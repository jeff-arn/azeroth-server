import Mathlib.Tactic
import AzerothSpec.Opcode

/-!
Opcode dispatch totality theorems (opcode seam JEF-328,
slice JEF-377) — proven properties of the model in
`AzerothSpec.Opcode` (reqs P-OPC-1..P-OPC-10,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model (in particular of the 828-slot table) to the Rust
dispatch sources is established by the table DRT (a later
slice), not by extra assumptions in this file. The axiom
audit for every theorem below lives in
`AzerothSpec.OpcodeAxiomAudit` (`#print axioms`); this file
contains zero stub proofs.

Centerpieces, the totality claims of this seam: the table
census partitions all 828 slots by status, by processing
class, and by registration with no slot missing and none
counted twice (`opcodeTable_length`, the `count_status_*`
and `count_processing_*` families and their sums); every
pipeline stage is characterized by branch predicates that
are pairwise disjoint and exhaustive over its whole input
type (the `*_iff` families for `headerCheck`, `socketRoute`,
`queueAdmission`, `statusStep`, `allowPacket`, and the
composed `inboundPacket_queued_iff`); the queued stage is
pinned over all 96 status-by-flag combinations, each with
exactly one verdict (the `statusStep_*_iff` characterizations
plus the decidable combination census); and the drain
accounts for every queued packet exactly once
(`drainFrom_length_accounting`).

Dead arms stay dead by proof, not by omission (P-OPC-9):
the wrong-status verdict needs a raw status code from 6,
which no table row carries (`statusStepByCode_wrongStatus_iff`,
`table_statusStepByCode_ne_wrongStatus`, and the stronger
`drainFrom_dispatches_ne_wrongStatus` over every queue);
the two unhandled rows are exactly the unregistered
empty rows and never reach the queued stage from a
production entry (`unhandled_slots`, `unhandled_never_queued`,
`production_ne_dropUnhandled`); and the tick lookup-miss
arm (EXC-OPC-4) counts zero on every in-range queue, hence
on every socket-fed queue (`drainFrom_skippedZero_of_all_lt`,
`production_skippedUnknown_zero`).

Named exceptions stay named, never closed. Where Rust and
the C++ oracle diverge, the theorems pin the modeled Rust
side only and say so at the theorem: the silent maxType
queue skip (EXC-OPC-1, `queueAdmission_maxType_drop` and
its 524-slot census), the two silent logged-in drops
(EXC-OPC-2/EXC-OPC-3, `statusStep_dropSilent_iff`), the
malformed-header close (D1, `inboundPacket_malformed`), the
queue-class collapse (D2, `enqueuePacket_eq_append` and
`inboundPacket_queued_of_admission`), and the flood
decision-versus-sanction split (D3, `allowPacket_verdict_iff`
and `floodKicks_default`). U-OPC-1..U-OPC-3 stay open at
their model definitions; no theorem here settles them.

Proof methods follow the earlier seams: kernel `decide`
over the finite censuses (the 828-slot table, the 96
status-by-flag combinations, the flood lists), exhaustive
constructor case splits for the finite status, processing,
and flag types, and `unfold`/`simp` with `omega` for the
branch characterizations over unbounded sizes and counters.
The raised `maxRecDepth` set for this file is for kernel
evaluation over the 828-entry table literal only. The model
file stays import-free; only this proofs file depends on
Mathlib tactics. Handler behavior stays OUT, as in the model.
-/

set_option maxRecDepth 10000

namespace AzerothSpec.Opcode

/-! ## Finite enumerations (theorem-side fixtures) -/

/-- All six session statuses in numeric order. -/
def allStatuses : List SessionStatus :=
  [.authed, .loggedIn, .transfer, .loggedInOrRecentlyLoggedOut, .never, .unhandled]

/-- All six processing classes in numeric order. -/
def allProcessings : List PacketProcessing :=
  [.world, .map, .spells, .movement, .async, .maxType]

/-- All sixteen session-flag combinations, field order
`hasPlayer`, `playerInWorld`, `recentlyLoggedOut`, `inQueue`. -/
def allFlags : List SessionFlags :=
  [⟨false, false, false, false⟩, ⟨false, false, false, true⟩,
   ⟨false, false, true, false⟩, ⟨false, false, true, true⟩,
   ⟨false, true, false, false⟩, ⟨false, true, false, true⟩,
   ⟨false, true, true, false⟩, ⟨false, true, true, true⟩,
   ⟨true, false, false, false⟩, ⟨true, false, false, true⟩,
   ⟨true, false, true, false⟩, ⟨true, false, true, true⟩,
   ⟨true, true, false, false⟩, ⟨true, true, false, true⟩,
   ⟨true, true, true, false⟩, ⟨true, true, true, true⟩]

/-- All 96 status-by-flag combinations the queued stage can see. -/
def statusFlagCombos : List (SessionStatus × SessionFlags) :=
  allStatuses.flatMap (fun s => allFlags.map (fun f => (s, f)))

/-- Every status occurs in the enumeration. -/
theorem mem_allStatuses (s : SessionStatus) : s ∈ allStatuses := by
  cases s <;> decide

/-- Every processing class occurs in the enumeration. -/
theorem mem_allProcessings (p : PacketProcessing) : p ∈ allProcessings := by
  cases p <;> decide

/-- Every flag combination occurs in the enumeration. -/
theorem mem_allFlags (f : SessionFlags) : f ∈ allFlags := by
  obtain ⟨a, b, c, d⟩ := f
  cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- Enumeration sizes: 6 statuses, 6 classes, 16 flag
combinations, 96 queued-stage combinations. -/
theorem enumeration_lengths :
    allStatuses.length = 6 ∧ allProcessings.length = 6 ∧
    allFlags.length = 16 ∧ statusFlagCombos.length = 96 := by
  decide

/-- The enumerations list each value once: no combination is
double-counted in the censuses below. -/
theorem enumeration_nodup :
    allStatuses.Nodup ∧ allProcessings.Nodup ∧
    allFlags.Nodup ∧ statusFlagCombos.Nodup := by
  decide

/-! ## P-OPC-1: table census -/

/-- P-OPC-1: the table carries exactly 828 slots. -/
theorem opcodeTable_length : opcodeTable.length = 828 := by
  decide

/-- P-OPC-1: the slot count is the shared `NUM_MSG_TYPES`. -/
theorem numMsgTypes_eq : numMsgTypes = 828 := rfl

/-- P-OPC-1: table length against the named count, so the
range theorems below read in either currency. -/
theorem opcodeTable_length_eq_numMsgTypes :
    opcodeTable.length = numMsgTypes := by
  decide

/-- P-OPC-4 bound pin: the largest accepted client packet
size, `0x2800` in decimal. -/
theorem maxClientPacketSize_eq : maxClientPacketSize = 10240 := rfl

/-- P-OPC-1: 826 slots carry a registration row. -/
theorem count_registered :
    (opcodeTable.filter (fun r => r.registered)).length = 826 := by
  decide

/-- P-OPC-1: exactly two slots are unregistered. -/
theorem count_unregistered :
    (opcodeTable.filter (fun r => !r.registered)).length = 2 := by
  decide

/-- P-OPC-1 census: never-class slots. -/
theorem count_status_never :
    (opcodeTable.filter (fun r => decide (r.status = .never))).length = 525 := by
  decide

/-- P-OPC-1 census: logged-in slots. -/
theorem count_status_loggedIn :
    (opcodeTable.filter (fun r => decide (r.status = .loggedIn))).length = 290 := by
  decide

/-- P-OPC-1 census: authed slots. -/
theorem count_status_authed :
    (opcodeTable.filter (fun r => decide (r.status = .authed))).length = 8 := by
  decide

/-- P-OPC-1 census: transfer slots. -/
theorem count_status_transfer :
    (opcodeTable.filter (fun r => decide (r.status = .transfer))).length = 1 := by
  decide

/-- P-OPC-1 census: logged-in-or-recently-logged-out slots. -/
theorem count_status_loggedInOrRecentlyLoggedOut :
    (opcodeTable.filter
      (fun r => decide (r.status = .loggedInOrRecentlyLoggedOut))).length = 2 := by
  decide

/-- P-OPC-1 census: unhandled slots. -/
theorem count_status_unhandled :
    (opcodeTable.filter (fun r => decide (r.status = .unhandled))).length = 2 := by
  decide

/-- P-OPC-1 totality: the six status counts partition the
table — every slot has a status, and the counts sum to the
slot total, so no slot is missing or counted twice. -/
theorem status_counts_sum :
    (opcodeTable.filter (fun r => decide (r.status = .authed))).length +
    (opcodeTable.filter (fun r => decide (r.status = .loggedIn))).length +
    (opcodeTable.filter (fun r => decide (r.status = .transfer))).length +
    (opcodeTable.filter
      (fun r => decide (r.status = .loggedInOrRecentlyLoggedOut))).length +
    (opcodeTable.filter (fun r => decide (r.status = .never))).length +
    (opcodeTable.filter (fun r => decide (r.status = .unhandled))).length = 828 := by
  decide

/-- P-OPC-1 census: world-class slots. -/
theorem count_processing_world :
    (opcodeTable.filter (fun r => decide (r.processing = .world))).length = 94 := by
  decide

/-- P-OPC-1 census: map-class slots. -/
theorem count_processing_map :
    (opcodeTable.filter (fun r => decide (r.processing = .map))).length = 154 := by
  decide

/-- P-OPC-1 census: spells-class slots. -/
theorem count_processing_spells :
    (opcodeTable.filter (fun r => decide (r.processing = .spells))).length = 8 := by
  decide

/-- P-OPC-1 census: movement-class slots. -/
theorem count_processing_movement :
    (opcodeTable.filter (fun r => decide (r.processing = .movement))).length = 39 := by
  decide

/-- P-OPC-1 census: async-class slots. -/
theorem count_processing_async :
    (opcodeTable.filter (fun r => decide (r.processing = .async))).length = 9 := by
  decide

/-- P-OPC-1 census: maxType-class slots (the droppable
sentinel class; see EXC-OPC-1 at the queue stage). -/
theorem count_processing_maxType :
    (opcodeTable.filter (fun r => decide (r.processing = .maxType))).length = 524 := by
  decide

/-- P-OPC-1 totality: the six class counts partition the table. -/
theorem processing_counts_sum :
    (opcodeTable.filter (fun r => decide (r.processing = .world))).length +
    (opcodeTable.filter (fun r => decide (r.processing = .map))).length +
    (opcodeTable.filter (fun r => decide (r.processing = .spells))).length +
    (opcodeTable.filter (fun r => decide (r.processing = .movement))).length +
    (opcodeTable.filter (fun r => decide (r.processing = .async))).length +
    (opcodeTable.filter (fun r => decide (r.processing = .maxType))).length = 828 := by
  decide

/-- P-OPC-1 joint census: 521 of the 525 never-class rows
also sit in the maxType class. -/
theorem count_never_maxType :
    (opcodeTable.filter
      (fun r => decide (r.status = .never) && decide (r.processing = .maxType))).length = 521 := by
  decide

/-- P-OPC-1: the unregistered slots are exactly 512 (named in
the client enum with no registration) and 826 (the enum gap). -/
theorem unregistered_slots :
    (opcodeTable.zipIdx.filter (fun p => !p.1.registered)).map Prod.snd = [512, 826] := by
  decide

/-- P-OPC-1/P-OPC-9: the unhandled slots are exactly the two
unregistered slots — no registered row carries that status. -/
theorem unhandled_slots :
    (opcodeTable.zipIdx.filter
      (fun p => decide (p.1.status = .unhandled))).map Prod.snd = [512, 826] := by
  decide

/-- P-OPC-1/P-OPC-9: the fallback empty row occurs at exactly
the unregistered slots. -/
theorem empty_row_slots :
    (opcodeTable.zipIdx.filter
      (fun p => decide (p.1 = emptyOpcodeMeta))).map Prod.snd = [512, 826] := by
  decide

/-- P-OPC-1: slot 112 is the sole logged-in row in the
droppable maxType class. -/
theorem loggedIn_maxType_slots :
    (opcodeTable.zipIdx.filter
      (fun p => decide (p.1.status = .loggedIn) &&
        decide (p.1.processing = .maxType))).map Prod.snd = [112] := by
  decide

/-- P-OPC-1: the four never-class rows with a live queue
class are 87, 129, 458, and 493. -/
theorem never_live_slots :
    (opcodeTable.zipIdx.filter
      (fun p => decide (p.1.status = .never) &&
        decide (p.1.processing ≠ .maxType))).map Prod.snd = [87, 129, 458, 493] := by
  decide

/-- P-OPC-1: the only transfer slot is 220. -/
theorem transfer_slots :
    (opcodeTable.zipIdx.filter
      (fun p => decide (p.1.status = .transfer))).map Prod.snd = [220] := by
  decide

/-- P-OPC-1: the logged-in-or-recently-logged-out slots are
284 and 523. -/
theorem loggedInOrRecentlyLoggedOut_slots :
    (opcodeTable.zipIdx.filter
      (fun p => decide (p.1.status = .loggedInOrRecentlyLoggedOut))).map Prod.snd =
      [284, 523] := by
  decide

/-- P-OPC-1: the eight authed slots. -/
theorem authed_slots :
    (opcodeTable.zipIdx.filter
      (fun p => decide (p.1.status = .authed))).map Prod.snd =
      [54, 55, 56, 61, 84, 703, 711, 743] := by
  decide

/-- P-OPC-1 slot pins: the two unregistered slots read back
as the fallback empty row through the production lookup. -/
theorem opcodeMeta_unregistered_pins :
    opcodeMeta 512 = some emptyOpcodeMeta ∧
    opcodeMeta 826 = some emptyOpcodeMeta := by
  decide

/-- P-OPC-1/P-OPC-2/P-OPC-5 slot pins: the rows behind the
socket bypass and the chat reroute. The ping row is
never/maxType and the auth row is one of the four live
never rows; neither is ever consulted (P-OPC-2). -/
theorem opcodeMeta_special_pins :
    opcodeMeta 476 = some ⟨.never, .maxType, true⟩ ∧
    opcodeMeta 493 = some ⟨.never, .map, true⟩ ∧
    opcodeMeta 149 = some ⟨.loggedIn, .world, true⟩ ∧
    opcodeMeta 112 = some ⟨.loggedIn, .maxType, true⟩ := by
  decide

/-- P-OPC-1 slot pins: the live never rows and the singleton
transfer and logged-in-or-recently-logged-out rows. -/
theorem opcodeMeta_joint_pins :
    opcodeMeta 87 = some ⟨.never, .async, true⟩ ∧
    opcodeMeta 129 = some ⟨.never, .world, true⟩ ∧
    opcodeMeta 458 = some ⟨.never, .map, true⟩ ∧
    opcodeMeta 220 = some ⟨.transfer, .world, true⟩ ∧
    opcodeMeta 284 = some ⟨.loggedInOrRecentlyLoggedOut, .map, true⟩ ∧
    opcodeMeta 523 = some ⟨.loggedInOrRecentlyLoggedOut, .world, true⟩ := by
  decide

/-- P-OPC-1 totality: the slot lookup misses exactly out of
range — no in-range slot is missing. -/
theorem opcodeMeta_eq_none_iff (opcode : Nat) :
    opcodeMeta opcode = none ↔ numMsgTypes ≤ opcode := by
  unfold opcodeMeta
  rw [List.getElem?_eq_none_iff, opcodeTable_length]
  rfl

/-- P-OPC-1 totality: every in-range slot has a row. -/
theorem opcodeMeta_of_lt {opcode : Nat} (h : opcode < numMsgTypes) :
    ∃ row, opcodeMeta opcode = some row := by
  have hlen : opcode < opcodeTable.length := by
    rw [opcodeTable_length]
    exact h
  exact ⟨opcodeTable[opcode], List.getElem?_eq_getElem hlen⟩

/-- P-OPC-1: a successful slot lookup bounds the opcode. -/
theorem lt_of_opcodeMeta_eq_some {opcode : Nat} {row : OpcodeMeta}
    (h : opcodeMeta opcode = some row) : opcode < numMsgTypes := by
  by_contra hc
  rw [(opcodeMeta_eq_none_iff opcode).mpr (Nat.le_of_not_lt hc)] at h
  simp at h

/-- Bridge between the lookup and the indexed table: a
successful lookup is exactly an indexed-table membership.
The slot-list censuses transfer to lookup facts through
this lemma. -/
theorem mem_zipIdx_of_opcodeMeta {opcode : Nat} {row : OpcodeMeta}
    (h : opcodeMeta opcode = some row) : (row, opcode) ∈ opcodeTable.zipIdx := by
  unfold opcodeMeta at h
  rw [List.getElem?_eq_some_iff] at h
  obtain ⟨hlen, hget⟩ := h
  have hex := (List.exists_mem_zipIdx' (l := opcodeTable)
    (p := fun x => x = (row, opcode))).mpr ⟨opcode, hlen, by simp [hget]⟩
  obtain ⟨x, hx, rfl⟩ := hex
  exact hx

/-- P-OPC-1: the registered-only lookup returns a row
exactly when the slot lookup does and the row is registered. -/
theorem lookupOpcode_eq_some_iff (opcode : Nat) (row : OpcodeMeta) :
    lookupOpcode opcode = some row ↔
      opcodeMeta opcode = some row ∧ row.registered = true := by
  unfold lookupOpcode
  cases h : opcodeMeta opcode <;> simp_all

/-- P-OPC-1: the registered-only lookup misses exactly on
out-of-range opcodes and unregistered slots. -/
theorem lookupOpcode_eq_none_iff (opcode : Nat) :
    lookupOpcode opcode = none ↔
      opcodeMeta opcode = none ∨
      ∃ row, opcodeMeta opcode = some row ∧ row.registered = false := by
  unfold lookupOpcode
  cases h : opcodeMeta opcode with
  | none => simp
  | some row =>
    cases hreg : row.registered <;> simp [hreg]

/-- P-OPC-1 pins: the registered-only lookup at the two
unregistered slots, at the first out-of-range opcode, and
at the bypass slots (registered, so present here even
though dispatch never reads them). -/
theorem lookupOpcode_pins :
    lookupOpcode 512 = none ∧ lookupOpcode 826 = none ∧
    lookupOpcode 828 = none ∧
    lookupOpcode 476 = some ⟨.never, .maxType, true⟩ ∧
    lookupOpcode 493 = some ⟨.never, .map, true⟩ := by
  decide

/-! ## P-OPC-1: status and processing codes -/

/-- P-OPC-1: numeric status codes, the shared wire order. -/
theorem statusCode_pins :
    statusCode .authed = 0 ∧ statusCode .loggedIn = 1 ∧
    statusCode .transfer = 2 ∧
    statusCode .loggedInOrRecentlyLoggedOut = 3 ∧
    statusCode .never = 4 ∧ statusCode .unhandled = 5 := by
  decide

/-- P-OPC-1 round trip: decoding an encoded status returns it. -/
theorem statusOfCode_statusCode (s : SessionStatus) :
    statusOfCode (statusCode s) = some s := by
  cases s <;> rfl

/-- Codes from 6 have no status (the substrate of the
wrong-status dead arm, P-OPC-9). -/
theorem statusOfCode_of_ge_six {n : Nat} (h : 6 ≤ n) : statusOfCode n = none := by
  obtain ⟨k, rfl⟩ := Nat.le.dest h
  rw [Nat.add_comm]
  rfl

/-- P-OPC-1/P-OPC-9: a raw code decodes to nothing exactly
from 6 up. -/
theorem statusOfCode_eq_none_iff (n : Nat) :
    statusOfCode n = none ↔ 6 ≤ n := by
  constructor
  · intro h
    by_contra hc
    push Not at hc
    interval_cases n <;> simp [statusOfCode] at h
  · exact statusOfCode_of_ge_six

/-- P-OPC-1 round trip, other direction: any decoded status
re-encodes to its code. -/
theorem statusCode_statusOfCode {n : Nat} {s : SessionStatus}
    (h : statusOfCode n = some s) : statusCode s = n := by
  have hn : n < 6 := by
    by_contra hc
    rw [statusOfCode_of_ge_six (Nat.le_of_not_lt hc)] at h
    simp at h
  interval_cases n <;> cases s <;> simp_all [statusOfCode, statusCode]

/-- Distinct statuses carry distinct codes. -/
theorem statusCode_injective : Function.Injective statusCode := by
  intro a b h
  cases a <;> cases b <;> revert h <;> decide

/-- Every status code is below 6, so every table status
decodes back (P-OPC-9). -/
theorem statusCode_lt_six (s : SessionStatus) : statusCode s < 6 := by
  cases s <;> decide

/-- P-OPC-1: numeric processing codes, the shared wire order. -/
theorem processingCode_pins :
    processingCode .world = 0 ∧ processingCode .map = 1 ∧
    processingCode .spells = 2 ∧ processingCode .movement = 3 ∧
    processingCode .async = 4 ∧ processingCode .maxType = 5 := by
  decide

/-- P-OPC-1 round trip: decoding an encoded class returns it. -/
theorem processingOfCode_processingCode (p : PacketProcessing) :
    processingOfCode (processingCode p) = some p := by
  cases p <;> rfl

/-- Codes from 6 have no processing class. -/
theorem processingOfCode_of_ge_six {n : Nat} (h : 6 ≤ n) :
    processingOfCode n = none := by
  obtain ⟨k, rfl⟩ := Nat.le.dest h
  rw [Nat.add_comm]
  rfl

/-- P-OPC-1: a raw code decodes to no class exactly from 6 up. -/
theorem processingOfCode_eq_none_iff (n : Nat) :
    processingOfCode n = none ↔ 6 ≤ n := by
  constructor
  · intro h
    by_contra hc
    push Not at hc
    interval_cases n <;> simp [processingOfCode] at h
  · exact processingOfCode_of_ge_six

/-- P-OPC-1 round trip, other direction: any decoded class
re-encodes to its code. -/
theorem processingCode_processingOfCode {n : Nat} {p : PacketProcessing}
    (h : processingOfCode n = some p) : processingCode p = n := by
  have hn : n < 6 := by
    by_contra hc
    rw [processingOfCode_of_ge_six (Nat.le_of_not_lt hc)] at h
    simp at h
  interval_cases n <;> cases p <;> simp_all [processingOfCode, processingCode]

/-- Distinct classes carry distinct codes. -/
theorem processingCode_injective : Function.Injective processingCode := by
  intro a b h
  cases a <;> cases b <;> revert h <;> decide

/-- Every processing code is below 6. -/
theorem processingCode_lt_six (p : PacketProcessing) : processingCode p < 6 := by
  cases p <;> decide

/-- P-OPC-1: the five queue-class aliases and their values. -/
theorem processing_alias_pins :
    processingSelfItems = .map ∧ processingDbQuery = .async ∧
    processingChannel = .world ∧ processingGroup = .world ∧
    processingGuild = .world ∧
    processingCode processingSelfItems = 1 ∧
    processingCode processingDbQuery = 4 := by
  decide

/-- P-OPC-1/P-OPC-9: the fallback row is unhandled status,
maxType class, unregistered — the shape both dead slots carry. -/
theorem emptyOpcodeMeta_fields :
    emptyOpcodeMeta = ⟨.unhandled, .maxType, false⟩ ∧
    emptyOpcodeMeta.status = .unhandled ∧
    emptyOpcodeMeta.processing = .maxType ∧
    emptyOpcodeMeta.registered = false := by
  decide

/-! ## P-OPC-4: header range check -/

/-- P-OPC-4 totality: a header is accepted exactly when the
size is at least 4, at most the shared maximum, and the
opcode is in range — the one combined predicate both
sources test. -/
theorem headerCheck_eq_none_iff (size opcode : Nat) :
    headerCheck size opcode = none ↔
      4 ≤ size ∧ size ≤ maxClientPacketSize ∧ opcode < numMsgTypes := by
  unfold headerCheck
  split_ifs <;> simp_all

/-- P-OPC-4: the too-small test runs first, whatever the
other two tests would say. -/
theorem headerCheck_sizeTooSmall {size opcode : Nat} (h : size < 4) :
    headerCheck size opcode = some (.sizeTooSmall size opcode) := by
  unfold headerCheck
  rw [ite_eq_left h]

/-- P-OPC-4: the too-large test runs second, ahead of the
range test. -/
theorem headerCheck_sizeTooLarge {size opcode : Nat}
    (h1 : 4 ≤ size) (h2 : maxClientPacketSize < size) :
    headerCheck size opcode = some (.sizeTooLarge size opcode) := by
  unfold headerCheck
  rw [ite_eq_right (by omega), ite_eq_left h2]

/-- P-OPC-4: the range test runs last, on sizes that pass. -/
theorem headerCheck_opcodeOutOfRange {size opcode : Nat}
    (h1 : 4 ≤ size) (h2 : size ≤ maxClientPacketSize)
    (h3 : numMsgTypes ≤ opcode) :
    headerCheck size opcode = some (.opcodeOutOfRange size opcode) := by
  unfold headerCheck
  rw [ite_eq_right (by omega), ite_eq_right (by omega), ite_eq_left h3]

/-- P-OPC-4 characterization: the too-small verdict holds
exactly below size 4. -/
theorem headerCheck_sizeTooSmall_iff (size opcode : Nat) :
    headerCheck size opcode = some (.sizeTooSmall size opcode) ↔ size < 4 := by
  unfold headerCheck
  split_ifs <;> simp_all

/-- P-OPC-4 characterization: the too-large verdict holds
exactly above the maximum (with the small test already passed). -/
theorem headerCheck_sizeTooLarge_iff (size opcode : Nat) :
    headerCheck size opcode = some (.sizeTooLarge size opcode) ↔
      4 ≤ size ∧ maxClientPacketSize < size := by
  unfold headerCheck
  split_ifs <;> simp_all

/-- P-OPC-4 characterization: the range verdict holds
exactly for in-size headers with an out-of-range opcode. -/
theorem headerCheck_opcodeOutOfRange_iff (size opcode : Nat) :
    headerCheck size opcode = some (.opcodeOutOfRange size opcode) ↔
      4 ≤ size ∧ size ≤ maxClientPacketSize ∧ numMsgTypes ≤ opcode := by
  unfold headerCheck
  split_ifs <;> simp_all

/-- P-OPC-4: a rejected header keeps the decoded size and
opcode it was rejected with (the log-line arguments). -/
theorem headerCheck_some_fields {size opcode : Nat} {m : MalformedHeader}
    (h : headerCheck size opcode = some m) :
    malformedSize m = size ∧ malformedOpcode m = opcode := by
  unfold headerCheck at h
  split_ifs at h
  · have hm := Option.some.inj h
    subst hm
    exact ⟨rfl, rfl⟩
  · have hm := Option.some.inj h
    subst hm
    exact ⟨rfl, rfl⟩
  · have hm := Option.some.inj h
    subst hm
    exact ⟨rfl, rfl⟩

/-- P-OPC-4: the size projection of each rejection shape. -/
theorem malformedSize_pins (s o : Nat) :
    malformedSize (.sizeTooSmall s o) = s ∧
    malformedSize (.sizeTooLarge s o) = s ∧
    malformedSize (.opcodeOutOfRange s o) = s :=
  ⟨rfl, rfl, rfl⟩

/-- P-OPC-4: the opcode projection of each rejection shape. -/
theorem malformedOpcode_pins (s o : Nat) :
    malformedOpcode (.sizeTooSmall s o) = o ∧
    malformedOpcode (.sizeTooLarge s o) = o ∧
    malformedOpcode (.opcodeOutOfRange s o) = o :=
  ⟨rfl, rfl, rfl⟩

/-- P-OPC-4: the three rejection shapes are distinct values,
so a rejection is never double-classified. -/
theorem malformed_shapes_distinct (s o s' o' : Nat) :
    MalformedHeader.sizeTooSmall s o ≠ .sizeTooLarge s' o' ∧
    MalformedHeader.sizeTooSmall s o ≠ .opcodeOutOfRange s' o' ∧
    MalformedHeader.sizeTooLarge s o ≠ .opcodeOutOfRange s' o' := by
  exact ⟨by simp, by simp, by simp⟩

/-- P-OPC-4 boundary pins: sizes 3/4, the maximum and one
past it, opcodes 827/828, and the two priority collisions
(small beats range, large beats range). -/
theorem headerCheck_boundary_pins :
    headerCheck 3 0 = some (.sizeTooSmall 3 0) ∧
    headerCheck 4 0 = none ∧
    headerCheck 4 827 = none ∧
    headerCheck 4 828 = some (.opcodeOutOfRange 4 828) ∧
    headerCheck maxClientPacketSize 0 = none ∧
    headerCheck (maxClientPacketSize + 1) 0 =
      some (.sizeTooLarge (maxClientPacketSize + 1) 0) ∧
    headerCheck 3 9999 = some (.sizeTooSmall 3 9999) ∧
    headerCheck (maxClientPacketSize + 1) 9999 =
      some (.sizeTooLarge (maxClientPacketSize + 1) 9999) := by
  decide

/-- P-OPC-4: payload length is size minus the 4-byte header,
with the accepted-header reading that the header bytes are
recoverable. -/
theorem payloadLen_eq (size : Nat) : payloadLen size = size - 4 := rfl

/-- P-OPC-4: on an accepted header the payload length plus
the header is the size. -/
theorem payloadLen_add_of_accepted {size opcode : Nat}
    (h : headerCheck size opcode = none) :
    payloadLen size + 4 = size := by
  have hge : 4 ≤ size := (headerCheck_eq_none_iff size opcode).mp h |>.1
  unfold payloadLen
  omega

/-- P-OPC-4 pins: the empty payload and the largest payload. -/
theorem payloadLen_pins :
    payloadLen 4 = 0 ∧ payloadLen 5 = 1 ∧
    payloadLen maxClientPacketSize = 10236 := by
  decide

/-! ## P-OPC-2/P-OPC-3: socket bypass -/

/-- P-OPC-2: the two bypass opcodes and the chat opcode,
wire values. -/
theorem special_opcode_pins :
    cmsgPing = 476 ∧ cmsgAuthSession = 493 ∧ cmsgMessageChat = 149 ∧
    cmsgPing ≠ cmsgAuthSession ∧ cmsgPing ≠ cmsgMessageChat ∧
    cmsgAuthSession ≠ cmsgMessageChat := by
  decide

/-- P-OPC-2: the bypass and chat opcodes are all in range,
so each has a table row behind it (consulted or not). -/
theorem special_opcodes_lt :
    cmsgPing < numMsgTypes ∧ cmsgAuthSession < numMsgTypes ∧
    cmsgMessageChat < numMsgTypes := by
  decide

/-- P-OPC-2: ping is handled at the socket with or without
a session, ahead of every other test. -/
theorem socketRoute_ping (hasSession : Bool) :
    socketRoute cmsgPing hasSession = .ping := by
  unfold socketRoute
  simp

/-- P-OPC-2 characterization: the ping route is taken
exactly by the ping opcode. -/
theorem socketRoute_ping_iff (opcode : Nat) (hasSession : Bool) :
    socketRoute opcode hasSession = .ping ↔ opcode = cmsgPing := by
  unfold socketRoute
  split_ifs <;> simp_all

/-- P-OPC-2 characterization: the auth route is the auth
opcode without a live session. -/
theorem socketRoute_auth_iff (opcode : Nat) (hasSession : Bool) :
    socketRoute opcode hasSession = .auth ↔
      opcode = cmsgAuthSession ∧ hasSession = false := by
  have hne : cmsgPing ≠ cmsgAuthSession := by decide
  unfold socketRoute
  split_ifs <;> simp_all

/-- P-OPC-3 characterization: a second auth packet on a
live session closes as a re-auth, exactly on that pair. -/
theorem socketRoute_closeReauth_iff (opcode : Nat) (hasSession : Bool) :
    socketRoute opcode hasSession = .closeReauth ↔
      opcode = cmsgAuthSession ∧ hasSession = true := by
  have hne : cmsgPing ≠ cmsgAuthSession := by decide
  unfold socketRoute
  split_ifs <;> simp_all

/-- P-OPC-2/P-OPC-3 characterization: forwarding is every
non-bypass opcode with a live session. -/
theorem socketRoute_forward_iff (opcode : Nat) (hasSession : Bool) :
    socketRoute opcode hasSession = .forward ↔
      opcode ≠ cmsgPing ∧ opcode ≠ cmsgAuthSession ∧ hasSession = true := by
  unfold socketRoute
  split_ifs <;> simp_all

/-- P-OPC-3 characterization: the unauthed close is every
non-bypass opcode without a session. -/
theorem socketRoute_closeUnauthed_iff (opcode : Nat) (hasSession : Bool) :
    socketRoute opcode hasSession = .closeUnauthed ↔
      opcode ≠ cmsgPing ∧ opcode ≠ cmsgAuthSession ∧ hasSession = false := by
  unfold socketRoute
  split_ifs <;> simp_all

/-- P-OPC-2/P-OPC-3 totality: every opcode and session
state pair takes one of the five routes (the five
characterizations above are disjoint, so exactly one). -/
theorem socketRoute_exhaustive (opcode : Nat) (hasSession : Bool) :
    socketRoute opcode hasSession = .ping ∨
    socketRoute opcode hasSession = .auth ∨
    socketRoute opcode hasSession = .closeReauth ∨
    socketRoute opcode hasSession = .closeUnauthed ∨
    socketRoute opcode hasSession = .forward := by
  unfold socketRoute
  split_ifs <;> simp

/-- P-OPC-2/P-OPC-3 slot census with a live session over all
828 slots: one ping, one re-auth close, 826 forwards, and
no fresh auth or unauthed close. -/
theorem socketRoute_counts_with_session :
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op true = .ping))).length = 1 ∧
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op true = .auth))).length = 0 ∧
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op true = .closeReauth))).length = 1 ∧
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op true = .closeUnauthed))).length = 0 ∧
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op true = .forward))).length = 826 := by
  decide

