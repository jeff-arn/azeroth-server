import Mathlib.Tactic
import AzerothSpec.Threat

/-!
Threat-table manager theorems (threat seam JEF-329, slice
JEF-385) — proven properties of the model in
`AzerothSpec.Threat` (reqs P-THR-1..P-THR-27,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to `mangos-threat` is established by the untimed
trace DRT (a later slice), not by extra assumptions in
this file. The axiom audit for every theorem below lives
in `AzerothSpec.ThreatAxiomAudit` (`#print axioms`); this
file contains zero stub proofs.

Centerpieces. Ordering stability (P-THR-12, P-THR-13):
the stable descending sort preserves membership and length
and yields a pairwise-descending list whose head bounds
every row (`sortDescending_sortedDesc`,
`sortDescending_head_max`, equal-threat stability
`sortDescending_pair_eq`), and the selection scan keeps
the current victim while scanned rows stay at or below
the 110% melee factor, continues without switching in
the band between 110% and 130% without melee reach, and
switches only past the strict 130% line or past 110%
with melee reach, with both exact boundaries keeping the
current victim (`scanEntries_found_current_of_le_melee`,
`scanEntries_continue_between`, `scanEntries_switch_ranged`,
`scanEntries_switch_melee`, and the
`selectNextVictim_ranged_threshold_pins` /
`selectNextVictim_melee_threshold_pins` census at 110,
111, 120, 130, 131 against a 100-threat current victim).
Non-negative clamping (P-THR-2): `clampThreat` is
non-negative, idempotent, and monotone, and the
located-rewrite / entry-add paths preserve all-rows
non-negative threat from a non-negative table
(`updateLocatedRef_preserves_threatsNonneg`,
`entryAddCore_preserves_threatsNonneg_of_online`,
`entryAddThreat_preserves_threatsNonneg_of_online_no_pet`;
the offline-refresh move is pinned concretely at
`entryAdd_offline_refresh_pin`), while the paths the
sources leave raw stay raw (stored `tempModifier`
keeps its pre-clamp value, `setTempThreatOf_pins`).
Taunt and fixate expiry (P-THR-9, P-THR-24): taunt is an
apply and fade EVENT pair (no timer exists in this
seam); apply raises a lower online taunter to the current
victim exactly and is inert while a modifier is active,
and fade subtracts exactly the stored modifier, restoring
the pre-taunt threat when nothing intervened and
preserving intervening deltas when it did
(`tauntApply_raises_pin`, `taunt_fade_roundtrip_pin`,
`taunt_fade_after_damage_pin`). The C'Thun head pins the
one live fixate: newest-first casters, skipped casters
zeroed by the exact `-100` arm with rows kept.

Named exceptions stay named, never closed — with two
closures: JEF-389 closed EXC-THR-2 (kill_unit tables),
JEF-390 ARM D closed EXC-THR-3 (production taunt).
Where Rust and the C++ oracle still diverge
(EXC-THR-1, EXC-THR-4..EXC-THR-18), the theorems pin
the modeled Rust side only and say so at the theorem:
the dead-front-row selection abort (EXC-THR-1,
`live_dead_front_aborts_exc1`), the kill owner-drop
plus survivor purge with dead-gated removal fan-outs
(EXC-THR-2, closed by JEF-389:
`killUnitThreatStep_eq_drop_purge`,
`killUnitThreatStep_pins`), production taunt (EXC-THR-3,
closed by JEF-390 arms A/E/BC/D: `excThr3EffectTaunt_eq`,
`effectTauntStep_*`, `callerEvadeStep_*`,
`tauntAuraApplyStep_*`, `tauntAuraFadeStep_*`,
`liveSelectVictim_*`; 391/EXC-THR-4 is re-masked on
taunted ticks), the constant-false
low-priority pass (EXC-THR-4,
`live_lowPriority_pass_eq_exc4`), liveness-only gates
(EXC-THR-5/6), no GM and position refresh (EXC-THR-7),
dead pet registration (EXC-THR-8,
`live_entryAddThreat_eq_core_exc8`), identity crate
spellmod (EXC-THR-9), the unread `NO_HARMFUL_THREAT` bit
(EXC-THR-10, `threatSpellFor_pins_exc10`),
any-row tables (EXC-THR-11), the reduced valid-target
test (EXC-THR-12), dead hated-by sync with live
zero-link deletion (EXC-THR-13, the crate/live zero
assist contrast), the whole-spell positivity input
(EXC-THR-14), the unchecked victim store (EXC-THR-15),
first school from 7 returning one (EXC-THR-16), GUID rows
against the link graph (EXC-THR-17, named at the row and
sync pins), and the dropped creature-owner assertion
(EXC-THR-18, named at `newManager_fields`). Unresolved
U-THR-1..U-THR-6 stay open at their model definitions;
no theorem here settles them.

Proof methods follow the earlier seams: `norm_num` with
explicit unfold sets for exact-`Rat` concrete pins
(kernel `decide` stalls on `Rat` comparisons under the
table transitions, so it is used only on `Nat`/`Bool`/
option observations), list induction for the substrate,
sort, and non-negativity preservation lemmas, and
`linarith` for the switch-factor arithmetic. The model
file stays import-free; only this proofs file depends on
Mathlib tactics.
-/

namespace AzerothSpec.Threat

/-! ## Fixtures (theorem-side hosts and tables) -/

/-- Identity host: every gate open, every modifier the
identity, refresh online, no pets, nothing invalid or
out of area, no melee reach (the ranged selection arm). -/
def idHost : ThreatHost where
  spellmodThreat := fun _ _ t => t
  critThreatMultiplier := fun _ _ => 1
  applyTotalThreatModifier := fun _ t _ => t
  addGate := fun _ _ _ => .allow
  directGate := fun _ _ => true
  isGamemasterPlayer := fun _ => false
  refreshOnline := fun _ _ => true
  petOwners := []
  outOfThreatArea := fun _ _ => false
  validAttackTarget := fun _ _ => true
  lowPriorityTarget := fun _ _ => false
  canReachWithMelee := fun _ _ => false
  factionId := fun _ => 0

/-- Identity host with melee reach (the 110% switch arm). -/
def meleeHost : ThreatHost :=
  { idHost with canReachWithMelee := fun _ _ => true }

/-- Identity host whose gated add always rejects. -/
def rejectHost : ThreatHost :=
  { idHost with addGate := fun _ _ _ => .reject }

/-- Identity host whose gated add always zeroes assists. -/
def zeroedHost : ThreatHost :=
  { idHost with addGate := fun _ _ _ => .zeroedAssist }

/-- Identity host whose direct gate always fails. -/
def noDirectHost : ThreatHost :=
  { idHost with directGate := fun _ _ => false }

/-- Identity host where every victim is a GM player. -/
def gmHost : ThreatHost :=
  { idHost with isGamemasterPlayer := fun _ => true }

/-- Identity host where unit 3 is a pet of unit 4 and
unit 4 is a pet of unit 5. -/
def petHost : ThreatHost :=
  { idHost with petOwners := [(3, 4), (4, 5)] }

/-- Calculator host: spellmod doubles, crit triples, and
the total modifier adds one, so `calcThreat` step order
and the zero early-out are observable. -/
def calcHost : ThreatHost :=
  { idHost with
    spellmodThreat := fun _ _ t => t * 2,
    critThreatMultiplier := fun _ _ => 3,
    applyTotalThreatModifier := fun _ t _ => t + 1 }

/-- Identity host where target 9 is out of the threat area. -/
def outHost : ThreatHost :=
  { idHost with outOfThreatArea := fun _ t => t = 9 }

/-- Identity host where target 9 is not a valid target. -/
def invalidHost : ThreatHost :=
  { idHost with validAttackTarget := fun _ t => t != 9 }

/-- Identity host where target 9 is low priority. -/
def lowHost : ThreatHost :=
  { idHost with lowPriorityTarget := fun _ t => t = 9 }

/-- Identity host where the current victim 2 is low
priority (the pass-one current-drop shape). -/
def lowCurrentHost : ThreatHost :=
  { idHost with lowPriorityTarget := fun _ t => t = 2 }

/-- Identity host whose online refresh always answers
offline. -/
def refreshOfflineHost : ThreatHost :=
  { idHost with refreshOnline := fun _ _ => false }

/-- Online row fixture at zero temp modifier. -/
def refOf (target : Nat) (threat : Rat) : HostileRef :=
  newHostileRef target threat

/-- Online row fixture with a stored temp modifier. -/
def trefOf (target : Nat) (threat temp : Rat) : HostileRef :=
  { newHostileRef target threat with tempModifier := temp }

/-- Offline row fixture (flag and container agree). -/
def orefOf (target : Nat) (threat : Rat) : HostileRef :=
  { newHostileRef target threat with online := false }

/-- Manager fixture: owner 1, clean online list, empty
offline list. -/
def mgrOf (victim : Option Nat) (online : List HostileRef) :
    Manager :=
  { owner := 1, currentVictim := victim,
    online := { entries := online, dirty := false },
    offline := emptyContainer }

/-- Taunt fixture: current victim 2 at threat 100 and a
lower taunter 3 at threat 10, in list order. -/
def tauntMgr : Manager :=
  mgrOf (some 2) [refOf 2 100, refOf 3 10]

/-- Selection fixture: current victim 2 at threat 100
with challenger 3 at `threat` in front of it. -/
def vsMgr (threat : Rat) : Manager :=
  mgrOf (some 2) [refOf 3 threat, refOf 2 100]

/-- Sorted-descending predicate on entry lists
(pairwise non-increasing threat). -/
def SortedDesc (entries : List HostileRef) : Prop :=
  entries.Pairwise (fun a b => b.threat ≤ a.threat)

/-- Every stored threat in both containers is
non-negative (the clamp invariant shape). -/
def ThreatsNonneg (m : Manager) : Prop :=
  ∀ e ∈ m.online.entries ++ m.offline.entries, 0 ≤ e.threat

/-! ## Vocabulary pins -/

/-- Recorded mask and attribute values stay exact. -/
theorem vocabulary_pins :
    schoolMaskNone = 0 ∧ schoolMaskNormal = 1 ∧
    spellAttrExNoThreat = 0x400 ∧
    spellAttrEx4NoHelpfulThreat = 0x8 ∧ auraModThreat = 10 ∧
    auraModTaunt = 11 ∧ auraModTotalThreat = 103 ∧
    auraModCriticalThreat = 183 ∧ spellmodThreat = 2 ∧
    effectThreat = 63 ∧ classPaladin = 2 ∧
    arcaneShroudSpell = 26400 ∧ eyeOfDiminutionSpell = 28862 := by
  decide

/-- EXC-THR-10 stays a record: the `NO_HARMFUL_THREAT`
bit value is fixed at `0x10`; that no definition reads
it is pinned at `threatSpellFor_pins_exc10`. -/
theorem excThr10_bit_eq :
    excThr10SpellAttrEx4NoHarmfulThreat = 0x10 := rfl

/-- EXC-THR-3 ARM A closed: the taunt spell effect id
stays 114, now with a dispatch arm on the modeled side
(`effectTauntStep`). -/
theorem excThr3EffectTaunt_eq : excThr3EffectTaunt = 114 := rfl

/-- The switch factors stay exact decimals: melee `1.1`
and ranged `1.3`, strictly ordered above one, which is
what separates the keep, middle-band, and switch regions
in the scan lemmas below. -/
theorem switch_factors :
    meleeSwitchFactor = 11 / 10 ∧ rangedSwitchFactor = 13 / 10 ∧
    (1 : Rat) < meleeSwitchFactor ∧
    meleeSwitchFactor < rangedSwitchFactor ∧
    0 < meleeSwitchFactor ∧ 0 < rangedSwitchFactor := by
  norm_num [meleeSwitchFactor, rangedSwitchFactor]

/-- Fresh rows are online, accessible, zero-temp, and at
the given threat. EXC-THR-17 is named here: the row is a
GUID-keyed value, not a linked-reference node, as in Rust. -/
theorem newHostileRef_fields (target : Nat) (threat : Rat) :
    newHostileRef target threat =
      { target := target, threat := threat, tempModifier := 0,
        online := true, accessible := true } := rfl

/-- Fresh tables are empty, victimless, and clean for
ANY owner GUID. EXC-THR-18 is named here: Rust has no
creature-owner assertion, so neither does the model. -/
theorem newManager_fields (owner : Nat) :
    newManager owner =
      { owner := owner, currentVictim := none,
        online := emptyContainer, offline := emptyContainer }
    ∧ (newManager owner).online.entries = []
    ∧ (newManager owner).offline.entries = [] := by
  exact ⟨rfl, rfl, rfl⟩

/-- Fresh hated-by lists are empty. EXC-THR-17 touches
the manually synced GUID list behind this record. -/
theorem newHatedBy_fields (owner : Nat) :
    newHatedBy owner = { owner := owner, attackers := [] } := rfl

/-! ## Clamp and dirty predicate (P-THR-2, P-THR-3) -/

/-- The stored-threat clamp never returns a negative. -/
theorem clampThreat_nonneg (t : Rat) : 0 ≤ clampThreat t := by
  unfold clampThreat
  split_ifs with h
  · exact le_rfl
  · exact not_lt.mp h

/-- Non-negative inputs pass through the clamp. -/
theorem clampThreat_of_nonneg {t : Rat} (h : 0 ≤ t) :
    clampThreat t = t := by
  simp [clampThreat, not_lt.mpr h]

/-- Negative inputs land on exact zero. -/
theorem clampThreat_of_neg {t : Rat} (h : t < 0) :
    clampThreat t = 0 := by
  simp [clampThreat, h]

/-- Zero is a fixed point of the clamp. -/
theorem clampThreat_zero : clampThreat (0 : Rat) = 0 := by
  exact clampThreat_of_nonneg le_rfl

/-- The clamp is idempotent. -/
theorem clampThreat_idem (t : Rat) :
    clampThreat (clampThreat t) = clampThreat t :=
  clampThreat_of_nonneg (clampThreat_nonneg t)

/-- Every clamp output is zero or the input itself. -/
theorem clampThreat_eq_zero_or_self (t : Rat) :
    clampThreat t = 0 ∨ clampThreat t = t := by
  unfold clampThreat
  split_ifs
  · exact Or.inl rfl
  · exact Or.inr rfl

/-- The clamp result determines the input sign: a zero
result at a negative input, the input otherwise. -/
theorem clampThreat_eq_zero_iff {t : Rat} :
    clampThreat t = 0 ↔ t ≤ 0 := by
  unfold clampThreat
  split_ifs with h
  · exact ⟨fun _ => le_of_lt h, fun _ => rfl⟩
  · constructor
    · intro h0
      exact le_of_eq h0
    · intro hle
      exact le_antisymm hle (not_lt.mp h)

/-- The clamp is monotone, so clamped accumulation
preserves threat order between two sums. -/
theorem clampThreat_mono {a b : Rat} (h : a ≤ b) :
    clampThreat a ≤ clampThreat b := by
  unfold clampThreat
  split_ifs <;> linarith

/-- Clamped addition from a negative overshoot lands on
exact zero and never below it. -/
theorem clampThreat_add_neg_pin :
    clampThreat (10 + (-25) : Rat) = 0 ∧
    clampThreat (10 + 5 : Rat) = 15 ∧
    clampThreat ((0 : Rat) + (-1)) = 0 := by
  norm_num [clampThreat_of_neg, clampThreat_of_nonneg]

/-- P-THR-3: the current victim losing threat threatens
the order. -/
theorem threatensOrder_current_loss {d : Rat} (h : d < 0) :
    threatensOrder true d = true := by
  simp [threatensOrder, h]

/-- P-THR-3: the current victim gaining (or flat) does
not threaten the order. -/
theorem threatensOrder_current_gain {d : Rat} (h : 0 ≤ d) :
    threatensOrder true d = false := by
  simpa [threatensOrder] using h

/-- P-THR-3: anyone else gaining threatens the order. -/
theorem threatensOrder_other_gain {d : Rat} (h : 0 < d) :
    threatensOrder false d = true := by
  simp [threatensOrder, h]

/-- P-THR-3: anyone else losing (or flat) does not. -/
theorem threatensOrder_other_loss {d : Rat} (h : d ≤ 0) :
    threatensOrder false d = false := by
  simpa [threatensOrder] using h

/-- P-THR-3: a zero delta never threatens the order,
current victim or not (the `delta != 0` caller guard in
`entryAddCore` is redundant on this arm). -/
theorem threatensOrder_zero (isCurrent : Bool) :
    threatensOrder isCurrent 0 = false := by
  cases isCurrent <;> simp [threatensOrder]

/-! ## Entry-list substrate -/

/-- Lookup in the empty list finds nothing. -/
theorem findRef_nil (target : Nat) :
    findRef target ([] : List HostileRef) = none := rfl

/-- A head row for the target is the lookup result. -/
theorem findRef_cons_self {e : HostileRef}
    (l : List HostileRef) :
    findRef e.target (e :: l) = some e := by
  simp [findRef]

/-- A head row for another target defers to the tail. -/
theorem findRef_cons_ne {e : HostileRef} {target : Nat}
    (h : e.target ≠ target) (l : List HostileRef) :
    findRef target (e :: l) = findRef target l := by
  simp [findRef, h]

/-- A found row is in the list and carries the target. -/
theorem mem_of_findRef_eq_some {target : Nat}
    {l : List HostileRef} {e : HostileRef}
    (h : findRef target l = some e) :
    e ∈ l ∧ e.target = target := by
  induction l with
  | nil => simp [findRef] at h
  | cons a rest ih =>
    by_cases ha : a.target = target
    · have h2 := @findRef_cons_self a rest
      rw [ha] at h2
      rw [h2] at h
      have hae : a = e := Option.some.inj h
      subst hae
      exact ⟨List.mem_cons_self, ha⟩
    · rw [findRef_cons_ne ha] at h
      obtain ⟨hmem, ht⟩ := ih h
      exact ⟨List.mem_cons_of_mem a hmem, ht⟩

/-- A row for the target in the list makes the lookup hit. -/
theorem hasRef_of_mem {e : HostileRef} {l : List HostileRef}
    (h : e ∈ l) : hasRef l e.target = true := by
  induction l with
  | nil => simp at h
  | cons a rest ih =>
    rw [List.mem_cons] at h
    rcases h with rfl | hmem
    · simp [hasRef, findRef]
    · have ih' := ih hmem
      by_cases ha : a.target = e.target
      · simp [hasRef, findRef, ha]
      · unfold hasRef
        rw [findRef_cons_ne ha]
        unfold hasRef at ih'
        exact ih'

/-- The hit test agrees with a lookup hit. -/
theorem hasRef_eq_true_iff (l : List HostileRef) (target : Nat) :
    hasRef l target = true ↔ ∃ e, findRef target l = some e := by
  unfold hasRef
  cases findRef target l <;> simp

/-- Rewriting the first matching row preserves length. -/
theorem updateFirstRef_length (target : Nat)
    (f : HostileRef -> HostileRef) (l : List HostileRef) :
    (updateFirstRef target f l).length = l.length := by
  induction l with
  | nil => rfl
  | cons a rest ih =>
    simp only [updateFirstRef]
    split_ifs <;> simp [ih]

/-- Rewriting a target no row carries changes nothing. -/
theorem updateFirstRef_of_missing {target : Nat}
    {f : HostileRef -> HostileRef} {l : List HostileRef}
    (h : ∀ e ∈ l, e.target ≠ target) :
    updateFirstRef target f l = l := by
  induction l with
  | nil => rfl
  | cons a rest ih =>
    have ha := h a (List.mem_cons_self)
    have hrest : ∀ e ∈ rest, e.target ≠ target :=
      fun e he => h e (List.mem_cons_of_mem a he)
    simp [updateFirstRef, ha, ih hrest]

/-- Every row of a rewritten list was already there or is
the rewrite of a row carrying the target. -/
theorem mem_updateFirstRef {target : Nat}
    {f : HostileRef -> HostileRef} {l : List HostileRef}
    {e : HostileRef} (h : e ∈ updateFirstRef target f l) :
    e ∈ l ∨ ∃ a ∈ l, a.target = target ∧ e = f a := by
  induction l with
  | nil => simp [updateFirstRef] at h
  | cons a rest ih =>
    simp only [updateFirstRef] at h
    split_ifs at h with ha
    · rw [List.mem_cons] at h
      rcases h with rfl | hmem
      · exact Or.inr ⟨a, List.mem_cons_self, ha, rfl⟩
      · exact Or.inl (List.mem_cons_of_mem a hmem)
    · rw [List.mem_cons] at h
      rcases h with rfl | hmem
      · exact Or.inl (List.mem_cons_self)
      · rcases ih hmem with h1 | ⟨b, hb, hbt, rfl⟩
        · exact Or.inl (List.mem_cons_of_mem a h1)
        · exact Or.inr ⟨b, List.mem_cons_of_mem a hb, hbt, rfl⟩

/-- Removing a row keeps every remaining row from the
original list. -/
theorem mem_removeFirstRef {target : Nat}
    {l : List HostileRef} {e : HostileRef}
    (h : e ∈ removeFirstRef target l) : e ∈ l := by
  induction l with
  | nil => simp [removeFirstRef] at h
  | cons a rest ih =>
    simp only [removeFirstRef] at h
    split_ifs at h
    · exact List.mem_cons_of_mem a h
    · rw [List.mem_cons] at h
      rcases h with rfl | hmem
      · exact List.mem_cons_self
      · exact List.mem_cons_of_mem a (ih hmem)

/-- Removing a row never grows the list. -/
theorem removeFirstRef_length_le (target : Nat)
    (l : List HostileRef) :
    (removeFirstRef target l).length ≤ l.length := by
  induction l with
  | nil => simp [removeFirstRef]
  | cons a rest ih =>
    simp only [removeFirstRef]
    split_ifs
    · simp
    · exact Nat.succ_le_succ ih

/-- Removing a missing target changes nothing. -/
theorem removeFirstRef_of_missing {target : Nat}
    {l : List HostileRef}
    (h : ∀ e ∈ l, e.target ≠ target) :
    removeFirstRef target l = l := by
  induction l with
  | nil => rfl
  | cons a rest ih =>
    have ha := h a (List.mem_cons_self)
    have hrest : ∀ e ∈ rest, e.target ≠ target :=
      fun e he => h e (List.mem_cons_of_mem a he)
    simp [removeFirstRef, ha, ih hrest]

/-- Removing the head row for its own target drops it. -/
theorem removeFirstRef_cons_self (e : HostileRef)
    (l : List HostileRef) :
    removeFirstRef e.target (e :: l) = l := by
  simp [removeFirstRef]

/-! ## Stable descending sort (P-THR-12) -/

/-- Insertion into the empty list is a singleton. -/
theorem insertDescending_nil (x : HostileRef) :
    insertDescending x [] = [x] := rfl

/-- Insertion grows length by exactly one. -/
theorem insertDescending_length (x : HostileRef)
    (l : List HostileRef) :
    (insertDescending x l).length = l.length + 1 := by
  induction l with
  | nil => rfl
  | cons a rest ih =>
    simp only [insertDescending]
    split_ifs <;> simp [ih]

/-- Membership after insertion is the new row or an old one. -/
theorem mem_insertDescending {x e : HostileRef}
    {l : List HostileRef} :
    e ∈ insertDescending x l ↔ e = x ∨ e ∈ l := by
  induction l with
  | nil => simp [insertDescending]
  | cons a rest ih =>
    simp only [insertDescending]
    split_ifs
    · simp [eq_comm]
    · simp only [List.mem_cons, ih]
      tauto

/-- Insertion in front of a strictly lower head puts the
new row first. -/
theorem insertDescending_head_of_lt {x y : HostileRef}
    (h : y.threat < x.threat) (l : List HostileRef) :
    insertDescending x (y :: l) = x :: y :: l := by
  simp [insertDescending, h]

/-- Insertion behind a head at or above it keeps that
head: the step that makes equal-threat order stable. -/
theorem insertDescending_tail_of_le {x y : HostileRef}
    (h : x.threat ≤ y.threat) (l : List HostileRef) :
    insertDescending x (y :: l) = y :: insertDescending x l := by
  simp [insertDescending, not_lt.mpr h]

/-- Insertion preserves descending order. -/
theorem insertDescending_sortedDesc (x : HostileRef)
    {l : List HostileRef} (h : SortedDesc l) :
    SortedDesc (insertDescending x l) := by
  induction l with
  | nil => simp [SortedDesc, insertDescending]
  | cons a rest ih =>
    unfold SortedDesc at h ⊢
    rw [List.pairwise_cons] at h
    obtain ⟨ha, hrest⟩ := h
    simp only [insertDescending]
    by_cases hlt : a.threat < x.threat
    · rw [ite_eq_left hlt]
      rw [List.pairwise_cons]
      constructor
      · intro b hb
        rw [List.mem_cons] at hb
        rcases hb with rfl | hb
        · exact le_of_lt hlt
        · exact le_trans (ha b hb) (le_of_lt hlt)
      · exact List.Pairwise.cons ha hrest
    · rw [ite_eq_right hlt]
      rw [List.pairwise_cons]
      constructor
      · intro b hb
        rw [mem_insertDescending] at hb
        rcases hb with rfl | hb
        · exact not_lt.mp hlt
        · exact ha b hb
      · exact ih hrest

/-- Sorting the empty list and a singleton is identity. -/
theorem sortDescending_nil_singleton (x : HostileRef) :
    sortDescending [] = [] ∧ sortDescending [x] = [x] := by
  exact ⟨rfl, rfl⟩

/-- Two-row sort: the second row jumps in front exactly
when its threat is strictly greater. -/
theorem sortDescending_pair (a b : HostileRef) :
    sortDescending [a, b] =
      if a.threat < b.threat then [b, a] else [a, b] := by
  simp [sortDescending, insertDescending]

/-- Stability at equal threat: equal rows keep their
prior order through the sort. -/
theorem sortDescending_pair_eq {a b : HostileRef}
    (h : a.threat = b.threat) :
    sortDescending [a, b] = [a, b] := by
  rw [sortDescending_pair]
  exact ite_eq_right (by simp [h])

/-- A strictly higher second row moves to the front. -/
theorem sortDescending_pair_lt {a b : HostileRef}
    (h : a.threat < b.threat) :
    sortDescending [a, b] = [b, a] := by
  rw [sortDescending_pair]
  exact ite_eq_left h

/-- Three equal-threat rows keep their full prior order
(stability beyond one adjacent pair). -/
theorem sortDescending_triple_eq :
    sortDescending [refOf 2 50, refOf 3 50, refOf 4 50] =
      [refOf 2 50, refOf 3 50, refOf 4 50] := by
  norm_num [sortDescending, insertDescending, refOf, newHostileRef]

/-- Sorting preserves length. -/
theorem sortDescending_length (l : List HostileRef) :
    (sortDescending l).length = l.length := by
  unfold sortDescending
  have aux : ∀ (acc : List HostileRef) (xs : List HostileRef),
      (xs.foldl (fun a e => insertDescending e a) acc).length =
        acc.length + xs.length := by
    intro acc xs
    induction xs generalizing acc with
    | nil => simp
    | cons a rest ih =>
      simp only [List.foldl_cons, List.length_cons]
      rw [ih, insertDescending_length]
      omega
  rw [aux]
  simp

/-- Sorting preserves membership exactly. -/
theorem mem_sortDescending {e : HostileRef}
    {l : List HostileRef} :
    e ∈ sortDescending l ↔ e ∈ l := by
  unfold sortDescending
  have aux : ∀ (acc : List HostileRef) (xs : List HostileRef),
      e ∈ xs.foldl (fun a x => insertDescending x a) acc ↔
        e ∈ acc ∨ e ∈ xs := by
    intro acc xs
    induction xs generalizing acc with
    | nil => simp
    | cons a rest ih =>
      simp only [List.foldl_cons, List.mem_cons]
      rw [ih, mem_insertDescending]
      tauto
  rw [aux]
  simp

/-- The sorted list is descending, for every input. -/
theorem sortDescending_sortedDesc (l : List HostileRef) :
    SortedDesc (sortDescending l) := by
  unfold sortDescending
  have aux : ∀ (acc : List HostileRef) (xs : List HostileRef),
      SortedDesc acc →
        SortedDesc (xs.foldl (fun a e => insertDescending e a) acc) := by
    intro acc xs
    induction xs generalizing acc with
    | nil => intro h; exact h
    | cons a rest ih =>
      intro h
      exact ih (insertDescending a acc)
        (insertDescending_sortedDesc a h)
  exact aux [] l (by exact List.Pairwise.nil)

/-- After sorting, the head row's threat bounds every row
of the original list: sorting puts a maximum first. -/
theorem sortDescending_head_max {l : List HostileRef}
    {a : HostileRef} {rest : List HostileRef}
    (h : sortDescending l = a :: rest) {e : HostileRef}
    (he : e ∈ l) : e.threat ≤ a.threat := by
  have hs := sortDescending_sortedDesc l
  rw [h] at hs
  unfold SortedDesc at hs
  rw [List.pairwise_cons] at hs
  have he' : e ∈ a :: rest := by
    have : e ∈ sortDescending l := mem_sortDescending.mpr he
    rwa [h] at this
  rw [List.mem_cons] at he'
  rcases he' with rfl | he'
  · exact le_rfl
  · exact hs.1 e he'

/-- Container update always clears the dirty flag. -/
theorem containerUpdate_dirty (c : Container) :
    (containerUpdate c).dirty = false := rfl

/-- A clean container keeps its entries exactly: update
never sorts an unmarked list, however unordered. -/
theorem containerUpdate_of_clean {c : Container}
    (h : c.dirty = false) :
    (containerUpdate c).entries = c.entries := by
  simp [containerUpdate, h]

/-- A short container keeps its entries even when dirty:
sorting is skipped below two rows. -/
theorem containerUpdate_of_short {c : Container}
    (h : c.entries.length ≤ 1) :
    (containerUpdate c).entries = c.entries := by
  simp only [containerUpdate]
  split_ifs with hd
  · have : c.entries.length > 1 := by
      simp only [Bool.and_eq_true, decide_eq_true_eq] at hd
      exact hd.2
    omega
  · rfl

/-- Update either keeps the entries or replaces them by
their stable descending sort — nothing else. -/
theorem containerUpdate_entries_cases (c : Container) :
    (containerUpdate c).entries = c.entries ∨
    (containerUpdate c).entries = sortDescending c.entries := by
  simp only [containerUpdate]
  split_ifs
  · exact Or.inr rfl
  · exact Or.inl rfl

/-- Update preserves entry count. -/
theorem containerUpdate_length (c : Container) :
    (containerUpdate c).entries.length = c.entries.length := by
  rcases containerUpdate_entries_cases c with h | h
  · rw [h]
  · rw [h, sortDescending_length]

/-- A dirty update leaves the list descending: either it
sorted, or the list was too short to be unordered. -/
theorem containerUpdate_sortedDesc_of_dirty {c : Container}
    (h : c.dirty = true) :
    SortedDesc (containerUpdate c).entries := by
  simp only [containerUpdate]
  split_ifs with hd
  · exact sortDescending_sortedDesc c.entries
  · have hlen : c.entries.length ≤ 1 := by
      by_contra hcon
      apply hd
      simp [h, show 1 < c.entries.length by omega]
    unfold SortedDesc
    cases hce : c.entries with
    | nil => exact List.Pairwise.nil
    | cons a rest =>
      cases rest with
      | nil => simp
      | cons b rest' =>
        rw [hce] at hlen
        simp at hlen

/-- Manager update touches only the online container:
victim, owner, and offline list survive verbatim. -/
theorem managerUpdate_fields (m : Manager) :
    (managerUpdate m).owner = m.owner ∧
    (managerUpdate m).currentVictim = m.currentVictim ∧
    (managerUpdate m).offline = m.offline ∧
    (managerUpdate m).online.dirty = false := by
  exact ⟨rfl, rfl, rfl, rfl⟩

/-! ## Non-negativity preservation (clamp invariant) -/

/-- A cross-container hit lives in one of the containers
and carries the target. -/
theorem mem_of_findReference_eq_some {m : Manager}
    {target : Nat} {e : HostileRef}
    (h : findReference m target = some e) :
    (e ∈ m.online.entries ∨ e ∈ m.offline.entries) ∧
    e.target = target := by
  unfold findReference at h
  cases h1 : findRef target m.online.entries with
  | none =>
    rw [h1] at h
    obtain ⟨hm, ht⟩ := mem_of_findRef_eq_some h
    exact ⟨Or.inr hm, ht⟩
  | some r =>
    rw [h1] at h
    rw [Option.some.injEq] at h
    subst h
    obtain ⟨hm, ht⟩ := mem_of_findRef_eq_some h1
    exact ⟨Or.inl hm, ht⟩

/-- A fresh table has (vacuously) non-negative threats:
the invariant's base case. -/
theorem threatsNonneg_newManager (owner : Nat) :
    ThreatsNonneg (newManager owner) := by
  intro e he
  simp [newManager, emptyContainer] at he

/-- Row rewriting preserves per-row non-negativity when
the rewrite does. -/
theorem updateFirstRef_threatsNonneg {target : Nat}
    {f : HostileRef -> HostileRef} {l : List HostileRef}
    (hf : ∀ e : HostileRef, 0 ≤ e.threat → 0 ≤ (f e).threat)
    (hl : ∀ e ∈ l, 0 ≤ e.threat) :
    ∀ e ∈ updateFirstRef target f l, 0 ≤ e.threat := by
  intro e he
  rcases mem_updateFirstRef he with h1 | ⟨a, ha, _, rfl⟩
  · exact hl e h1
  · exact hf a (hl a ha)

/-- Located rewriting preserves the table invariant when
the rewrite preserves each row's non-negativity. -/
theorem updateLocatedRef_preserves_threatsNonneg
    {m : Manager} {target : Nat} {f : HostileRef -> HostileRef}
    (hf : ∀ e : HostileRef, 0 ≤ e.threat → 0 ≤ (f e).threat)
    (hm : ThreatsNonneg m) :
    ThreatsNonneg (updateLocatedRef m target f) := by
  unfold updateLocatedRef
  split_ifs
  · intro e he
    rw [List.mem_append] at he
    rcases he with he | he
    · exact updateFirstRef_threatsNonneg hf
        (fun a ha => hm a (List.mem_append_left _ ha)) e he
    · exact hm e (List.mem_append_right _ he)
  · intro e he
    rw [List.mem_append] at he
    rcases he with he | he
    · exact hm e (List.mem_append_left _ he)
    · exact updateFirstRef_threatsNonneg hf
        (fun a ha => hm a (List.mem_append_right _ ha)) e he
  · exact hm

/-- Marking dirty changes no threat. -/
theorem setDirty_preserves_threatsNonneg {m : Manager}
    {d : Bool} (hm : ThreatsNonneg m) :
    ThreatsNonneg (setDirty m d) := by
  intro e he
  exact hm e he

/-- Accessibility writes change no threat, so they
preserve the invariant. -/
theorem setAccessibleStateOf_preserves_threatsNonneg
    {m : Manager} {target : Nat} {acc : Bool}
    (hm : ThreatsNonneg m) :
    ThreatsNonneg (setAccessibleStateOf m target acc) := by
  unfold setAccessibleStateOf
  exact updateLocatedRef_preserves_threatsNonneg
    (fun e he => he) hm

/-- The online/offline move on a missing row is the
identity. -/
theorem setOnlineOfflineStateOf_of_missing {m : Manager}
    {target : Nat} {online : Bool}
    (h : findReference m target = none) :
    setOnlineOfflineStateOf m target online = m := by
  simp [setOnlineOfflineStateOf, h]

/-- The online/offline move with no flag change is the
identity: no move, no dirty write, no victim forget. -/
theorem setOnlineOfflineStateOf_of_same {m : Manager}
    {target : Nat} {online : Bool} {entry : HostileRef}
    (h : findReference m target = some entry)
    (hsame : entry.online = online) :
    setOnlineOfflineStateOf m target online = m := by
  simp [setOnlineOfflineStateOf, h, hsame]

/-- Refresh on a missing row is the identity. -/
theorem updateOnlineStatusOf_of_missing {host : ThreatHost}
    {m : Manager} {target : Nat}
    (h : findReference m target = none) :
    updateOnlineStatusOf host m target = m := by
  simp [updateOnlineStatusOf, h]

/-- Row removal preserves the invariant (remaining rows
are a subset, plus a dirty write). -/
theorem removeReference_preserves_threatsNonneg
    {m : Manager} {target : Nat} (hm : ThreatsNonneg m) :
    ThreatsNonneg (removeReference m target) := by
  intro e he
  have hsub : e ∈ m.online.entries ++ m.offline.entries := by
    unfold removeReference at he
    cases hfr : findReference m target with
    | none =>
      rw [hfr] at he
      exact he
    | some entry =>
      rw [hfr] at he
      dsimp only at he
      rw [List.mem_append] at he ⊢
      split_ifs at he with hv hon
      · rcases he with he | he
        · exact Or.inl (mem_removeFirstRef he)
        · exact Or.inr he
      · rcases he with he | he
        · exact Or.inl (mem_removeFirstRef he)
        · exact Or.inr he
      · rcases he with he | he
        · exact Or.inl he
        · exact Or.inr (mem_removeFirstRef he)
      · rcases he with he | he
        · exact Or.inl he
        · exact Or.inr (mem_removeFirstRef he)
  exact hm e hsub

/-! ## Lookups and victim writes (P-THR-15) -/

/-- Two-container manager fixture. -/
def mgrBoth (victim : Option Nat) (online offline : List HostileRef) :
    Manager :=
  { owner := 1, currentVictim := victim,
    online := { entries := online, dirty := false },
    offline := { entries := offline, dirty := false } }

/-- Online lookup finds the online row. -/
theorem referenceByTarget_online_pin :
    referenceByTarget (mgrOf none [refOf 2 100, refOf 3 10]) 3 =
      some (refOf 3 10) := by
  decide

/-- Online lookup ignores offline rows entirely. -/
theorem referenceByTarget_offline_none_pin :
    referenceByTarget (mgrBoth none [] [orefOf 3 10]) 3 = none := by
  decide

/-- Cross-container lookup prefers the online row when a
target (inconsistently) sits in both containers. -/
theorem findReference_online_priority_pin :
    findReference (mgrBoth none [refOf 3 10] [orefOf 3 99]) 3 =
      some (refOf 3 10) := by
  decide

/-- Cross-container lookup falls back to the offline row. -/
theorem findReference_offline_pin :
    findReference (mgrBoth none [refOf 2 5] [orefOf 3 99]) 3 =
      some (orefOf 3 99) := by
  decide

/-- Cross-container lookup of a missing target is none. -/
theorem findReference_missing_pin :
    findReference (mgrBoth none [refOf 2 5] [orefOf 3 99]) 7 =
      none := by
  decide

/-- Threat reads: online wins, offline counts only on
request, missing reads as exact zero. -/
theorem getThreat_pins :
    getThreat (mgrBoth none [refOf 2 100] [orefOf 3 99]) 2 false = 100 ∧
    getThreat (mgrBoth none [refOf 2 100] [orefOf 3 99]) 3 false = 0 ∧
    getThreat (mgrBoth none [refOf 2 100] [orefOf 3 99]) 3 true = 99 ∧
    getThreat (mgrBoth none [refOf 2 100] [orefOf 3 99]) 7 true = 0 ∧
    getThreat (mgrBoth none [refOf 2 100] [orefOf 3 99]) 7 false = 0 := by
  norm_num [getThreat, findRef, mgrBoth, refOf, orefOf, newHostileRef]

/-- `mostHated` is the unsorted head, not the maximum:
on an unsorted list it returns the oldest row even at
lower threat. Sorting is the caller's job (P-THR-12). -/
theorem mostHated_unsorted_head_pin :
    mostHated (mgrOf none [refOf 3 10, refOf 2 100]) =
      some (refOf 3 10) ∧
    mostHated (mgrOf none []) = none := by
  exact ⟨by decide, by decide⟩

/-- Emptiness reads the online container only: an
offline-only table counts as empty. -/
theorem isThreatListEmpty_online_only_pin :
    isThreatListEmpty (mgrBoth none [] [orefOf 3 10]) = true ∧
    isThreatListEmpty (mgrOf none [refOf 3 10]) = false := by
  exact ⟨by decide, by decide⟩

/-- The dirty flag round-trips through its setter and
reads back through `isDirty`. -/
theorem dirty_flag_pins (m : Manager) :
    isDirty (setDirty m true) = true ∧
    isDirty (setDirty m false) = false ∧
    (setDirty m true).online.entries = m.online.entries := by
  exact ⟨rfl, rfl, rfl⟩

/-- EXC-THR-15: `setCurrentVictim` stores any GUID with
no row check at all (the modeled Rust shape), and
clearing stores `none`. Entries are untouched. -/
theorem setCurrentVictim_unchecked_exc15 (victim : Nat) :
    (setCurrentVictim (newManager 1) (some victim)).currentVictim =
      some victim ∧
    (setCurrentVictim tauntMgr none).currentVictim = none ∧
    (setCurrentVictim tauntMgr (some victim)).online.entries =
      tauntMgr.online.entries := by
  exact ⟨rfl, rfl, rfl⟩

/-- The checked victim write lands only for online rows:
offline-only and missing victims keep the old victim. -/
theorem setCurrentVictimIfCan_pins :
    (setCurrentVictimIfCan (mgrOf (some 2) [refOf 2 100, refOf 3 10]) 3
      ).currentVictim = some 3 ∧
    (setCurrentVictimIfCan (mgrOf (some 2) [refOf 2 100, refOf 3 10]) 7
      ).currentVictim = some 2 ∧
    (setCurrentVictimIfCan
      (mgrBoth (some 2) [refOf 2 100] [orefOf 3 10]) 3
      ).currentVictim = some 2 := by
  exact ⟨by decide, by decide, by decide⟩

/-- Clearing empties both containers and forgets the
victim but preserves both dirty flags and the owner
(contrast `evadeThreatWipe`, which resets the flags). -/
theorem clearReferences_pins :
    let m : Manager :=
      { owner := 5, currentVictim := some 2,
        online := { entries := [refOf 2 100], dirty := true },
        offline := { entries := [orefOf 3 10], dirty := true } }
    (clearReferences m).online.entries = [] ∧
    (clearReferences m).offline.entries = [] ∧
    (clearReferences m).currentVictim = none ∧
    (clearReferences m).online.dirty = true ∧
    (clearReferences m).offline.dirty = true ∧
    (clearReferences m).owner = 5 := by
  exact ⟨rfl, rfl, rfl, rfl, rfl, rfl⟩

/-! ## Threat calculator (P-THR-1) -/

/-- A zero input returns zero before any host modifier
runs, for every host, spell, and crit flag. -/
theorem calcThreat_zero (host : ThreatHost) (hated : Nat)
    (crit : Bool) (mask : Nat) (spell : Option ThreatSpell) :
    calcThreat host hated 0 crit mask spell = 0 := by
  simp [calcThreat]

/-- Without spell facts only the total modifier runs
(the crit input is inert on this arm). -/
theorem calcThreat_no_spell {host : ThreatHost} {hated : Nat}
    {threat : Rat} (h : threat ≠ 0) (crit : Bool) (mask : Nat) :
    calcThreat host hated threat crit mask none =
      host.applyTotalThreatModifier hated threat mask := by
  simp [calcThreat, h]

/-- With spell facts and no crit: spellmod first, total
modifier last. -/
theorem calcThreat_spell_no_crit {host : ThreatHost}
    {hated : Nat} {threat : Rat} (h : threat ≠ 0) (mask : Nat)
    (s : ThreatSpell) :
    calcThreat host hated threat false mask (some s) =
      host.applyTotalThreatModifier hated
        (host.spellmodThreat hated s.id threat) mask := by
  simp [calcThreat, h]

/-- With spell facts and a crit: spellmod, then the crit
multiplier on the spellmod result, then total. Step
order is the pin. -/
theorem calcThreat_spell_crit {host : ThreatHost} {hated : Nat}
    {threat : Rat} (h : threat ≠ 0) (mask : Nat)
    (s : ThreatSpell) :
    calcThreat host hated threat true mask (some s) =
      host.applyTotalThreatModifier hated
        (host.spellmodThreat hated s.id threat *
          host.critThreatMultiplier hated mask) mask := by
  simp [calcThreat, h]

/-- Calculator order made numeric: doubling spellmod,
tripling crit, plus-one total give 61 on a crit spell
input of 10 and 21 without the crit; a zero input gives
0, not the plus-one total — the early-out runs first. -/
theorem calcThreat_calcHost_pins :
    calcThreat calcHost 7 10 true 1
        (some { id := 7, schoolMask := 1, noThreat := false,
                noHelpfulThreat := false }) = 61 ∧
    calcThreat calcHost 7 10 false 1
        (some { id := 7, schoolMask := 1, noThreat := false,
                noHelpfulThreat := false }) = 21 ∧
    calcThreat calcHost 7 10 true 1 none = 11 ∧
    calcThreat calcHost 7 0 true 1
        (some { id := 7, schoolMask := 1, noThreat := false,
                noHelpfulThreat := false }) = 0 := by
  norm_num [calcThreat, calcHost, idHost]

/-- Under the identity host the calculator is the
identity on every arm. -/
theorem calcThreat_idHost_pins (threat : Rat) :
    calcThreat idHost 7 threat true 1
        (some { id := 7, schoolMask := 1, noThreat := false,
                noHelpfulThreat := false }) = threat ∧
    calcThreat idHost 7 threat false 1 none = threat := by
  by_cases h : threat = 0
  · subst h
    exact ⟨calcThreat_zero _ _ _ _ _, calcThreat_zero _ _ _ _ _⟩
  · exact ⟨by simp [calcThreat, h, idHost],
      by simp [calcThreat, h, idHost]⟩

/-! ## Entry adds: clamp, dirty, pet hook (P-THR-2, P-THR-3) -/

/-- Entry updates on a missing row change nothing,
core and full forms alike. -/
theorem entryAdd_of_missing {host : ThreatHost} {m : Manager}
    {target : Nat} (h : findReference m target = none)
    (delta : Rat) :
    entryAddCore host m target delta = m ∧
    entryAddThreat host m target delta = m := by
  exact ⟨by simp [entryAddCore, h], by simp [entryAddThreat, h]⟩

/-- With no pet owner to register, the full entry update
is exactly its core: the hook adds nothing. -/
theorem entryAddThreat_eq_core_of_no_pet {host : ThreatHost}
    {m : Manager} {target : Nat} {entry : HostileRef}
    (hfind : findReference m target = some entry)
    (hpet : petOwnerToRegister host target = none)
    (delta : Rat) :
    entryAddThreat host m target delta =
      entryAddCore host m target delta := by
  simp [entryAddThreat, hfind, hpet]

/-- The entry core preserves all-rows non-negative
threat for an ONLINE row: the stored sum passes through
`clampThreat`, other rows are untouched, and only the
dirty flag may change after. (Offline rows additionally
refresh online; that move's threat preservation is
pinned concretely at `entryAdd_offline_refresh_pin`.) -/
theorem entryAddCore_preserves_threatsNonneg_of_online
    {host : ThreatHost} {m : Manager} {target : Nat}
    {delta : Rat} {entry : HostileRef}
    (hfind : findReference m target = some entry)
    (hon : entry.online = true) (hm : ThreatsNonneg m) :
    ThreatsNonneg (entryAddCore host m target delta) := by
  have hm1 : ThreatsNonneg (updateLocatedRef m target
      (fun e => { e with
                    threat := clampThreat (e.threat + delta) })) :=
    updateLocatedRef_preserves_threatsNonneg
      (fun e _ => clampThreat_nonneg (e.threat + delta)) hm
  unfold entryAddCore
  rw [hfind]
  dsimp only
  rw [ite_eq_left hon]
  split_ifs
  · exact setDirty_preserves_threatsNonneg hm1
  · exact hm1

/-- The full entry update preserves the invariant for an
online row whose pet hook registers nobody. -/
theorem entryAddThreat_preserves_threatsNonneg_of_online_no_pet
    {host : ThreatHost} {m : Manager} {target : Nat}
    {delta : Rat} {entry : HostileRef}
    (hfind : findReference m target = some entry)
    (hon : entry.online = true)
    (hpet : petOwnerToRegister host target = none)
    (hm : ThreatsNonneg m) :
    ThreatsNonneg (entryAddThreat host m target delta) := by
  rw [entryAddThreat_eq_core_of_no_pet hfind hpet]
  exact entryAddCore_preserves_threatsNonneg_of_online hfind hon hm

/-- Stored threat clamps at zero on an overshooting
negative delta and adds plainly otherwise. The clamp is
at the STORED value: 10 with -25 lands on exact 0. -/
theorem entryAdd_clamp_and_add_pins :
    getThreat (entryAddThreat idHost tauntMgr 3 (-25)) 3 true = 0 ∧
    getThreat (entryAddThreat idHost tauntMgr 3 5) 3 true = 15 ∧
    getThreat (entryAddThreat idHost tauntMgr 3 5) 2 true = 100 ∧
    getThreat (entryAddThreat idHost tauntMgr 2 (-100)) 2 true = 0 := by
  norm_num [entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty, tauntMgr,
    mgrOf, idHost, refOf, newHostileRef]

/-- Entry adds on a missing target return the table
verbatim (no creation happens at this layer). -/
theorem entryAdd_missing_pin :
    entryAddThreat idHost tauntMgr 99 5 = tauntMgr := by
  decide

/-- Dirty-on-change (P-THR-3) through the core: the
current victim losing threat dirties, gaining does not;
another row gaining dirties, losing does not; a zero
delta never dirties. The untouched baseline is clean. -/
theorem entryAddCore_dirty_pins :
    isDirty (entryAddCore idHost tauntMgr 2 (-10)) = true ∧
    isDirty (entryAddCore idHost tauntMgr 2 10) = false ∧
    isDirty (entryAddCore idHost tauntMgr 3 10) = true ∧
    isDirty (entryAddCore idHost tauntMgr 3 (-5)) = false ∧
    isDirty (entryAddCore idHost tauntMgr 2 0) = false ∧
    isDirty (entryAddCore idHost tauntMgr 3 0) = false := by
  norm_num [entryAddCore, isDirty, findReference, findRef,
    updateLocatedRef, updateFirstRef, clampThreat, threatensOrder,
    hasRef, setDirty, tauntMgr, mgrOf, idHost, refOf, newHostileRef]

/-- An offline row taking an entry update is refreshed
with the NEW (clamped) threat already stored: under an
always-online refresh it reappears online at the updated
value, offline list empty. -/
theorem entryAdd_offline_refresh_pin :
    getThreat
        (entryAddThreat idHost
          (mgrBoth (some 2) [refOf 2 100] [orefOf 3 10]) 3 (-25))
        3 false = 0 ∧
    (entryAddThreat idHost
        (mgrBoth (some 2) [refOf 2 100] [orefOf 3 10]) 3 5
      ).offline.entries = [] ∧
    getThreat
        (entryAddThreat idHost
          (mgrBoth (some 2) [refOf 2 100] [orefOf 3 10]) 3 5)
        3 false = 15 := by
  norm_num [entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    updateOnlineStatusOf, setOnlineOfflineStateOf,
    setAccessibleStateOf, removeFirstRef, mgrBoth, idHost, refOf,
    orefOf, newHostileRef, meleeSwitchFactor]

/-- The same offline update under an always-offline
refresh stays offline at the clamped value (the refresh
result is the host's answer, read verbatim). -/
theorem entryAdd_offline_stays_offline_pin :
    referenceByTarget
        (entryAddThreat refreshOfflineHost
          (mgrBoth none [refOf 2 100] [orefOf 3 10]) 3 5) 3 = none ∧
    getThreat
        (entryAddThreat refreshOfflineHost
          (mgrBoth none [refOf 2 100] [orefOf 3 10]) 3 5) 3 true = 15 := by
  norm_num [entryAddThreat, entryAddCore, getThreat, findReference,
    referenceByTarget, findRef, updateLocatedRef, updateFirstRef,
    clampThreat, threatensOrder, hasRef, petOwnerToRegister,
    setDirty, updateOnlineStatusOf, setOnlineOfflineStateOf,
    setAccessibleStateOf, removeFirstRef, mgrBoth, idHost,
    refreshOfflineHost, refOf, orefOf, newHostileRef,
    meleeSwitchFactor]

/-- Pet-owner lookup: first table row wins; empty table
never registers. -/
theorem petOwnerToRegister_pins (target : Nat) :
    petOwnerToRegister
        { idHost with petOwners := [(3, 4), (3, 9)] } 3 = some 4 ∧
    petOwnerToRegister petHost 3 = some 4 ∧
    petOwnerToRegister petHost 7 = none ∧
    petOwnerToRegister idHost target = none := by
  refine ⟨by decide, by decide, by decide, ?_⟩
  simp [petOwnerToRegister, idHost]

/-- The pet chain walk: zero fuel and the owner itself
are exact no-ops. -/
theorem petRegisterGo_stop_pins (host : ThreatHost)
    (m : Manager) (victim : Nat) :
    petRegisterGo host m victim 0 = m ∧
    petRegisterGo host m m.owner 5 = m := by
  exact ⟨rfl, by simp [petRegisterGo]⟩

/-- A non-negative entry update on a pet registers the
owner chain at zero threat (owner 4, then its owner 5);
a zero delta still registers; a negative delta never
does. Registration creates rows, it adds no threat. -/
theorem entryAdd_pet_chain_pins :
    hasRef (entryAddThreat petHost
        (mgrOf none [refOf 3 50]) 3 10).online.entries 4 = true ∧
    hasRef (entryAddThreat petHost
        (mgrOf none [refOf 3 50]) 3 10).online.entries 5 = true ∧
    getThreat (entryAddThreat petHost
        (mgrOf none [refOf 3 50]) 3 10) 4 true = 0 ∧
    hasRef (entryAddThreat petHost
        (mgrOf none [refOf 3 50]) 3 0).online.entries 4 = true ∧
    hasRef (entryAddThreat petHost
        (mgrOf none [refOf 3 50]) 3 (-10)).online.entries 4 = false ∧
    getThreat (entryAddThreat petHost
        (mgrOf none [refOf 3 50]) 3 (-10)) 3 true = 40 := by
  refine ⟨by decide, by decide, ?_, by decide, by decide,
    by norm_num [entryAddThreat, entryAddCore, getThreat,
      findReference, findRef, updateLocatedRef, updateFirstRef,
      clampThreat, threatensOrder, hasRef, petOwnerToRegister,
      setDirty, mgrOf, idHost, petHost, refOf, newHostileRef,
      emptyContainer]⟩
  norm_num [entryAddThreat, entryAddCore, petRegisterGo, getThreat,
    findReference, findRef, updateLocatedRef, updateFirstRef,
    clampThreat, threatensOrder, hasRef, petOwnerToRegister,
    setDirty, setOnlineOfflineStateOf, removeFirstRef, mgrOf,
    idHost, petHost, refOf, newHostileRef, emptyContainer]

/-! ## Direct and gated adds (P-THR-4, P-THR-5) -/

/-- The container probe reports the container it was
asked about: an online row probed through the offline
container reports a miss and changes nothing, even
though the update itself would re-locate online-first. -/
theorem containerAddThreat_probe_pins :
    (containerAddThreat idHost tauntMgr true 3 5).2 = true ∧
    getThreat (containerAddThreat idHost tauntMgr true 3 5).1 3 true
      = 15 ∧
    (containerAddThreat idHost tauntMgr false 3 5).2 = false ∧
    (containerAddThreat idHost tauntMgr false 3 5).1 = tauntMgr ∧
    (containerAddThreat idHost
      (mgrBoth none [] [orefOf 3 10]) false 3 5).2 = true := by
  norm_num [containerAddThreat, entryAddThreat, entryAddCore,
    getThreat, findReference, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, updateOnlineStatusOf,
    setOnlineOfflineStateOf, setAccessibleStateOf,
    removeFirstRef, tauntMgr, mgrOf, mgrBoth, idHost, refOf,
    orefOf, newHostileRef, meleeSwitchFactor, emptyContainer]

/-- Self-adds drop before every gate, for every host. -/
theorem addThreatDirectly_self (host : ThreatHost) (m : Manager)
    (threat : Rat) (noNew : Bool) :
    addThreatDirectly host m m.owner threat noNew = m := by
  simp [addThreatDirectly]

/-- A failed direct gate drops the add outright. -/
theorem addThreatDirectly_gate_false (m : Manager)
    (victim : Nat) (threat : Rat) (noNew : Bool) :
    addThreatDirectly noDirectHost m victim threat noNew = m := by
  simp [addThreatDirectly, noDirectHost, idHost]

/-- Creation: a positive first add creates the row at
that threat; a negative first add still creates the row,
at clamped exact zero; `noNew` leaves a missing victim
missing but still updates existing rows. -/
theorem addThreatDirectly_creation_pins :
    getThreat (addThreatDirectly idHost (mgrOf none []) 3 30 false)
        3 true = 30 ∧
    hasRef (addThreatDirectly idHost (mgrOf none []) 3 (-30) false
        ).online.entries 3 = true ∧
    getThreat (addThreatDirectly idHost (mgrOf none []) 3 (-30) false)
        3 true = 0 ∧
    hasRef (addThreatDirectly idHost (mgrOf none []) 3 30 true
        ).online.entries 3 = false ∧
    getThreat (addThreatDirectly idHost (mgrOf none [refOf 3 10])
        3 5 true) 3 true = 15 := by
  norm_num [addThreatDirectly, containerAddThreat, entryAddThreat,
    entryAddCore, getThreat, findReference, findRef,
    updateLocatedRef, updateFirstRef, clampThreat, threatensOrder,
    hasRef, petOwnerToRegister, setDirty, setOnlineOfflineStateOf,
    removeFirstRef, mgrOf, idHost, refOf, newHostileRef, emptyContainer]

/-- A GM victim created by the direct add is forced
offline after creation, threat kept (crate shape; the
live host has no GM, EXC-THR-7). -/
theorem addThreatDirectly_gm_created_offline_pin :
    referenceByTarget
        (addThreatDirectly gmHost (mgrOf none []) 3 30 false) 3 =
        none ∧
    getThreat (addThreatDirectly gmHost (mgrOf none []) 3 30 false)
        3 true = 30 := by
  norm_num [addThreatDirectly, containerAddThreat, entryAddThreat,
    entryAddCore, getThreat, referenceByTarget, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    setOnlineOfflineStateOf, removeFirstRef, mgrOf, idHost,
    gmHost, refOf, newHostileRef, emptyContainer]

/-- Gated-add self and reject arms are exact no-ops for
every spell shape. -/
theorem addThreat_self_and_reject (m : Manager) (victim : Nat)
    (threat : Rat) (crit : Bool) (mask : Nat)
    (spell : Option ThreatSpell) (assist : Bool) :
    addThreat idHost m m.owner threat crit mask spell assist = m ∧
    addThreat rejectHost m victim threat crit mask spell assist = m ∨
      victim = m.owner := by
  by_cases hself : victim = m.owner
  · exact Or.inr hself
  · refine Or.inl ⟨by simp [addThreat], ?_⟩
    simp [addThreat, rejectHost, idHost, hself]

/-- A zeroed assist proceeds at exact zero and still
creates the row (the calculator early-outs at zero, so
creation follows the direct add at zero). -/
theorem addThreat_zeroed_assist_creates_zero_pin :
    hasRef (addThreat zeroedHost (mgrOf none []) 3 50 false 1 none
        true).online.entries 3 = true ∧
    getThreat (addThreat zeroedHost (mgrOf none []) 3 50 false 1 none
        true) 3 true = 0 := by
  norm_num [addThreat, addThreatDirectly, containerAddThreat,
    calcThreat, entryAddThreat, entryAddCore, getThreat,
    findReference, findRef, updateLocatedRef, updateFirstRef,
    clampThreat, threatensOrder, hasRef, petOwnerToRegister,
    setDirty, setOnlineOfflineStateOf, removeFirstRef, mgrOf,
    idHost, zeroedHost, refOf, newHostileRef, emptyContainer]

/-- `NO_THREAT` spell facts forbid creation but still
add to an existing row; without the bit the same add
creates at the calculated threat. -/
theorem addThreat_noThreat_spell_pins :
    hasRef (addThreat idHost (mgrOf none []) 3 50 false 1
        (some { id := 7, schoolMask := 1, noThreat := true,
                noHelpfulThreat := false }) false
        ).online.entries 3 = false ∧
    getThreat (addThreat idHost (mgrOf none [refOf 3 10]) 3 50 false 1
        (some { id := 7, schoolMask := 1, noThreat := true,
                noHelpfulThreat := false }) false) 3 true = 60 ∧
    getThreat (addThreat idHost (mgrOf none []) 3 50 false 1 none
        false) 3 true = 50 := by
  norm_num [addThreat, addThreatDirectly, containerAddThreat,
    calcThreat, entryAddThreat, entryAddCore, getThreat,
    findReference, findRef, updateLocatedRef, updateFirstRef,
    clampThreat, threatensOrder, hasRef, petOwnerToRegister,
    setDirty, setOnlineOfflineStateOf, removeFirstRef, mgrOf,
    idHost, refOf, newHostileRef, emptyContainer]

/-- The simple add is the gated add at no crit, no
spell, no assist, and the NONE mask — by definition,
with the total modifier still inside. -/
theorem addThreatSimple_eq (host : ThreatHost) (m : Manager)
    (victim : Nat) (threat : Rat) :
    addThreatSimple host m victim threat =
      addThreat host m victim threat false schoolMaskNone none false :=
  rfl

/-- Simple add under the identity host creates at the
raw amount (and clamps a negative creation to zero,
through the same entry path). -/
theorem addThreatSimple_idHost_pins :
    getThreat (addThreatSimple idHost (mgrOf none []) 3 42) 3 true
      = 42 ∧
    getThreat (addThreatSimple idHost (mgrOf none []) 3 (-42)) 3 true
      = 0 := by
  norm_num [addThreatSimple, addThreat, addThreatDirectly,
    containerAddThreat, calcThreat, entryAddThreat, entryAddCore,
    getThreat, findReference, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, setOnlineOfflineStateOf,
    removeFirstRef, mgrOf, idHost, refOf, newHostileRef,
    schoolMaskNone, emptyContainer]

/-! ## Percent, set, and temp threat (P-THR-6, P-THR-7, P-THR-8) -/

/-- Exactly `-100` is the negation arm (exact-zero
landing, row kept). -/
theorem percentDelta_neg100 (threat : Rat) :
    percentDelta threat (-100) = -threat := by
  simp [percentDelta]

/-- Every other percent multiplies first and divides by
100 second, in written order. -/
theorem percentDelta_of_ne {threat : Rat} {percent : Int}
    (h : percent ≠ -100) :
    percentDelta threat percent = threat * (percent : Rat) / 100 := by
  simp [percentDelta, h]

/-- Percent edge values: 0 gives no delta, 100 gives the
threat itself, and -100 exactly cancels any threat. -/
theorem percentDelta_edges (threat : Rat) :
    percentDelta threat 0 = 0 ∧ percentDelta threat 100 = threat ∧
    threat + percentDelta threat (-100) = 0 := by
  refine ⟨by norm_num [percentDelta], by norm_num [percentDelta],
    by simp [percentDelta]⟩

/-- The raw percent delta is NOT clamped (a -50 delta on
200 is -100); clamping happens only when the entry add
stores the sum (P-THR-2). -/
theorem percentDelta_raw_pins :
    percentDelta 200 50 = 100 ∧ percentDelta 200 (-50) = -100 ∧
    percentDelta 200 (-150) = -300 := by
  norm_num [percentDelta]

/-- Percent updates on a missing row change nothing on
either percent entry point's shared helper. -/
theorem addThreatPercentTo_of_missing {host : ThreatHost}
    {m : Manager} {target : Nat}
    (h : findReference m target = none) (percent : Int) :
    addThreatPercentTo host m target percent = m := by
  simp [addThreatPercentTo, h]

/-- Either-container percent: -100 zeroes and KEEPS the
row (no percent ever deletes on this path, not even
-150, whose stored sum clamps to zero). -/
theorem addThreatPercentTo_pins :
    getThreat (addThreatPercentTo idHost (mgrOf none [refOf 3 50])
        3 (-100)) 3 true = 0 ∧
    hasRef (addThreatPercentTo idHost (mgrOf none [refOf 3 50])
        3 (-100)).online.entries 3 = true ∧
    getThreat (addThreatPercentTo idHost (mgrOf none [refOf 3 50])
        3 50) 3 true = 75 ∧
    hasRef (addThreatPercentTo idHost (mgrOf none [refOf 3 50])
        3 (-150)).online.entries 3 = true ∧
    getThreat (addThreatPercentTo idHost (mgrOf none [refOf 3 50])
        3 (-150)) 3 true = 0 := by
  norm_num [addThreatPercentTo, percentDelta, entryAddThreat,
    entryAddCore, getThreat, findReference, findRef,
    updateLocatedRef, updateFirstRef, clampThreat, threatensOrder,
    hasRef, petOwnerToRegister, setDirty, mgrOf, idHost, refOf,
    newHostileRef, emptyContainer]

/-- The online-only percent update is the identity on
any victim without an online row — offline or missing,
at every percent including below -100. -/
theorem modifyThreatPercent_of_not_online {host : ThreatHost}
    {m : Manager} {victim : Nat}
    (h : hasRef m.online.entries victim = false) (percent : Int) :
    modifyThreatPercent host m victim percent = m := by
  simp [modifyThreatPercent, h]

/-- The -100 / -101 boundary pair on an online row: -100
keeps the row at exact zero, -101 deletes it. Neighbors
survive the deletion untouched. -/
theorem modifyThreatPercent_boundary_pins :
    hasRef (modifyThreatPercent idHost
        (mgrOf none [refOf 2 100, refOf 3 50]) 3 (-100)
        ).online.entries 3 = true ∧
    getThreat (modifyThreatPercent idHost
        (mgrOf none [refOf 2 100, refOf 3 50]) 3 (-100)) 3 true = 0 ∧
    hasRef (modifyThreatPercent idHost
        (mgrOf none [refOf 2 100, refOf 3 50]) 3 (-101)
        ).online.entries 3 = false ∧
    getThreat (modifyThreatPercent idHost
        (mgrOf none [refOf 2 100, refOf 3 50]) 3 (-101)) 2 true
      = 100 := by
  norm_num [modifyThreatPercent, addThreatPercentTo, percentDelta,
    removeReference, entryAddThreat, entryAddCore, getThreat,
    findReference, findRef, updateLocatedRef, updateFirstRef,
    clampThreat, threatensOrder, hasRef, petOwnerToRegister,
    setDirty, removeFirstRef, mgrOf, idHost, refOf, newHostileRef,
    emptyContainer]

/-- An offline victim below -100 is untouched verbatim:
the deletion arm never sees offline rows. -/
theorem modifyThreatPercent_offline_below_pin :
    modifyThreatPercent idHost
        (mgrBoth none [refOf 2 100] [orefOf 3 50]) 3 (-101) =
      mgrBoth none [refOf 2 100] [orefOf 3 50] :=
  modifyThreatPercent_of_not_online (by decide) _

/-- Set-to-level goes through a computed delta, so the
stored result clamps: setting to a negative level lands
on exact zero, not on the level. -/
theorem setThreatOf_pins :
    getThreat (setThreatOf idHost (mgrOf none [refOf 3 10]) 3 30)
        3 true = 30 ∧
    getThreat (setThreatOf idHost (mgrOf none [refOf 3 10]) 3 (-5))
        3 true = 0 ∧
    setThreatOf idHost (mgrOf none [refOf 3 10]) 7 30 =
      mgrOf none [refOf 3 10] := by
  refine ⟨?_, ?_, by decide⟩ <;>
    norm_num [setThreatOf, entryAddThreat, entryAddCore, getThreat,
      findReference, findRef, updateLocatedRef, updateFirstRef,
      clampThreat, threatensOrder, hasRef, petOwnerToRegister,
      setDirty, mgrOf, idHost, refOf, newHostileRef, emptyContainer]

/-- Temp-threat set: the modifier is stored BEFORE the
update as the raw difference — on a clamped row the
stored modifier keeps its pre-clamp value (-15 stored
while threat clamps to 0). Threat clamps; the modifier
does not. -/
theorem setTempThreatOf_pins :
    getThreat (setTempThreatOf idHost (mgrOf none [refOf 3 10]) 3 100)
        3 true = 100 ∧
    (findReference (setTempThreatOf idHost (mgrOf none [refOf 3 10])
        3 100) 3).map HostileRef.tempModifier = some 90 ∧
    getThreat (setTempThreatOf idHost (mgrOf none [refOf 3 10])
        3 (-5)) 3 true = 0 ∧
    (findReference (setTempThreatOf idHost (mgrOf none [refOf 3 10])
        3 (-5)) 3).map HostileRef.tempModifier = some (-15) := by
  norm_num [setTempThreatOf, entryAddThreat, entryAddCore,
    getThreat, findReference, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, mgrOf, idHost, refOf,
    newHostileRef, emptyContainer]

/-- The asymmetry at zero modifier: `setTempThreatOf` to
the current level stores 0 and SKIPS the update (an
offline row stays offline), while `setTempModifierOf`
at 0 still runs the update and relinks the row online. -/
theorem temp_zero_asymmetry_pins :
    referenceByTarget (setTempThreatOf idHost
        (mgrBoth none [] [orefOf 3 10]) 3 10) 3 = none ∧
    (findReference (setTempThreatOf idHost
        (mgrBoth none [] [orefOf 3 10]) 3 10) 3
      ).map HostileRef.tempModifier = some 0 ∧
    (referenceByTarget (setTempModifierOf idHost
        (mgrBoth none [] [orefOf 3 10]) 3 0) 3).isSome = true := by
  norm_num [setTempThreatOf, setTempModifierOf, entryAddThreat,
    entryAddCore, referenceByTarget, findReference, findRef,
    updateLocatedRef, updateFirstRef, clampThreat, threatensOrder,
    hasRef, petOwnerToRegister, setDirty, updateOnlineStatusOf,
    setOnlineOfflineStateOf, setAccessibleStateOf,
    removeFirstRef, mgrBoth, idHost, refOf, orefOf, newHostileRef,
    emptyContainer, meleeSwitchFactor]

/-- Raw temp modification applies and stores verbatim. -/
theorem setTempModifierOf_pin :
    getThreat (setTempModifierOf idHost (mgrOf none [refOf 3 10])
        3 25) 3 true = 35 ∧
    (findReference (setTempModifierOf idHost (mgrOf none [refOf 3 10])
        3 25) 3).map HostileRef.tempModifier = some 25 ∧
    setTempModifierOf idHost (mgrOf none [refOf 3 10]) 7 25 =
      mgrOf none [refOf 3 10] := by
  refine ⟨?_, ?_, by decide⟩ <;>
    norm_num [setTempModifierOf, entryAddThreat, entryAddCore,
      getThreat, findReference, findRef, updateLocatedRef,
      updateFirstRef, clampThreat, threatensOrder, hasRef,
      petOwnerToRegister, setDirty, mgrOf, idHost, refOf,
      newHostileRef, emptyContainer]

/-- Temp reset at zero modifier is the identity: no
relink, no hook, nothing. -/
theorem resetTempThreatOf_of_zero_modifier {host : ThreatHost}
    {m : Manager} {target : Nat} {entry : HostileRef}
    (h : findReference m target = some entry)
    (h0 : entry.tempModifier = 0) :
    resetTempThreatOf host m target = m := by
  simp [resetTempThreatOf, h, h0]

/-- Temp round-trip without clamping restores the
original threat exactly and clears the modifier. -/
theorem resetTempThreatOf_roundtrip_pin :
    getThreat (resetTempThreatOf idHost
        (setTempThreatOf idHost (mgrOf none [refOf 3 10]) 3 25) 3)
        3 true = 10 ∧
    (findReference (resetTempThreatOf idHost
        (setTempThreatOf idHost (mgrOf none [refOf 3 10]) 3 25) 3) 3
      ).map HostileRef.tempModifier = some 0 := by
  norm_num [resetTempThreatOf, setTempThreatOf, entryAddThreat,
    entryAddCore, getThreat, findReference, findRef,
    updateLocatedRef, updateFirstRef, clampThreat, threatensOrder,
    hasRef, petOwnerToRegister, setDirty, mgrOf, idHost, refOf,
    newHostileRef, emptyContainer]

/-- Temp round-trip through a clamp does NOT restore:
set to -5 (stored 0, modifier -15), reset adds +15 and
lands on 15, not the original 10. Both sources keep
this arithmetic; the pin keeps it visible. -/
theorem resetTempThreatOf_clamped_no_restore_pin :
    getThreat (resetTempThreatOf idHost
        (setTempThreatOf idHost (mgrOf none [refOf 3 10]) 3 (-5)) 3)
        3 true = 15 ∧
    (findReference (resetTempThreatOf idHost
        (setTempThreatOf idHost (mgrOf none [refOf 3 10]) 3 (-5)) 3) 3
      ).map HostileRef.tempModifier = some 0 := by
  norm_num [resetTempThreatOf, setTempThreatOf, entryAddThreat,
    entryAddCore, getThreat, findReference, findRef,
    updateLocatedRef, updateFirstRef, clampThreat, threatensOrder,
    hasRef, petOwnerToRegister, setDirty, mgrOf, idHost, refOf,
    newHostileRef, emptyContainer]

/-- Threat reset (script shape): every nonzero online
row is zeroed through the exact -100 arm and kept;
offline rows are untouched. -/
theorem resetThreat_pins :
    getThreat (resetThreat idHost
        (mgrBoth none [refOf 2 100, refOf 3 0, refOf 4 50]
          [orefOf 5 70])) 2 true = 0 ∧
    getThreat (resetThreat idHost
        (mgrBoth none [refOf 2 100, refOf 3 0, refOf 4 50]
          [orefOf 5 70])) 4 true = 0 ∧
    hasRef (resetThreat idHost
        (mgrBoth none [refOf 2 100, refOf 3 0, refOf 4 50]
          [orefOf 5 70])).online.entries 2 = true ∧
    getThreat (resetThreat idHost
        (mgrBoth none [refOf 2 100, refOf 3 0, refOf 4 50]
          [orefOf 5 70])) 5 true = 70 := by
  have htargets :
      (mgrBoth none [refOf 2 100, refOf 3 0, refOf 4 50]
        [orefOf 5 70]).online.entries.filterMap
        (fun e => if e.threat != 0 then some e.target else none) =
        [2, 4] := by
    decide
  have hreset :
      resetThreat idHost
          (mgrBoth none [refOf 2 100, refOf 3 0, refOf 4 50]
            [orefOf 5 70]) =
        modifyThreatPercent idHost
          (modifyThreatPercent idHost
            (mgrBoth none [refOf 2 100, refOf 3 0, refOf 4 50]
              [orefOf 5 70]) 2 (-100)) 4 (-100) := by
    unfold resetThreat
    rw [htargets]
    rfl
  rw [hreset]
  norm_num [modifyThreatPercent, addThreatPercentTo, percentDelta,
    entryAddThreat, entryAddCore, getThreat, findReference, findRef,
    updateLocatedRef, updateFirstRef, clampThreat, threatensOrder,
    hasRef, petOwnerToRegister, setDirty, mgrBoth, idHost, refOf,
    orefOf, newHostileRef, emptyContainer]

/-! ## Taunt apply and fade events (P-THR-9) -/

/-- Taunt apply on a taunter with no online row is the
identity (an offline taunter does not count). -/
theorem tauntApply_of_no_online_row {host : ThreatHost}
    {m : Manager} {taunter : Nat}
    (h : referenceByTarget m taunter = none) :
    tauntApply host m taunter = m := by
  simp [tauntApply, h]

/-- Taunt apply with no current victim is the identity. -/
theorem tauntApply_of_no_victim {host : ThreatHost}
    {m : Manager} (h : m.currentVictim = none) (taunter : Nat) :
    tauntApply host m taunter = m := by
  unfold tauntApply
  cases referenceByTarget m taunter <;> simp [h]

/-- Taunt apply outside its one applicable shape (online
taunter strictly below the current victim, no modifier
in use) is the identity. -/
theorem tauntApply_of_not_applicable {host : ThreatHost}
    {m : Manager} {taunter : Nat} {entry : HostileRef}
    {current : Nat}
    (href : referenceByTarget m taunter = some entry)
    (hcur : m.currentVictim = some current)
    (hnot : ¬ (entry.threat < getThreat m current true ∧
      entry.tempModifier = 0)) :
    tauntApply host m taunter = m := by
  simp [tauntApply, href, hcur, hnot]

/-- Apply raises a lower online taunter exactly to the
current victim's threat, storing the difference as the
temp modifier; victim and current-victim fields are
untouched. This is an EVENT: no duration is armed
anywhere (timer reuse denied in this seam). -/
theorem tauntApply_raises_pin :
    getThreat (tauntApply idHost tauntMgr 3) 3 true = 100 ∧
    (findReference (tauntApply idHost tauntMgr 3) 3
      ).map HostileRef.tempModifier = some 90 ∧
    getThreat (tauntApply idHost tauntMgr 3) 2 true = 100 ∧
    (tauntApply idHost tauntMgr 3).currentVictim = some 2 := by
  norm_num [tauntApply, setTempThreatOf, entryAddThreat,
    entryAddCore, getThreat, findReference, referenceByTarget,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    tauntMgr, mgrOf, idHost, refOf, newHostileRef, emptyContainer]

/-- A second apply while the modifier is active changes
nothing observable: same threat, same stored modifier. -/
theorem tauntApply_second_noop_pin :
    getThreat (tauntApply idHost (tauntApply idHost tauntMgr 3) 3)
        3 true = 100 ∧
    (findReference (tauntApply idHost (tauntApply idHost tauntMgr 3)
        3) 3).map HostileRef.tempModifier = some 90 := by
  norm_num [tauntApply, setTempThreatOf, entryAddThreat,
    entryAddCore, getThreat, findReference, referenceByTarget,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    tauntMgr, mgrOf, idHost, refOf, newHostileRef, emptyContainer]

/-- Apply no-op shapes, each the verbatim identity: at
or above the current victim, a modifier already in use,
the current victim taunting itself, and no victim. -/
theorem tauntApply_noop_pins :
    tauntApply idHost (mgrOf (some 2) [refOf 2 100, refOf 3 100]) 3 =
      mgrOf (some 2) [refOf 2 100, refOf 3 100] ∧
    tauntApply idHost (mgrOf (some 2) [refOf 2 100, refOf 3 150]) 3 =
      mgrOf (some 2) [refOf 2 100, refOf 3 150] ∧
    tauntApply idHost
        (mgrOf (some 2) [refOf 2 100, trefOf 3 10 5]) 3 =
      mgrOf (some 2) [refOf 2 100, trefOf 3 10 5] ∧
    tauntApply idHost tauntMgr 2 = tauntMgr ∧
    tauntApply idHost (mgrOf none [refOf 3 10]) 3 =
      mgrOf none [refOf 3 10] ∧
    tauntApply idHost
        (mgrBoth (some 2) [refOf 2 100] [orefOf 3 10]) 3 =
      mgrBoth (some 2) [refOf 2 100] [orefOf 3 10] := by
  exact ⟨by decide, by decide, by decide, by decide, by decide,
    by decide⟩

/-- Apply reads the current victim's threat with the
offline search on: a remembered victim whose row is
offline still sets the raise level (80 here). -/
theorem tauntApply_offline_current_level_pin :
    getThreat (tauntApply idHost
        (mgrBoth (some 9) [refOf 3 10] [orefOf 9 80]) 3) 3 true
      = 80 := by
  norm_num [tauntApply, setTempThreatOf, entryAddThreat,
    entryAddCore, getThreat, findReference, referenceByTarget,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    mgrBoth, idHost, refOf, orefOf, newHostileRef, emptyContainer]

/-- Fade on a taunter without an online row is the
identity, temp modifier and all: expiry reaches online
rows only. -/
theorem tauntFadeOut_of_not_online {host : ThreatHost}
    {m : Manager} {taunter : Nat}
    (h : hasRef m.online.entries taunter = false) :
    tauntFadeOut host m taunter = m := by
  simp [tauntFadeOut, h]

/-- The expiry round-trip: apply then fade restores the
pre-taunt threat exactly and clears the modifier, when
nothing intervened. -/
theorem taunt_fade_roundtrip_pin :
    getThreat (tauntFadeOut idHost (tauntApply idHost tauntMgr 3) 3)
        3 true = 10 ∧
    (findReference (tauntFadeOut idHost
        (tauntApply idHost tauntMgr 3) 3) 3
      ).map HostileRef.tempModifier = some 0 ∧
    getThreat (tauntFadeOut idHost (tauntApply idHost tauntMgr 3) 3)
        2 true = 100 := by
  norm_num [tauntFadeOut, tauntApply, resetTempThreatOf,
    setTempThreatOf, entryAddThreat, entryAddCore, getThreat,
    findReference, referenceByTarget, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, tauntMgr, mgrOf, idHost, refOf,
    newHostileRef, emptyContainer]

/-- Fade subtracts the STORED modifier, not a snapshot:
damage taken while taunted survives expiry (+20 while
at the raised 100 fades back to 30, not to 10). -/
theorem taunt_fade_after_damage_pin :
    getThreat
        (tauntFadeOut idHost
          (entryAddThreat idHost (tauntApply idHost tauntMgr 3) 3 20)
          3) 3 true = 30 ∧
    (findReference
        (tauntFadeOut idHost
          (entryAddThreat idHost (tauntApply idHost tauntMgr 3) 3 20)
          3) 3).map HostileRef.tempModifier = some 0 := by
  norm_num [tauntFadeOut, tauntApply, resetTempThreatOf,
    setTempThreatOf, entryAddThreat, entryAddCore, getThreat,
    findReference, referenceByTarget, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, tauntMgr, mgrOf, idHost, refOf,
    newHostileRef, emptyContainer]

/-- Fade after a clamped loss: the raised row driven to
clamped zero stays at zero through expiry (the fade
delta re-clamps instead of going negative). -/
theorem taunt_fade_after_clamped_loss_pin :
    getThreat
        (tauntFadeOut idHost
          (entryAddThreat idHost (tauntApply idHost tauntMgr 3)
            3 (-150)) 3) 3 true = 0 := by
  norm_num [tauntFadeOut, tauntApply, resetTempThreatOf,
    setTempThreatOf, entryAddThreat, entryAddCore, getThreat,
    findReference, referenceByTarget, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, tauntMgr, mgrOf, idHost, refOf,
    newHostileRef, emptyContainer]

/-- Fade no-op shapes: no modifier stored, missing
taunter, and an offline taunter whose modifier (20) and
threat both survive expiry untouched. -/
theorem tauntFadeOut_noop_pins :
    tauntFadeOut idHost tauntMgr 3 = tauntMgr ∧
    tauntFadeOut idHost tauntMgr 7 = tauntMgr ∧
    (findReference (tauntFadeOut idHost
        (mgrBoth none [] [{ orefOf 3 50 with
                              tempModifier := 20 }]) 3) 3
      ).map HostileRef.tempModifier = some 20 ∧
    getThreat (tauntFadeOut idHost
        (mgrBoth none [] [{ orefOf 3 50 with
                              tempModifier := 20 }]) 3) 3 true = 50 := by
  refine ⟨by decide, by decide, ?_, ?_⟩ <;>
    norm_num [tauntFadeOut, resetTempThreatOf, getThreat,
      findReference, findRef, hasRef, mgrBoth, orefOf,
      newHostileRef, emptyContainer]

/-! ## Effect taunt step (P-THR-9, ARM A) -/

/-- Effect taunt on a non-creature victim is the identity
(players have no threat list). -/
theorem effectTauntStep_of_not_creature (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimAlive taunterPresent alreadyOnCaster
      creatureRowPresent : Bool) :
    effectTauntStep host table victim taunter false victimAlive
        taunterPresent alreadyOnCaster creatureRowPresent =
      table := by
  simp [effectTauntStep]

/-- Effect taunt on a dead victim is the identity. -/
theorem effectTauntStep_of_dead_victim (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature taunterPresent alreadyOnCaster
      creatureRowPresent : Bool) :
    effectTauntStep host table victim taunter victimIsCreature
        false taunterPresent alreadyOnCaster creatureRowPresent =
      table := by
  simp [effectTauntStep]

/-- Effect taunt from an absent taunter is the identity. -/
theorem effectTauntStep_of_absent_taunter (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature victimAlive alreadyOnCaster
      creatureRowPresent : Bool) :
    effectTauntStep host table victim taunter victimIsCreature
        victimAlive false alreadyOnCaster creatureRowPresent =
      table := by
  simp [effectTauntStep]

/-- Effect taunt on an already-on-caster victim is the
identity (dont-report is packet-only, no state change). -/
theorem effectTauntStep_of_already (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature victimAlive taunterPresent
      creatureRowPresent : Bool) :
    effectTauntStep host table victim taunter victimIsCreature
        victimAlive taunterPresent true creatureRowPresent =
      table := by
  simp [effectTauntStep]

/-- Effect taunt with no table for the victim is the identity
(and ensures none — the read side nulls first). -/
theorem effectTauntStep_of_no_table (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (creatureRowPresent : Bool)
    (h : lookupManager table victim = none) :
    effectTauntStep host table victim taunter true true true
        false creatureRowPresent = table := by
  simp [effectTauntStep, h]

/-- Effect taunt with no remembered live victim is the
identity. -/
theorem effectTauntStep_of_no_victim (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat) (m : Manager)
    (creatureRowPresent : Bool)
    (h : lookupManager table victim = some m)
    (hn : m.currentVictim = none) :
    effectTauntStep host table victim taunter true true true
        false creatureRowPresent = table := by
  simp [effectTauntStep, h, hn]

/-- Effect taunt raises the taunter permanently to the live
victim's level and switches the victim at once: 3 goes 10 to
100 with temp still 0 (this is `addThreat`, not the aura's
temp raise), 2 stays 100, victim becomes 3, the add dirties. -/
theorem effectTauntStep_raises_and_switches_pin :
    (lookupManager
        (effectTauntStep idHost [(1, tauntMgr)] 1 3
          true true true false true) 1).map
        (fun m => getThreat m 3 true) = some 100 ∧
    (lookupManager
        (effectTauntStep idHost [(1, tauntMgr)] 1 3
          true true true false true) 1).map
        (fun m => (findReference m 3).map
          HostileRef.tempModifier) = some (some 0) ∧
    (lookupManager
        (effectTauntStep idHost [(1, tauntMgr)] 1 3
          true true true false true) 1).map
        (fun m => getThreat m 2 true) = some 100 ∧
    (lookupManager
        (effectTauntStep idHost [(1, tauntMgr)] 1 3
          true true true false true) 1).map
        (fun m => m.currentVictim) = some (some 3) := by
  norm_num [effectTauntStep, liveAddThreat, ensureManager,
    lookupManager, updateManager, addThreat, addThreatSimple,
    addThreatDirectly, containerAddThreat, calcThreat,
    entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    setOnlineOfflineStateOf, removeFirstRef,
    setCurrentVictimIfCan, newManager, tauntMgr, mgrOf,
    idHost, refOf, newHostileRef, emptyContainer,
    schoolMaskNone]

/-- Effect taunt seats a rowless taunter at the live victim's
level (appended at the list end) and still switches. -/
theorem effectTauntStep_rowless_seats_row_pin :
    (lookupManager
        (effectTauntStep idHost
          [(1, mgrOf (some 2) [refOf 2 100])] 1 3
          true true true false true) 1).map
        (fun m => getThreat m 3 true) = some 100 ∧
    (lookupManager
        (effectTauntStep idHost
          [(1, mgrOf (some 2) [refOf 2 100])] 1 3
          true true true false true) 1).map
        (fun m => (findReference m 3).map
          HostileRef.tempModifier) = some (some 0) ∧
    (lookupManager
        (effectTauntStep idHost
          [(1, mgrOf (some 2) [refOf 2 100])] 1 3
          true true true false true) 1).map
        (fun m => m.currentVictim) = some (some 3) := by
  norm_num [effectTauntStep, liveAddThreat, ensureManager,
    lookupManager, updateManager, addThreat, addThreatSimple,
    addThreatDirectly, containerAddThreat, calcThreat,
    entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    setOnlineOfflineStateOf, removeFirstRef,
    setCurrentVictimIfCan, newManager, mgrOf,
    idHost, refOf, newHostileRef, emptyContainer,
    schoolMaskNone]

/-- Taunt-aura apply on a non-creature victim is the identity
(players have no threat list). -/
theorem tauntAuraApplyStep_of_not_creature (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimAlive taunterAlive alreadyOnTaunter taunterIsGM : Bool) :
    tauntAuraApplyStep host table victim taunter false victimAlive
        taunterAlive alreadyOnTaunter taunterIsGM = table := by
  simp [tauntAuraApplyStep]

/-- Taunt-aura apply on a dead victim is the identity. -/
theorem tauntAuraApplyStep_of_dead_victim (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature taunterAlive alreadyOnTaunter taunterIsGM : Bool) :
    tauntAuraApplyStep host table victim taunter victimIsCreature
        false taunterAlive alreadyOnTaunter taunterIsGM = table := by
  simp [tauntAuraApplyStep]

/-- Taunt-aura apply from a dead taunter is the identity
(`HandleModTaunt` liveness gate — unlike the effect arm,
a dead caster applies nothing). -/
theorem tauntAuraApplyStep_of_dead_taunter (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature victimAlive alreadyOnTaunter taunterIsGM : Bool) :
    tauntAuraApplyStep host table victim taunter victimIsCreature
        victimAlive false alreadyOnTaunter taunterIsGM = table := by
  simp [tauntAuraApplyStep]

/-- Taunt-aura apply on an already-on-taunter victim is the
identity (the early-out precedes any temp). -/
theorem tauntAuraApplyStep_of_already (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature victimAlive taunterAlive taunterIsGM : Bool) :
    tauntAuraApplyStep host table victim taunter victimIsCreature
        victimAlive taunterAlive true taunterIsGM = table := by
  simp [tauntAuraApplyStep]

/-- Taunt-aura apply from a GM-player taunter is the identity
(ARM D: `Unit.cpp:7550` returns before any temp or melee
effect). -/
theorem tauntAuraApplyStep_of_gm (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature victimAlive taunterAlive alreadyOnTaunter : Bool) :
    tauntAuraApplyStep host table victim taunter victimIsCreature
        victimAlive taunterAlive alreadyOnTaunter true = table := by
  simp [tauntAuraApplyStep]

/-- Taunt-aura apply with no table for the victim is the
identity. -/
theorem tauntAuraApplyStep_of_no_table (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (h : lookupManager table victim = none) :
    tauntAuraApplyStep host table victim taunter true true true
        false false = table := by
  simp [tauntAuraApplyStep, h]

/-- Taunt-aura apply raises through temp exactly like the
crate event: 3 goes 10 to 100 with 90 stored, 2 stays
100, the current victim stays 2, and the raise dirties. -/
theorem tauntAuraApplyStep_raises_pin :
    (lookupManager
        (tauntAuraApplyStep idHost [(1, tauntMgr)] 1 3
          true true true false false) 1).map
        (fun m => getThreat m 3 true) = some 100 ∧
    (lookupManager
        (tauntAuraApplyStep idHost [(1, tauntMgr)] 1 3
          true true true false false) 1).map
        (fun m => (findReference m 3).map
          HostileRef.tempModifier) = some (some 90) ∧
    (lookupManager
        (tauntAuraApplyStep idHost [(1, tauntMgr)] 1 3
          true true true false false) 1).map
        (fun m => getThreat m 2 true) = some 100 ∧
    (lookupManager
        (tauntAuraApplyStep idHost [(1, tauntMgr)] 1 3
          true true true false false) 1).map
        (fun m => m.currentVictim) = some (some 2) ∧
    (lookupManager
        (tauntAuraApplyStep idHost [(1, tauntMgr)] 1 3
          true true true false false) 1).map
        (fun m => isDirty m) = some true := by
  norm_num [tauntAuraApplyStep, lookupManager, updateManager,
    tauntApply, setTempThreatOf, entryAddThreat, entryAddCore,
    getThreat, findReference, referenceByTarget, findRef,
    updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    isDirty, tauntMgr, mgrOf, idHost, refOf, newHostileRef,
    emptyContainer]

/-- Taunt-aura apply with no remembered current victim is
the identity (the raise level is missing). -/
theorem tauntAuraApplyStep_no_current_noop_pin :
    tauntAuraApplyStep idHost [(1, mgrOf none [refOf 3 10])] 1 3
        true true true false false =
      [(1, mgrOf none [refOf 3 10])] := by
  decide

/-- Taunt-aura apply seats no row for a rowless taunter:
the table is unchanged (C++-true — the oracle never adds
threat on this path; Rust's fresh-combat zero seat is
the named residual, unexercised by every trace). -/
theorem tauntAuraApplyStep_rowless_noop_pin :
    tauntAuraApplyStep idHost
        [(1, mgrOf (some 2) [refOf 2 100])] 1 3
        true true true false false =
      [(1, mgrOf (some 2) [refOf 2 100])] := by
  decide

/-- Taunt-aura fade on a non-creature victim is the
identity with the flag clear. -/
theorem tauntAuraFadeStep_of_not_creature (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimAlive taunterAlive meleeIsTaunter taunterIsGM : Bool) :
    tauntAuraFadeStep host table victim taunter false victimAlive
        taunterAlive meleeIsTaunter taunterIsGM = (table, false) := by
  simp [tauntAuraFadeStep]

/-- Taunt-aura fade on a dead victim is the identity with
the flag clear (the death-funnel shape: the strip runs,
the fade does not). -/
theorem tauntAuraFadeStep_of_dead_victim (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature taunterAlive meleeIsTaunter taunterIsGM : Bool) :
    tauntAuraFadeStep host table victim taunter victimIsCreature
        false taunterAlive meleeIsTaunter taunterIsGM = (table, false) := by
  simp [tauntAuraFadeStep]

/-- Taunt-aura fade from a dead taunter is the identity
with the flag clear. -/
theorem tauntAuraFadeStep_of_dead_taunter (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature victimAlive meleeIsTaunter taunterIsGM : Bool) :
    tauntAuraFadeStep host table victim taunter victimIsCreature
        victimAlive false meleeIsTaunter taunterIsGM = (table, false) := by
  simp [tauntAuraFadeStep]

/-- Taunt-aura fade with melee off the taunter is the
identity with the flag clear (the raised temp survives
the fade). -/
theorem tauntAuraFadeStep_of_melee_ne (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature victimAlive taunterAlive taunterIsGM : Bool) :
    tauntAuraFadeStep host table victim taunter victimIsCreature
        victimAlive taunterAlive false taunterIsGM = (table, false) := by
  simp [tauntAuraFadeStep]

/-- Taunt-aura fade from a GM-player taunter is the identity
with the flag clear (ARM D: `Unit.cpp:7580` returns before
any fade effect). -/
theorem tauntAuraFadeStep_of_gm (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (victimIsCreature victimAlive taunterAlive meleeIsTaunter : Bool) :
    tauntAuraFadeStep host table victim taunter victimIsCreature
        victimAlive taunterAlive meleeIsTaunter true =
      (table, false) := by
  simp [tauntAuraFadeStep]

/-- Taunt-aura fade with no table for the victim is the
identity with the flag clear. -/
theorem tauntAuraFadeStep_of_no_table (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat)
    (h : lookupManager table victim = none) :
    tauntAuraFadeStep host table victim taunter true true true
        true false = (table, false) := by
  simp [tauntAuraFadeStep, h]

/-- Taunt-aura fade on an empty online list evicts: the
victim's manager is the fresh wipe and the flag is set. -/
theorem tauntAuraFadeStep_evicts_on_empty (host : ThreatHost)
    (table : ManagerTable) (victim taunter : Nat) (m : Manager)
    (h : lookupManager table victim = some m)
    (hempty : m.online.entries = []) :
    tauntAuraFadeStep host table victim taunter true true true
        true false =
      (updateManager victim
        (fun _ => evadeThreatWipe victim) table, true) := by
  simp [tauntAuraFadeStep, h, hempty]

/-- Taunt-aura fade on an empty list wipes to the fresh
manager, concretely: victim forgotten, rows gone, flag
set. -/
theorem tauntAuraFadeStep_evict_wipe_pin :
    tauntAuraFadeStep idHost [(1, mgrOf (some 2) [])] 1 3
        true true true true false =
      ([(1, newManager 1)], true) := by
  decide

/-- Taunt-aura fade clears the raised temp and re-seats
the current victim through the selector: 3 drops 100 to
10 with the modifier cleared, 2 stays 100 and stays
current, no evict. -/
theorem tauntAuraFadeStep_fade_reselect_pin :
    (lookupManager
        (tauntAuraFadeStep idHost [(1, tauntApply idHost tauntMgr 3)]
          1 3 true true true true false).1 1).map
        (fun m => getThreat m 3 true) = some 10 ∧
    (lookupManager
        (tauntAuraFadeStep idHost [(1, tauntApply idHost tauntMgr 3)]
          1 3 true true true true false).1 1).map
        (fun m => (findReference m 3).map
          HostileRef.tempModifier) = some (some 0) ∧
    (lookupManager
        (tauntAuraFadeStep idHost [(1, tauntApply idHost tauntMgr 3)]
          1 3 true true true true false).1 1).map
        (fun m => getThreat m 2 true) = some 100 ∧
    (lookupManager
        (tauntAuraFadeStep idHost [(1, tauntApply idHost tauntMgr 3)]
          1 3 true true true true false).1 1).map
        (fun m => m.currentVictim) = some (some 2) ∧
    (tauntAuraFadeStep idHost [(1, tauntApply idHost tauntMgr 3)]
        1 3 true true true true false).2 = false := by
  norm_num [tauntAuraFadeStep, tauntFadeOut, resetTempThreatOf,
    tauntApply, setTempThreatOf, getHostileTarget,
    managerUpdate, containerUpdate, sortDescending,
    insertDescending, selectNextVictim, scanEntries,
    entryAddThreat, entryAddCore, getThreat, findReference,
    referenceByTarget, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, lookupManager,
    updateManager, tauntMgr, mgrOf, idHost, refOf,
    newHostileRef, meleeSwitchFactor, rangedSwitchFactor,
    emptyContainer]

/-- Taunt-aura fade preserves intervening threat: +20
stacked atop the raised 100 fades back to 30, not to
10, with the victim re-seated and no evict. -/
theorem tauntAuraFadeStep_fade_after_damage_pin :
    (lookupManager
        (tauntAuraFadeStep idHost
          [(1, entryAddThreat idHost (tauntApply idHost tauntMgr 3)
            3 20)] 1 3 true true true true false).1 1).map
        (fun m => getThreat m 3 true) = some 30 ∧
    (lookupManager
        (tauntAuraFadeStep idHost
          [(1, entryAddThreat idHost (tauntApply idHost tauntMgr 3)
            3 20)] 1 3 true true true true false).1 1).map
        (fun m => (findReference m 3).map
          HostileRef.tempModifier) = some (some 0) ∧
    (lookupManager
        (tauntAuraFadeStep idHost
          [(1, entryAddThreat idHost (tauntApply idHost tauntMgr 3)
            3 20)] 1 3 true true true true false).1 1).map
        (fun m => m.currentVictim) = some (some 2) ∧
    (tauntAuraFadeStep idHost
        [(1, entryAddThreat idHost (tauntApply idHost tauntMgr 3)
          3 20)] 1 3 true true true true false).2 = false := by
  norm_num [tauntAuraFadeStep, tauntFadeOut, resetTempThreatOf,
    tauntApply, setTempThreatOf, getHostileTarget,
    managerUpdate, containerUpdate, sortDescending,
    insertDescending, selectNextVictim, scanEntries,
    entryAddThreat, entryAddCore, getThreat, findReference,
    referenceByTarget, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, lookupManager,
    updateManager, tauntMgr, mgrOf, idHost, refOf,
    newHostileRef, meleeSwitchFactor, rangedSwitchFactor,
    emptyContainer]

/-! ## Online/offline moves and removal (P-THR-10, P-THR-11, P-THR-27) -/

/-- Going offline: the row appends to the offline list
with flag flipped and accessibility cleared; when it was
the current victim the victim is forgotten and the
online list is marked dirty. -/
theorem setOnlineOffline_going_offline_pins :
    (setOnlineOfflineStateOf tauntMgr 2 false).currentVictim = none ∧
    isDirty (setOnlineOfflineStateOf tauntMgr 2 false) = true ∧
    ((setOnlineOfflineStateOf tauntMgr 2 false
      ).online.entries.map HostileRef.target) = [3] ∧
    ((setOnlineOfflineStateOf tauntMgr 2 false
      ).offline.entries.map HostileRef.target) = [2] ∧
    (findReference (setOnlineOfflineStateOf tauntMgr 2 false) 2
      ).map HostileRef.online = some false ∧
    (findReference (setOnlineOfflineStateOf tauntMgr 2 false) 2
      ).map HostileRef.accessible = some false ∧
    getThreat (setOnlineOfflineStateOf tauntMgr 2 false) 2 true
      = 100 := by
  norm_num [setOnlineOfflineStateOf, isDirty, getThreat,
    findReference, findRef, updateLocatedRef, updateFirstRef,
    hasRef, setDirty, removeFirstRef, tauntMgr, mgrOf, refOf,
    newHostileRef, emptyContainer, meleeSwitchFactor]

/-- Going offline for a non-current row keeps the victim
and appends at the offline END (behind existing rows). -/
theorem setOnlineOffline_offline_append_pin :
    ((setOnlineOfflineStateOf
        (mgrBoth (some 2) [refOf 2 100, refOf 3 10] [orefOf 4 5])
        3 false).offline.entries.map HostileRef.target) = [4, 3] ∧
    (setOnlineOfflineStateOf
        (mgrBoth (some 2) [refOf 2 100, refOf 3 10] [orefOf 4 5])
        3 false).currentVictim = some 2 := by
  norm_num [setOnlineOfflineStateOf, findReference, findRef,
    updateLocatedRef, updateFirstRef, hasRef, setDirty,
    removeFirstRef, mgrBoth, refOf, orefOf, newHostileRef,
    emptyContainer, meleeSwitchFactor, getThreat]

/-- Coming online appends at the online END (not in
threat order — sorting is `managerUpdate`'s job) with
the flag restored. -/
theorem setOnlineOffline_coming_online_pin :
    ((setOnlineOfflineStateOf
        (mgrBoth (some 2) [refOf 2 100] [orefOf 3 500]) 3 true
      ).online.entries.map HostileRef.target) = [2, 3] ∧
    (setOnlineOfflineStateOf
        (mgrBoth (some 2) [refOf 2 100] [orefOf 3 500]) 3 true
      ).offline.entries = [] ∧
    (findReference (setOnlineOfflineStateOf
        (mgrBoth (some 2) [refOf 2 100] [orefOf 3 500]) 3 true) 3
      ).map HostileRef.online = some true := by
  norm_num [setOnlineOfflineStateOf, findReference, findRef,
    updateLocatedRef, updateFirstRef, hasRef, setDirty,
    removeFirstRef, getThreat, mgrBoth, refOf, orefOf,
    newHostileRef, emptyContainer, meleeSwitchFactor]

/-- The coming-online dirty test is a strict comparison
against 11/10 of the current victim, read after the flag
flip: exactly 110 against a 100 current does not dirty,
111 does, and with no current victim nothing dirties. -/
theorem setOnlineOffline_online_dirty_boundary_pins :
    isDirty (setOnlineOfflineStateOf
        (mgrBoth (some 2) [refOf 2 100] [orefOf 3 110]) 3 true)
      = false ∧
    isDirty (setOnlineOfflineStateOf
        (mgrBoth (some 2) [refOf 2 100] [orefOf 3 111]) 3 true)
      = true ∧
    isDirty (setOnlineOfflineStateOf
        (mgrBoth none [refOf 2 100] [orefOf 3 999]) 3 true)
      = false := by
  norm_num [setOnlineOfflineStateOf, isDirty, findReference,
    findRef, updateLocatedRef, updateFirstRef, hasRef, setDirty,
    removeFirstRef, getThreat, mgrBoth, refOf, orefOf,
    newHostileRef, emptyContainer, meleeSwitchFactor]

/-- P-THR-27: refresh always writes accessibility
false, even when the row stays online and nothing else
changes. Past creation the flag is write-only-false on
the refresh path. -/
theorem updateOnlineStatusOf_accessible_false_pin :
    (findReference (updateOnlineStatusOf idHost tauntMgr 2) 2
      ).map HostileRef.accessible = some false ∧
    referenceByTarget (updateOnlineStatusOf idHost tauntMgr 2) 2 =
      some { refOf 2 100 with accessible := false } ∧
    (findReference (updateOnlineStatusOf refreshOfflineHost
        tauntMgr 2) 2).map HostileRef.online = some false ∧
    getThreat (updateOnlineStatusOf idHost tauntMgr 2) 2 true
      = 100 := by
  norm_num [updateOnlineStatusOf, setOnlineOfflineStateOf,
    setAccessibleStateOf, getThreat, findReference,
    referenceByTarget, findRef, updateLocatedRef, updateFirstRef,
    hasRef, setDirty, removeFirstRef, tauntMgr, mgrOf, idHost,
    refreshOfflineHost, refOf, newHostileRef, emptyContainer,
    meleeSwitchFactor]

/-- Accessibility writes touch only that flag; missing
targets are verbatim no-ops. -/
theorem setAccessibleStateOf_pins :
    (findReference (setAccessibleStateOf
        (mgrOf none [{ refOf 3 10 with accessible := false }])
        3 true) 3).map HostileRef.accessible = some true ∧
    setAccessibleStateOf tauntMgr 7 false = tauntMgr ∧
    getThreat (setAccessibleStateOf tauntMgr 3 false) 3 true = 10 := by
  refine ⟨?_, by decide, ?_⟩ <;>
    norm_num [setAccessibleStateOf, updateLocatedRef, getThreat,
      findReference, findRef, updateFirstRef, hasRef, tauntMgr,
      mgrOf, refOf, newHostileRef, emptyContainer]

/-- Target destruction is exactly the offline move: the
row is kept (offline), not deleted. -/
theorem onTargetDestroyed_pins (m : Manager) (target : Nat) :
    onTargetDestroyed m target =
      setOnlineOfflineStateOf m target false ∧
    (findReference (onTargetDestroyed tauntMgr 3) 3).isSome = true ∧
    referenceByTarget (onTargetDestroyed tauntMgr 3) 3 = none := by
  refine ⟨rfl, ?_, ?_⟩ <;>
    norm_num [onTargetDestroyed, setOnlineOfflineStateOf,
      findReference, referenceByTarget, findRef, updateLocatedRef,
      updateFirstRef, hasRef, setDirty, removeFirstRef, getThreat,
      tauntMgr, mgrOf, refOf, newHostileRef, emptyContainer,
      meleeSwitchFactor]

/-- Removal on a missing row is the identity. -/
theorem removeReference_of_missing {m : Manager} {target : Nat}
    (h : findReference m target = none) :
    removeReference m target = m := by
  simp [removeReference, h]

/-- Removal from either container keeps the remaining
rows in order; a current-victim removal forgets the
victim and dirties even when the removed row was
offline; a non-current removal does neither. -/
theorem removeReference_pins :
    ((removeReference (mgrOf none [refOf 2 100, refOf 3 10,
        refOf 4 5]) 3).online.entries.map HostileRef.target)
      = [2, 4] ∧
    ((removeReference
        (mgrBoth none [] [orefOf 2 100, orefOf 3 10]) 3
      ).offline.entries.map HostileRef.target) = [2] ∧
    (removeReference tauntMgr 2).currentVictim = none ∧
    isDirty (removeReference tauntMgr 2) = true ∧
    (removeReference
        (mgrBoth (some 3) [refOf 2 100] [orefOf 3 10]) 3
      ).currentVictim = none ∧
    isDirty (removeReference
        (mgrBoth (some 3) [refOf 2 100] [orefOf 3 10]) 3)
      = true ∧
    (removeReference tauntMgr 3).currentVictim = some 2 ∧
    isDirty (removeReference tauntMgr 3) = false := by
  norm_num [removeReference, isDirty, findReference, findRef,
    hasRef, setDirty, removeFirstRef, tauntMgr, mgrOf, mgrBoth,
    refOf, orefOf, newHostileRef, emptyContainer]

/-! ## Victim selection: the 110/130 scan (P-THR-13, P-THR-14) -/

/-- An exhausted scan hands its (possibly dropped)
current victim to the next pass. -/
theorem scanEntries_nil (host : ThreatHost) (owner : Nat)
    (allow : Bool) (current : Option (Nat × Rat)) :
    scanEntries host owner allow current [] =
      ScanOutcome.exhausted current := rfl

/-- The out-of-area test precedes every other test and
aborts the whole selection at the first such row. -/
theorem scanEntries_abort_of_out {host : ThreatHost}
    {owner : Nat} {allow : Bool}
    {current : Option (Nat × Rat)} {e : HostileRef}
    {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = true) :
    scanEntries host owner allow current (e :: rest) =
      ScanOutcome.abort := by
  simp [scanEntries, hout]

/-- An invalid current-victim row drops the current
victim from comparison for the rest of the scan. -/
theorem scanEntries_skip_invalid_drop {host : ThreatHost}
    {owner : Nat} {allow : Bool} {ct : Rat} {e : HostileRef}
    {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = false) :
    scanEntries host owner allow (some (e.target, ct)) (e :: rest) =
      scanEntries host owner allow none rest := by
  simp [scanEntries, hout, hvalid]

/-- An invalid non-current row is skipped with the
current victim kept for comparison. -/
theorem scanEntries_skip_invalid_keep {host : ThreatHost}
    {owner : Nat} {allow : Bool} {g : Nat} {ct : Rat}
    {e : HostileRef} {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = false)
    (hne : g ≠ e.target) :
    scanEntries host owner allow (some (g, ct)) (e :: rest) =
      scanEntries host owner allow (some (g, ct)) rest := by
  simp [scanEntries, hout, hvalid, hne]

/-- On the strict pass a low-priority current-victim row
is likewise skipped and drops the current victim. -/
theorem scanEntries_skip_low_drop {host : ThreatHost}
    {owner : Nat} {ct : Rat} {e : HostileRef}
    {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = true)
    (hlow : host.lowPriorityTarget owner e.target = true) :
    scanEntries host owner false (some (e.target, ct)) (e :: rest) =
      scanEntries host owner false none rest := by
  simp [scanEntries, hout, hvalid, hlow]

/-- Ordering stability inside the melee factor: a valid
row at or below 11/10 of the current threat settles the
scan on the current victim immediately, in either pass. -/
theorem scanEntries_found_current_of_le_melee {host : ThreatHost}
    {owner : Nat} {allow : Bool} {g : Nat} {ct : Rat}
    {e : HostileRef} {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = true)
    (hlow : host.lowPriorityTarget owner e.target = false)
    (hle : e.threat ≤ meleeSwitchFactor * ct) :
    scanEntries host owner allow (some (g, ct)) (e :: rest) =
      ScanOutcome.found g := by
  simp [scanEntries, hout, hvalid, hlow, hle]

/-- Scanning the current victim's own row settles on it
regardless of its threat. -/
theorem scanEntries_found_current_self {host : ThreatHost}
    {owner : Nat} {allow : Bool} {ct : Rat} {e : HostileRef}
    {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = true)
    (hlow : host.lowPriorityTarget owner e.target = false) :
    scanEntries host owner allow (some (e.target, ct)) (e :: rest) =
      ScanOutcome.found e.target := by
  simp [scanEntries, hout, hvalid, hlow]

/-- With no live current victim, the first valid row
wins immediately. -/
theorem scanEntries_found_of_no_current {host : ThreatHost}
    {owner : Nat} {allow : Bool} {e : HostileRef}
    {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = true)
    (hlow : host.lowPriorityTarget owner e.target = false) :
    scanEntries host owner allow none (e :: rest) =
      ScanOutcome.found e.target := by
  simp [scanEntries, hout, hvalid, hlow]

/-- Switch past the ranged line: a row strictly above
13/10 (and above 11/10) takes the victim at any range. -/
theorem scanEntries_switch_ranged {host : ThreatHost}
    {owner : Nat} {allow : Bool} {g : Nat} {ct : Rat}
    {e : HostileRef} {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = true)
    (hlow : host.lowPriorityTarget owner e.target = false)
    (hne : g ≠ e.target)
    (hgt110 : ¬ e.threat ≤ meleeSwitchFactor * ct)
    (hgt130 : rangedSwitchFactor * ct < e.threat) :
    scanEntries host owner allow (some (g, ct)) (e :: rest) =
      ScanOutcome.found e.target := by
  simp [scanEntries, hout, hvalid, hlow, hne, hgt110, hgt130]

/-- For a non-negative current threat, past 13/10 alone
implies past 11/10, so the ranged switch needs no second
hypothesis (the shape every clamped table presents). -/
theorem scanEntries_switch_ranged_of_nonneg {host : ThreatHost}
    {owner : Nat} {allow : Bool} {g : Nat} {ct : Rat}
    {e : HostileRef} {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = true)
    (hlow : host.lowPriorityTarget owner e.target = false)
    (hne : g ≠ e.target) (hct : 0 ≤ ct)
    (hgt130 : rangedSwitchFactor * ct < e.threat) :
    scanEntries host owner allow (some (g, ct)) (e :: rest) =
      ScanOutcome.found e.target := by
  have hle : meleeSwitchFactor * ct ≤ rangedSwitchFactor * ct :=
    mul_le_mul_of_nonneg_right
      (by norm_num [meleeSwitchFactor, rangedSwitchFactor]) hct
  exact scanEntries_switch_ranged hout hvalid hlow hne
    (not_le.mpr (lt_of_le_of_lt hle hgt130)) hgt130

/-- Switch inside the band with melee reach: strictly
above 11/10 plus reach takes the victim. -/
theorem scanEntries_switch_melee {host : ThreatHost}
    {owner : Nat} {allow : Bool} {g : Nat} {ct : Rat}
    {e : HostileRef} {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = true)
    (hlow : host.lowPriorityTarget owner e.target = false)
    (hne : g ≠ e.target)
    (hgt110 : meleeSwitchFactor * ct < e.threat)
    (hreach : host.canReachWithMelee owner e.target = true) :
    scanEntries host owner allow (some (g, ct)) (e :: rest) =
      ScanOutcome.found e.target := by
  simp [scanEntries, hout, hvalid, hlow, hne, not_le.mpr hgt110,
    hgt110, hreach]

/-- Stability in the middle band: strictly above 11/10
but at or below 13/10 without melee reach, the row does
NOT take the victim — the scan continues with the same
current. Outside the strict thresholds there is no
switch at this row. -/
theorem scanEntries_continue_between {host : ThreatHost}
    {owner : Nat} {allow : Bool} {g : Nat} {ct : Rat}
    {e : HostileRef} {rest : List HostileRef}
    (hout : host.outOfThreatArea owner e.target = false)
    (hvalid : host.validAttackTarget owner e.target = true)
    (hlow : host.lowPriorityTarget owner e.target = false)
    (hne : g ≠ e.target)
    (hgt110 : meleeSwitchFactor * ct < e.threat)
    (hle130 : e.threat ≤ rangedSwitchFactor * ct)
    (hreach : host.canReachWithMelee owner e.target = false) :
    scanEntries host owner allow (some (g, ct)) (e :: rest) =
      scanEntries host owner allow (some (g, ct)) rest := by
  simp [scanEntries, hout, hvalid, hlow, hne, not_le.mpr hgt110,
    not_lt.mpr hle130, hreach]

/-- Empty online list selects nobody, whatever the
remembered victim. -/
theorem selectNextVictim_of_empty {host : ThreatHost}
    {m : Manager} (h : m.online.entries = []) :
    selectNextVictim host m = none := by
  simp [selectNextVictim, scanEntries, h]

/-- Threshold census against a 100-threat current victim
(ranged arm): keep at 0, 100 (equal), exactly 110, 111,
120, exactly 130; switch at 131 and 200. Both exact
factor boundaries keep, because every switch test is
strict. -/
theorem selectNextVictim_ranged_threshold_pins :
    selectNextVictim idHost (vsMgr 0) = some 2 ∧
    selectNextVictim idHost (vsMgr 100) = some 2 ∧
    selectNextVictim idHost (vsMgr 110) = some 2 ∧
    selectNextVictim idHost (vsMgr 111) = some 2 ∧
    selectNextVictim idHost (vsMgr 120) = some 2 ∧
    selectNextVictim idHost (vsMgr 130) = some 2 ∧
    selectNextVictim idHost (vsMgr 131) = some 3 ∧
    selectNextVictim idHost (vsMgr 200) = some 3 := by
  norm_num [selectNextVictim, scanEntries, referenceByTarget,
    findRef, vsMgr, mgrOf, idHost, refOf, newHostileRef,
    meleeSwitchFactor, rangedSwitchFactor, emptyContainer]

/-- The same census with melee reach: exactly 110 still
keeps, everything strictly above it switches. -/
theorem selectNextVictim_melee_threshold_pins :
    selectNextVictim meleeHost (vsMgr 100) = some 2 ∧
    selectNextVictim meleeHost (vsMgr 110) = some 2 ∧
    selectNextVictim meleeHost (vsMgr 111) = some 3 ∧
    selectNextVictim meleeHost (vsMgr 120) = some 3 ∧
    selectNextVictim meleeHost (vsMgr 130) = some 3 := by
  norm_num [selectNextVictim, scanEntries, referenceByTarget,
    findRef, vsMgr, mgrOf, idHost, meleeHost, refOf,
    newHostileRef, meleeSwitchFactor, rangedSwitchFactor,
    emptyContainer]

/-- Selection scans in LIST order without sorting: a
current victim sitting in front of a higher challenger
on an unsorted list is found first and keeps the victim. -/
theorem selectNextVictim_current_first_unsorted_pin :
    selectNextVictim idHost
        (mgrOf (some 2) [refOf 2 100, refOf 3 200]) = some 2 := by
  norm_num [selectNextVictim, scanEntries, referenceByTarget,
    findRef, mgrOf, idHost, refOf, newHostileRef,
    meleeSwitchFactor, rangedSwitchFactor, emptyContainer]

/-- No current, missing current GUID (EXC-THR-15: the
unchecked store resolves to no current), and empty list
shapes, plus both passes finding nobody when every row
is invalid. -/
theorem selectNextVictim_no_current_pins :
    selectNextVictim idHost (mgrOf none [refOf 3 50, refOf 2 100])
      = some 3 ∧
    selectNextVictim idHost
        (mgrOf (some 9) [refOf 3 50, refOf 2 100]) = some 3 ∧
    selectNextVictim idHost (mgrOf (some 2) []) = none ∧
    selectNextVictim invalidHost (mgrOf none [refOf 9 100])
      = none := by
  norm_num [selectNextVictim, scanEntries, referenceByTarget,
    findRef, mgrOf, idHost, invalidHost, refOf, newHostileRef,
    meleeSwitchFactor, rangedSwitchFactor, emptyContainer]

/-- Invalid rows are skipped, in order, and an invalid
current-victim row drops the current victim for the
rest of the scan (the 50 row then wins as if there were
no current; kept, it would have lost to the 100). -/
theorem selectNextVictim_invalid_pins :
    selectNextVictim invalidHost
        (mgrOf none [refOf 9 200, refOf 3 50]) = some 3 ∧
    selectNextVictim invalidHost
        (mgrOf (some 9) [refOf 9 100, refOf 3 50]) = some 3 := by
  norm_num [selectNextVictim, scanEntries, referenceByTarget,
    findRef, mgrOf, idHost, invalidHost, refOf, newHostileRef,
    meleeSwitchFactor, rangedSwitchFactor, emptyContainer]

/-- Low-priority two-pass shape: the strict pass skips a
low row for a later normal row, but a table of only low
rows still yields its first row on the second pass; a
low CURRENT victim dropped on pass one stays dropped,
so a middle-band challenger (120, ranged) wins on pass
two where it kept under `idHost`. -/
theorem selectNextVictim_low_priority_pins :
    selectNextVictim lowHost
        (mgrOf none [refOf 9 200, refOf 3 50]) = some 3 ∧
    selectNextVictim lowHost (mgrOf none [refOf 9 200]) = some 9 ∧
    selectNextVictim lowCurrentHost (vsMgr 120) = some 3 := by
  norm_num [selectNextVictim, scanEntries, referenceByTarget,
    findRef, vsMgr, mgrOf, idHost, lowHost, lowCurrentHost, refOf,
    newHostileRef, meleeSwitchFactor, rangedSwitchFactor,
    emptyContainer]

/-- The abort precedes validity: an out-of-area front
row aborts the whole selection even with a valid row
behind it, but a row found before it wins first. -/
theorem selectNextVictim_abort_pins :
    selectNextVictim outHost
        (mgrOf none [refOf 9 200, refOf 3 50]) = none ∧
    selectNextVictim outHost
        (mgrOf none [refOf 3 50, refOf 9 200]) = some 3 ∧
    selectNextVictim outHost
        (mgrOf (some 2) [refOf 9 200, refOf 2 100]) = none := by
  norm_num [selectNextVictim, scanEntries, referenceByTarget,
    findRef, mgrOf, idHost, outHost, refOf, newHostileRef,
    meleeSwitchFactor, rangedSwitchFactor, emptyContainer]

/-- Selection does not sort, but `getHostileTarget`
does (when dirty): the same unsorted list keeps its
head clean and picks its maximum dirty. The result is
remembered as the new current victim either way. -/
theorem getHostileTarget_sorting_pins :
    (getHostileTarget idHost (mgrOf none [refOf 3 10, refOf 2 100])
      ).2 = some 3 ∧
    (getHostileTarget idHost
        { owner := 1, currentVictim := none,
          online := { entries := [refOf 3 10, refOf 2 100],
                      dirty := true },
          offline := emptyContainer }).2 = some 2 ∧
    (getHostileTarget idHost
        { owner := 1, currentVictim := none,
          online := { entries := [refOf 3 10, refOf 2 100],
                      dirty := true },
          offline := emptyContainer }).1.currentVictim = some 2 ∧
    ((getHostileTarget idHost
        { owner := 1, currentVictim := none,
          online := { entries := [refOf 3 10, refOf 2 100],
                      dirty := true },
          offline := emptyContainer }
      ).1.online.entries.map HostileRef.target) = [2, 3] := by
  norm_num [getHostileTarget, managerUpdate, containerUpdate,
    sortDescending, insertDescending, selectNextVictim,
    scanEntries, referenceByTarget, findRef, mgrOf, idHost, refOf,
    newHostileRef, meleeSwitchFactor, rangedSwitchFactor,
    emptyContainer]

/-- `getHostileTarget` remembers even a `none` result:
a table that selects nobody forgets its old victim. -/
theorem getHostileTarget_remembers_none_pin :
    (getHostileTarget idHost (mgrOf (some 2) [])).2 = none ∧
    (getHostileTarget idHost (mgrOf (some 2) [])).1.currentVictim
      = none ∧
    (getHostileTarget idHost (vsMgr 110)).1.currentVictim = some 2 ∧
    (getHostileTarget idHost (vsMgr 131)).2 = some 3 := by
  norm_num [getHostileTarget, managerUpdate, containerUpdate,
    sortDescending, insertDescending, selectNextVictim,
    scanEntries, referenceByTarget, findRef, vsMgr, mgrOf, idHost,
    refOf, newHostileRef, meleeSwitchFactor, rangedSwitchFactor,
    emptyContainer]

/-! ## Hated-by fan-outs (P-THR-16, P-THR-17) -/

/-- Manager fixture with a chosen owner. -/
def mgrOwn (owner : Nat) (victim : Option Nat)
    (online : List HostileRef) : Manager :=
  { owner := owner, currentVictim := victim,
    online := { entries := online, dirty := false },
    offline := emptyContainer }

/-- Identity host where unit 11 is faction 1 and every
other unit is faction 0. -/
def factionHost : ThreatHost :=
  { idHost with factionId := fun u => if u = 11 then 1 else 0 }

/-- Table resolution: first key wins, missing is none. -/
theorem lookupManager_pins (a b : Manager) :
    lookupManager [(10, a), (10, b), (11, b)] 10 = some a ∧
    lookupManager [(10, a), (11, b)] 11 = some b ∧
    lookupManager [(10, a), (11, b)] 12 = none ∧
    lookupManager ([] : ManagerTable) 10 = none := by
  simp [lookupManager]

/-- Table update rewrites only the first matching row. -/
theorem updateManager_first_only_pin :
    (updateManager 10 (fun m => setDirty m true)
        [(10, mgrOwn 10 none []), (10, mgrOwn 10 none [])]
      ).map (fun row => (row.1, isDirty row.2)) =
        [(10, true), (10, false)] := by
  decide

/-- Table update on a missing owner is the identity. -/
theorem updateManager_of_missing {owner : Nat}
    {f : Manager -> Manager} {table : ManagerTable}
    (h : ∀ row ∈ table, row.1 ≠ owner) :
    updateManager owner f table = table := by
  induction table with
  | nil => rfl
  | cons row rest ih =>
    have hrow := h row List.mem_cons_self
    have hrest : ∀ r ∈ rest, r.1 ≠ owner :=
      fun r hr => h r (List.mem_cons_of_mem row hr)
    simp [updateManager, hrow, ih hrest]

/-- Manual link sync: note once, in order; forget drops
every record. EXC-THR-13 and EXC-THR-17 are named here:
Rust needs this manual call the C++ link graph made
automatic, and production never makes it, so these pins
describe dead-live crate shape only. -/
theorem note_and_forget_hater_pins :
    (noteHater (newHatedBy 99) 10).attackers = [10] ∧
    (noteHater (noteHater (newHatedBy 99) 10) 10).attackers = [10] ∧
    (noteHater (noteHater (newHatedBy 99) 10) 11).attackers =
      [10, 11] ∧
    (forgetHater { owner := 99, attackers := [10, 11, 10] } 10
      ).attackers = [11] ∧
    (forgetHater { owner := 99, attackers := [10, 11] } 7
      ).attackers = [10, 11] := by
  exact ⟨by decide, by decide, by decide, by decide, by decide⟩

/-- The live hater scan lists table owners holding the
victim, in table order, skipping non-holders. -/
theorem managersHolding_pin :
    managersHolding
        [(10, mgrOwn 10 none [refOf 99 5]),
         (11, mgrOwn 11 none [refOf 3 5]),
         (12, mgrOwn 12 none [refOf 99 7])] 99 = [10, 12] ∧
    managersHolding [(10, mgrOwn 10 none [])] 99 = [] := by
  exact ⟨by decide, by decide⟩

/-- The crate assist fan-out stops at `NO_HELPFUL_THREAT`
and at an empty attacker list, for every amount. -/
theorem hatedByThreatAssist_noop_gates {host : ThreatHost}
    (table : ManagerTable) (h : HatedBy) (victim : Nat)
    (threat : Rat) {s : ThreatSpell}
    (hs : s.noHelpfulThreat = true) (single : Bool) :
    hatedByThreatAssist host table h victim threat (some s) single
        = table ∧
    hatedByThreatAssist host table (newHatedBy h.owner) victim
        threat none single = table := by
  exact ⟨by simp [hatedByThreatAssist, hs],
    by simp [hatedByThreatAssist, newHatedBy]⟩

/-- Divided assist: 100 over two haters credits the
healer 50 in each table; single-target credits the full
100 in each (no division). -/
theorem hatedByThreatAssist_divides_pin :
    (lookupManager (hatedByThreatAssist idHost
        [(10, mgrOwn 10 none []), (11, mgrOwn 11 none [])]
        { owner := 99, attackers := [10, 11] } 3 100 none false) 10
      ).map (fun m => getThreat m 3 true) = some 50 ∧
    (lookupManager (hatedByThreatAssist idHost
        [(10, mgrOwn 10 none []), (11, mgrOwn 11 none [])]
        { owner := 99, attackers := [10, 11] } 3 100 none false) 11
      ).map (fun m => getThreat m 3 true) = some 50 ∧
    (lookupManager (hatedByThreatAssist idHost
        [(10, mgrOwn 10 none []), (11, mgrOwn 11 none [])]
        { owner := 99, attackers := [10, 11] } 3 100 none true) 11
      ).map (fun m => getThreat m 3 true) = some 100 := by
  norm_num [hatedByThreatAssist, lookupManager, updateManager,
    addThreat, addThreatDirectly, containerAddThreat, calcThreat,
    entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    setOnlineOfflineStateOf, removeFirstRef, mgrOwn, idHost,
    newHostileRef, emptyContainer, schoolMaskNormal]

/-- EXC-THR-13 (crate side): the crate assist has NO
positivity gate, so a zero amount still links the victim
at zero threat in every hater's table. The live fan-out
deletes exactly this (`liveAssistThreat_zero_no_link_exc13`). -/
theorem hatedByThreatAssist_zero_links_pin :
    (lookupManager (hatedByThreatAssist idHost
        [(10, mgrOwn 10 none []), (11, mgrOwn 11 none [])]
        { owner := 99, attackers := [10, 11] } 3 0 none false) 10
      ).map (fun m => hasRef m.online.entries 3) = some true ∧
    (lookupManager (hatedByThreatAssist idHost
        [(10, mgrOwn 10 none []), (11, mgrOwn 11 none [])]
        { owner := 99, attackers := [10, 11] } 3 0 none false) 11
      ).map (fun m => getThreat m 3 true) = some 0 := by
  norm_num [hatedByThreatAssist, lookupManager, updateManager,
    addThreat, addThreatDirectly, containerAddThreat, calcThreat,
    entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    setOnlineOfflineStateOf, removeFirstRef, mgrOwn, idHost,
    newHostileRef, emptyContainer, schoolMaskNormal]

/-- Percent fan-out reaches every hater through the
either-container helper: -100 zeroes and keeps both rows. -/
theorem addThreatPercentAll_pin :
    (lookupManager (addThreatPercentAll idHost
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 80])]
        { owner := 99, attackers := [10, 11] } (-100)) 10
      ).map (fun m => getThreat m 99 true) = some 0 ∧
    (lookupManager (addThreatPercentAll idHost
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 80])]
        { owner := 99, attackers := [10, 11] } (-100)) 11
      ).map (fun m => hasRef m.online.entries 99) = some true := by
  norm_num [addThreatPercentAll, addThreatPercentTo, percentDelta,
    lookupManager, updateManager, entryAddThreat, entryAddCore,
    getThreat, findReference, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, mgrOwn, idHost, refOf,
    newHostileRef, emptyContainer]

