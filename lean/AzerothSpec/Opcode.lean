/-
Opcode dispatch totality — Lean 4 model (opcode seam JEF-328,
slice JEF-376).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs P-OPC-1..P-OPC-10). This file models
the RUST behavior branch-for-branch. Where Rust and C++ diverge,
the divergence stays named at the exact definition it touches:
EXC-OPC-1..EXC-OPC-4 (silent-drop arms; the first three are
C++-faithful, the fourth is defensive-dead with no C++
counterpart) and D1/D2/D3 (filed as JEF-380..382). Nothing is
smoothed toward either side. Totality theorems over this model
and the 828-slot table comparison against Rust are the following
slices.

One-enumeration verdict (inventory JEF-375): ONE model, no
submodels. The pipeline is a single linear pure chain over one
table substrate: header range check, socket bypass, queue
admission (with the chat-type reroute), flood gate, status
filter — flood before status, as both codebases order it. The
table is DATA: pipeline steps take the slot metadata as an
input, and `opcodeTable` below carries all 828 slots so the
table slice can diff dispositions slot by slot. Handler
behavior stays OUT (see the substrate notes).

Rust sources:
* Registry: `vmangos-rs/crates/mangos-protocol/src/opcodes.rs`,
  generated table `.../src/opcode_table.rs` (`opcode_id` :9,
  `OPCODE_TABLE` :841; generator
  `vmangos-rs/scripts/opcode_table_gen.py`)
* Wire/session enums and header checks:
  `vmangos-rs/crates/mangos-protocol/src/world.rs`
* Admission core: `vmangos-rs/crates/mangosd/src/session_core.rs`
* Socket routing: `vmangos-rs/crates/mangosd/src/socket.rs`
* World-actor drain and log arms:
  `vmangos-rs/crates/mangosd/src/world_actor/tick.rs`, fan-in
  `.../src/world_actor.rs`

C++ oracle (all under `vmangos/src/game/`):
`Server/Protocol/Opcodes_1_12_1.h`, `Server/Protocol/Opcodes.h`,
`Server/Protocol/Opcodes.cpp`, `PacketProcessing.h`,
`Server/WorldSocket.cpp`, `Server/WorldSession.cpp`,
`Server/WorldSession.h`, `SharedDefines.h` (chat values),
`World.cpp` and `Maps/Map.cpp` (per-class passes, D2).

Substrate, uniform across the file:

* An opcode is its wire value as a `Nat` (Rust `u16` at the
  table, `u32` in the decoded header). There is deliberately no
  constructor-per-opcode type: slot 826 has no name in either
  source (the C++ enum jumps 825 to 827), so the enumeration is
  the 828-slot table function. Every slot has exactly one
  `(status, processing, registered)` class by construction.
* `OpcodeMeta` is the dispatch-relevant projection of a table
  row. The Rust `name` and `handler_name` strings (and the C++
  handler pointer) are OUT with handler behavior: no admission,
  flood, or status arm reads them — the socket and admission
  core read only `processing`, the status filter reads only
  `status`, and names appear only inside log format strings,
  which this model carries as level-plus-reason data. The
  276-handler census stays a Rust test fact (P-OPC-1).
* Packet bodies are OUT except one extraction input: the chat
  reroute reads the first four body bytes as a little-endian
  chat type, which enters as `Option Nat` (`none` = short
  body). `chatTypeFromBytes` pins the byte order.
* Session flags, flood counters, the flood sanction value, and
  the session-existence flag at the socket are explicit inputs.
  Their writers (login/logout flow, queue bookkeeping, config
  loading) are outside this seam.
* Counts and sizes are unbounded `Nat`. Wire sizes and flood
  counters stay far below every machine width on live paths, so
  no wrap arm is reachable in scope.

Explicitly OUT of this seam: handler behavior (the world-actor
Execute routing and every handler body, including the ping and
auth handler bodies behind the socket bypass and their internal
closes), log format strings and log sinks, socket and queue
concurrency, the per-class threading contracts behind the C++
queue classes (D2 collapses them; the collapse itself is
pinned), sniff and movement-anticheat logging hooks in the C++
queue step, and the anticheat action machinery behind a flood
refusal (D3; the allow/refuse decision and counters are IN).
Unresolved items U-OPC-1..U-OPC-3 from the inventory stay
unresolved here and are named at the definitions they touch.
-/

namespace AzerothSpec.Opcode

/-! ## Table vocabulary -/

/-- P-OPC-1: opcode slot count (Rust `NUM_MSG_TYPES`,
world.rs:17; C++ `NUM_MSG_TYPES = 828`,
Opcodes_1_12_1.h:830). -/
def numMsgTypes : Nat := 828

/-- P-OPC-4 (bound): largest accepted client packet size,
command included (Rust `MAX_CLIENT_PACKET_SIZE`, world.rs:25;
C++ literal `0x2800` in the malformed test,
WorldSocket.cpp:105). -/
def maxClientPacketSize : Nat := 0x2800

/-- Session states gating dispatch (Rust `SessionStatus`,
world.rs:78-85; C++ `enum SessionStatus`, Opcodes.h:140-148).
Constructor order is the shared numeric order on both sides. -/
inductive SessionStatus
  | authed
  | loggedIn
  | transfer
  | loggedInOrRecentlyLoggedOut
  | never
  | unhandled