/-- P-OPC-2/P-OPC-3 slot census without a session: one
ping, one fresh auth, 826 unauthed closes, nothing forwarded. -/
theorem socketRoute_counts_without_session :
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op false = .ping))).length = 1 ∧
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op false = .auth))).length = 1 ∧
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op false = .closeReauth))).length = 0 ∧
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op false = .closeUnauthed))).length = 826 ∧
    ((List.range numMsgTypes).filter
      (fun op => decide (socketRoute op false = .forward))).length = 0 := by
  decide

/-! ## P-OPC-5: chat reroute and queue admission -/

/-- P-OPC-5: the eleven async chat types, each pinned. -/
theorem chatProcessing_async_pins :
    chatProcessing 0x0E = .async ∧ chatProcessing 0x06 = .async ∧
    chatProcessing 0x01 = .async ∧ chatProcessing 0x03 = .async ∧
    chatProcessing 0x04 = .async ∧ chatProcessing 0x02 = .async ∧
    chatProcessing 0x57 = .async ∧ chatProcessing 0x58 = .async ∧
    chatProcessing 0x5C = .async ∧ chatProcessing 0x5D = .async ∧
    chatProcessing 0x15 = .async := by
  decide

/-- P-OPC-5: the three map chat types (say, emote, yell). -/
theorem chatProcessing_map_pins :
    chatProcessing 0x00 = .map ∧ chatProcessing 0x08 = .map ∧
    chatProcessing 0x05 = .map := by
  decide