/-- Temp fan-out lifecycle across a hater table: apply
writes only where no modifier is active (a second apply
is inert), and remove resets back to the base threat. -/
theorem addTempThreatAll_lifecycle_pin :
    (lookupManager (addTempThreatAll idHost
        [(10, mgrOwn 10 none [refOf 99 50])]
        { owner := 99, attackers := [10] } 30 true) 10
      ).map (fun m => getThreat m 99 true) = some 80 ∧
    (lookupManager (addTempThreatAll idHost
        (addTempThreatAll idHost
          [(10, mgrOwn 10 none [refOf 99 50])]
          { owner := 99, attackers := [10] } 30 true)
        { owner := 99, attackers := [10] } 30 true) 10
      ).map (fun m => getThreat m 99 true) = some 80 ∧
    (lookupManager (addTempThreatAll idHost
        (addTempThreatAll idHost
          [(10, mgrOwn 10 none [refOf 99 50])]
          { owner := 99, attackers := [10] } 30 true)
        { owner := 99, attackers := [10] } 30 false) 10
      ).map (fun m => getThreat m 99 true) = some 50 := by
  norm_num [addTempThreatAll, setTempModifierOf, resetTempThreatOf,
    lookupManager, updateManager, entryAddThreat, entryAddCore,
    getThreat, findReference, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, mgrOwn, idHost, refOf,
    newHostileRef, emptyContainer]

