/-
Golden-vector generator over the opcode dispatch model (JEF-328,
slice JEF-378).

`lake exe oracle opcode` prints one JSON object per line (JSONL)
to stdout. Each line pins one dispatch input to the model's
output:

  {"id":0,"fn":"consts","in":{},"lean":{...},"pins":[...]}

Schema notes (the Rust DRT in
`vmangos-rs/crates/mangosd/src/opcode_table_tests.rs` parses
exactly this shape; keep the two in sync):

* `"fn"` is one of `consts`, `slot`, `status`, `chat`,
  `chatbody`, `header`, `flood`.
* `consts` carries the shared numeric pins (table size, bypass
  opcodes, chat opcode, max packet size).
* `slot` carries one vector per opcode 0..828: the row
  (`status`/`processing` codes, `registered`), the queue
  admission for an empty body (`admission` + `class` when
  queued), and the status verdict under canonical logged-in
  flags (`canonical` + `canonFlags`). The Rust side diffs the
  row against `OPCODE_TABLE`, the admission against the real
  `queue_admission`, and the canonical verdict against the
  real `SessionCore::process`.
* `status` carries the full 6-status by 16-flag-census (96
  vectors) through `statusStep`: verdict + updated flags, each
  with the representative opcode the Rust side replays.
* `chat` maps chat types to queue classes; `chatbody` runs
  `queueAdmission` over real bodies (reroute, short-body
  fallthrough, non-chat ignore, byte order).
* `header` runs `headerCheck` over size/opcode pairs (written
  priority, boundaries, u16/u32 edges); `flood` replays
  `allowPacket` over opcode sequences (per-opcode probes +
  boundary sequences).
* Status/processing classes travel as their numeric codes (the
  shared `repr(u8)` order); verdicts as short strings;
  `"pins"` lists inventory tags the Rust test requires hit
  (exact counts for the census pins).
* No floats, no nulls, no escaping: objects, strings, small
  integers, booleans, and arrays of those only.

Coverage and classification only, as in the model: handler
behavior stays OUT. Families with no callable Rust unit carry
no vectors here (the SRP/CBT-18 precedent, named in
`agent-docs/spec-mapping.md`): the socket route (inline async in
`socket.rs`; the two opcode constants ARE diffed via
`consts`), the drain composition (inline in `tick.rs`; every
called unit IS diffed), the flood kick bit (private const +
inline test), and the EXC-OPC-4 skip (unreachable; proven zero
in `OpcodeTheorems`).

Silent arms stay named, never smoothed: `exc-opc-1` marks the
524 maxType queue silences, `exc-opc-2`/`exc-opc-3` the two
logged-in status silences, `bypass-row` the ping/auth rows
whose admission value is counterfactual (production never
consults them, P-OPC-2). Any further silent arm the DRT finds
fails loudly instead of drifting.
-/

import AzerothSpec.Opcode
import AzerothSpec.Gen

namespace AzerothSpec.OpcodeGen

open AzerothSpec.Opcode
open AzerothSpec.Gen

/-! ## JSON rendering -/

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

def jPins (pins : List String) : String :=
  jArr (pins.map jStr)

def jNats (xs : List Nat) : String :=
  jArr (xs.map toString)

def jBools (xs : List Bool) : String :=
  jArr (xs.map jBool)

def jVerdicts (xs : List Bool) : String :=
  jArr (xs.map fun b => jStr (if b then "allow" else "deny"))

/-! ## Verdict encodings (the Rust test maps to these same strings) -/

/-- Short status tag for pins. -/
def statusTag : SessionStatus → String
  | .authed => "authed"
  | .loggedIn => "loggedIn"
  | .transfer => "transfer"
  | .loggedInOrRecentlyLoggedOut => "lrolo"
  | .never => "never"
  | .unhandled => "unhandled"

/-- Dispatch verdict encoding. -/
def dispatchStr : Dispatch → String
  | .execute => "execute"
  | .dropUnexpected .notLoggedIn => "unexpected:notLoggedIn"
  | .dropUnexpected .notLoggedInNotRecent => "unexpected:notLoggedInNotRecent"
  | .dropUnexpected .stillInWorld => "unexpected:stillInWorld"
  | .dropUnexpected .stillInQueue => "unexpected:stillInQueue"
  | .dropSilent => "silent"
  | .dropNotAllowed => "notAllowed"
  | .dropUnhandled => "unhandled"
  | .dropWrongStatus => "wrongStatus"
  | .floodBreak => "floodBreak"

/-- Flags as a four-bool list in field order. -/
def flagsBools (f : SessionFlags) : List Bool :=
  [f.hasPlayer, f.playerInWorld, f.recentlyLoggedOut, f.inQueue]