/-- P-OPC-5 pins: unlisted chat types take the world class,
including the gaps inside the listed ranges. -/
theorem chatProcessing_world_pins :
    chatProcessing 0x07 = .world ∧ chatProcessing 0x09 = .world ∧
    chatProcessing 0x10 = .world ∧ chatProcessing 0xFF = .world ∧
    chatProcessing 4294967295 = .world := by
  decide

/-- P-OPC-5 characterization: async exactly on the eleven
listed chat types. -/
theorem chatProcessing_async_iff (t : Nat) :
    chatProcessing t = .async ↔
      t = 0x0E ∨ t = 0x06 ∨ t = 0x01 ∨ t = 0x03 ∨ t = 0x04 ∨ t = 0x02 ∨
      t = 0x57 ∨ t = 0x58 ∨ t = 0x5C ∨ t = 0x5D ∨ t = 0x15 := by
  unfold chatProcessing
  split <;> simp_all

/-- P-OPC-5 characterization: map exactly on say, emote, yell. -/
theorem chatProcessing_map_iff (t : Nat) :
    chatProcessing t = .map ↔ t = 0x00 ∨ t = 0x08 ∨ t = 0x05 := by
  unfold chatProcessing
  split <;> simp_all

/-- P-OPC-5 totality: every chat type lands in one of the
three live classes — the reroute never produces spells,
movement, or the droppable maxType class. -/
theorem chatProcessing_range (t : Nat) :
    chatProcessing t = .async ∨ chatProcessing t = .map ∨
    chatProcessing t = .world := by
  unfold chatProcessing
  split <;> simp

/-- P-OPC-5: a rerouted chat packet can never be dropped by
the maxType test it bypasses (EXC-OPC-1 cannot reach it). -/
theorem chatProcessing_ne_maxType (t : Nat) :
    chatProcessing t ≠ .maxType := by
  rcases chatProcessing_range t with h | h | h <;> simp [h]

/-- P-OPC-5: the chat type reads only the low eight bits of
each input byte. -/
theorem chatTypeFromBytes_mod_congr (b0 b1 b2 b3 : Nat) :
    chatTypeFromBytes b0 b1 b2 b3 =
      chatTypeFromBytes (b0 % 256) (b1 % 256) (b2 % 256) (b3 % 256) := by
  unfold chatTypeFromBytes
  simp

/-- P-OPC-5: the decoded chat type fits the four wire bytes. -/
theorem chatTypeFromBytes_lt (b0 b1 b2 b3 : Nat) :
    chatTypeFromBytes b0 b1 b2 b3 < 4294967296 := by
  unfold chatTypeFromBytes
  have h0 : b0 % 256 < 256 := Nat.mod_lt _ (by norm_num)
  have h1 : b1 % 256 < 256 := Nat.mod_lt _ (by norm_num)
  have h2 : b2 % 256 < 256 := Nat.mod_lt _ (by norm_num)
  have h3 : b3 % 256 < 256 := Nat.mod_lt _ (by norm_num)
  omega

/-- P-OPC-5 pins: little-endian order (first byte lowest),
masking above 255, and the channel byte decoding to the
async channel type. -/
theorem chatTypeFromBytes_pins :
    chatTypeFromBytes 1 2 3 4 = 0x04030201 ∧
    chatTypeFromBytes (256 + 5) 0 0 0 = 5 ∧
    chatTypeFromBytes 0x0E 0 0 0 = 0x0E ∧
    chatTypeFromBytes 0 0 0 0 = 0 ∧
    chatProcessing (chatTypeFromBytes 0x0E 0 0 0) = .async ∧
    chatProcessing (chatTypeFromBytes 0x00 0 0 0) = .map := by
  decide

/-- P-OPC-5: the rerouted arm — a chat packet with a decoded
type queues in the rerouted class, whatever its table row says. -/
theorem queueAdmission_chat_rerouted (row : OpcodeMeta) (t : Nat) :
    queueAdmission row cmsgMessageChat (some t) = .queue (chatProcessing t) := by
  simp [queueAdmission]

/-- P-OPC-5: off the chat opcode the extraction input is
ignored, as in both sources. -/
theorem queueAdmission_ignore_chatType (row : OpcodeMeta) (opcode : Nat)
    (h : opcode ≠ cmsgMessageChat) (c1 c2 : Option Nat) :
    queueAdmission row opcode c1 = queueAdmission row opcode c2 := by
  simp [queueAdmission, h]

/-- P-OPC-5/EXC-OPC-1 characterization: the silent queue
drop holds exactly when no reroute applies and the row is
in the maxType class. -/
theorem queueAdmission_dropSilently_iff (row : OpcodeMeta) (opcode : Nat)
    (chatType : Option Nat) :
    queueAdmission row opcode chatType = .dropSilently ↔
      (opcode ≠ cmsgMessageChat ∨ chatType = none) ∧
      row.processing = .maxType := by
  by_cases hop : opcode = cmsgMessageChat <;> cases chatType <;>
    simp [queueAdmission, hop]

/-- EXC-OPC-1 (named at `queueAdmission`): every maxType row
with no reroute vanishes silently — the drop carries no log
data on either side. -/
theorem queueAdmission_maxType_drop (row : OpcodeMeta) (opcode : Nat)
    (chatType : Option Nat)
    (h1 : opcode ≠ cmsgMessageChat ∨ chatType = none)
    (h2 : row.processing = .maxType) :
    queueAdmission row opcode chatType = .dropSilently :=
  (queueAdmission_dropSilently_iff row opcode chatType).mpr ⟨h1, h2⟩

/-- P-OPC-5: with no reroute, a live-class row queues in its
own table class. -/
theorem queueAdmission_queue_row (row : OpcodeMeta) (opcode : Nat)
    (chatType : Option Nat)
    (h1 : opcode ≠ cmsgMessageChat ∨ chatType = none)
    (h2 : row.processing ≠ .maxType) :
    queueAdmission row opcode chatType = .queue row.processing := by
  cases chatType with
  | none => simp [queueAdmission, h2]
  | some t =>
    rcases h1 with h | h
    · simp [queueAdmission, h, h2]
    · simp at h

/-- P-OPC-5 partition: a queued verdict comes from exactly
one of the two sources — the reroute (chat opcode with a
decoded type) or the table class (live, never maxType). No
packet is handled by both. -/
theorem queueAdmission_queue_cases (row : OpcodeMeta) (opcode : Nat)
    (chatType : Option Nat) (p : PacketProcessing)
    (h : queueAdmission row opcode chatType = .queue p) :
    (opcode = cmsgMessageChat ∧ ∃ t, chatType = some t ∧ p = chatProcessing t) ∨
    ((opcode ≠ cmsgMessageChat ∨ chatType = none) ∧ p = row.processing ∧
      p ≠ .maxType) := by
  by_cases hmax : row.processing = .maxType
  · cases chatType with
    | none =>
      rw [queueAdmission_maxType_drop row opcode none (Or.inr rfl) hmax] at h
      simp at h
    | some t =>
      by_cases hop : opcode = cmsgMessageChat
      · subst hop
        rw [queueAdmission_chat_rerouted row t] at h
        exact Or.inl ⟨rfl, t, rfl, (QueueAdmission.queue.inj h).symm⟩
      · rw [queueAdmission_maxType_drop row opcode (some t) (Or.inl hop) hmax] at h
        simp at h
  · cases chatType with
    | none =>
      rw [queueAdmission_queue_row row opcode none (Or.inr rfl) hmax] at h
      have hp : p = row.processing := (QueueAdmission.queue.inj h).symm
      exact Or.inr ⟨Or.inr rfl, hp, by rw [hp]; exact hmax⟩
    | some t =>
      by_cases hop : opcode = cmsgMessageChat
      · subst hop
        rw [queueAdmission_chat_rerouted row t] at h
        exact Or.inl ⟨rfl, t, rfl, (QueueAdmission.queue.inj h).symm⟩
      · rw [queueAdmission_queue_row row opcode (some t) (Or.inl hop) hmax] at h
        have hp : p = row.processing := (QueueAdmission.queue.inj h).symm
        exact Or.inr ⟨Or.inl hop, hp, by rw [hp]; exact hmax⟩