/-- Online-state fan-outs: all haters at once, or one
named hater only. -/
theorem setOnlineOfflineState_fanout_pins :
    (lookupManager (setOnlineOfflineStateAll
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 50])]
        { owner := 99, attackers := [10, 11] } false) 11
      ).map (fun m => hasRef m.online.entries 99) = some false ∧
    (lookupManager (setOnlineOfflineStateFor
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 50])]
        { owner := 99, attackers := [10, 11] } 10 false) 10
      ).map (fun m => hasRef m.online.entries 99) = some false ∧
    (lookupManager (setOnlineOfflineStateFor
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 50])]
        { owner := 99, attackers := [10, 11] } 10 false) 11
      ).map (fun m => hasRef m.online.entries 99) = some true := by
  norm_num [setOnlineOfflineStateAll, setOnlineOfflineStateFor,
    setOnlineOfflineStateOf, lookupManager, updateManager,
    findReference, findRef, updateLocatedRef, updateFirstRef,
    hasRef, setDirty, removeFirstRef, getThreat, mgrOwn, refOf,
    newHostileRef, emptyContainer, meleeSwitchFactor]

/-- Table refresh fan-out brings every offline row for
the owner back online under an always-online refresh. -/
theorem updateThreatTables_pin :
    (lookupManager (updateThreatTables idHost
        [(10, { mgrOwn 10 none [] with
                  offline :=
                    { entries := [orefOf 99 50], dirty := false } })]
        { owner := 99, attackers := [10] }) 10
      ).map (fun m => hasRef m.online.entries 99) = some true := by
  norm_num [updateThreatTables, updateOnlineStatusOf,
    setOnlineOfflineStateOf, setAccessibleStateOf, lookupManager,
    updateManager, findReference, findRef, updateLocatedRef,
    updateFirstRef, hasRef, setDirty, removeFirstRef, getThreat,
    mgrOwn, idHost, orefOf, newHostileRef, emptyContainer,
    meleeSwitchFactor]