/-- Canonical logged-in session: player present and in world,
fresh login, out of the queue. Every slot's `canonical`
verdict runs under these flags. -/
def canonFlags : SessionFlags := ⟨true, true, false, false⟩

/-! ## `consts`: shared numeric pins -/

def constsPayloads : List (String × String × String × List String) :=
  [("consts", jObj [],
    jObj [("numMsgTypes", toString numMsgTypes),
      ("ping", toString cmsgPing),
      ("auth", toString cmsgAuthSession),
      ("chat", toString cmsgMessageChat),
      ("maxPkt", toString maxClientPacketSize)],
    ["consts"])]

/-! ## `slot`: all 828 rows plus per-slot pipeline verdicts -/

/-- The eight authed slots (model census pin). -/
def authedSlots : List Nat := [54, 55, 56, 61, 84, 703, 711, 743]

/-- The four never-class rows with a live queue class. -/
def liveNeverSlots : List Nat := [87, 129, 458, 493]

/-- The two logged-in-or-recently-logged-out slots. -/
def lroloSlots : List Nat := [284, 523]

/-- The two unregistered slots. -/
def unregisteredSlots : List Nat := [512, 826]

def slotPins (opcode : Nat) (row : OpcodeMeta)
    (canon : Dispatch) : List String :=
  let base := ["slot", "st:" ++ statusTag row.status]
  let base := if row.processing = .maxType then base ++ ["exc-opc-1"] else base
  let base :=
    if !row.registered then base ++ ["unregistered"] else base
  let base :=
    if opcode = cmsgPing ∨ opcode = cmsgAuthSession then
      base ++ ["bypass-row"]
    else base
  let base :=
    if opcode = cmsgMessageChat then base ++ ["chat-row"] else base
  let base :=
    if liveNeverSlots.contains opcode then base ++ ["live-never"]
    else base
  let base := if opcode = 112 then base ++ ["sole-112"] else base
  let base := if opcode = 220 then base ++ ["transfer-220"] else base
  let base :=
    if lroloSlots.contains opcode then base ++ ["lrolo-slot"] else base
  let base :=
    if authedSlots.contains opcode then base ++ ["authed-slot"] else base
  base ++ ["canon:" ++ dispatchStr canon]