/-- P-OPC-5: whatever the source, an admitted packet never
queues in the droppable class. -/
theorem queueAdmission_queue_ne_maxType (row : OpcodeMeta) (opcode : Nat)
    (chatType : Option Nat) (p : PacketProcessing)
    (h : queueAdmission row opcode chatType = .queue p) : p ≠ .maxType := by
  rcases queueAdmission_queue_cases row opcode chatType p h with
    ⟨_, t, _, rfl⟩ | ⟨_, _, hne⟩
  · exact chatProcessing_ne_maxType t
  · exact hne

/-- P-OPC-5 pins on the chat slot itself: short body falls
through to the table world class; say reroutes to map,
channel to async, an unlisted type back to world. -/
theorem queueAdmission_chat_pins :
    queueAdmission ⟨.loggedIn, .world, true⟩ cmsgMessageChat none =
      .queue .world ∧
    queueAdmission ⟨.loggedIn, .world, true⟩ cmsgMessageChat (some 0x00) =
      .queue .map ∧
    queueAdmission ⟨.loggedIn, .world, true⟩ cmsgMessageChat (some 0x0E) =
      .queue .async ∧
    queueAdmission ⟨.loggedIn, .world, true⟩ cmsgMessageChat (some 0x07) =
      .queue .world ∧
    queueAdmission ⟨.loggedIn, .maxType, true⟩ cmsgMessageChat (some 0x00) =
      .queue .map := by
  decide

/-- EXC-OPC-1 census: over all 828 production rows with no
decoded chat body, exactly the 524 maxType slots vanish at
queue admission and the other 304 queue. -/
theorem queueAdmission_slot_census :
    (opcodeTable.zipIdx.filter
      (fun p => decide (queueAdmission p.1 p.2 none = .dropSilently))).length = 524 ∧
    (opcodeTable.zipIdx.filter
      (fun p => match queueAdmission p.1 p.2 none with
        | .queue _ => true
        | .dropSilently => false)).length = 304 := by
  decide

/-! ## P-OPC-6/P-OPC-7: status filter -/

/-- EXC-OPC-2 (named at `statusStep`): logged-in packet, no
player, recently logged out — silent drop, flags untouched. -/
theorem statusStep_loggedIn_silent_recent (f : SessionFlags)
    (h1 : f.hasPlayer = false) (h2 : f.recentlyLoggedOut = true) :
    statusStep .loggedIn f = (.dropSilent, f) := by
  unfold statusStep
  simp [h1, h2]

/-- P-OPC-6: logged-in packet with no player and no recent
logout is unexpected (not logged in). -/
theorem statusStep_loggedIn_unexpected (f : SessionFlags)
    (h1 : f.hasPlayer = false) (h2 : f.recentlyLoggedOut = false) :
    statusStep .loggedIn f = (.dropUnexpected .notLoggedIn, f) := by
  unfold statusStep
  simp [h1, h2]

/-- P-OPC-6: logged-in packet with the player in world executes. -/
theorem statusStep_loggedIn_execute (f : SessionFlags)
    (h1 : f.hasPlayer = true) (h2 : f.playerInWorld = true) :
    statusStep .loggedIn f = (.execute, f) := by
  unfold statusStep
  simp [h1, h2]

/-- EXC-OPC-3 (named at `statusStep`): logged-in packet,
player present but not in world — silent drop. -/
theorem statusStep_loggedIn_silent_transfer (f : SessionFlags)
    (h1 : f.hasPlayer = true) (h2 : f.playerInWorld = false) :
    statusStep .loggedIn f = (.dropSilent, f) := by
  unfold statusStep
  simp [h1, h2]

/-- P-OPC-6: the recently-logged-out-tolerant status rejects
only the no-player, not-recent combination. -/
theorem statusStep_loggedInOrRecentlyLoggedOut_unexpected (f : SessionFlags)
    (h1 : f.hasPlayer = false) (h2 : f.recentlyLoggedOut = false) :
    statusStep .loggedInOrRecentlyLoggedOut f =
      (.dropUnexpected .notLoggedInNotRecent, f) := by
  unfold statusStep
  simp [h1, h2]

/-- P-OPC-6: that status executes with a player or a recent
logout, in world or not. -/
theorem statusStep_loggedInOrRecentlyLoggedOut_execute (f : SessionFlags)
    (h : f.hasPlayer = true ∨ f.recentlyLoggedOut = true) :
    statusStep .loggedInOrRecentlyLoggedOut f = (.execute, f) := by
  unfold statusStep
  rcases h with h | h <;> simp [h]

/-- P-OPC-6: a transfer packet with no player is unexpected. -/
theorem statusStep_transfer_noPlayer (f : SessionFlags)
    (h1 : f.hasPlayer = false) :
    statusStep .transfer f = (.dropUnexpected .notLoggedIn, f) := by
  unfold statusStep
  simp [h1]

/-- P-OPC-6: a transfer packet while still in world is
unexpected (still in world). -/
theorem statusStep_transfer_stillInWorld (f : SessionFlags)
    (h1 : f.hasPlayer = true) (h2 : f.playerInWorld = true) :
    statusStep .transfer f = (.dropUnexpected .stillInWorld, f) := by
  unfold statusStep
  simp [h1, h2]

/-- P-OPC-6: a transfer packet executes exactly mid-transfer
(player present, not in world). -/
theorem statusStep_transfer_execute (f : SessionFlags)
    (h1 : f.hasPlayer = true) (h2 : f.playerInWorld = false) :
    statusStep .transfer f = (.execute, f) := by
  unfold statusStep
  simp [h1, h2]

/-- P-OPC-6: an authed packet still in the login queue is
unexpected, and the flags (recent logout included) stay. -/
theorem statusStep_authed_stillInQueue (f : SessionFlags)
    (h1 : f.inQueue = true) :
    statusStep .authed f = (.dropUnexpected .stillInQueue, f) := by
  unfold statusStep
  simp [h1]

/-- P-OPC-7: an authed packet out of the queue executes and
clears the recently-logged-out flag first — the only state
write in the whole status match. -/
theorem statusStep_authed_execute (f : SessionFlags)
    (h1 : f.inQueue = false) :
    statusStep .authed f = (.execute, { f with recentlyLoggedOut := false }) := by
  unfold statusStep
  simp [h1]

/-- P-OPC-6: never-class packets are always not-allowed drops. -/
theorem statusStep_never (f : SessionFlags) :
    statusStep .never f = (.dropNotAllowed, f) := rfl

/-- P-OPC-6/P-OPC-9: unhandled-class packets drop as
unhandled (production-unreachable; see the dead-arm section). -/
theorem statusStep_unhandled (f : SessionFlags) :
    statusStep .unhandled f = (.dropUnhandled, f) := rfl

/-- P-OPC-6 totality over all 96 combinations: execute holds
exactly on the four status-specific flag conditions. -/
theorem statusStep_execute_iff (s : SessionStatus) (f : SessionFlags) :
    (statusStep s f).1 = .execute ↔
      (s = .loggedIn ∧ f.hasPlayer = true ∧ f.playerInWorld = true) ∨
      (s = .loggedInOrRecentlyLoggedOut ∧
        (f.hasPlayer = true ∨ f.recentlyLoggedOut = true)) ∨
      (s = .transfer ∧ f.hasPlayer = true ∧ f.playerInWorld = false) ∨
      (s = .authed ∧ f.inQueue = false) := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- EXC-OPC-2/EXC-OPC-3 exactly: the silent queued drop is
only the two logged-in lag arms, over all 96 combinations. -/
theorem statusStep_dropSilent_iff (s : SessionStatus) (f : SessionFlags) :
    (statusStep s f).1 = .dropSilent ↔
      s = .loggedIn ∧
        ((f.hasPlayer = false ∧ f.recentlyLoggedOut = true) ∨
         (f.hasPlayer = true ∧ f.playerInWorld = false)) := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6 over all 96 combinations: not-logged-in comes
from logged-in without player or recent logout, or from
transfer without a player. -/
theorem statusStep_unexpected_notLoggedIn_iff (s : SessionStatus)
    (f : SessionFlags) :
    (statusStep s f).1 = .dropUnexpected .notLoggedIn ↔
      (s = .loggedIn ∧ f.hasPlayer = false ∧ f.recentlyLoggedOut = false) ∨
      (s = .transfer ∧ f.hasPlayer = false) := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6 over all 96 combinations: the not-recent reason
is only the tolerant status with neither player nor logout. -/
theorem statusStep_unexpected_notLoggedInNotRecent_iff (s : SessionStatus)
    (f : SessionFlags) :
    (statusStep s f).1 = .dropUnexpected .notLoggedInNotRecent ↔
      s = .loggedInOrRecentlyLoggedOut ∧ f.hasPlayer = false ∧
      f.recentlyLoggedOut = false := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6 over all 96 combinations: still-in-world is
only transfer with the player in world. -/
theorem statusStep_unexpected_stillInWorld_iff (s : SessionStatus)
    (f : SessionFlags) :
    (statusStep s f).1 = .dropUnexpected .stillInWorld ↔
      s = .transfer ∧ f.hasPlayer = true ∧ f.playerInWorld = true := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6 over all 96 combinations: still-in-queue is
only authed while queued. -/
theorem statusStep_unexpected_stillInQueue_iff (s : SessionStatus)
    (f : SessionFlags) :
    (statusStep s f).1 = .dropUnexpected .stillInQueue ↔
      s = .authed ∧ f.inQueue = true := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6 over all 96 combinations: not-allowed is exactly
the never status (all sixteen flag combinations). -/
theorem statusStep_dropNotAllowed_iff (s : SessionStatus) (f : SessionFlags) :
    (statusStep s f).1 = .dropNotAllowed ↔ s = .never := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6 over all 96 combinations: the unhandled verdict
is exactly the unhandled status. -/
theorem statusStep_dropUnhandled_iff (s : SessionStatus) (f : SessionFlags) :
    (statusStep s f).1 = .dropUnhandled ↔ s = .unhandled := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-9: the status match never builds the wrong-status
verdict — that constructor needs a raw code, see below. -/
theorem statusStep_ne_dropWrongStatus (s : SessionStatus) (f : SessionFlags) :
    (statusStep s f).1 ≠ .dropWrongStatus := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6/P-OPC-8: the status match never builds the flood
verdict either; that one belongs to the earlier flood gate. -/
theorem statusStep_ne_floodBreak (s : SessionStatus) (f : SessionFlags) :
    (statusStep s f).1 ≠ .floodBreak := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6: off the authed status the flags pass through
untouched on every verdict. -/
theorem statusStep_snd_eq_of_ne_authed (s : SessionStatus) (f : SessionFlags)
    (h : s ≠ .authed) : (statusStep s f).2 = f := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> revert h <;> decide

/-- P-OPC-6/P-OPC-7: three of the four flags are never
written by any status on any verdict. -/
theorem statusStep_flags_preserved (s : SessionStatus) (f : SessionFlags) :
    (statusStep s f).2.hasPlayer = f.hasPlayer ∧
    (statusStep s f).2.playerInWorld = f.playerInWorld ∧
    (statusStep s f).2.inQueue = f.inQueue := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-7: the recently-logged-out flag reads false after
the match exactly when it already was, or the authed execute
arm cleared it — no other arm writes it. -/
theorem statusStep_recentlyLoggedOut_false_iff (s : SessionStatus)
    (f : SessionFlags) :
    (statusStep s f).2.recentlyLoggedOut = false ↔
      f.recentlyLoggedOut = false ∨ (s = .authed ∧ f.inQueue = false) := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-7: the flags change on exactly the authed execute
combinations where a recent logout was showing. -/
theorem statusStep_flags_change_iff (s : SessionStatus) (f : SessionFlags) :
    (statusStep s f).2 ≠ f ↔
      s = .authed ∧ f.inQueue = false ∧ f.recentlyLoggedOut = true := by
  cases s <;> obtain ⟨a, b, c, d⟩ := f <;>
    cases a <;> cases b <;> cases c <;> cases d <;> decide

/-- P-OPC-6 decidable census over all 96 combinations: 28
execute, 8 silent (EXC-OPC-2/3), 16 not-allowed, 16
unhandled, and zero wrong-status or flood verdicts. The
six counts sum to 96 with the unexpected census below. -/
theorem statusStep_combo_census :
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 = .execute))).length = 28 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 = .dropSilent))).length = 8 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 = .dropNotAllowed))).length = 16 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 = .dropUnhandled))).length = 16 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 = .dropWrongStatus))).length = 0 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 = .floodBreak))).length = 0 := by
  decide

/-- P-OPC-6 decidable census: the four unexpected reasons
over all 96 combinations (28 total, completing the sum to 96). -/
theorem statusStep_reason_census :
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 =
        .dropUnexpected .notLoggedIn))).length = 12 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 =
        .dropUnexpected .notLoggedInNotRecent))).length = 4 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 =
        .dropUnexpected .stillInWorld))).length = 4 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).1 =
        .dropUnexpected .stillInQueue))).length = 8 ∧
    (statusFlagCombos.filter
      (fun c => decide ((statusStep c.1 c.2).2 ≠ c.2))).length = 4 := by
  decide

/-- P-OPC-6 per-status execute counts over the sixteen flag
combinations, in enumeration order (authed 8, logged-in 4,
transfer 4, tolerant 12, never and unhandled 0). -/
theorem statusStep_execute_counts_by_status :
    allStatuses.map (fun s =>
      (allFlags.filter (fun f => decide ((statusStep s f).1 = .execute))).length) =
      [8, 4, 4, 12, 0, 0] := by
  decide

/-- EXC-OPC-2/EXC-OPC-3 per-status census: the silent drop
occurs only under logged-in, on 8 of its 16 combinations. -/
theorem statusStep_silent_counts_by_status :
    allStatuses.map (fun s =>
      (allFlags.filter (fun f => decide ((statusStep s f).1 = .dropSilent))).length) =
      [0, 8, 0, 0, 0, 0] := by
  decide