/-- Delete fan-outs: all references plus list emptying;
one reference plus link forget (the forget runs even
with no table); faction-scoped removal keeps the other
faction's rows and links, while a matching attacker with
no table still leaves the list. -/
theorem delete_fanout_pins :
    (deleteReferences
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 50])]
        { owner := 99, attackers := [10, 11] }).2.attackers = [] ∧
    (lookupManager (deleteReferences
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 50])]
        { owner := 99, attackers := [10, 11] }).1 10
      ).map (fun m => findReference m 99) = some none ∧
    (deleteReferenceFor [(10, mgrOwn 10 none [refOf 99 50])]
        { owner := 99, attackers := [10, 12] } 12).2.attackers
      = [10] ∧
    (lookupManager (deleteReferenceFor
        [(10, mgrOwn 10 none [refOf 99 50])]
        { owner := 99, attackers := [10, 12] } 10).1 10
      ).map (fun m => findReference m 99) = some none ∧
    (deleteReferencesForFaction factionHost
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 50])]
        { owner := 99, attackers := [10, 11, 12] } 0).2.attackers
      = [11] ∧
    (lookupManager (deleteReferencesForFaction factionHost
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 50])]
        { owner := 99, attackers := [10, 11, 12] } 0).1 11
      ).map (fun m => getThreat m 99 true) = some 50 := by
  norm_num [deleteReferences, deleteReferenceFor,
    deleteReferencesForFaction, forgetHater, removeReference,
    lookupManager, updateManager, getThreat, findReference,
    findRef, hasRef, setDirty, removeFirstRef, mgrOwn, idHost,
    factionHost, refOf, newHostileRef, emptyContainer]