deriving DecidableEq

/-- Numeric status code (Rust `#[repr(u8)]` discriminants,
world.rs:77-85; C++ enum values from `STATUS_AUTHED = 0`,
Opcodes.h:142-147). -/
def statusCode : SessionStatus → Nat
  | .authed => 0
  | .loggedIn => 1
  | .transfer => 2
  | .loggedInOrRecentlyLoggedOut => 3
  | .never => 4
  | .unhandled => 5

/-- Status from a raw code; codes from 6 have no status. No
table row carries one — the C++ switch still has a `default`
arm for them (WorldSession.cpp:520-522), which
`statusStepByCode` models; Rust has no such input at all (its
enum is closed, world.rs:78-85). See P-OPC-9. -/
def statusOfCode : Nat → Option SessionStatus
  | 0 => some .authed
  | 1 => some .loggedIn
  | 2 => some .transfer
  | 3 => some .loggedInOrRecentlyLoggedOut
  | 4 => some .never
  | 5 => some .unhandled
  | _ => none

/-- Packet-processing queue classes (Rust `PacketProcessing`,
world.rs:91-98; C++ `enum PacketProcessing`,
PacketProcessing.h:38-76). Order is the shared numeric order;
`maxType` is the droppable sentinel class on both sides. -/
inductive PacketProcessing
  | world
  | map
  | spells
  | movement
  | async
  | maxType
deriving DecidableEq

/-- Numeric processing code (Rust `#[repr(u8)]` discriminants,
world.rs:90-98; C++ values from `PACKET_PROCESS_WORLD = 0` to
`PACKET_PROCESS_MAX_TYPE`, PacketProcessing.h:38-76). -/
def processingCode : PacketProcessing → Nat
  | .world => 0
  | .map => 1
  | .spells => 2
  | .movement => 3
  | .async => 4
  | .maxType => 5

/-- Processing class from a raw code; codes from 6 have no
class. Table rows never carry one; the C++ queue step compares
with `>= PACKET_PROCESS_MAX_TYPE` (WorldSession.cpp:270)
where Rust compares equality with `MaxType`
(session_core.rs:32) — the same verdict on every row either
source can produce. -/
def processingOfCode : Nat → Option PacketProcessing
  | 0 => some .world
  | 1 => some .map
  | 2 => some .spells
  | 3 => some .movement
  | 4 => some .async
  | 5 => some .maxType
  | _ => none

/-- Alias `SELF_ITEMS` = map class (Rust world.rs:101; C++
`PACKET_PROCESS_SELF_ITEMS = PACKET_PROCESS_MAP`,
PacketProcessing.h:89). -/
def processingSelfItems : PacketProcessing := .map

/-- Alias `DB_QUERY` = async class (Rust world.rs:102; C++
PacketProcessing.h:95). -/
def processingDbQuery : PacketProcessing := .async

/-- Alias `CHANNEL` = world class (Rust world.rs:103; C++
PacketProcessing.h:103). -/
def processingChannel : PacketProcessing := .world

/-- Alias `GROUP` = world class (Rust world.rs:104; C++
PacketProcessing.h:112). -/
def processingGroup : PacketProcessing := .world

/-- Alias `GUILD` = world class (Rust world.rs:105; C++
PacketProcessing.h:121). -/
def processingGuild : PacketProcessing := .world

/-- One opcode registration, dispatch projection (Rust
`OpcodeMeta`, opcodes.rs:10-16; C++ `struct OpcodeHandler`,
Opcodes.h:152-158). The name and handler fields of both
records are OUT with handler behavior — see the file header. -/
structure OpcodeMeta where
  /-- Session state required by the slot. -/
  status : SessionStatus
  /-- Queue class of the slot. -/
  processing : PacketProcessing
  /-- Whether a registration row exists for the slot. -/
  registered : Bool
deriving DecidableEq

/-- P-OPC-1/P-OPC-9: fallback row for unregistered slots
(Rust `EMPTY_OPCODE_META`, opcodes.rs:20-26; C++
`Opcodes::emptyHandler`, Opcodes.cpp:31, returned by
`operator[]`, Opcodes.h:190-196). Both unregistered slots
(512 and 826) carry exactly this projection in the table. -/
def emptyOpcodeMeta : OpcodeMeta :=
  ⟨.unhandled, .maxType, false⟩