/-- P-OPC-9: on any decodable code the raw-code match is
the status match. -/
theorem statusStepByCode_statusCode (s : SessionStatus) (f : SessionFlags) :
    statusStepByCode (statusCode s) f = statusStep s f := by
  unfold statusStepByCode
  rw [statusOfCode_statusCode]

/-- P-OPC-9: from code 6 up the raw-code match is the
wrong-status drop with flags untouched — the `default` arm. -/
theorem statusStepByCode_of_ge_six {code : Nat} (h : 6 ≤ code)
    (f : SessionFlags) :
    statusStepByCode code f = (.dropWrongStatus, f) := by
  unfold statusStepByCode
  rw [statusOfCode_of_ge_six h]

/-- P-OPC-9 characterization: the wrong-status verdict
holds exactly for codes from 6 — inputs neither source can
produce from a table row. -/
theorem statusStepByCode_wrongStatus_iff (code : Nat) (f : SessionFlags) :
    (statusStepByCode code f).1 = .dropWrongStatus ↔ 6 ≤ code := by
  constructor
  · intro h
    by_contra hc
    push Not at hc
    have hsome : ∃ s, statusOfCode code = some s := by
      interval_cases code
      exacts [⟨.authed, rfl⟩, ⟨.loggedIn, rfl⟩, ⟨.transfer, rfl⟩,
        ⟨.loggedInOrRecentlyLoggedOut, rfl⟩, ⟨.never, rfl⟩, ⟨.unhandled, rfl⟩]
    obtain ⟨s, hs⟩ := hsome
    have hstep : statusStepByCode code f = statusStep s f := by
      unfold statusStepByCode
      rw [hs]
    rw [hstep] at h
    exact statusStep_ne_dropWrongStatus s f h
  · intro h
    rw [statusStepByCode_of_ge_six h]

/-- P-OPC-9 dead arm: through any status code a table row
can carry, the raw-code match never wrong-drops. -/
theorem statusStepByCode_ne_wrong_of_statusCode (s : SessionStatus)
    (f : SessionFlags) :
    (statusStepByCode (statusCode s) f).1 ≠ .dropWrongStatus := by
  rw [statusStepByCode_statusCode]
  exact statusStep_ne_dropWrongStatus s f

/-- P-OPC-9 dead arm over the table itself: every row,
read through its own status code, avoids the wrong-status
verdict under every flag combination. -/
theorem table_statusStepByCode_ne_wrongStatus (row : OpcodeMeta)
    (_hrow : row ∈ opcodeTable) (f : SessionFlags) :
    (statusStepByCode (statusCode row.status) f).1 ≠ .dropWrongStatus :=
  statusStepByCode_ne_wrong_of_statusCode row.status f

/-! ## P-OPC-8: flood gate -/

/-- P-OPC-8: the flood list sizes — ten exempt, eleven
very-slow, five slow-only opcodes. -/
theorem flood_list_lengths :
    floodExemptList.length = 10 ∧ floodVerySlowList.length = 11 ∧
    floodSlowList.length = 5 := by
  decide

/-- P-OPC-8: no opcode repeats inside a flood list, so the
range counts below count distinct opcodes. -/
theorem flood_list_nodup :
    floodExemptList.Nodup ∧ floodVerySlowList.Nodup ∧
    floodSlowList.Nodup := by
  decide

/-- P-OPC-8: every flood-listed opcode is a real slot. -/
theorem flood_list_bounds :
    floodExemptList.all (fun op => decide (op < numMsgTypes)) = true ∧
    floodVerySlowList.all (fun op => decide (op < numMsgTypes)) = true ∧
    floodSlowList.all (fun op => decide (op < numMsgTypes)) = true := by
  decide

/-- P-OPC-8: the exempt test is list membership. -/
theorem floodExemptB_true_iff (opcode : Nat) :
    floodExemptB opcode = true ↔ opcode ∈ floodExemptList := by
  simp [floodExemptB, List.contains_eq_mem]

/-- P-OPC-8: the very-slow test is list membership. -/
theorem floodVerySlowB_true_iff (opcode : Nat) :
    floodVerySlowB opcode = true ↔ opcode ∈ floodVerySlowList := by
  simp [floodVerySlowB, List.contains_eq_mem]

/-- P-OPC-8: the slow-only test is list membership. -/
theorem floodSlowB_true_iff (opcode : Nat) :
    floodSlowB opcode = true ↔ opcode ∈ floodSlowList := by
  simp [floodSlowB, List.contains_eq_mem]

/-- P-OPC-8 totality over the production range: the three
flood classes count 10/11/5 and are pairwise disjoint — no
opcode is double-classed by the gate (very-slow counting
toward the slow counter is the increment rule below, not a
second classification). -/
theorem flood_range_census :
    ((List.range numMsgTypes).filter floodExemptB).length = 10 ∧
    ((List.range numMsgTypes).filter floodVerySlowB).length = 11 ∧
    ((List.range numMsgTypes).filter floodSlowB).length = 5 ∧
    ((List.range numMsgTypes).filter
      (fun op => floodExemptB op && floodVerySlowB op)).length = 0 ∧
    ((List.range numMsgTypes).filter
      (fun op => floodExemptB op && floodSlowB op)).length = 0 ∧
    ((List.range numMsgTypes).filter
      (fun op => floodVerySlowB op && floodSlowB op)).length = 0 := by
  decide

/-- P-OPC-8: the per-update allowances (2 very-slow, 8 slow,
300 total). -/
theorem flood_limit_pins :
    floodVerySlowLimit = 2 ∧ floodSlowLimit = 8 ∧
    floodTotalLimit = 300 := by
  decide

/-- P-OPC-8: an exempt packet is always allowed and counts
nothing, however full the counters already are. -/
theorem allowPacket_exempt {fl : FloodCounters} {opcode : Nat}
    (h : floodExemptB opcode = true) :
    allowPacket fl opcode = (true, fl) := by
  unfold allowPacket
  rw [ite_eq_left h]

/-- P-OPC-8: the total counter moves exactly on counted packets. -/
theorem allowPacket_total (fl : FloodCounters) (opcode : Nat) :
    (allowPacket fl opcode).2.total =
      if floodExemptB opcode then fl.total else fl.total + 1 := by
  cases h : floodExemptB opcode <;> simp [allowPacket, h]

/-- P-OPC-8: the slow counter moves on slow and very-slow
packets (the fallthrough both sources share). -/
theorem allowPacket_slow (fl : FloodCounters) (opcode : Nat) :
    (allowPacket fl opcode).2.slow =
      if floodExemptB opcode then fl.slow
      else if floodVerySlowB opcode || floodSlowB opcode then fl.slow + 1
      else fl.slow := by
  cases he : floodExemptB opcode <;> cases hv : floodVerySlowB opcode <;>
    cases hs : floodSlowB opcode <;> simp_all [allowPacket]

/-- P-OPC-8: the very-slow counter moves only on very-slow packets. -/
theorem allowPacket_verySlow (fl : FloodCounters) (opcode : Nat) :
    (allowPacket fl opcode).2.verySlow =
      if floodExemptB opcode then fl.verySlow
      else if floodVerySlowB opcode then fl.verySlow + 1
      else fl.verySlow := by
  cases he : floodExemptB opcode <;> cases hv : floodVerySlowB opcode <;>
    simp_all [allowPacket]

/-- P-OPC-8/D3: on a counted packet the verdict compares the
already-incremented counters against 2/8/300 — the decision
both sources agree on (the refusal action behind it is D3,
kept OUT at `allowPacket`). -/
theorem allowPacket_verdict_iff (fl : FloodCounters) (opcode : Nat)
    (h : floodExemptB opcode = false) :
    (allowPacket fl opcode).1 = true ↔
      (if floodVerySlowB opcode then fl.verySlow + 1 else fl.verySlow) ≤
        floodVerySlowLimit ∧
      (if floodVerySlowB opcode || floodSlowB opcode then fl.slow + 1
        else fl.slow) ≤ floodSlowLimit ∧
      fl.total + 1 ≤ floodTotalLimit := by
  cases hv : floodVerySlowB opcode <;> cases hs : floodSlowB opcode <;>
    simp [allowPacket, h, hv, hs, floodVerySlowLimit, floodSlowLimit,
      floodTotalLimit, and_assoc]

/-- P-OPC-8: a refusal is never an exempt packet, and the
refused packet still raised the total — counting happens
before the comparison on both sides. -/
theorem allowPacket_refusal_counted (fl : FloodCounters) (opcode : Nat)
    (h : (allowPacket fl opcode).1 = false) :
    floodExemptB opcode = false ∧
    (allowPacket fl opcode).2.total = fl.total + 1 := by
  cases he : floodExemptB opcode with
  | true =>
    rw [allowPacket_exempt he] at h
    simp at h
  | false =>
    refine ⟨rfl, ?_⟩
    rw [allowPacket_total]
    simp [he]

/-- P-OPC-8: counters never decrease through the gate. -/
theorem allowPacket_counters_mono (fl : FloodCounters) (opcode : Nat) :
    fl.total ≤ (allowPacket fl opcode).2.total ∧
    fl.slow ≤ (allowPacket fl opcode).2.slow ∧
    fl.verySlow ≤ (allowPacket fl opcode).2.verySlow := by
  cases he : floodExemptB opcode <;> cases hv : floodVerySlowB opcode <;>
    cases hs : floodSlowB opcode <;> simp_all [allowPacket]

/-- P-OPC-8: a very-slow packet raises all three counters —
the shared fallthrough, pinned as one step from zero. -/
theorem allowPacket_verySlow_counts_as_slow :
    allowPacket ⟨0, 0, 0⟩ 54 = (true, ⟨1, 1, 1⟩) := by
  decide

/-- P-OPC-8 boundary pins: exactly at every limit the packet
passes with counters on the limits; one past any single
limit it refuses with the raised counters kept; an exempt
packet passes over saturated counters untouched. -/
theorem allowPacket_boundary_pins :
    allowPacket ⟨299, 7, 1⟩ 54 = (true, ⟨300, 8, 2⟩) ∧
    allowPacket ⟨300, 0, 0⟩ 0 = (false, ⟨301, 0, 0⟩) ∧
    allowPacket ⟨0, 8, 0⟩ 75 = (false, ⟨1, 9, 0⟩) ∧
    allowPacket ⟨0, 0, 2⟩ 54 = (false, ⟨1, 1, 3⟩) ∧
    allowPacket ⟨999, 999, 999⟩ 94 = (true, ⟨999, 999, 999⟩) := by
  decide

/-- D3 (kick half, named at `floodKicks`): the disconnect
test is bit 3 of the raw sanction value, nothing else. -/
theorem floodKicks_eq (sanction : Nat) :
    floodKicks sanction = Nat.testBit sanction 3 := rfl

/-- D3: bit 3 in division form — the sanction kicks exactly
when its 8s digit is odd. -/
theorem floodKicks_eq_true_iff (sanction : Nat) :
    floodKicks sanction = true ↔ (sanction / 8) % 2 = 1 := by
  unfold floodKicks
  simp [Nat.testBit, Nat.shiftRight_eq_div_pow]

/-- D3: the Rust default sanction value 8 is the kick bit
itself, so the default disconnects (U-OPC-1, the C++
default mapping, stays open at `floodKicks`). -/
theorem floodKicks_default : floodKicks 8 = true := by
  decide

/-- D3 pins around the kick bit. -/
theorem floodKicks_pins :
    floodKicks 0 = false ∧ floodKicks 7 = false ∧
    floodKicks 9 = true ∧ floodKicks 15 = true ∧
    floodKicks 16 = false ∧ floodKicks 255 = true := by
  decide

/-! ## P-OPC-6/P-OPC-8: queued processing (flood, then status) -/

/-- P-OPC-6/P-OPC-8: when the flood gate allows, the whole
queued step is the status match on the incremented counters. -/
theorem processPacket_of_allowed {st : SessionState} {row : OpcodeMeta}
    {opcode : Nat} (h : (allowPacket st.flood opcode).1 = true) :
    processPacket st row opcode =
      ((statusStep row.status st.flags).1,
        ⟨(statusStep row.status st.flags).2, (allowPacket st.flood opcode).2⟩) := by
  have hallow : allowPacket st.flood opcode =
      (true, (allowPacket st.flood opcode).2) := Prod.ext h rfl
  unfold processPacket
  rw [hallow]
  rfl

/-- P-OPC-8: when the flood gate refuses, the step is the
flood break on the incremented counters, flags untouched —
the status match never runs. -/
theorem processPacket_of_refused {st : SessionState} {row : OpcodeMeta}
    {opcode : Nat} (h : (allowPacket st.flood opcode).1 = false) :
    processPacket st row opcode =
      (.floodBreak, { st with flood := (allowPacket st.flood opcode).2 }) := by
  have hallow : allowPacket st.flood opcode =
      (false, (allowPacket st.flood opcode).2) := Prod.ext h rfl
  unfold processPacket
  rw [hallow]
  rfl

/-- P-OPC-8 characterization: the flood verdict appears
exactly on a flood refusal. -/
theorem processPacket_floodBreak_iff (st : SessionState) (row : OpcodeMeta)
    (opcode : Nat) :
    (processPacket st row opcode).1 = .floodBreak ↔
      (allowPacket st.flood opcode).1 = false := by
  by_cases h : (allowPacket st.flood opcode).1 = true
  · rw [processPacket_of_allowed h]
    simp [statusStep_ne_floodBreak, h]
  · have hf : (allowPacket st.flood opcode).1 = false := by
      cases hb : (allowPacket st.flood opcode).1 <;> simp_all
    rw [processPacket_of_refused hf]
    simp [hf]

/-- P-OPC-6 partition: every other verdict appears exactly
when the gate allowed the packet and the status match
produced that verdict — flood and status never both handle
one packet. -/
theorem processPacket_fst_eq_iff (st : SessionState) (row : OpcodeMeta)
    (opcode : Nat) (d : Dispatch) (hd : d ≠ .floodBreak) :
    (processPacket st row opcode).1 = d ↔
      (allowPacket st.flood opcode).1 = true ∧
      (statusStep row.status st.flags).1 = d := by
  have hd' : Dispatch.floodBreak ≠ d := fun hh => hd hh.symm
  unfold processPacket
  cases hallow : allowPacket st.flood opcode with
  | mk a fl =>
    cases hstep : statusStep row.status st.flags with
    | mk d0 fl0 => cases a <;> simp_all