/-! ## Live wiring (P-THR-18..P-THR-27) -/

/-- Live map-input fixture: everyone alive except unit 9,
everyone positioned, everyone but unit 1 a player, no
melee reach, unit aura products. -/
def liveInp : LiveHostInputs where
  unitAlive := fun u => u != 9
  unitHasPosition := fun _ => true
  guidIsPlayer := fun u => u != 1
  canReachMelee := fun _ _ => false
  critMultiplier := fun _ _ => 1
  totalModifier := fun _ _ => 1
  factionOf := fun _ => 0

/-- EXC-THR-9: the production crate spellmod is the
identity for every input set. -/
theorem live_spellmod_identity_exc9 (inp : LiveHostInputs)
    (hated spellId : Nat) (threat : Rat) :
    (liveThreatHost inp).spellmodThreat hated spellId threat =
      threat := rfl

/-- The production total modifier is a plain product of
threat and the school product input; crit is a direct pass. -/
theorem live_total_and_crit (inp : LiveHostInputs) (hated : Nat)
    (threat : Rat) (mask : Nat) :
    (liveThreatHost inp).applyTotalThreatModifier hated threat mask =
      threat * inp.totalModifier hated mask ∧
    (liveThreatHost inp).critThreatMultiplier hated mask =
      inp.critMultiplier hated mask := ⟨rfl, rfl⟩