/-- P-OPC-1: all 828 slots in wire order, dispatch projection
(Rust `OPCODE_TABLE`, opcode_table.rs:841, generated from the
C++ registrations in Opcodes.cpp `BuildOpcodeList` by
`opcode_table_gen.py`; numeric ids Opcodes_1_12_1.h:1-830).
Census: 826 registered, 525 never-class (521 of them also
maxType; the other four are slots 87, 129, 458, 493), sole
loggedIn-plus-maxType row at slot 112, unregistered slots 512
(named in the C++ enum at Opcodes_1_12_1.h:515 with no
registration) and 826 (the enum gap,
Opcodes_1_12_1.h:828-829). Slot `i` of this list is wire
opcode `i`. The literal was transcribed mechanically from the
Rust table; the following slices prove its census and diff
every slot. -/
def opcodeTable : List OpcodeMeta :=
  [
    -- slots 0–31
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 32–63
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.authed, .world, true⟩, ⟨.authed, .world, true⟩,
    ⟨.authed, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.authed, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 64–95
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.authed, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .async, true⟩, ⟨.never, .async, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .async, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .async, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .async, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 96–127
    ⟨.loggedIn, .async, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 128–159
    ⟨.never, .maxType, true⟩, ⟨.never, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    -- slots 160–191
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩,
    -- slots 192–223
    ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.transfer, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 224–255
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .movement, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    -- slots 256–287
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedInOrRecentlyLoggedOut, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    -- slots 288–319
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .spells, true⟩, ⟨.loggedIn, .spells, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .spells, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .spells, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .spells, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 320–351
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .spells, true⟩, ⟨.loggedIn, .spells, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    -- slots 352–383
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .spells, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .async, true⟩,
    -- slots 384–415
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 416–447
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 448–479
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .async, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 480–511
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩,
    -- slots 512–543
    ⟨.unhandled, .maxType, false⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedInOrRecentlyLoggedOut, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 544–575
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 576–607
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 608–639
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    -- slots 640–671
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 672–703
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.authed, .map, true⟩,
    -- slots 704–735
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .async, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.authed, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.loggedIn, .movement, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .movement, true⟩,
    -- slots 736–767
    ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.authed, .world, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 768–799
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .map, true⟩,
    ⟨.loggedIn, .map, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    -- slots 800–827
    ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.loggedIn, .world, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩,
    ⟨.never, .maxType, true⟩, ⟨.never, .maxType, true⟩, ⟨.unhandled, .maxType, false⟩, ⟨.never, .maxType, true⟩,
  ]

/-- Metadata for any slot in range, unregistered included;
`none` exactly out of range (Rust `opcode_meta`,
opcodes.rs:30-32). The C++ spelling splits in two:
`operator[]` (Opcodes.h:190-196) never fails because the
range test already ran at the socket, and `LookupOpcode`
(Opcodes.h:180-186) is the registered-only form below. Rust
keeps the failure as data — that extra `none` arm is the
structural half of EXC-OPC-4 (see `drainFrom`). -/
def opcodeMeta (opcode : Nat) : Option OpcodeMeta :=
  opcodeTable[opcode]?

/-- Registered-only lookup (Rust `lookup_opcode`,
opcodes.rs:36-38; C++ `LookupOpcode`, Opcodes.h:180-186,
which returns null for unregistered ids). -/
def lookupOpcode (opcode : Nat) : Option OpcodeMeta :=
  (opcodeMeta opcode).filter (fun m => m.registered)

/-! ## Header range check -/

/-- P-OPC-4: a rejected client header, decoded values kept
for the log line (Rust `MalformedHeader`, world.rs:209-213).
C++ keeps no such value: one combined test logs size and
command directly (WorldSocket.cpp:105-108). The three-way
split is Rust-only presentation; the predicate is shared
(see `headerCheck`). -/
inductive MalformedHeader
  | sizeTooSmall (size opcode : Nat)
  | sizeTooLarge (size opcode : Nat)
  | opcodeOutOfRange (size opcode : Nat)
deriving DecidableEq

/-- Decoded size of a rejected header (Rust
`MalformedHeader::size`, world.rs:218-224; C++ log argument
`header->size`, WorldSocket.cpp:107). -/
def malformedSize : MalformedHeader → Nat
  | .sizeTooSmall s _ => s
  | .sizeTooLarge s _ => s
  | .opcodeOutOfRange s _ => s

/-- Decoded opcode of a rejected header (Rust
`MalformedHeader::opcode`, world.rs:228-234; C++ log argument
`header->cmd`, WorldSocket.cpp:107). -/
def malformedOpcode : MalformedHeader → Nat
  | .sizeTooSmall _ o => o
  | .sizeTooLarge _ o => o
  | .opcodeOutOfRange _ o => o

/-- P-OPC-4: header validation — `none` accepts, `some`
rejects (Rust `ClientHeader::decode` tests, world.rs:287-304,
in written order: too small, too large, out of range; C++ one
combined test `(size < 4) || (size > 0x2800) || (cmd >=
NUM_MSG_TYPES)`, WorldSocket.cpp:105). Same predicate and
same log text on both sides; what happens next diverges —
that is D1, named at `inboundPacket`. Decryption and byte
order sit outside the decision: arguments arrive decoded. -/
def headerCheck (size opcode : Nat) : Option MalformedHeader :=
  if size < 4 then some (.sizeTooSmall size opcode)
  else if size > maxClientPacketSize then
    some (.sizeTooLarge size opcode)
  else if opcode ≥ numMsgTypes then
    some (.opcodeOutOfRange size opcode)
  else none

/-- Payload bytes after the client header (Rust
`ClientHeader::payload_len`, world.rs:310-312; C++
`header->size - sizeof(header->cmd)`, WorldSocket.cpp:111).
Only accepted headers reach a payload read, where the size is
at least 4; the subtraction stays total here. -/
def payloadLen (size : Nat) : Nat :=
  size - 4

/-! ## Socket bypass -/