/-- P-OPC-6: execution at the queued stage is exactly an
allowed packet whose status match executes. -/
theorem processPacket_execute_iff (st : SessionState) (row : OpcodeMeta)
    (opcode : Nat) :
    (processPacket st row opcode).1 = .execute ↔
      (allowPacket st.flood opcode).1 = true ∧
      (statusStep row.status st.flags).1 = .execute :=
  processPacket_fst_eq_iff st row opcode .execute (by decide)

/-- P-OPC-6 substrate for the dead arm: the unhandled verdict
needs an allowed packet on an unhandled-status row. -/
theorem processPacket_dropUnhandled_iff (st : SessionState) (row : OpcodeMeta)
    (opcode : Nat) :
    (processPacket st row opcode).1 = .dropUnhandled ↔
      (allowPacket st.flood opcode).1 = true ∧ row.status = .unhandled := by
  rw [processPacket_fst_eq_iff st row opcode .dropUnhandled (by decide),
    statusStep_dropUnhandled_iff]

/-- P-OPC-8: on both arms the counters that leave the step
are the gate's incremented counters. -/
theorem processPacket_flood_counters (st : SessionState) (row : OpcodeMeta)
    (opcode : Nat) :
    (processPacket st row opcode).2.flood = (allowPacket st.flood opcode).2 := by
  unfold processPacket
  cases allowPacket st.flood opcode with
  | mk a fl => cases a <;> rfl

/-- P-OPC-8 order: a flood refusal preserves the session
flags wholesale, because the status match is never reached. -/
theorem processPacket_refusal_flags (st : SessionState) (row : OpcodeMeta)
    (opcode : Nat) (h : (processPacket st row opcode).1 = .floodBreak) :
    (processPacket st row opcode).2.flags = st.flags := by
  have hf : (allowPacket st.flood opcode).1 = false :=
    (processPacket_floodBreak_iff st row opcode).mp h
  rw [processPacket_of_refused hf]

/-- P-OPC-7 order corollary: a refused authed packet cannot
clear the recently-logged-out flag the way an executed one
does — flood runs first on both sides. -/
theorem processPacket_refusal_preserves_recentlyLoggedOut (st : SessionState)
    (row : OpcodeMeta) (opcode : Nat)
    (h : (processPacket st row opcode).1 = .floodBreak) :
    (processPacket st row opcode).2.flags.recentlyLoggedOut =
      st.flags.recentlyLoggedOut := by
  rw [processPacket_refusal_flags st row opcode h]

/-- P-OPC-9: no queued step ever produces the wrong-status
verdict, on any row, flags, or counters. -/
theorem processPacket_ne_dropWrongStatus (st : SessionState) (row : OpcodeMeta)
    (opcode : Nat) :
    (processPacket st row opcode).1 ≠ .dropWrongStatus := by
  by_cases h : (allowPacket st.flood opcode).1 = true
  · rw [processPacket_of_allowed h]
    exact statusStep_ne_dropWrongStatus row.status st.flags
  · have hf : (allowPacket st.flood opcode).1 = false := by
      cases hb : (allowPacket st.flood opcode).1 <;> simp_all
    rw [processPacket_of_refused hf]
    simp

/-! ## P-OPC-6: log levels and final dispositions -/

/-- P-OPC-6 log map, every verdict pinned: unexpected and
unhandled log at debug, not-allowed, wrong-status, and the
flood break at error; execute and the silent drop log nothing. -/
theorem logLevelOfDispatch_pins :
    logLevelOfDispatch .execute = none ∧
    logLevelOfDispatch (.dropUnexpected .notLoggedIn) = some .debug ∧
    logLevelOfDispatch (.dropUnexpected .notLoggedInNotRecent) = some .debug ∧
    logLevelOfDispatch (.dropUnexpected .stillInWorld) = some .debug ∧
    logLevelOfDispatch (.dropUnexpected .stillInQueue) = some .debug ∧
    logLevelOfDispatch .dropSilent = none ∧
    logLevelOfDispatch .dropNotAllowed = some .error ∧
    logLevelOfDispatch .dropUnhandled = some .debug ∧
    logLevelOfDispatch .dropWrongStatus = some .error ∧
    logLevelOfDispatch .floodBreak = some .error := by
  decide

/-- P-OPC-6: the verdict carries the final disposition,
every verdict pinned (a flood break lands as a logged drop
of the popped packet; stopping the queue is a drain fact). -/
theorem dispositionOfDispatch_pins :
    dispositionOfDispatch .execute = .execute ∧
    dispositionOfDispatch (.dropUnexpected .notLoggedIn) =
      .dropLogged .debug (.dropUnexpected .notLoggedIn) ∧
    dispositionOfDispatch (.dropUnexpected .stillInQueue) =
      .dropLogged .debug (.dropUnexpected .stillInQueue) ∧
    dispositionOfDispatch .dropSilent = .dropSilent ∧
    dispositionOfDispatch .dropNotAllowed =
      .dropLogged .error .dropNotAllowed ∧
    dispositionOfDispatch .dropUnhandled =
      .dropLogged .debug .dropUnhandled ∧
    dispositionOfDispatch .dropWrongStatus =
      .dropLogged .error .dropWrongStatus ∧
    dispositionOfDispatch .floodBreak = .dropLogged .error .floodBreak := by
  decide

/-- P-OPC-6 characterization: no log line exactly for
execute and the silent drop (EXC-OPC-2/EXC-OPC-3 ride the
second). -/
theorem logLevelOfDispatch_none_iff (d : Dispatch) :
    logLevelOfDispatch d = none ↔ d = .execute ∨ d = .dropSilent := by
  cases d <;> simp [logLevelOfDispatch]

/-- P-OPC-6 characterization: the executing disposition
comes only from the execute verdict. -/
theorem dispositionOfDispatch_execute_iff (d : Dispatch) :
    dispositionOfDispatch d = .execute ↔ d = .execute := by
  cases d <;> simp [dispositionOfDispatch]

/-- P-OPC-6 characterization: the silent disposition comes
only from the silent verdict at this stage (the socket
stage has its own silent arm, EXC-OPC-1). -/
theorem dispositionOfDispatch_dropSilent_iff (d : Dispatch) :
    dispositionOfDispatch d = .dropSilent ↔ d = .dropSilent := by
  cases d <;> simp [dispositionOfDispatch]

/-- P-OPC-6 agreement: a logged disposition carries its own
verdict and exactly the level the log map assigns it — the
two maps cannot disagree or double-label a verdict. -/
theorem dispositionOfDispatch_dropLogged_iff (d : Dispatch) (l : LogLevel)
    (d' : Dispatch) :
    dispositionOfDispatch d = .dropLogged l d' ↔
      logLevelOfDispatch d = some l ∧ d = d' := by
  cases d <;> simp [dispositionOfDispatch, logLevelOfDispatch]

/-- P-OPC-6: distinct verdicts land as distinct final
dispositions at the queued stage (the logged form carries
its verdict, so nothing merges). -/
theorem dispositionOfDispatch_injective :
    Function.Injective dispositionOfDispatch := by
  intro a b h
  cases a <;> cases b <;> simp_all [dispositionOfDispatch]

/-- P-OPC-6 stage separation: no queued verdict lands as a
socket-stage disposition or a close — the two stages never
both claim one packet outcome. -/
theorem dispositionOfDispatch_ne_socket (d : Dispatch) :
    dispositionOfDispatch d ≠ .socketPing ∧
    dispositionOfDispatch d ≠ .socketAuth ∧
    ∀ (l : LogLevel) (r : CloseReason),
      dispositionOfDispatch d ≠ .close l r := by
  cases d <;> simp [dispositionOfDispatch]

/-! ## Inbound composition: header, bypass, admission -/

/-- D1 (named at `inboundPacket`): a malformed header closes
at basic level with the rejection kept, ahead of the bypass,
the session test, and the table — modeled as Rust behaves
(the C++ bare-return stall is U-OPC-2 territory). -/
theorem inboundPacket_malformed {row : OpcodeMeta} {size opcode : Nat}
    {hasSession : Bool} {chatType : Option Nat} {m : MalformedHeader}
    (h : headerCheck size opcode = some m) :
    inboundPacket row size opcode hasSession chatType =
      .done (.close .basic (.malformed m)) := by
  unfold inboundPacket
  rw [h]

/-- P-OPC-2: with a good header the ping opcode finishes at
the socket for every row, session state, and chat input. -/
theorem inboundPacket_ping {row : OpcodeMeta} {size : Nat}
    {hasSession : Bool} {chatType : Option Nat}
    (h : headerCheck size cmsgPing = none) :
    inboundPacket row size cmsgPing hasSession chatType = .done .socketPing := by
  unfold inboundPacket
  rw [h, socketRoute_ping]

/-- P-OPC-2: with a good header and no session the auth
opcode finishes at the socket. -/
theorem inboundPacket_auth {row : OpcodeMeta} {size : Nat}
    {chatType : Option Nat} (h : headerCheck size cmsgAuthSession = none) :
    inboundPacket row size cmsgAuthSession false chatType = .done .socketAuth := by
  have hr : socketRoute cmsgAuthSession false = .auth :=
    (socketRoute_auth_iff cmsgAuthSession false).mpr ⟨rfl, rfl⟩
  unfold inboundPacket
  rw [h, hr]

/-- P-OPC-3: with a good header, a second auth packet closes
the connection as a re-auth at error level. -/
theorem inboundPacket_reauth {row : OpcodeMeta} {size : Nat}
    {chatType : Option Nat} (h : headerCheck size cmsgAuthSession = none) :
    inboundPacket row size cmsgAuthSession true chatType =
      .done (.close .error .reauth) := by
  have hr : socketRoute cmsgAuthSession true = .closeReauth :=
    (socketRoute_closeReauth_iff cmsgAuthSession true).mpr ⟨rfl, rfl⟩
  unfold inboundPacket
  rw [h, hr]

/-- P-OPC-3: with a good header, any non-bypass opcode
without a session closes as unauthed at error level. -/
theorem inboundPacket_unauthed {row : OpcodeMeta} {size opcode : Nat}
    {chatType : Option Nat} (h : headerCheck size opcode = none)
    (h1 : opcode ≠ cmsgPing) (h2 : opcode ≠ cmsgAuthSession) :
    inboundPacket row size opcode false chatType =
      .done (.close .error .unauthed) := by
  have hr : socketRoute opcode false = .closeUnauthed :=
    (socketRoute_closeUnauthed_iff opcode false).mpr ⟨h1, h2, rfl⟩
  unfold inboundPacket
  rw [h, hr]

/-- EXC-OPC-1 at the composition: a forwarded packet the
queue stage drops finishes silent at the socket. -/
theorem inboundPacket_forward_drop {row : OpcodeMeta} {size opcode : Nat}
    {hasSession : Bool} {chatType : Option Nat}
    (h : headerCheck size opcode = none)
    (hr : socketRoute opcode hasSession = .forward)
    (ha : queueAdmission row opcode chatType = .dropSilently) :
    inboundPacket row size opcode hasSession chatType = .done .dropSilent := by
  unfold inboundPacket
  rw [h, hr, ha]

/-- D2 (named at `enqueuePacket`): a forwarded packet the
queue stage takes is simply queued — the computed class
`p` appears nowhere in the outcome, exactly the fan-in
collapse. -/
theorem inboundPacket_queued_of_admission {row : OpcodeMeta} {size opcode : Nat}
    {hasSession : Bool} {chatType : Option Nat} {p : PacketProcessing}
    (h : headerCheck size opcode = none)
    (hr : socketRoute opcode hasSession = .forward)
    (ha : queueAdmission row opcode chatType = .queue p) :
    inboundPacket row size opcode hasSession chatType = .queued := by
  unfold inboundPacket
  rw [h, hr, ha]

/-- Totality of the inbound composition: queued exactly on a
good header, a forward route, and a taking admission — the
three stage predicates compose with no gap and no overlap. -/
theorem inboundPacket_queued_iff (row : OpcodeMeta) (size opcode : Nat)
    (hasSession : Bool) (chatType : Option Nat) :
    inboundPacket row size opcode hasSession chatType = .queued ↔
      headerCheck size opcode = none ∧
      socketRoute opcode hasSession = .forward ∧
      ∃ p, queueAdmission row opcode chatType = .queue p := by
  unfold inboundPacket
  cases h1 : headerCheck size opcode <;>
  cases h2 : socketRoute opcode hasSession <;>
  cases h3 : queueAdmission row opcode chatType <;>
  simp_all

/-- Production invariant: anything that queues passed the
header range test, so its opcode is a real slot — the
substrate of the EXC-OPC-4 dead arm at the drain. -/
theorem inboundPacket_queued_opcode_lt {row : OpcodeMeta} {size opcode : Nat}
    {hasSession : Bool} {chatType : Option Nat}
    (h : inboundPacket row size opcode hasSession chatType = .queued) :
    opcode < numMsgTypes := by
  obtain ⟨hh, -, -⟩ := (inboundPacket_queued_iff row size opcode hasSession
    chatType).mp h
  have h3 := (headerCheck_eq_none_iff size opcode).mp hh
  exact h3.2.2

/-- Production invariant: anything that queues came through
the forward route — live session, neither bypass opcode. -/
theorem inboundPacket_queued_forward {row : OpcodeMeta} {size opcode : Nat}
    {hasSession : Bool} {chatType : Option Nat}
    (h : inboundPacket row size opcode hasSession chatType = .queued) :
    hasSession = true ∧ opcode ≠ cmsgPing ∧ opcode ≠ cmsgAuthSession := by
  obtain ⟨-, hr, -⟩ := (inboundPacket_queued_iff row size opcode hasSession
    chatType).mp h
  have hf := (socketRoute_forward_iff opcode hasSession).mp hr
  exact ⟨hf.2.2, hf.1, hf.2.1⟩

/-- Range of the socket stage: a finished inbound packet is
a malformed close, a bypass handling, a re-auth or unauthed
close, or the silent queue drop — never a queued-stage
outcome in disguise. -/
theorem inboundPacket_done_range (row : OpcodeMeta) (size opcode : Nat)
    (hasSession : Bool) (chatType : Option Nat) (d : Disposition)
    (h : inboundPacket row size opcode hasSession chatType = .done d) :
    (∃ m, d = .close .basic (.malformed m)) ∨
    d = .socketPing ∨ d = .socketAuth ∨
    d = .close .error .reauth ∨
    d = .close .error .unauthed ∨
    d = .dropSilent := by
  unfold inboundPacket at h
  cases h1 : headerCheck size opcode <;>
  cases h2 : socketRoute opcode hasSession <;>
  cases h3 : queueAdmission row opcode chatType <;>
  simp_all <;> aesop

/-- Stage separation: the socket stage never finishes a
packet as execute or as a logged queued drop. -/
theorem inboundPacket_ne_done_execute (row : OpcodeMeta) (size opcode : Nat)
    (hasSession : Bool) (chatType : Option Nat) :
    inboundPacket row size opcode hasSession chatType ≠ .done .execute ∧
    ∀ (l : LogLevel) (dd : Dispatch),
      inboundPacket row size opcode hasSession chatType ≠ .done (.dropLogged l dd) := by
  constructor
  · intro h
    have hr := inboundPacket_done_range row size opcode hasSession chatType
      .execute h
    rcases hr with ⟨m, hm⟩ | h1 | h1 | h1 | h1 | h1 <;> simp_all
  · intro l dd h
    have hr := inboundPacket_done_range row size opcode hasSession chatType
      (.dropLogged l dd) h
    rcases hr with ⟨m, hm⟩ | h1 | h1 | h1 | h1 | h1 <;> simp_all

/-- P-OPC-2 no double-handling: the ping outcome reads no
table row and no chat input — good header or bad, the row
behind slot 476 is never consulted. -/
theorem inboundPacket_ping_irrelevant (row1 row2 : OpcodeMeta) (size : Nat)
    (hasSession : Bool) (c1 c2 : Option Nat) :
    inboundPacket row1 size cmsgPing hasSession c1 =
      inboundPacket row2 size cmsgPing hasSession c2 := by
  cases hh : headerCheck size cmsgPing with
  | some m => rw [inboundPacket_malformed hh, inboundPacket_malformed hh]
  | none => rw [inboundPacket_ping hh, inboundPacket_ping hh]

/-- P-OPC-2 no double-handling: the auth outcome likewise
reads no row and no chat input. -/
theorem inboundPacket_auth_irrelevant (row1 row2 : OpcodeMeta) (size : Nat)
    (hasSession : Bool) (c1 c2 : Option Nat) :
    inboundPacket row1 size cmsgAuthSession hasSession c1 =
      inboundPacket row2 size cmsgAuthSession hasSession c2 := by
  cases hh : headerCheck size cmsgAuthSession with
  | some m => rw [inboundPacket_malformed hh, inboundPacket_malformed hh]
  | none =>
    cases hasSession with
    | false => rw [inboundPacket_auth hh, inboundPacket_auth hh]
    | true => rw [inboundPacket_reauth hh, inboundPacket_reauth hh]

/-- P-OPC-5 at the composition: off the chat opcode the
whole inbound path ignores the extraction input. -/
theorem inboundPacket_chatType_irrelevant_of_ne (row : OpcodeMeta)
    (size opcode : Nat) (hasSession : Bool) (hop : opcode ≠ cmsgMessageChat)
    (c1 c2 : Option Nat) :
    inboundPacket row size opcode hasSession c1 =
      inboundPacket row size opcode hasSession c2 := by
  cases hh : headerCheck size opcode with
  | some m => rw [inboundPacket_malformed hh, inboundPacket_malformed hh]
  | none =>
    cases hr : socketRoute opcode hasSession with
    | ping =>
      unfold inboundPacket
      rw [hh, hr]
    | auth =>
      unfold inboundPacket
      rw [hh, hr]
    | closeReauth =>
      unfold inboundPacket
      rw [hh, hr]
    | closeUnauthed =>
      unfold inboundPacket
      rw [hh, hr]
    | forward =>
      have hadm := queueAdmission_ignore_chatType row opcode hop c1 c2
      unfold inboundPacket
      rw [hh, hr, hadm]

/-- Decidable slot census of the whole inbound path with a
live session, a good size, and no decoded chat body, over
the production rows: 303 queue, 523 vanish silently
(EXC-OPC-1 minus the bypassed ping slot), one ping, one
re-auth close, and nothing else — every slot exactly once. -/
theorem inbound_slot_census_with_session :
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 true none = .queued))).length = 303 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 true none =
        .done .dropSilent))).length = 523 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 true none =
        .done .socketPing))).length = 1 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 true none =
        .done (.close .error .reauth)))).length = 1 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 true none =
        .done .socketAuth))).length = 0 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 true none =
        .done (.close .error .unauthed)))).length = 0 ∧
    (opcodeTable.zipIdx.filter
      (fun p => match inboundPacket p.1 10 p.2 true none with
        | .done (.close .basic _) => true
        | _ => false)).length = 0 := by
  decide