/-- EXC-THR-5: the production gated add tests victim
liveness only — and in particular never answers
`zeroedAssist`, which is unreachable live. -/
theorem live_addGate_exc5 (inp : LiveHostInputs) (owner victim : Nat)
    (assist : Bool) :
    (liveThreatHost inp).addGate owner victim assist =
        (if inp.unitAlive victim then AddDecision.allow
         else AddDecision.reject) ∧
    (liveThreatHost inp).addGate owner victim assist ≠
      AddDecision.zeroedAssist := by
  refine ⟨rfl, ?_⟩
  cases h : inp.unitAlive victim <;> simp [liveThreatHost, h]

/-- EXC-THR-6: the production direct gate is position
existence only. -/
theorem live_directGate_exc6 (inp : LiveHostInputs)
    (owner victim : Nat) :
    (liveThreatHost inp).directGate owner victim =
      inp.unitHasPosition victim := rfl

/-- EXC-THR-7: nobody is a GM and refresh is position
existence, so the GM-offline creation arm never fires
live. -/
theorem live_gm_and_refresh_exc7 (inp : LiveHostInputs)
    (owner victim : Nat) :
    (liveThreatHost inp).isGamemasterPlayer victim = false ∧
    (liveThreatHost inp).refreshOnline owner victim =
      inp.unitHasPosition victim := ⟨rfl, rfl⟩