/-- Ping opcode, handled at the socket (Rust
`opcode::CMSG_PING`, world.rs:38, table id
opcode_table.rs:486; C++ `CMSG_PING = 476`,
Opcodes_1_12_1.h:479). Its table row (never/maxType,
opcode_table.rs:4175) is never consulted — see P-OPC-2. -/
def cmsgPing : Nat := 476

/-- Auth-session opcode, handled at the socket (Rust
`opcode::CMSG_AUTH_SESSION`, world.rs:41, table id
opcode_table.rs:503; C++ `CMSG_AUTH_SESSION = 493`,
Opcodes_1_12_1.h:496). Its table row is one of the four
never-class rows with a live queue class
(opcode_table.rs:4294) and is still never consulted —
see P-OPC-2. -/
def cmsgAuthSession : Nat := 493

/-- Socket routing verdict for an accepted header (Rust
`handle_packet` match, socket.rs:250-289; C++
`_HandleCompleteReceivedPacket` switch,
WorldSocket.cpp:159-180). -/
inductive SocketRoute
  | ping
  | auth
  | closeReauth
  | closeUnauthed
  | forward
deriving DecidableEq

/-- P-OPC-2/P-OPC-3: routing before any table lookup. Ping
and auth are handled at the socket in both sources (Rust
socket.rs:251-261; C++ WorldSocket.cpp:161-170); a second
auth packet on a live session closes with an error log (Rust
socket.rs:253-259; C++ WorldSocket.cpp:164-168, same text);
any other opcode without a session closes with an error log
(Rust socket.rs:263-271; C++ WorldSocket.cpp:171-175, same
text). Everything else proceeds to queue admission. The ping
and auth handler bodies behind the first two arms — parses,
their own session tests, replies — are handler behavior and
stay OUT. -/
def socketRoute (opcode : Nat) (hasSession : Bool) :
    SocketRoute :=
  if opcode = cmsgPing then .ping
  else if opcode = cmsgAuthSession then
    if hasSession then .closeReauth else .auth
  else if hasSession then .forward else .closeUnauthed

/-! ## Queue admission -/

/-- Chat opcode, the only rerouted slot (Rust table id
opcode_table.rs:159, row loggedIn/world at
opcode_table.rs:1886; C++ `CMSG_MESSAGECHAT = 149`,
Opcodes_1_12_1.h:152). -/
def cmsgMessageChat : Nat := 149

/-- Chat type from the first four body bytes, little-endian
(Rust `u32::from_le_bytes`, session_core.rs:29; C++ raw
`uint32` read of the body, WorldSession.cpp:264 — the same
value on the little-endian wire; Rust spells the order, so
the model does too). Bytes mask to their low eight bits, the
`u8` reading. This decode is the whole body read of this
seam: callers pass its result (or `none` for a short body)
as the chat extraction input. -/
def chatTypeFromBytes (b0 b1 b2 b3 : Nat) : Nat :=
  (b0 % 256) + 256 * ((b1 % 256) + 256 * ((b2 % 256) +
    256 * (b3 % 256)))

/-- P-OPC-5 (reroute table): queue class by chat type (Rust
`chat_processing`, session_core.rs:41-49; C++
`GetChatPacketProcessingType`, WorldSession.cpp:220-250).
Hex values are the shared chat-type table (SharedDefines.h:
say `0x00` :1207, party `0x01` :1208, raid `0x02` :1209,
guild `0x03` :1210, officer `0x04` :1211, yell `0x05` :1212,
whisper `0x06` :1213, emote `0x08` :1215, channel `0x0E`
:1221, DND `0x15` :1228, raid leader/warning
`0x57`/`0x58` :1301-1302, battleground pair
`0x5C`/`0x5D` :1308-1309) — the same eleven async and three
map values on both sides at the 1.12.1 build, world class
otherwise. -/
def chatProcessing (chatType : Nat) : PacketProcessing :=
  match chatType with
  | 0x0E | 0x06 | 0x01 | 0x03 | 0x04 | 0x02 | 0x57 | 0x58
  | 0x5C | 0x5D | 0x15 => .async
  | 0x00 | 0x08 | 0x05 => .map
  | _ => .world

/-- Queue-class verdict for an admitted packet (Rust
`QueueAdmission`, session_core.rs:15-22; C++ has no such
value — `QueuePacket` either returns early or enqueues,
WorldSession.cpp:252-282). -/
inductive QueueAdmission
  | queue (queueClass : PacketProcessing)
  | dropSilently
deriving DecidableEq

/-- P-OPC-5: chat reroute, then the maxType drop (Rust
`queue_admission`, session_core.rs:27-36; C++
`WorldSession::QueuePacket`, WorldSession.cpp:252-282 —
sniff and movement-log hooks there are OUT). A chat packet
with at least four body bytes (`chatType` is `some`) takes
the rerouted class and never sees the maxType test; every
other packet, short chat bodies included, falls through to
its table class. The input contract is that `chatType` is
`some` only for the chat opcode with a long enough body; the
value is ignored for other opcodes, as in both sources.