/-- The same census without a session: nothing queues, one
ping and one fresh auth finish at the socket, the other 826
slots close unauthed. -/
theorem inbound_slot_census_without_session :
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 false none = .queued))).length = 0 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 false none =
        .done .dropSilent))).length = 0 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 false none =
        .done .socketPing))).length = 1 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 false none =
        .done (.close .error .reauth)))).length = 0 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 false none =
        .done .socketAuth))).length = 1 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 false none =
        .done (.close .error .unauthed)))).length = 826 := by
  decide

/-- D1 census: at a malformed size every one of the 828
slots closes as malformed (bypass slots included) and
nothing queues — the header test runs first, everywhere. -/
theorem inbound_slot_census_malformed_size :
    (opcodeTable.zipIdx.filter
      (fun p => match inboundPacket p.1 3 p.2 true none with
        | .done (.close .basic _) => true
        | _ => false)).length = 828 ∧
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 3 p.2 true none = .queued))).length = 0 := by
  decide

/-- Queued slots by table status (live session, good size,
no chat body), in enumeration order: all 8 authed, 289 of
290 logged-in (slot 112 drops at admission), the transfer
slot, both tolerant slots, 3 never rows (87, 129, 458 — the
fourth, 493, is the bypass), and zero unhandled rows. -/
theorem inbound_queued_status_census :
    allStatuses.map (fun s =>
      (opcodeTable.zipIdx.filter
        (fun p => decide (inboundPacket p.1 10 p.2 true none = .queued) &&
          decide (p.1.status = s))).length) = [8, 289, 1, 2, 3, 0] := by
  decide

/-- D2 at census scale: handing every slot a decoded say
type queues the same 303 slots — the reroute moves only the
chat slot's discarded class. -/
theorem inbound_chat_queued_census :
    (opcodeTable.zipIdx.filter
      (fun p => decide (inboundPacket p.1 10 p.2 true (some 0) = .queued))).length =
      303 := by
  decide

/-- Exactly one socket-stage outcome per packet: finished
here with one disposition, or queued — never both, never
neither. -/
theorem inboundPacket_cases (row : OpcodeMeta) (size opcode : Nat)
    (hasSession : Bool) (chatType : Option Nat) :
    (∃ d, inboundPacket row size opcode hasSession chatType = .done d) ∨
    inboundPacket row size opcode hasSession chatType = .queued := by
  cases inboundPacket row size opcode hasSession chatType with
  | done d => exact Or.inl ⟨d, rfl⟩
  | queued => exact Or.inr rfl

/-- Exactly one queued-stage verdict per packet: the seven
verdict shapes exhaust the queued step (with reachability
of each shape pinned below). -/
theorem processPacket_cases (st : SessionState) (row : OpcodeMeta)
    (opcode : Nat) :
    (processPacket st row opcode).1 = .execute ∨
    (∃ r, (processPacket st row opcode).1 = .dropUnexpected r) ∨
    (processPacket st row opcode).1 = .dropSilent ∨
    (processPacket st row opcode).1 = .dropNotAllowed ∨
    (processPacket st row opcode).1 = .dropUnhandled ∨
    (processPacket st row opcode).1 = .dropWrongStatus ∨
    (processPacket st row opcode).1 = .floodBreak := by
  cases (processPacket st row opcode).1 with
  | execute => exact Or.inl rfl
  | dropUnexpected r => exact Or.inr (Or.inl ⟨r, rfl⟩)
  | dropSilent => exact Or.inr (Or.inr (Or.inl rfl))
  | dropNotAllowed => exact Or.inr (Or.inr (Or.inr (Or.inl rfl)))
  | dropUnhandled => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inl rfl))))
  | dropWrongStatus => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl rfl)))))
  | floodBreak => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr rfl)))))

/-! ## P-OPC-8/P-OPC-10: fan-in and the update drain -/

/-- D2 (named here): fan-in appends the bare opcode at the
tail of the one queue — the admission class is gone by this
point in both shape and value. -/
theorem enqueuePacket_eq_append (q : List Nat) (opcode : Nat) :
    enqueuePacket q opcode = q ++ [opcode] := rfl

/-- P-OPC-10: each fan-in adds exactly one queued packet. -/
theorem enqueuePacket_length (q : List Nat) (opcode : Nat) :
    (enqueuePacket q opcode).length = q.length + 1 := by
  simp [enqueuePacket]

/-- P-OPC-10: membership after fan-in is the old queue plus
the new tail element — order is arrival order. -/
theorem enqueuePacket_mem_iff (q : List Nat) (opcode x : Nat) :
    x ∈ enqueuePacket q opcode ↔ x ∈ q ∨ x = opcode := by
  simp [enqueuePacket]

/-- P-OPC-10 FIFO shape: fanning into a nonempty queue
keeps its head — the drain pops front-first. -/
theorem enqueuePacket_cons (a : Nat) (q : List Nat) (opcode : Nat) :
    enqueuePacket (a :: q) opcode = a :: enqueuePacket q opcode := rfl

/-- P-OPC-10: fan-in preserves the in-range invariant that
keeps the drain lookup-miss arm dead (EXC-OPC-4). -/
theorem enqueuePacket_all_lt (q : List Nat) (opcode : Nat)
    (hq : ∀ x ∈ q, x < numMsgTypes) (hop : opcode < numMsgTypes) :
    ∀ x ∈ enqueuePacket q opcode, x < numMsgTypes := by
  intro x hx
  rw [enqueuePacket_mem_iff] at hx
  rcases hx with hx | rfl
  · exact hq x hx
  · exact hop

/-- An empty queue drains to no verdicts, state untouched. -/
theorem drainFrom_nil (sanction : Nat) (st : SessionState) :
    drainFrom sanction st [] = ⟨[], [], st, 0, false⟩ := rfl

/-- EXC-OPC-4 (named at `drainFrom`): the lookup-miss arm
skips the packet, counts the skip, and keeps draining. -/
theorem drainFrom_cons_none (sanction : Nat) (st : SessionState)
    (op : Nat) (rest : List Nat) (h : opcodeMeta op = none) :
    drainFrom sanction st (op :: rest) =
      { drainFrom sanction st rest with
        skippedUnknown := (drainFrom sanction st rest).skippedUnknown + 1 } := by
  simp only [drainFrom, h]