/-- EXC-THR-8: production pet registration always
answers none (empty pet table), so live entry adds are
exactly their core. -/
theorem live_pet_none_exc8 (inp : LiveHostInputs) (victim : Nat) :
    petOwnerToRegister (liveThreatHost inp) victim = none := by
  simp [petOwnerToRegister, liveThreatHost]

/-- EXC-THR-8 consequence: under the production host the
full entry update collapses to the core update. -/
theorem live_entryAddThreat_eq_core_exc8 (inp : LiveHostInputs)
    {m : Manager} {target : Nat} {entry : HostileRef}
    (hfind : findReference m target = some entry) (delta : Rat) :
    entryAddThreat (liveThreatHost inp) m target delta =
      entryAddCore (liveThreatHost inp) m target delta :=
  entryAddThreat_eq_core_of_no_pet hfind
    (live_pet_none_exc8 inp target) delta

/-- EXC-THR-1 and EXC-THR-12: out-of-area means not
alive, and valid-target is both-alive plus player-kind
mismatch — the reduced production tests, verbatim. -/
theorem live_area_and_valid_exc1_exc12 (inp : LiveHostInputs)
    (attacker target : Nat) :
    (liveThreatHost inp).outOfThreatArea attacker target =
        !inp.unitAlive target ∧
    (liveThreatHost inp).validAttackTarget attacker target =
        (inp.unitAlive target && inp.unitAlive attacker &&
          (inp.guidIsPlayer attacker != inp.guidIsPlayer target)) :=
  ⟨rfl, rfl⟩

/-- EXC-THR-4: low priority is constant false live, so
the second selection pass is an exact re-scan of the
first — it can only repeat its verdict. -/
theorem live_lowPriority_pass_eq_exc4 (inp : LiveHostInputs)
    (owner : Nat) (current : Option (Nat × Rat))
    (entries : List HostileRef) :
    scanEntries (liveThreatHost inp) owner true current entries =
      scanEntries (liveThreatHost inp) owner false current entries := by
  induction entries generalizing current with
  | nil => rfl
  | cons e rest ih =>
    cases ho : (liveThreatHost inp).outOfThreatArea owner e.target with
    | true => simp [scanEntries, ho]
    | false =>
      cases hv : (liveThreatHost inp).validAttackTarget owner
          e.target with
      | false =>
        simp only [scanEntries, ho, Bool.false_eq_true, ↓reduceIte,
          hv, Bool.not_false]
        exact ih _
      | true =>
        have hlow : (liveThreatHost inp).lowPriorityTarget owner
            e.target = false := rfl
        simp only [scanEntries, ho, Bool.false_eq_true, ↓reduceIte,
          hv, Bool.not_true, hlow, Bool.and_self, Bool.or_eq_true,
          decide_eq_true_eq, gt_iff_lt, Bool.and_eq_true,
          Bool.not_false, Bool.and_false]
        cases current with
        | none => rfl
        | some cur =>
          obtain ⟨g, ct⟩ := cur
          dsimp only
          split_ifs
          · rfl
          · rfl
          · exact ih _

/-- EXC-THR-1 composed: a dead front row aborts live
selection into `none` even with a living, valid row
behind it, where the same row alive would be selected.
That abort is what the live caller turns into evade. -/
theorem live_dead_front_aborts_exc1 :
    selectNextVictim (liveThreatHost liveInp)
        (mgrOf none [refOf 9 200, refOf 3 50]) = none ∧
    selectNextVictim (liveThreatHost liveInp)
        (mgrOf none [refOf 8 200, refOf 3 50]) = some 8 := by
  norm_num [selectNextVictim, scanEntries, liveThreatHost,
    liveInp, referenceByTarget, findRef, mgrOf, refOf,
    newHostileRef, meleeSwitchFactor, rangedSwitchFactor,
    emptyContainer]

/-- EXC-THR-12 composed: a same-kind living pair is
invalid, so selection over it alone finds nobody. -/
theorem live_same_kind_invalid_exc12 :
    selectNextVictim
        (liveThreatHost { liveInp with
                            guidIsPlayer := fun _ => true })
        (mgrOf none [refOf 3 50]) = none := by
  norm_num [selectNextVictim, scanEntries, liveThreatHost,
    liveInp, referenceByTarget, findRef, mgrOf, refOf,
    newHostileRef, meleeSwitchFactor, rangedSwitchFactor,
    emptyContainer]

/-- EXC-THR-11: any present creature row gets a fresh
table, appended; an existing table is kept verbatim and
an absent row gets nothing. No C++ `CanHaveThreatList`
sub-gate is consulted. -/
theorem ensureManager_pins_exc11 (m : Manager)
    (table : ManagerTable) :
    ensureManager ((7, m) :: table) 7 true = (7, m) :: table ∧
    ensureManager [] 7 true = [(7, newManager 7)] ∧
    ensureManager [] 7 false = [] ∧
    ensureManager [(8, m)] 7 true = [(8, m), (7, newManager 7)] := by
  simp [ensureManager, lookupManager]

/-- Live adds ensure then add; without a creature row
and without an existing table they change nothing. -/
theorem liveAddThreat_pins :
    (lookupManager
        (liveAddThreat idHost [] 10 3 40 true) 10
      ).map (fun m => getThreat m 3 true) = some 40 ∧
    liveAddThreat idHost [] 10 3 40 false = [] ∧
    (lookupManager
        (liveAddThreatFull idHost [] 10 3 40 false 1
          { id := 7, schoolMask := 1, noThreat := false,
            noHelpfulThreat := false } false true) 10
      ).map (fun m => getThreat m 3 true) = some 40 := by
  norm_num [liveAddThreat, liveAddThreatFull, ensureManager,
    lookupManager, updateManager, addThreat, addThreatSimple,
    addThreatDirectly, containerAddThreat, calcThreat,
    entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    setOnlineOfflineStateOf, removeFirstRef, newManager,
    idHost, newHostileRef, emptyContainer, schoolMaskNone]

/-- The script percent wrapper does NOT ensure a table
(contrast the live adds): a missing creature is a
verbatim no-op. -/
theorem modifyThreatPercentOf_no_ensure_pin :
    modifyThreatPercentOf idHost [] 10 3 (-100) = [] ∧
    (lookupManager (modifyThreatPercentOf idHost
        [(10, mgrOwn 10 none [refOf 3 50])] 10 3 (-100)) 10
      ).map (fun m => getThreat m 3 true) = some 0 := by
  norm_num [modifyThreatPercentOf, modifyThreatPercent,
    addThreatPercentTo, percentDelta, lookupManager, updateManager,
    entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty, mgrOwn,
    idHost, refOf, newHostileRef, emptyContainer]

/-- Flag and school bit readers at their exact bits. -/
theorem flag_and_school_bit_pins :
    hasFlagBit 0x400 spellAttrExNoThreat = true ∧
    hasFlagBit 0 spellAttrExNoThreat = false ∧
    hasFlagBit (0x400 + 0x8) spellAttrEx4NoHelpfulThreat = true ∧
    hasFlagBit 0x10 spellAttrEx4NoHelpfulThreat = false ∧
    schoolBitSet 0b100 2 = true ∧ schoolBitSet 0b100 1 = false ∧
    firstSchool 1 = 0 ∧ firstSchool 2 = 1 ∧ firstSchool 4 = 2 ∧
    firstSchool (2 ^ 5 + 2 ^ 2) = 2 ∧ firstSchool 0 = 32 := by
  exact ⟨by decide, by decide, by decide, by decide, by decide,
    by decide, by decide, by decide, by decide, by decide,
    by decide⟩

/-- Spell facts read one-hot school, the `0x400` bit, and
the `0x8` bit. EXC-THR-10: flipping only the `0x10`
`NO_HARMFUL_THREAT` bit changes nothing — it is never
read, exactly as in Rust. -/
theorem threatSpellFor_pins_exc10 :
    (threatSpellFor 7 2 0x400 0x8).schoolMask = 4 ∧
    (threatSpellFor 7 2 0x400 0x8).noThreat = true ∧
    (threatSpellFor 7 2 0x400 0x8).noHelpfulThreat = true ∧
    threatSpellFor 7 2 0x400 0x10 = threatSpellFor 7 2 0x400 0 ∧
    (threatSpellFor 7 2 0 0).noThreat = false := by
  exact ⟨by decide, by decide, by decide, by decide, by decide⟩

/-- Damage facts pair the spell row with the crit flag
passed through untouched. -/
theorem spellThreatFacts_eq (spellId school ex ex4 : Nat)
    (crit : Bool) :
    spellThreatFacts spellId school ex ex4 crit =
      (threatSpellFor spellId school ex ex4, crit) := rfl

/-- The over-60 bumps: nothing at 60, +2/level for
Arcane Shroud and +1/level for Eye of Diminution past
60, nothing for other spells at any level. -/
theorem modThreatAmountAtLevel_pins :
    modThreatAmountAtLevel 60
        { caster := 5, holderSpellId := 26400, auraType := 10,
          miscMask := 1, amount := 20 } = 20 ∧
    modThreatAmountAtLevel 70
        { caster := 5, holderSpellId := 26400, auraType := 10,
          miscMask := 1, amount := 20 } = 40 ∧
    modThreatAmountAtLevel 70
        { caster := 5, holderSpellId := 28862, auraType := 10,
          miscMask := 1, amount := 20 } = 30 ∧
    modThreatAmountAtLevel 70
        { caster := 5, holderSpellId := 7, auraType := 10,
          miscMask := 1, amount := 20 } = 20 ∧
    modThreatAmountAtLevel 61
        { caster := 5, holderSpellId := 26400, auraType := 10,
          miscMask := 1, amount := 20 } = 22 := by
  norm_num [modThreatAmountAtLevel, arcaneShroudSpell,
    eyeOfDiminutionSpell]

/-- Total-threat product gates: non-players and the
empty mask always return one, for every effect list. -/
theorem totalThreatModifier_gates (mask level : Nat)
    (effects : List HolderEffect) :
    totalThreatModifier false mask level effects = 1 ∧
    totalThreatModifier true 0 level effects = 1 := by
  simp [totalThreatModifier]

/-- The product reads the FIRST school only: matching
effects multiply `(100 + amount)/100` in order, other
schools and other aura types are skipped, and
EXC-THR-16 — a first school at 7 returns one even with
an effect matching that school. -/
theorem totalThreatModifier_pins_exc16 :
    totalThreatModifier true 2 50
        [{ caster := 5, holderSpellId := 7, auraType := 10,
           miscMask := 2, amount := 20 }] = 6 / 5 ∧
    totalThreatModifier true 2 50
        [{ caster := 5, holderSpellId := 7, auraType := 10,
           miscMask := 2, amount := 20 },
         { caster := 5, holderSpellId := 7, auraType := 10,
           miscMask := 2, amount := 10 }] = 33 / 25 ∧
    totalThreatModifier true 2 50
        [{ caster := 5, holderSpellId := 7, auraType := 11,
           miscMask := 2, amount := 20 }] = 1 ∧
    totalThreatModifier true 6 50
        [{ caster := 5, holderSpellId := 7, auraType := 10,
           miscMask := 4, amount := 20 }] = 1 ∧
    totalThreatModifier true 128 50
        [{ caster := 5, holderSpellId := 7, auraType := 10,
           miscMask := 128, amount := 20 }] = 1 := by
  norm_num [totalThreatModifier, firstSchool, firstSchoolFrom,
    schoolBitSet, modThreatAmountAtLevel, auraModThreat,
    arcaneShroudSpell, eyeOfDiminutionSpell]

/-- Spell-threat row lookup: first match wins, a missing
row multiplies by one. -/
theorem spellThreatEntry_and_multiplier_pins :
    spellThreatEntry
        [(7, { threat := 10, apBonus := 2, multiplier := 3 }),
         (7, { threat := 1, apBonus := 1, multiplier := 9 })] 7 =
      some { threat := 10, apBonus := 2, multiplier := 3 } ∧
    spellThreatEntry
        [(7, { threat := 10, apBonus := 2, multiplier := 3 })] 8 =
      none ∧
    spellThreatMultiplier
        [(7, { threat := 10, apBonus := 2, multiplier := 3 })] 7 = 3 ∧
    spellThreatMultiplier
        [(7, { threat := 10, apBonus := 2, multiplier := 3 })] 8
      = 1 := by
  exact ⟨by decide, by decide, by decide, by decide⟩

/-- Amount shapes in written order: row multiplier
before the call-site spell-mod for damage; class factor
(a paladin quarter, else half) inside the heal amount;
periodic is a flat half with no class factor at all. -/
theorem threat_amount_shape_pins :
    spellDamageThreatAmount 100 2 (fun t => t + 1) = 201 ∧
    healClassModifier classPaladin = 1 / 4 ∧
    healClassModifier 1 = 1 / 2 ∧
    healThreatAmount 100 classPaladin 2 id = 50 ∧
    healThreatAmount 100 1 2 id = 100 ∧
    periodicThreatAmount 100 2 id = 100 ∧
    healThreatAmount 100 1 1 (fun t => t + 1) = 51 := by
  norm_num [spellDamageThreatAmount, healClassModifier,
    healThreatAmount, periodicThreatAmount, classPaladin]

/-- EXC-THR-13 (live side): the live assist deletes the
crate's zero-linking — at non-positive threat it returns
the table verbatim, creating nothing. -/
theorem liveAssistThreat_zero_no_link_exc13 {host : ThreatHost}
    (table : ManagerTable) (healer victim : Nat) {threat : Rat}
    (h : threat ≤ 0) (facts : ThreatSpell)
    (alive present : Nat -> Bool) :
    liveAssistThreat host table healer victim threat facts alive
        present = table := by
  simp [liveAssistThreat, h]

/-- Live assist gates: `NO_HELPFUL_THREAT` facts and a
dead healer or dead victim each return the table. -/
theorem liveAssistThreat_gate_pins {host : ThreatHost}
    (table : ManagerTable) (healer victim : Nat) (threat : Rat)
    {facts : ThreatSpell} (hfacts : facts.noHelpfulThreat = true)
    (alive present : Nat -> Bool) :
    liveAssistThreat host table healer victim threat facts alive
        present = table ∧
    liveAssistThreat host table healer victim threat
        { id := 7, schoolMask := 1, noThreat := false,
          noHelpfulThreat := false }
        (fun u => u != healer) present = table ∧
    liveAssistThreat host table healer victim threat
        { id := 7, schoolMask := 1, noThreat := false,
          noHelpfulThreat := false }
        (fun u => u != victim) present = table := by
  refine ⟨by simp [liveAssistThreat, hfacts], by simp [liveAssistThreat],
    by simp [liveAssistThreat]⟩

/-- Live assist divides over ALL scanned haters (no
single-target arm exists live): 100 over two haters
credits the healer 50 in each. A dead hater is skipped
for the add but still counted in the divisor, so the
living hater still gets only 50. -/
theorem liveAssistThreat_divides_pins :
    (lookupManager (liveAssistThreat idHost
        [(10, mgrOwn 10 none [refOf 99 5]),
         (11, mgrOwn 11 none [refOf 99 5])] 3 99 100
        { id := 7, schoolMask := 1, noThreat := false,
          noHelpfulThreat := false } (fun _ => true)
        (fun _ => true)) 10).map (fun m => getThreat m 3 true)
      = some 50 ∧
    (lookupManager (liveAssistThreat idHost
        [(10, mgrOwn 10 none [refOf 99 5]),
         (11, mgrOwn 11 none [refOf 99 5])] 3 99 100
        { id := 7, schoolMask := 1, noThreat := false,
          noHelpfulThreat := false } (fun u => u != 11)
        (fun _ => true)) 10).map (fun m => getThreat m 3 true)
      = some 50 ∧
    (lookupManager (liveAssistThreat idHost
        [(10, mgrOwn 10 none [refOf 99 5]),
         (11, mgrOwn 11 none [refOf 99 5])] 3 99 100
        { id := 7, schoolMask := 1, noThreat := false,
          noHelpfulThreat := false } (fun u => u != 11)
        (fun _ => true)) 11).map (fun m => findReference m 3)
      = some none ∧
    liveAssistThreat idHost [(10, mgrOwn 10 none [])] 3 99 100
        { id := 7, schoolMask := 1, noThreat := false,
          noHelpfulThreat := false } (fun _ => true)
        (fun _ => true) = [(10, mgrOwn 10 none [])] := by
  have hhaters :
      managersHolding
          [(10, mgrOwn 10 none [refOf 99 5]),
           (11, mgrOwn 11 none [refOf 99 5])] 99 = [10, 11] := by
    decide
  simp only [liveAssistThreat, hhaters]
  norm_num [liveAddThreatFull, ensureManager,
    lookupManager, updateManager, managersHolding, addThreat,
    addThreatDirectly, containerAddThreat, calcThreat,
    entryAddThreat, entryAddCore, getThreat, findReference,
    findRef, updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    setOnlineOfflineStateOf, removeFirstRef, mgrOwn, idHost,
    refOf, newHostileRef, emptyContainer]

/-- Total-threat capture keeps holder order and only
`MOD_TOTAL_THREAT` effects, as (caster, amount) pairs. -/
theorem totalThreatCapture_pin :
    totalThreatCapture
        [{ caster := 5, holderSpellId := 7, auraType := 103,
           miscMask := 0, amount := 30 },
         { caster := 6, holderSpellId := 7, auraType := 10,
           miscMask := 0, amount := 99 },
         { caster := 7, holderSpellId := 7, auraType := 103,
           miscMask := 0, amount := -10 }] =
      [(5, 30), (7, -10)] := by
  decide