EXC-OPC-1 (named here, at the `maxType` arm): all 524
maxType slots — 521 never-class rows, slot 112, and both
unregistered slots — vanish with no log on either side
(Rust session_core.rs:32-34 feeding socket.rs:274; C++
WorldSession.cpp:270-278, where the skip log sits commented
out). C++-faithful, kept silent here by construction:
`dropSilently` carries no log data. -/
def queueAdmission (row : OpcodeMeta) (opcode : Nat)
    (chatType : Option Nat) : QueueAdmission :=
  let rerouted :=
    if opcode = cmsgMessageChat then chatType.map chatProcessing
    else none
  match rerouted with
  | some p => .queue p
  | none =>
    if row.processing = .maxType then .dropSilently
    else .queue row.processing

/-- P-OPC-10 (D2, named here): fan-in to the one session
queue. Rust computes a class at admission and throws it away
at the send (`Queue(_)` at socket.rs:275; `session_core`
:16-18 keeps it only for a future full port), appends to a
single per-session FIFO (world_actor.rs:2186-2189), and
drains it front-first (tick.rs:426) — so this step records
the opcode only, in arrival order. C++ keeps five queues
(WorldSession.h:784) drained in separate per-class passes
(World.cpp:1954-1955, World.cpp:2751, Maps/Map.cpp:865-866),
which can order the same arrivals differently. The collapse
is modeled as-is; no pass structure is invented. Queue
elements are bare opcodes because the drain re-reads the
table row and the body beyond the chat type is handler
input (OUT). -/
def enqueuePacket (queue : List Nat) (opcode : Nat) :
    List Nat :=
  queue ++ [opcode]

/-! ## Log and close vocabulary -/

/-- Log levels carried by dispositions (Rust log levels at
the arms in tick.rs:803-845 and socket.rs:188-270; C++
`LOG_LVL_BASIC`/`LOG_LVL_DEBUG`/`LOG_LVL_ERROR` at the same
arms in WorldSession.cpp:285,514-522 and
WorldSocket.cpp:107,166,173). Format strings stay OUT; the
reason rides in the dispatch or close value itself. -/
inductive LogLevel
  | basic
  | debug
  | error
deriving DecidableEq

/-- Why the socket closed a connection (Rust `Flow::Close`
arms in socket.rs:186-197 and :253-271; C++ `Fail` returns
in WorldSocket.cpp:164-175 plus the malformed arm whose
shape diverges — D1 at `inboundPacket`). -/
inductive CloseReason
  | malformed (m : MalformedHeader)
  | reauth
  | unauthed
deriving DecidableEq

/-! ## Status filter -/

/-- The four independent session flags the filter reads
(Rust `SessionCore` fields, session_core.rs:123-129; C++
reads the player pointer, its in-world test, the
recently-logged-out flag, and the in-queue flag,
WorldSession.cpp:472-512 over WorldSession.h state). Rust
splits player presence and in-world into two flags; the
model keeps that split. Writers of the flags (login and
logout flow) are outside this seam. -/
structure SessionFlags where
  /-- A player object exists for the session. -/
  hasPlayer : Bool
  /-- The player is in the world (not transferring). -/
  playerInWorld : Bool
  /-- A logout happened recently on this session. -/
  recentlyLoggedOut : Bool
  /-- The session still sits in the login queue. -/
  inQueue : Bool
deriving DecidableEq

/-- The four unexpected-opcode reasons, text-identical on
both sides (Rust reason strings, session_core.rs:189-217;
C++ `LogUnexpectedOpcode` call sites,
WorldSession.cpp:478-504, helper at :285). Carried as data;
the strings themselves stay OUT. -/
inductive UnexpectedReason
  | notLoggedIn
  | notLoggedInNotRecent
  | stillInWorld
  | stillInQueue
deriving DecidableEq

/-- Outcome of the queued-packet filter for one packet (Rust
`Dispatch`, session_core.rs:53-71, kept variant-for-variant;
C++ has no such value — `ProcessPackets` logs or executes
inline, WorldSession.cpp:470-523). The `dropWrongStatus`
variant is never produced from a table status on either
side; see P-OPC-9 at `statusStepByCode`. -/
inductive Dispatch
  | execute
  | dropUnexpected (reason : UnexpectedReason)
  | dropSilent
  | dropNotAllowed
  | dropUnhandled
  | dropWrongStatus
  | floodBreak
deriving DecidableEq

/-- P-OPC-6/P-OPC-7: the status match for one queued packet,
returning the verdict and the updated flags (Rust match in
`SessionCore::process`, session_core.rs:183-225; C++ switch
in `ProcessPackets`, WorldSession.cpp:470-523). Only the
authed execute arm writes state: it clears the
recently-logged-out flag before the handler runs (Rust
session_core.rs:219; C++ WorldSession.cpp:510 — P-OPC-7).
Log levels per verdict live at `logLevelOfDispatch`.

EXC-OPC-2 (named here, loggedIn arm): no player but recently
logged out drops with no log — lag-delayed packets (Rust
session_core.rs:186-187 to the empty arm at tick.rs:810;
C++ WorldSession.cpp:474-479). C++-faithful.