def slotPayload (opcode : Nat)
    : (String × String × String × List String) :=
  let row := opcodeTable.getD opcode emptyOpcodeMeta
  let adm := queueAdmission row opcode none
  let (admStr, classField) :=
    match adm with
    | .dropSilently => ("silent", [])
    | .queue p => ("queue", [("class", toString (processingCode p))])
  let (canon, canonFlags') := statusStep row.status canonFlags
  ("slot",
    jObj [("opcode", toString opcode)],
    jObj ([("status", toString (statusCode row.status)),
      ("processing", toString (processingCode row.processing)),
      ("registered", jBool row.registered),
      ("admission", jStr admStr)] ++ classField ++
      [("canonical", jStr (dispatchStr canon)),
        ("canonFlags", jBools (flagsBools canonFlags'))]),
    slotPins opcode row canon)

def slotPayloads : List (String × String × String × List String) :=
  (List.range 828).map slotPayload

/-! ## `status`: the 96 status-by-flag combinations -/

/-- All sixteen flag combinations in field order
(`hasPlayer`, `playerInWorld`, `recentlyLoggedOut`,
`inQueue`) — the same enumeration the totality slice proves
complete, restated here so the emitter stays Mathlib-free. -/
def allFlags16 : List SessionFlags :=
  [⟨false, false, false, false⟩, ⟨false, false, false, true⟩,
   ⟨false, false, true, false⟩, ⟨false, false, true, true⟩,
   ⟨false, true, false, false⟩, ⟨false, true, false, true⟩,
   ⟨false, true, true, false⟩, ⟨false, true, true, true⟩,
   ⟨true, false, false, false⟩, ⟨true, false, false, true⟩,
   ⟨true, false, true, false⟩, ⟨true, false, true, true⟩,
   ⟨true, true, false, false⟩, ⟨true, true, false, true⟩,
   ⟨true, true, true, false⟩, ⟨true, true, true, true⟩]

/-- One representative opcode per status for the Rust replay:
registered rows except unhandled, which replays the slot-512
fallback row through `opcode_meta`. -/
def statusReps : List (SessionStatus × Nat) :=
  [(.authed, 54), (.loggedIn, 75), (.transfer, 220),
   (.loggedInOrRecentlyLoggedOut, 284), (.never, 1),
   (.unhandled, 512)]

def statusPins (s : SessionStatus) (f : SessionFlags)
    (d : Dispatch) (f' : SessionFlags) : List String :=
  let base := ["status", "st:" ++ statusTag s]
  let base :=
    match d with
    | .dropSilent =>
      match s with
      | .loggedIn =>
        if !f.hasPlayer ∧ f.recentlyLoggedOut then
          base ++ ["exc-opc-2"]
        else base ++ ["exc-opc-3"]
      | _ => base ++ ["silent-unexpected"]
    | .dropUnexpected r =>
      let rt := match r with
        | .notLoggedIn => "notLoggedIn"
        | .notLoggedInNotRecent => "notLoggedInNotRecent"
        | .stillInWorld => "stillInWorld"
        | .stillInQueue => "stillInQueue"
      base ++ ["unexp:" ++ rt]
    | _ => base
  if f'.recentlyLoggedOut ≠ f.recentlyLoggedOut then
    base ++ ["p-opc-7-clear"]
  else base

def statusPayload (s : SessionStatus) (rep : Nat) (f : SessionFlags)
    : (String × String × String × List String) :=
  let (d, f') := statusStep s f
  ("status",
    jObj [("status", toString (statusCode s)),
      ("opcode", toString rep),
      ("flags", jBools (flagsBools f))],
    jObj [("dispatch", jStr (dispatchStr d)),
      ("flags", jBools (flagsBools f'))],
    statusPins s f d f')

def statusPayloads : List (String × String × String × List String) :=
  statusReps.flatMap fun (s, rep) =>
    allFlags16.map fun f => statusPayload s rep f

/-! ## `chat`: chat-type reroute table -/

def chatCases : List Nat :=
  [0x00, 0x08, 0x05, 0x0E, 0x06, 0x01, 0x03, 0x04, 0x02,
   0x57, 0x58, 0x5C, 0x5D, 0x15, 0x07, 0x09, 0x2A, 0x56,
   0x59, 0x100, 0xFFFFFFFF]

def chatPayload (ct : Nat)
    : (String × String × String × List String) :=
  let p := chatProcessing ct
  let cls := match p with
    | .async => "async"
    | .map => "map"
    | _ => "world"
  ("chat",
    jObj [("chatType", toString ct)],
    jObj [("class", toString (processingCode p))],
    ["chat", "chat:" ++ cls])

def chatPayloads : List (String × String × String × List String) :=
  chatCases.map chatPayload

/-! ## `chatbody`: reroute over real bodies -/

/-- (opcode, body bytes): reroute hits, the byte-order pin,
short-body fallthrough, and non-chat ignore. -/
def chatBodyCases : List (Nat × List Nat) :=
  [(149, [0x06, 0, 0, 0]), (149, [0, 0, 0, 0]),
   (149, [0x2A, 0, 0, 0]), (149, [1, 2, 3, 4]),
   (149, [0x0E]), (149, []), (75, [0x06, 0, 0, 0]),
   (512, [0x06, 0, 0, 0])]

def chatBodyPayload (opcode : Nat) (body : List Nat)
    : (String × String × String × List String) :=
  let chatOpt :=
    if opcode = cmsgMessageChat ∧ 4 ≤ body.length then
      some (chatTypeFromBytes body[0]! body[1]! body[2]! body[3]!)
    else none
  let row := opcodeTable.getD opcode emptyOpcodeMeta
  let adm := queueAdmission row opcode chatOpt
  let (admStr, classField) :=
    match adm with
    | .dropSilently => ("silent", [])
    | .queue p => ("queue", [("class", toString (processingCode p))])
  let chatField :=
    match chatOpt with
    | some ct => [("chatType", toString ct)]
    | none => []
  let pins :=
    if opcode = cmsgMessageChat ∧ 4 ≤ body.length then
      ["chatbody", "chatbody:reroute"]
    else if opcode = cmsgMessageChat then
      ["chatbody", "chatbody:short"]
    else ["chatbody", "chatbody:ignore"]
  ("chatbody",
    jObj [("opcode", toString opcode),
      ("body", jArr (body.map toString))],
    jObj ([("admission", jStr admStr)] ++ classField ++ chatField),
    pins)

def chatBodyPayloads : List (String × String × String × List String) :=
  chatBodyCases.map fun (op, body) => chatBodyPayload op body

/-! ## `header`: header range check -/

/-- (size, opcode): written-priority pins, boundaries, and
u16/u32 edges. -/
def headerCases : List (Nat × Nat) :=
  [(0, 0), (3, 827), (3, 999), (4, 0), (4, 827), (4, 828),
   (5, 828), (10240, 827), (10240, 828), (10241, 0),
   (10241, 99999), (65535, 0), (4, 4294967295), (4, 100000),
   (0, 828)]

def headerPayload (size opcode : Nat)
    : (String × String × String × List String) :=
  let verdict := headerCheck size opcode
  let (vstr, payField) :=
    match verdict with
    | none => ("ok", [("payload", toString (payloadLen size))])
    | some (.sizeTooSmall _ _) => ("small", [])
    | some (.sizeTooLarge _ _) => ("large", [])
    | some (.opcodeOutOfRange _ _) => ("range", [])
  ("header",
    jObj [("size", toString size), ("opcode", toString opcode)],
    jObj ([("verdict", jStr vstr), ("size", toString size),
      ("opcode", toString opcode)] ++ payField),
    ["header", "header:" ++ vstr])

def headerPayloads : List (String × String × String × List String) :=
  headerCases.map fun (s, o) => headerPayload s o

/-! ## `flood`: flood-gate replay -/

/-- Replay one sequence from zeroed counters: per-step
verdicts plus the final counters (a refusal still leaves the
counts raised, as on both sides). -/
def runFlood (seq : List Nat) : List Bool × FloodCounters :=
  seq.foldl (fun (vs, fl) op =>
    let (ok, fl') := allowPacket fl op
    (vs ++ [ok], fl')) ([], ⟨0, 0, 0⟩)

/-- Per-opcode probes: each listed opcode three times, plus
three neutrals. -/
def floodProbeCases : List Nat :=
  floodExemptList ++ floodVerySlowList ++ floodSlowList
    ++ [149, 1, 827]

def floodProbePayload (op : Nat)
    : (String × String × String × List String) :=
  let (vs, fl) := runFlood [op, op, op]
  let cls :=
    if floodExemptB op then "exempt"
    else if floodVerySlowB op then "vslow"
    else if floodSlowB op then "slow"
    else "neutral"
  ("flood",
    jObj [("seq", jNats [op, op, op])],
    jObj [("verdicts", jVerdicts vs),
      ("counters", jNats [fl.total, fl.slow, fl.verySlow])],
    ["flood", "flood:" ++ cls])

/-- Boundary sequences: the 2/8/300 allowances both ways, the
exempt non-count, and the very-slow-counts-as-slow
fallthrough. -/
def floodSeqCases : List (List Nat × List String) :=
  [(List.replicate 2 54, ["flood", "flood:vslow-bound"]),
   (List.replicate 3 54, ["flood", "flood:vslow-break",
     "flood:refusal-raised"]),
   (List.replicate 8 75, ["flood", "flood:slow-bound"]),
   (List.replicate 9 75, ["flood", "flood:slow-break",
     "flood:refusal-raised"]),
   (List.replicate 300 149, ["flood", "flood:total-bound"]),
   (List.replicate 301 149, ["flood", "flood:total-break",
     "flood:refusal-raised"]),
   (List.replicate 10 80 ++ List.replicate 301 149,
     ["flood", "flood:exempt-nocount", "flood:total-break",
       "flood:refusal-raised"]),
   ([54, 54] ++ List.replicate 7 75,
     ["flood", "flood:fallthrough", "flood:slow-break",
       "flood:refusal-raised"])]

def floodSeqPayload (seq : List Nat) (pins : List String)
    : (String × String × String × List String) :=
  let (vs, fl) := runFlood seq
  ("flood",
    jObj [("seq", jNats seq)],
    jObj [("verdicts", jVerdicts vs),
      ("counters", jNats [fl.total, fl.slow, fl.verySlow])],
    pins)

def floodPayloads : List (String × String × String × List String) :=
  floodProbeCases.map floodProbePayload
    ++ floodSeqCases.map fun (seq, pins) => floodSeqPayload seq pins

/-! ## Assembly -/

def allPayloads : List (String × String × String × List String) :=
  constsPayloads ++ slotPayloads ++ statusPayloads
    ++ chatPayloads ++ chatBodyPayloads ++ headerPayloads
    ++ floodPayloads

def withIds : Nat → List (String × String × String × List String)
    → List String
  | _, [] => []
  | n, (fn, inj, outj, pins) :: rest =>
    jObj [("id", toString n), ("fn", jStr fn), ("in", inj),
      ("lean", outj), ("pins", jPins pins)] :: withIds (n + 1) rest

/-- The golden JSONL lines, IDs assigned sequentially from 0. -/
def opcodeGoldenLines : List String := withIds 0 allPayloads

end AzerothSpec.OpcodeGen