/-- Total-threat fan-out gates: a non-player victim, a
dead victim, or a dead caster each return the table —
on the removal arm too. -/
theorem totalThreatAuraFanout_gate_pins {host : ThreatHost}
    (table : ManagerTable) (victim caster : Nat) (amount : Rat)
    (apply : Bool) (alive : Nat -> Bool) :
    totalThreatAuraFanout host table victim caster amount apply
        false alive = table ∧
    totalThreatAuraFanout host table victim caster amount apply
        true (fun u => u != victim) = table ∧
    totalThreatAuraFanout host table victim caster amount apply
        true (fun u => u != caster) = table := by
  refine ⟨by simp [totalThreatAuraFanout],
    by simp [totalThreatAuraFanout], by simp [totalThreatAuraFanout]⟩

/-- Total-threat lifecycle through the live scan: apply
only where no modifier is active, second apply inert,
remove restores the base threat. -/
theorem totalThreatAuraFanout_lifecycle_pin :
    (lookupManager (totalThreatAuraFanout idHost
        [(10, mgrOwn 10 none [refOf 99 50])] 99 5 30 true true
        (fun _ => true)) 10).map (fun m => getThreat m 99 true)
      = some 80 ∧
    (lookupManager (totalThreatAuraFanout idHost
        (totalThreatAuraFanout idHost
          [(10, mgrOwn 10 none [refOf 99 50])] 99 5 30 true true
          (fun _ => true)) 99 5 30 true true (fun _ => true)) 10
      ).map (fun m => getThreat m 99 true) = some 80 ∧
    (lookupManager (totalThreatAuraFanout idHost
        (totalThreatAuraFanout idHost
          [(10, mgrOwn 10 none [refOf 99 50])] 99 5 30 true true
          (fun _ => true)) 99 5 30 false true (fun _ => true)) 10
      ).map (fun m => getThreat m 99 true) = some 50 := by
  have hhaters :
      managersHolding [(10, mgrOwn 10 none [refOf 99 50])] 99 =
        [10] := by
    decide
  have step1 :
      totalThreatAuraFanout idHost
          [(10, mgrOwn 10 none [refOf 99 50])] 99 5 30 true true
          (fun _ => true) =
        [(10, { owner := 10, currentVictim := none,
                online := { entries := [trefOf 99 80 30],
                            dirty := true },
                offline := emptyContainer })] := by
    simp only [totalThreatAuraFanout, hhaters]
    norm_num [setTempModifierOf, updateManager, entryAddThreat,
      entryAddCore, findReference, findRef, updateLocatedRef,
      updateFirstRef, clampThreat, threatensOrder, hasRef,
      petOwnerToRegister, setDirty, mgrOwn, idHost, refOf, trefOf,
      newHostileRef, emptyContainer]
  have hhaters2 :
      managersHolding
          [(10, { owner := 10, currentVictim := none,
                  online := { entries := [trefOf 99 80 30],
                              dirty := true },
                  offline := emptyContainer })] 99 = [10] := by
    decide
  rw [step1]
  simp only [totalThreatAuraFanout, hhaters2]
  norm_num [setTempModifierOf, resetTempThreatOf, lookupManager,
    updateManager, entryAddThreat, entryAddCore, getThreat,
    findReference, findRef, updateLocatedRef, updateFirstRef,
    clampThreat, threatensOrder, hasRef, petOwnerToRegister,
    setDirty, mgrOwn, idHost, refOf, trefOf, newHostileRef,
    emptyContainer]

/-- The captured-effects step is a fold of single
fan-outs: empty does nothing, one capture applies once. -/
theorem totalThreatEffectsStep_pins (host : ThreatHost)
    (table : ManagerTable) (victim : Nat) (apply isPlayer : Bool)
    (alive : Nat -> Bool) :
    totalThreatEffectsStep host table victim [] apply isPlayer
        alive = table ∧
    (lookupManager (totalThreatEffectsStep idHost
        [(10, mgrOwn 10 none [refOf 99 50])] 99 [(5, 30)] true true
        (fun _ => true)) 10).map (fun m => getThreat m 99 true)
      = some 80 := by
  refine ⟨rfl, ?_⟩
  have hhaters :
      managersHolding [(10, mgrOwn 10 none [refOf 99 50])] 99 =
        [10] := by
    decide
  have hstep :
      totalThreatEffectsStep idHost
          [(10, mgrOwn 10 none [refOf 99 50])] 99 [(5, 30)] true
          true (fun _ => true) =
        totalThreatAuraFanout idHost
          [(10, mgrOwn 10 none [refOf 99 50])] 99 5 30 true true
          (fun _ => true) := rfl
  rw [hstep]
  simp only [totalThreatAuraFanout, hhaters]
  norm_num [setTempModifierOf, lookupManager,
    updateManager, entryAddThreat, entryAddCore, getThreat,
    findReference, findRef, updateLocatedRef, updateFirstRef,
    clampThreat, threatensOrder, hasRef, petOwnerToRegister,
    setDirty, mgrOwn, idHost, refOf, newHostileRef, emptyContainer]

/-- Bonus-threat amount: no row and an all-zero row give
no amount; otherwise flat plus AP coefficient, then the
spell-mod, once. -/
theorem bonusThreatAmount_pins :
    bonusThreatAmount none 30 id = none ∧
    bonusThreatAmount
        (some { threat := 0, apBonus := 0, multiplier := 3 }) 30 id
      = none ∧
    bonusThreatAmount
        (some { threat := 10, apBonus := 2, multiplier := 3 }) 30 id
      = some 70 ∧
    bonusThreatAmount
        (some { threat := 10, apBonus := 2, multiplier := 3 }) 30
        (fun t => t * 2) = some 140 := by
  norm_num [bonusThreatAmount]

/-- Bonus-threat fan-out gates: no amount, a zero
amount, and a dead caster are each exact no-ops. -/
theorem handleThreatSpellsStep_gate_pins {host : ThreatHost}
    (table : ManagerTable) (caster : Nat) (facts : ThreatSpell)
    (positive : Bool) (victims : List Nat)
    (alive creature present : Nat -> Bool) :
    handleThreatSpellsStep host table caster none facts positive
        victims alive creature present = table ∧
    handleThreatSpellsStep host table caster (some 0) facts
        positive victims alive creature present = table ∧
    handleThreatSpellsStep host table caster (some 40) facts
        positive victims (fun u => u != caster) creature present
      = table := by
  refine ⟨rfl, by simp [handleThreatSpellsStep],
    by simp [handleThreatSpellsStep]⟩

/-- Bonus-threat arms. EXC-THR-14 is named here: the
`positive` input is Rust's whole-spell predicate; given
it, positive spells assist each living victim and
negative spells add the caster to each living creature
victim's own table. -/
theorem handleThreatSpellsStep_arm_pins_exc14 :
    (lookupManager (handleThreatSpellsStep idHost
        [(20, mgrOwn 20 none [])] 3 (some 40)
        { id := 7, schoolMask := 1, noThreat := false,
          noHelpfulThreat := false } false [20] (fun _ => true)
        (fun _ => true) (fun _ => true)) 20
      ).map (fun m => getThreat m 3 true) = some 40 ∧
    (lookupManager (handleThreatSpellsStep idHost
        [(10, mgrOwn 10 none [refOf 99 5])] 3 (some 40)
        { id := 7, schoolMask := 1, noThreat := false,
          noHelpfulThreat := false } true [99] (fun _ => true)
        (fun _ => true) (fun _ => true)) 10
      ).map (fun m => getThreat m 3 true) = some 40 := by
  have hhaters :
      managersHolding [(10, mgrOwn 10 none [refOf 99 5])] 99 =
        [10] := by
    decide
  have hneg :
      handleThreatSpellsStep idHost [(20, mgrOwn 20 none [])] 3
          (some 40)
          { id := 7, schoolMask := 1, noThreat := false,
            noHelpfulThreat := false } false [20] (fun _ => true)
          (fun _ => true) (fun _ => true) =
        liveAddThreatFull idHost [(20, mgrOwn 20 none [])] 20 3 40
          false 1
          { id := 7, schoolMask := 1, noThreat := false,
            noHelpfulThreat := false } false true := rfl
  have hpos :
      handleThreatSpellsStep idHost
          [(10, mgrOwn 10 none [refOf 99 5])] 3 (some 40)
          { id := 7, schoolMask := 1, noThreat := false,
            noHelpfulThreat := false } true [99] (fun _ => true)
          (fun _ => true) (fun _ => true) =
        liveAssistThreat idHost
          [(10, mgrOwn 10 none [refOf 99 5])] 3 99 40
          { id := 7, schoolMask := 1, noThreat := false,
            noHelpfulThreat := false } (fun _ => true)
          (fun _ => true) := rfl
  rw [hneg, hpos]
  simp only [liveAssistThreat, hhaters]
  norm_num [liveAddThreatFull, ensureManager, lookupManager,
    updateManager, addThreat, addThreatDirectly,
    containerAddThreat, calcThreat, entryAddThreat, entryAddCore,
    getThreat, findReference, findRef, updateLocatedRef,
    updateFirstRef, clampThreat, threatensOrder, hasRef,
    petOwnerToRegister, setDirty, setOnlineOfflineStateOf,
    removeFirstRef, mgrOwn, idHost, refOf, newHostileRef,
    emptyContainer]

/-- The flat threat effect goes through the simple add
on living creature victims from living casters only.
EXC-THR-9 is named here: no spell facts are forwarded on
this path. -/
theorem effectThreatStep_pins_exc9 {host : ThreatHost}
    (table : ManagerTable) (victim caster : Nat) (value : Rat)
    (present : Bool) :
    effectThreatStep host table victim caster value false true true
          present
        = table ∧
    effectThreatStep host table victim caster value true true true
          present =
      liveAddThreat host table victim caster value present := by
  exact ⟨by simp [effectThreatStep, AzerothSpec.ExecuteGate.threatGate],
    by simp [effectThreatStep, AzerothSpec.ExecuteGate.threatGate]⟩

/-- The flat threat effect skips dead victims and dead
casters (JEF-564 gates, C++ `SpellEffects.cpp:3403`). -/
theorem effectThreatStep_dead_arms {host : ThreatHost}
    (table : ManagerTable) (victim caster : Nat) (value : Rat)
    (present : Bool) :
    effectThreatStep host table victim caster value true false true
          present
        = table ∧
    effectThreatStep host table victim caster value true true false
          present
        = table := by
  exact ⟨by simp [effectThreatStep, AzerothSpec.ExecuteGate.threatGate],
    by simp [effectThreatStep, AzerothSpec.ExecuteGate.threatGate]⟩

/-- Evade wipe is a fresh table (dirty reset included,
unlike `clearReferences`), and the battleground purge
removes one player from every table while keeping the
rest. -/
theorem evade_and_bg_purge_pins (owner : Nat) :
    evadeThreatWipe owner = newManager owner ∧
    (evadeThreatWipe owner).online.dirty = false ∧
    (lookupManager (bgPurgePlayerThreat
        [(10, mgrOwn 10 none [refOf 99 50, refOf 3 10]),
         (11, mgrOwn 11 none [refOf 99 50])] 99) 10
      ).map (fun m => m.online.entries.map HostileRef.target)
      = some [3] ∧
    (bgPurgePlayerThreat
        [(10, mgrOwn 10 none [refOf 99 50]),
         (11, mgrOwn 11 none [refOf 99 50])] 99).length = 2 := by
  refine ⟨rfl, rfl, ?_, by decide⟩
  norm_num [bgPurgePlayerThreat, removeReference, lookupManager,
    findReference, findRef, setDirty, removeFirstRef, mgrOwn,
    refOf, newHostileRef, emptyContainer]

/-- Dropping an owner removes its lookup entirely:
no shadowed duplicate survives the `ai.remove` shape. -/
theorem dropManager_lookup_none (table : ManagerTable)
    (victim : Nat) :
    lookupManager (dropManager table victim) victim = none := by
  have hfind :
      ∀ l : List (Nat × Manager),
        List.find? (fun _ : Nat × Manager => false) l = none := by
    intro l
    induction l with
    | nil => rfl
    | cons _ _ ih2 => exact ih2
  induction table with
  | nil => rfl
  | cons row rest _ih =>
    by_cases h : row.1 = victim
    · simp [dropManager, lookupManager, h, hfind rest]
    · simp [dropManager, lookupManager, h, hfind rest]

/-- Dropping an owner no row carries changes nothing
(the non-owner kill shape: every player victim). -/
theorem dropManager_of_missing {table : ManagerTable}
    {victim : Nat}
    (h : ∀ row ∈ table, row.1 ≠ victim) :
    dropManager table victim = table := by
  unfold dropManager
  rw [List.filter_eq_self]
  intro row hmem
  simp [h row hmem]

/-- P-THR-25 (kill_unit tables; EXC-THR-2, closed by
JEF-389): the kill step is exactly the owner drop plus
the survivor purge. The composed `MOD_TOTAL_THREAT`
removal fan-outs contribute nothing because they see
the victim dead (P-THR-20 living-player gate), whatever
the victim carried and whoever cast it. Pinned, never
smoothed. -/
theorem killUnitThreatStep_eq_drop_purge (host : ThreatHost)
    (table : ManagerTable) (victim : Nat)
    (effects : List HolderEffect) (isPlayer : Bool)
    (alive : Nat -> Bool) :
    killUnitThreatStep host table victim effects isPlayer alive =
      ((dropManager table victim).map fun row =>
        (row.1, removeReference row.2 victim)) := by
  have hstep :
      ∀ (t : ManagerTable) (cap : List (Nat × Rat)),
        totalThreatEffectsStep host t victim cap false isPlayer
          (fun u => if u = victim then false else alive u) = t := by
    intro t cap
    induction cap generalizing t with
    | nil => rfl
    | cons row rest ih =>
      have hfan :
          totalThreatAuraFanout host t victim row.1 row.2 false
            isPlayer
            (fun u => if u = victim then false else alive u) = t := by
        simp [totalThreatAuraFanout]
      have hcons :
          totalThreatEffectsStep host t victim (row :: rest) false
              isPlayer
              (fun u => if u = victim then false else alive u) =
            totalThreatEffectsStep host
              (totalThreatAuraFanout host t victim row.1 row.2 false
                isPlayer
                (fun u => if u = victim then false else alive u))
              victim rest false isPlayer
              (fun u => if u = victim then false else alive u) := rfl
      rw [hcons, hfan]
      exact ih t
  unfold killUnitThreatStep
  exact hstep _ _

/-- P-THR-25 pins (EXC-THR-2, closed by JEF-389):
killing an owner drops its whole table while the
survivor's row for the victim is REMOVED (entries empty,
not zeroed); killing a non-owner removes its rows from
survivors — no longer the identity — even with a live
total-threat capture and an active temp modifier (no
reset runs: the fan-out is dead-gated, and the row is
gone with its temp). -/
theorem killUnitThreatStep_pins :
    lookupManager (killUnitThreatStep idHost
        [(10, mgrOwn 10 none [refOf 0 30]),
         (11, mgrOwn 11 none [refOf 10 20])] 10 [] false
        (fun _ => true)) 10 = none ∧
    lookupManager (killUnitThreatStep idHost
        [(10, mgrOwn 10 none [refOf 0 30]),
         (11, mgrOwn 11 none [refOf 10 20])] 10 [] false
        (fun _ => true)) 11 = some (mgrOwn 11 none []) ∧
    killUnitThreatStep idHost
        [(10, mgrOwn 10 none [trefOf 0 10 (-20)])] 0
        [{ caster := 1, holderSpellId := 9010,
           auraType := auraModTotalThreat, miscMask := 0,
           amount := -20 }] true (fun _ => true) =
      [(10, mgrOwn 10 none [])] := by
  simp only [killUnitThreatStep_eq_drop_purge]
  refine ⟨by decide, by decide, by decide⟩

/-- ARM D: with no casters the head is inert — live selection
is exactly the crate selection through the production host. -/
theorem liveSelectVictim_of_no_casters (host : ThreatHost)
    (m : Manager) (targetable : Nat -> Bool) :
    liveSelectVictim host m targetable [] =
      getHostileTarget host m := rfl

/-- ARM D: the first targetable caster wins newest-first with the
manager untouched (no current-victim write on the taunt path);
with no live caster the threat selection runs as before. -/
theorem liveSelectVictim_head_pins (host : ThreatHost)
    (m : Manager) :
    liveSelectVictim host m (fun _ => true) [3, 4] = (m, some 3) ∧
    liveSelectVictim host m (fun _ => false) [3, 4] =
      getHostileTarget host m := by
  exact ⟨by simp [liveSelectVictim], by simp [liveSelectVictim]⟩

/-- ARM D: an untargetable newest caster is skipped for the next
live one, and the winning table is the input table (skip reasons —
dead, flagged, GM — all fold into the `targetable` input,
cross-checked live-side). -/
theorem liveSelectVictim_skip_pin :
    (liveSelectVictim idHost (mgrOf none [refOf 3 50, refOf 4 60])
        (fun u => u = 4) [3, 4]).2 = some 4 ∧
    (liveSelectVictim idHost (mgrOf none [refOf 3 50, refOf 4 60])
        (fun u => u = 4) [3, 4]).1 =
      mgrOf none [refOf 3 50, refOf 4 60] := by
  norm_num [liveSelectVictim, mgrOf, refOf, newHostileRef,
    emptyContainer]

/-- ARM D: a live taunter preempts the dead-front abort (order: head
before scan), while the same table with no casters still aborts. -/
theorem liveSelectVictim_preempts_abort :
    (liveSelectVictim (liveThreatHost liveInp)
        (mgrOf none [refOf 9 200, refOf 3 50])
        (fun _ => true) [7]).2 = some 7 ∧
    (liveSelectVictim (liveThreatHost liveInp)
        (mgrOf none [refOf 9 200, refOf 3 50])
        (fun _ => true) []).2 = none := by
  norm_num [liveSelectVictim, getHostileTarget, managerUpdate,
    containerUpdate, sortDescending, insertDescending,
    selectNextVictim, scanEntries, liveThreatHost, liveInp,
    referenceByTarget, findRef, mgrOf, refOf, newHostileRef,
    meleeSwitchFactor, rangedSwitchFactor, emptyContainer]

/-- Taunt casters are re-derived newest-first from
holders carrying a taunt aura — the only taunt-caster
list Rust has (EXC-THR-3). -/
theorem tauntAuraCasters_pin :
    tauntAuraCasters
        [(5, [auraModTaunt]), (6, [auraModThreat]),
         (7, [auraModThreat, auraModTaunt]), (8, [])] = [7, 5] ∧
    tauntAuraCasters [] = [] := by
  exact ⟨by decide, by decide⟩

/-- ARM E: a selected victim never evades — the manager
and the false flag pass through whatever the hold bit. -/
theorem callerEvadeStep_of_some (m : Manager) (v : Nat)
    (held : Bool) :
    callerEvadeStep m (some v) held = (m, false) := by
  simp [callerEvadeStep]

/-- ARM E: none-selection with a held taunt keeps combat —
the manager passes through, no evade. -/
theorem callerEvadeStep_none_held (m : Manager) :
    callerEvadeStep m none true = (m, false) := by
  simp [callerEvadeStep]

/-- ARM E: none-selection without a held taunt evades —
the table is the fresh wipe. -/
theorem callerEvadeStep_none_unheld (m : Manager) :
    callerEvadeStep m none false =
      (evadeThreatWipe m.owner, true) := by
  simp [callerEvadeStep]

/-- ARM E wipe shape: the evaded table is fresh for the
same owner (victim none, rows empty, dirty clean). -/
theorem callerEvadeStep_unheld_fresh (m : Manager) :
    (callerEvadeStep m none false).1 =
      newManager m.owner := by
  simp [callerEvadeStep, evadeThreatWipe]

/-- C'Thun fixate head (P-THR-24): no casters, no pick;
the first targetable in-reach caster wins with the
table untouched. -/
theorem cthunTauntHead_basic_pins (host : ThreatHost)
    (m : Manager) (targetable reach : Nat -> Bool) :
    cthunTauntHead host m targetable reach [] = (m, none) ∧
    cthunTauntHead host m (fun _ => true) (fun _ => true) [3, 4] =
      (m, some 3) := by
  exact ⟨rfl, by simp [cthunTauntHead]⟩

/-- Skipped C'Thun casters lose all threat through the
exact -100 arm (rows kept at zero) until one wins; if
none wins, every caster is zeroed and the pick is none.
Skip reasons are targetability and melee reach alike. -/
theorem cthunTauntHead_skip_zeroes_pins :
    (cthunTauntHead idHost (mgrOf none [refOf 3 50, refOf 4 60])
        (fun u => u = 4) (fun _ => true) [3, 4]).2 = some 4 ∧
    getThreat (cthunTauntHead idHost
        (mgrOf none [refOf 3 50, refOf 4 60])
        (fun u => u = 4) (fun _ => true) [3, 4]).1 3 true = 0 ∧
    getThreat (cthunTauntHead idHost
        (mgrOf none [refOf 3 50, refOf 4 60])
        (fun u => u = 4) (fun _ => true) [3, 4]).1 4 true = 60 ∧
    hasRef (cthunTauntHead idHost
        (mgrOf none [refOf 3 50, refOf 4 60])
        (fun u => u = 4) (fun _ => true) [3, 4]
        ).1.online.entries 3 = true ∧
    (cthunTauntHead idHost (mgrOf none [refOf 3 50, refOf 4 60])
        (fun _ => true) (fun u => u = 4) [3, 4]).2 = some 4 ∧
    (cthunTauntHead idHost (mgrOf none [refOf 3 50, refOf 4 60])
        (fun _ => false) (fun _ => true) [3, 4]).2 = none ∧
    getThreat (cthunTauntHead idHost
        (mgrOf none [refOf 3 50, refOf 4 60])
        (fun _ => false) (fun _ => true) [3, 4]).1 4 true = 0 := by
  norm_num [cthunTauntHead, modifyThreatPercent,
    addThreatPercentTo, percentDelta, entryAddThreat,
    entryAddCore, getThreat, findReference, findRef,
    updateLocatedRef, updateFirstRef, clampThreat,
    threatensOrder, hasRef, petOwnerToRegister, setDirty,
    mgrOf, idHost, refOf, newHostileRef, emptyContainer]

end AzerothSpec.Threat