EXC-OPC-3 (named here, loggedIn arm): player present but
not in world drops with no log — transfer lag (Rust
session_core.rs:191-195 to tick.rs:810; C++
WorldSession.cpp:480-484, comment only). C++-faithful.
These two arms are the only silent drops of the queued
stage. -/
def statusStep (status : SessionStatus) (flags : SessionFlags) :
    Dispatch × SessionFlags :=
  match status with
  | .loggedIn =>
    if !flags.hasPlayer then
      if flags.recentlyLoggedOut then (.dropSilent, flags)
      else (.dropUnexpected .notLoggedIn, flags)
    else if flags.playerInWorld then (.execute, flags)
    else (.dropSilent, flags)
  | .loggedInOrRecentlyLoggedOut =>
    if !flags.hasPlayer && !flags.recentlyLoggedOut then
      (.dropUnexpected .notLoggedInNotRecent, flags)
    else (.execute, flags)
  | .transfer =>
    if !flags.hasPlayer then
      (.dropUnexpected .notLoggedIn, flags)
    else if flags.playerInWorld then
      (.dropUnexpected .stillInWorld, flags)
    else (.execute, flags)
  | .authed =>
    if flags.inQueue then
      (.dropUnexpected .stillInQueue, flags)
    else (.execute, { flags with recentlyLoggedOut := false })
  | .never => (.dropNotAllowed, flags)
  | .unhandled => (.dropUnhandled, flags)

/-- P-OPC-9 (wrong-status arm): the status match over a raw
code. Codes with no status take the wrong-status drop —
present as the C++ switch `default` (WorldSession.cpp:
520-522, error log) and as a Rust `Dispatch` variant that
`process` never constructs because its match is exhaustive
over the closed enum (session_core.rs:66, matched only at
tick.rs:825-831). Dead from every table row on both sides;
kept as its own arm so the totality slice can prove exactly
that instead of the model hiding it. -/
def statusStepByCode (code : Nat) (flags : SessionFlags) :
    Dispatch × SessionFlags :=
  match statusOfCode code with
  | some s => statusStep s flags
  | none => (.dropWrongStatus, flags)

/-! ## Flood gate -/

/-- Per-update flood counters (Rust `FloodCounters`,
session_core.rs:75-79; C++ `m_floodPacketsCount` indexed by
the flood enum, WorldSession.h:124-127 and :786). Field
order matches both. Reset per update at `drainPackets`. -/
structure FloodCounters where
  /-- Counted packets this update. -/
  total : Nat
  /-- Slow-class packets (very-slow included). -/
  slow : Nat
  /-- Very-slow-class packets. -/
  verySlow : Nat
deriving DecidableEq

/-- P-OPC-8: opcodes waved through with no counting, wire
values in source order (Rust `FLOOD_EXEMPT`,
session_core.rs:82-93; C++ exempt switch,
WorldSession.cpp:1172-1182). The ten values agree
element-for-element. -/
def floodExemptList : List Nat :=
  [94, 96, 386, 86, 80, 82, 84, 151, 600, 98]

/-- Exempt test (Rust `FLOOD_EXEMPT.contains`,
session_core.rs:146; C++ early `return true`,
WorldSession.cpp:1182). -/
def floodExemptB (opcode : Nat) : Bool :=
  floodExemptList.contains opcode

/-- P-OPC-8: very-slow opcodes, wire values in source order
(Rust `FLOOD_VERY_SLOW`, session_core.rs:96-108; C++
fallthrough case block, WorldSession.cpp:1191-1202). The
eleven values agree element-for-element. -/
def floodVerySlowList : List Nat :=
  [54, 55, 56, 172, 445, 448, 454, 705, 568, 61, 519]

/-- Very-slow test (Rust `FLOOD_VERY_SLOW.contains`,
session_core.rs:150; C++ case labels,
WorldSession.cpp:1191-1201). -/
def floodVerySlowB (opcode : Nat) : Bool :=
  floodVerySlowList.contains opcode

/-- P-OPC-8: slow-only opcodes, wire values in source order
(Rust `FLOOD_SLOW`, session_core.rs:111-117; C++ case block
after the fallthrough, WorldSession.cpp:1204-1209). The
five values agree element-for-element. -/
def floodSlowList : List Nat :=
  [75, 105, 106, 418, 416]

/-- Slow-only test (Rust `FLOOD_SLOW.contains`,
session_core.rs:153; C++ case labels,
WorldSession.cpp:1204-1208). -/
def floodSlowB (opcode : Nat) : Bool :=
  floodSlowList.contains opcode

/-- Very-slow allowance per update (Rust `very_slow <= 2`,
session_core.rs:156; C++ refusal above 2,
WorldSession.cpp:1217). -/
def floodVerySlowLimit : Nat := 2

/-- Slow allowance per update (Rust `slow <= 8`,
session_core.rs:156; C++ refusal above 8,
WorldSession.cpp:1219). -/
def floodSlowLimit : Nat := 8

/-- Total allowance per update (Rust `total <= 300`,
session_core.rs:156; C++ refusal above 300,
WorldSession.cpp:1221). -/
def floodTotalLimit : Nat := 300

/-- P-OPC-8: the allow test with counting, returning the
verdict and updated counters (Rust `allow_packet`,
session_core.rs:145-157; C++ `AllowPacket`,
WorldSession.cpp:1167-1231). Exempt packets return allowed
with counters untouched; every other packet increments the
total first, then its class counters — very-slow packets
also count as slow, the C++ fallthrough at :1202-1209 that
Rust spells out at :150-152 — and the verdict compares the
incremented values, so a refusal still leaves the counts
raised on both sides.