/-- P-OPC-8: a flood refusal stops the drain — the popped
packet is consumed as the break verdict (never left in
`remaining`), the tail stays queued, and the sanction bit
decides the disconnect flag. -/
theorem drainFrom_cons_floodBreak (sanction : Nat) (st : SessionState)
    (op : Nat) (rest : List Nat) {row : OpcodeMeta} {st' : SessionState}
    (hmeta : opcodeMeta op = some row)
    (hp : processPacket st row op = (.floodBreak, st')) :
    drainFrom sanction st (op :: rest) =
      ⟨[.floodBreak], rest, st', 0, floodKicks sanction⟩ := by
  simp only [drainFrom, hmeta, hp]
  rfl

/-- P-OPC-10: any other verdict records in queue order and
the drain continues on the threaded state. -/
theorem drainFrom_cons_continue (sanction : Nat) (st : SessionState)
    (op : Nat) (rest : List Nat) {row : OpcodeMeta} {d : Dispatch}
    {st' : SessionState} (hmeta : opcodeMeta op = some row)
    (hp : processPacket st row op = (d, st')) (hb : d ≠ .floodBreak) :
    drainFrom sanction st (op :: rest) =
      { drainFrom sanction st' rest with
        dispatches := d :: (drainFrom sanction st' rest).dispatches } := by
  simp only [drainFrom, hmeta, hp, hb]
  rfl

/-- Drain totality: every queued packet is accounted for
exactly once — as a verdict, as left queued behind a flood
break, or as a counted lookup miss (EXC-OPC-4). Nothing is
lost and nothing is double-counted. -/
theorem drainFrom_length_accounting (sanction : Nat) (st : SessionState)
    (q : List Nat) :
    (drainFrom sanction st q).dispatches.length +
    (drainFrom sanction st q).remaining.length +
    (drainFrom sanction st q).skippedUnknown = q.length := by
  induction q generalizing st with
  | nil => rfl
  | cons op rest ih =>
    cases hmeta : opcodeMeta op with
    | none =>
      have heq : drainFrom sanction st (op :: rest) =
          { drainFrom sanction st rest with
            skippedUnknown := (drainFrom sanction st rest).skippedUnknown + 1 } := by
        simp only [drainFrom, hmeta]
      rw [heq]
      have hih := ih (st := st)
      simp only [List.length_cons]
      omega
    | some row =>
      cases hp : processPacket st row op with
      | mk d st' =>
        by_cases hb : d = .floodBreak
        · subst hb
          have heq : drainFrom sanction st (op :: rest) =
              ⟨[.floodBreak], rest, st', 0, floodKicks sanction⟩ := by
            simp only [drainFrom, hmeta, hp]
            rfl
          rw [heq]
          simp
          omega
        · have heq : drainFrom sanction st (op :: rest) =
              { drainFrom sanction st' rest with
                dispatches := d :: (drainFrom sanction st' rest).dispatches } := by
            simp only [drainFrom, hmeta, hp, hb]
            rfl
          rw [heq]
          have hih := ih (st := st')
          simp only [List.length_cons]
          omega

/-- EXC-OPC-4 dead arm: a queue of in-range opcodes never
takes the lookup-miss skip — the counted skips are zero. -/
theorem drainFrom_skippedZero_of_all_lt (sanction : Nat) :
    ∀ (q : List Nat) (st : SessionState),
      (∀ op ∈ q, op < numMsgTypes) →
      (drainFrom sanction st q).skippedUnknown = 0 := by
  intro q
  induction q with
  | nil => intro st _; rfl
  | cons op rest ih =>
    intro st hq
    have hop : op < numMsgTypes := hq op (by simp)
    have hrest : ∀ x ∈ rest, x < numMsgTypes :=
      fun x hx => hq x (List.mem_cons_of_mem op hx)
    obtain ⟨row, hmeta⟩ := opcodeMeta_of_lt hop
    cases hp : processPacket st row op with
    | mk d st' =>
      by_cases hb : d = .floodBreak
      · subst hb
        rw [drainFrom_cons_floodBreak sanction st op rest hmeta hp]
      · rw [drainFrom_cons_continue sanction st op rest hmeta hp hb]
        exact ih st' hrest

/-- EXC-OPC-4 converse: a positive skip count witnesses an
out-of-range opcode actually sitting in the queue — the arm
fires only on input production cannot queue. -/
theorem drainFrom_skipped_pos_exists (sanction : Nat) (st : SessionState)
    (q : List Nat) (h : 0 < (drainFrom sanction st q).skippedUnknown) :
    ∃ op ∈ q, numMsgTypes ≤ op := by
  by_contra hc
  push Not at hc
  have hz := drainFrom_skippedZero_of_all_lt sanction q st hc
  omega

/-- P-OPC-9 at drain scale: no drain of any queue ever
records the wrong-status verdict. -/
theorem drainFrom_dispatches_ne_wrongStatus (sanction : Nat) :
    ∀ (q : List Nat) (st : SessionState),
      Dispatch.dropWrongStatus ∉ (drainFrom sanction st q).dispatches := by
  intro q
  induction q with
  | nil =>
    intro st
    simp [drainFrom_nil]
  | cons op rest ih =>
    intro st
    cases hmeta : opcodeMeta op with
    | none =>
      rw [drainFrom_cons_none sanction st op rest hmeta]
      exact ih st
    | some row =>
      cases hp : processPacket st row op with
      | mk d st' =>
        by_cases hb : d = .floodBreak
        · subst hb
          rw [drainFrom_cons_floodBreak sanction st op rest hmeta hp]
          simp
        · rw [drainFrom_cons_continue sanction st op rest hmeta hp hb]
          have hd : d ≠ .dropWrongStatus := by
            have hne := processPacket_ne_dropWrongStatus st row op
            rwa [hp] at hne
          intro hmem
          rcases List.mem_cons.mp hmem with h | h
          · exact hd h.symm
          · exact ih st' h

/-- P-OPC-8/D3: the disconnect flag is set only together
with a recorded flood break and a kicking sanction. -/
theorem drainFrom_floodKicked_implies (sanction : Nat) :
    ∀ (q : List Nat) (st : SessionState),
      (drainFrom sanction st q).floodKicked = true →
      Dispatch.floodBreak ∈ (drainFrom sanction st q).dispatches ∧
      floodKicks sanction = true := by
  intro q
  induction q with
  | nil =>
    intro st h
    simp [drainFrom_nil] at h
  | cons op rest ih =>
    intro st h
    cases hmeta : opcodeMeta op with
    | none =>
      rw [drainFrom_cons_none sanction st op rest hmeta] at h ⊢
      exact ih st h
    | some row =>
      cases hp : processPacket st row op with
      | mk d st' =>
        by_cases hb : d = .floodBreak
        · subst hb
          rw [drainFrom_cons_floodBreak sanction st op rest hmeta hp] at h ⊢
          exact ⟨by simp, h⟩
        · rw [drainFrom_cons_continue sanction st op rest hmeta hp hb] at h ⊢
          obtain ⟨hmem, hk⟩ := ih st' h
          exact ⟨List.mem_cons_of_mem d hmem, hk⟩

/-- P-OPC-8: packets are left queued only behind a flood
break (a break at the last packet leaves an empty tail, so
the converse is the length accounting above). -/
theorem drainFrom_remaining_implies_flood (sanction : Nat) :
    ∀ (q : List Nat) (st : SessionState),
      (drainFrom sanction st q).remaining ≠ [] →
      Dispatch.floodBreak ∈ (drainFrom sanction st q).dispatches := by
  intro q
  induction q with
  | nil =>
    intro st h
    simp [drainFrom_nil] at h
  | cons op rest ih =>
    intro st h
    cases hmeta : opcodeMeta op with
    | none =>
      rw [drainFrom_cons_none sanction st op rest hmeta] at h ⊢
      exact ih st h
    | some row =>
      cases hp : processPacket st row op with
      | mk d st' =>
        by_cases hb : d = .floodBreak
        · subst hb
          rw [drainFrom_cons_floodBreak sanction st op rest hmeta hp]
          simp
        · rw [drainFrom_cons_continue sanction st op rest hmeta hp hb] at h ⊢
          exact List.mem_cons_of_mem d (ih st' h)

/-- P-OPC-8: with no flood break recorded, the drain ran to
empty and no disconnect is owed. -/
theorem drainFrom_no_flood_clean (sanction : Nat) (st : SessionState)
    (q : List Nat)
    (h : Dispatch.floodBreak ∉ (drainFrom sanction st q).dispatches) :
    (drainFrom sanction st q).remaining = [] ∧
    (drainFrom sanction st q).floodKicked = false := by
  constructor
  · by_contra hc
    exact h (drainFrom_remaining_implies_flood sanction q st hc)
  · cases hk : (drainFrom sanction st q).floodKicked with
    | false => rfl
    | true =>
      exact absurd (drainFrom_floodKicked_implies sanction q st hk).1 h

/-- One update on an empty queue changes nothing — in
particular the flood reset is skipped, as in Rust (counters
are only read after a reset, so no verdict can tell). -/
theorem drainPackets_nil (sanction : Nat) (st : SessionState) :
    drainPackets sanction st [] = ⟨[], [], st, 0, false⟩ := rfl

/-- P-OPC-8: one update on a nonempty queue resets the
flood counters to zero, then drains. -/
theorem drainPackets_cons_reset (sanction : Nat) (st : SessionState)
    (op : Nat) (rest : List Nat) :
    drainPackets sanction st (op :: rest) =
      drainFrom sanction { st with flood := ⟨0, 0, 0⟩ } (op :: rest) := rfl

/-- Drain totality at update scale: the same exact-once
accounting, reset included. -/
theorem drainPackets_length_accounting (sanction : Nat) (st : SessionState)
    (q : List Nat) :
    (drainPackets sanction st q).dispatches.length +
    (drainPackets sanction st q).remaining.length +
    (drainPackets sanction st q).skippedUnknown = q.length := by
  cases q with
  | nil => rfl
  | cons op rest =>
    rw [drainPackets_cons_reset]
    exact drainFrom_length_accounting sanction _ (op :: rest)

/-- EXC-OPC-4 at update scale: in-range queues skip nothing. -/
theorem drainPackets_skippedZero_of_all_lt (sanction : Nat) :
    ∀ (q : List Nat) (st : SessionState),
      (∀ op ∈ q, op < numMsgTypes) →
      (drainPackets sanction st q).skippedUnknown = 0 := by
  intro q st hq
  cases q with
  | nil => rfl
  | cons op rest =>
    rw [drainPackets_cons_reset]
    exact drainFrom_skippedZero_of_all_lt sanction (op :: rest) _ hq

/-- P-OPC-9 at update scale: no update records wrong-status. -/
theorem drainPackets_dispatches_ne_wrongStatus (sanction : Nat) :
    ∀ (q : List Nat) (st : SessionState),
      Dispatch.dropWrongStatus ∉ (drainPackets sanction st q).dispatches := by
  intro q st
  cases q with
  | nil => simp [drainPackets_nil]
  | cons op rest =>
    rw [drainPackets_cons_reset]
    exact drainFrom_dispatches_ne_wrongStatus sanction (op :: rest) _

/-- P-OPC-8 pin: a saturated total breaks on the popped
packet, keeps the tail queued, raises the counter past the
limit, and kicks at the default sanction. -/
theorem drainFrom_floodBreak_pin :
    drainFrom 8 ⟨⟨false, false, false, false⟩, ⟨300, 0, 0⟩⟩ [0, 8] =
      ⟨[.floodBreak], [8], ⟨⟨false, false, false, false⟩, ⟨301, 0, 0⟩⟩,
        0, true⟩ := by
  decide

/-- EXC-OPC-4 pin (the arm itself, on non-production input):
an out-of-range opcode is counted and skipped, and the
following packet still drains normally. -/
theorem drainFrom_skipped_pin :
    drainFrom 8 ⟨⟨false, false, false, false⟩, ⟨0, 0, 0⟩⟩ [9999, 8] =
      ⟨[.dropUnexpected .notLoggedIn], [],
        ⟨⟨false, false, false, false⟩, ⟨1, 0, 0⟩⟩, 1, false⟩ := by
  decide

/-! ## P-OPC-9: dead arms unreachable from production entries -/

/-- P-OPC-9: an unhandled-status production row sits at one
of the two unregistered slots and is the empty row. -/
theorem opcodeMeta_unhandled_cases {opcode : Nat} {row : OpcodeMeta}
    (hmeta : opcodeMeta opcode = some row) (hst : row.status = .unhandled) :
    (opcode = 512 ∨ opcode = 826) ∧ row = emptyOpcodeMeta := by
  have hmem := mem_zipIdx_of_opcodeMeta hmeta
  have hfilt : (row, opcode) ∈ opcodeTable.zipIdx.filter
      (fun p => decide (p.1.status = .unhandled)) :=
    List.mem_filter.mpr ⟨hmem, by simp [hst]⟩
  have hidx : opcode ∈ (opcodeTable.zipIdx.filter
      (fun p => decide (p.1.status = .unhandled))).map Prod.snd :=
    List.mem_map.mpr ⟨(row, opcode), hfilt, rfl⟩
  rw [unhandled_slots] at hidx
  have hop : opcode = 512 ∨ opcode = 826 := by simpa using hidx
  refine ⟨hop, ?_⟩
  rcases hop with rfl | rfl
  · have hpin := opcodeMeta_unregistered_pins.1
    rw [hmeta] at hpin
    exact Option.some.inj hpin
  · have hpin := opcodeMeta_unregistered_pins.2
    rw [hmeta] at hpin
    exact Option.some.inj hpin

/-- P-OPC-9 dead arm: an unhandled production row never
queues — both such slots are maxType and neither is the
chat opcode, so EXC-OPC-1 drops them at the socket first. -/
theorem unhandled_never_queued {opcode : Nat} {row : OpcodeMeta}
    {size : Nat} {hasSession : Bool} {chatType : Option Nat}
    (hmeta : opcodeMeta opcode = some row) (hst : row.status = .unhandled) :
    inboundPacket row size opcode hasSession chatType ≠ .queued := by
  intro hq
  obtain ⟨hop, hrow⟩ := opcodeMeta_unhandled_cases hmeta hst
  obtain ⟨-, -, ⟨p, ha⟩⟩ := (inboundPacket_queued_iff row size opcode
    hasSession chatType).mp hq
  have hproc : row.processing = .maxType := by
    rw [hrow]
    rfl
  have hne : opcode ≠ cmsgMessageChat := by
    rcases hop with rfl | rfl <;> decide
  have hdrop := queueAdmission_maxType_drop row opcode chatType
    (Or.inl hne) hproc
  rw [hdrop] at ha
  simp at ha

/-- P-OPC-9 dead arm end to end: no production-queued packet
ever drains to the unhandled verdict. (A direct queued-stage
call on the empty row does produce it — see the reachability
pins — but the socket stage never lets that row queue.) -/
theorem production_ne_dropUnhandled {opcode : Nat} {row : OpcodeMeta}
    {st : SessionState} {size : Nat} {hasSession : Bool}
    {chatType : Option Nat} (hmeta : opcodeMeta opcode = some row)
    (hq : inboundPacket row size opcode hasSession chatType = .queued) :
    (processPacket st row opcode).1 ≠ .dropUnhandled := by
  intro hbad
  have hst : row.status = .unhandled :=
    ((processPacket_dropUnhandled_iff st row opcode).mp hbad).2
  exact unhandled_never_queued hmeta hst hq

/-- EXC-OPC-4 end to end: a queue built only from packets
the inbound path actually queued drains with zero lookup
misses, on every update — the counted arm is defensive-dead. -/
theorem production_skippedUnknown_zero (sanction : Nat) (st : SessionState)
    (q : List Nat)
    (hq : ∀ op ∈ q, ∃ (row : OpcodeMeta) (size : Nat) (sess : Bool)
      (chat : Option Nat),
      inboundPacket row size op sess chat = .queued) :
    (drainPackets sanction st q).skippedUnknown = 0 := by
  apply drainPackets_skippedZero_of_all_lt
  intro op hop
  obtain ⟨row, size, sess, chat, hqueued⟩ := hq op hop
  exact inboundPacket_queued_opcode_lt hqueued

/-- Reachability balance sheet for the queued stage: every
verdict shape except wrong-status is produced by some direct
call (unhandled included, on the empty row), while
wrong-status is produced by none
(`processPacket_ne_dropWrongStatus`) — the case split is
exhaustive and exactly one shape is dead. -/
theorem dispatch_reachability_pins :
    (processPacket ⟨⟨true, true, false, false⟩, ⟨0, 0, 0⟩⟩
      ⟨.loggedIn, .world, true⟩ 8).1 = .execute ∧
    (processPacket ⟨⟨false, false, true, false⟩, ⟨0, 0, 0⟩⟩
      ⟨.loggedIn, .world, true⟩ 8).1 = .dropSilent ∧
    (processPacket ⟨⟨false, false, false, false⟩, ⟨0, 0, 0⟩⟩
      ⟨.loggedIn, .world, true⟩ 8).1 = .dropUnexpected .notLoggedIn ∧
    (processPacket ⟨⟨true, true, false, false⟩, ⟨0, 0, 0⟩⟩
      ⟨.never, .async, true⟩ 87).1 = .dropNotAllowed ∧
    (processPacket ⟨⟨true, true, false, false⟩, ⟨0, 0, 0⟩⟩
      ⟨.unhandled, .maxType, false⟩ 512).1 = .dropUnhandled ∧
    (processPacket ⟨⟨true, true, false, false⟩, ⟨300, 0, 0⟩⟩
      ⟨.loggedIn, .world, true⟩ 0).1 = .floodBreak := by
  decide

end AzerothSpec.Opcode