D3 (named here): on refusal the mechanisms diverge — Rust
logs an AntiFlood error at the drain and kicks on a sanction
bit (tick.rs:832-848, see `floodKicks`), C++ runs an
anticheat action with a configured sanction inside this
test (WorldSession.cpp:1223-1228). The decision and the
counters agree; the action and its log text stay OUT.
U-OPC-1 (the C++ sanction default against Rust's) stays
open at `floodKicks`. -/
def allowPacket (flood : FloodCounters) (opcode : Nat) :
    Bool × FloodCounters :=
  if floodExemptB opcode then (true, flood)
  else
    let total := flood.total + 1
    let slow :=
      if floodVerySlowB opcode || floodSlowB opcode then
        flood.slow + 1
      else flood.slow
    let verySlow :=
      if floodVerySlowB opcode then flood.verySlow + 1
      else flood.verySlow
    (verySlow ≤ floodVerySlowLimit && slow ≤ floodSlowLimit &&
      total ≤ floodTotalLimit,
     ⟨total, slow, verySlow⟩)

/-- D3 (kick half, named here): whether a flood refusal
disconnects, from the raw sanction value (Rust
`antiflood_sanction & SANCTION_KICK` with the bit at
world_actor.rs:218, tested at tick.rs:846-848, disconnect
after the session loop at tick.rs:854-856; configured in
lib.rs:601 with default 8 — the kick bit itself, so the
default kicks). C++ instead hands its configured sanction
to the anticheat action (WorldSession.cpp:1226); whether
that default maps to the same kick is U-OPC-1, left open.
Modeled as Rust behaves. -/
def floodKicks (sanction : Nat) : Bool :=
  Nat.testBit sanction 3

/-! ## Queued processing -/

/-- Per-session filter state: flags plus flood counters
(Rust `SessionCore`, session_core.rs:123-129; C++ the same
state spread over `WorldSession` fields, read in
WorldSession.cpp:463-512 and :1167-1231). -/
structure SessionState where
  /-- Session flags for the status filter. -/
  flags : SessionFlags
  /-- Flood counters for the current update. -/
  flood : FloodCounters
deriving DecidableEq

/-- One queued packet through flood, then status (Rust
`SessionCore::process` whole, session_core.rs:179-226 —
allow test first at :180-182, status match after; C++
`ProcessPackets` loop body, WorldSession.cpp:463-464 then
:470-523). Order matters and is kept: a flood refusal never
reaches the status match, so it cannot clear the
recently-logged-out flag the way an authed execute does. A
refusal still carries the incremented counters out (see
`allowPacket`). The metadata arrives as an input, as the
Rust call passes the looked-up row. -/
def processPacket (state : SessionState) (row : OpcodeMeta)
    (opcode : Nat) : Dispatch × SessionState :=
  let (allowed, flood') := allowPacket state.flood opcode
  if !allowed then
    (.floodBreak, { state with flood := flood' })
  else
    let (d, flags') := statusStep row.status state.flags
    (d, ⟨flags', flood'⟩)

/-- Final per-packet disposition (inventory verdict:
execute, logged drop, silent drop, close). The two socket
variants refine execution for the bypass arms: ping and auth
are handled without ever reaching the queued dispatch, and
folding them into `execute` would hide that. `close` and
the logged drop carry their log level; the silent drop
carries nothing, which is the point (EXC-OPC-1..3). The
dispatch inside a logged drop keeps the reason. -/
inductive Disposition
  | execute
  | dropLogged (level : LogLevel) (dispatch : Dispatch)
  | dropSilent
  | close (level : LogLevel) (reason : CloseReason)
  | socketPing
  | socketAuth
deriving DecidableEq

/-- P-OPC-6 (log map): level at which a verdict logs, or
`none` when it does not (Rust arms, tick.rs:803-850 —
unexpected debug :803-809, silent empty :810, not-allowed
error :811-817, unhandled debug :818-824, wrong-status
error :825-831, flood error :832-850; C++ levels at
WorldSession.cpp:285 and :514-522 agree verdict for
verdict). The flood level is Rust-side presentation: C++
acts inside the allow test instead (D3). -/
def logLevelOfDispatch : Dispatch → Option LogLevel
  | .execute => none
  | .dropUnexpected _ => some .debug
  | .dropSilent => none
  | .dropNotAllowed => some .error
  | .dropUnhandled => some .debug
  | .dropWrongStatus => some .error
  | .floodBreak => some .error

/-- Queued-stage verdict as a final disposition (Rust drain
arms, tick.rs:802-850; C++ inline outcomes,
WorldSession.cpp:470-523). A flood break lands as a logged
drop of the popped packet; stopping the queue and the
optional disconnect are drain-level facts at `drainFrom`
and `floodKicks`, not properties of this packet alone. -/
def dispositionOfDispatch (d : Dispatch) : Disposition :=
  match d with
  | .execute => .execute
  | .dropSilent => .dropSilent
  | .dropUnexpected _ => .dropLogged .debug d
  | .dropNotAllowed => .dropLogged .error d
  | .dropUnhandled => .dropLogged .debug d
  | .dropWrongStatus => .dropLogged .error d
  | .floodBreak => .dropLogged .error d

/-- Socket-stage outcome: finished at the socket with a
final disposition, or queued for the drain (Rust
`Flow::Continue` split at socket.rs:273-288; C++
`HandlerResult::Okay` after `QueuePacket`,
WorldSocket.cpp:177-179). -/
inductive SocketStage
  | done (d : Disposition)
  | queued
deriving DecidableEq

/-- The whole inbound path up to the queue: header check,
socket bypass, queue admission (Rust `drain_frames` header
arm at socket.rs:181-197 feeding `handle_packet` at
:250-289; C++ `DoRecvIncomingData` at
WorldSocket.cpp:82-140 feeding
`_HandleCompleteReceivedPacket` at :142-180). The metadata
input is the caller's table row for the opcode (Rust looks
it up only in the admitted arm, socket.rs:272); it is read
on no other arm, table rows for ping and auth included
(P-OPC-2).

D1 (named here, malformed arm): Rust logs at basic level
and closes, then shuts the stream down (socket.rs:186-197
and :160). C++ logs the same text and simply returns from
the read callback — no close, no next read armed
(WorldSocket.cpp:105-109) — so the connection stalls where
Rust disconnects. Modeled as Rust behaves. What becomes of
the stalled C++ socket later is U-OPC-2, left open.

D2 touches the queued arm: the admission class is dropped
here, exactly as at socket.rs:275 (see `enqueuePacket`).
EXC-OPC-1 rides the silent arm (see `queueAdmission`). -/
def inboundPacket (row : OpcodeMeta) (pktSize opcode : Nat)
    (hasSession : Bool) (chatType : Option Nat) :
    SocketStage :=
  match headerCheck pktSize opcode with
  | some m => .done (.close .basic (.malformed m))
  | none =>
    match socketRoute opcode hasSession with
    | .ping => .done .socketPing
    | .auth => .done .socketAuth
    | .closeReauth => .done (.close .error .reauth)
    | .closeUnauthed => .done (.close .error .unauthed)
    | .forward =>
      match queueAdmission row opcode chatType with
      | .dropSilently => .done .dropSilent
      | .queue _ => .queued

/-! ## Update drain -/

/-- Result of draining one session queue for one update
(Rust per-session loop, tick.rs:422-856; C++ one
`ProcessPackets` pass, WorldSession.cpp:456-558, modulo
the D2 class collapse). -/
structure DrainResult where
  /-- Verdict per processed packet, in queue order. -/
  dispatches : List Dispatch
  /-- Packets left queued (only after a flood break). -/
  remaining : List Nat
  /-- Filter state after the pass. -/
  state : SessionState
  /-- Out-of-range packets silently skipped (EXC-OPC-4). -/
  skippedUnknown : Nat
  /-- Whether a flood refusal disconnects (D3 kick half). -/
  floodKicked : Bool
deriving DecidableEq

/-- P-OPC-8/P-OPC-10 (loop body): pop front-first, process,
stop at a flood break with the rest still queued (Rust
while loop, tick.rs:426-852 — pop at :426, flood arm breaks
at :832-850; C++ while loop, WorldSession.cpp:460-464 —
the pop inside the loop test means a refusal also consumes
the popped packet there). Handler execution behind an
execute verdict is OUT; the verdict list is the observable.

EXC-OPC-4 (named here, `none` arm): an out-of-range opcode
in the queue is silently skipped and the loop continues
(Rust tick.rs:428-429). Unreachable in production — the
socket header check rejects such opcodes first
(socket.rs:181-197 over world.rs:299-304) — and with no C++
counterpart, since `operator[]` cannot fail
(Opcodes.h:190-196); the nearest C++ arm, the second range
test at WorldSocket.cpp:146-150, is dead the same way
(P-OPC-9). Defensive-dead, counted here so the table slice
can prove the count is always zero on socket-fed queues. -/
def drainFrom (sanction : Nat) (state : SessionState) :
    List Nat → DrainResult
  | [] => ⟨[], [], state, 0, false⟩
  | op :: rest =>
    match opcodeMeta op with
    | none =>
      let r := drainFrom sanction state rest
      { r with skippedUnknown := r.skippedUnknown + 1 }
    | some row =>
      let (d, state') := processPacket state row op
      if d = .floodBreak then
        ⟨[d], rest, state', 0, floodKicks sanction⟩
      else
        let r := drainFrom sanction state' rest
        { r with dispatches := d :: r.dispatches }

/-- One update of one session queue, flood reset included
(Rust tick.rs:422-425 over `begin_update` at
session_core.rs:138-140; C++ reset at the head of `Update`,
WorldSession.cpp:373-374, before `ProcessPackets` at :377).
Rust skips the reset entirely when the queue is empty
(tick.rs:422-424) where C++ resets on every update — kept
as Rust behaves; the counters are only ever read after a
reset on either side, so no verdict can tell the two
apart. -/
def drainPackets (sanction : Nat) (state : SessionState)
    (queue : List Nat) : DrainResult :=
  match queue with
  | [] => ⟨[], [], state, 0, false⟩
  | _ :: _ =>
    drainFrom sanction { state with flood := ⟨0, 0, 0⟩ } queue

end AzerothSpec.Opcode
