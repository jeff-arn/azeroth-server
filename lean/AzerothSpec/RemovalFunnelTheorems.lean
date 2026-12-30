import Mathlib.Tactic
import AzerothSpec.RemovalFunnel
import AzerothSpec.StackGateTheorems

/-!
Aura removal funnel theorems (aura seam JEF-325, slice JEF-347) —
proven properties of the model in `AzerothSpec.RemovalFunnel`
(reqs P-AUR-11..P-AUR-13, P-AUR-16, and the CD-9 coupling in
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the model
is established by the following golden-trace slice, not by extra
assumptions in this file. The audit for every theorem below lives
in `AzerothSpec.AuraStackAxiomAudit` (`#print axioms`).

Named exceptions `EXC-AUR-19..22, 24..26` stay named at their
model definitions and are never closed here. Where a theorem
pins one — the mode-blind holder result (EXC-AUR-22),
stack-narrowed dispel (EXC-AUR-21), the save-filter heuristic
standing in for single-target tracking (EXC-AUR-25) — it
asserts the modeled Rust side only and says so.
-/
namespace AzerothSpec.RemovalFunnel

open AzerothSpec.StackGate

/-- Fixture: the CD-9 fade test that fires only for spell 100. -/
def onEvent100 : Nat → Bool := fun s => s = 100

/-- Fixture: no spell is cooldown-on-event. -/
def noEvent : Nat → Bool := fun _ => false

/-- Fixture: every spell is cooldown-on-event. -/
def allEvent : Nat → Bool := fun _ => true

/-- Fixture builder: a held aura carrying two present effects
(the whole-holder removal target). -/
def mkHeld2 (spell caster : Nat) : Held where
  base := ⟨spell, caster, 500, 1000,
    [some ⟨Aura.auraPeriodicDamage, 10, 0, 100, 100, 0⟩,
     some ⟨Aura.auraPeriodicHeal, 5, 0, 200, 200, 0⟩]⟩
  slot := 0
  positive := true
  cancelable := true
  stack := 1
  affected := true
  score := 0
  applyTime := 0

/-! ## Modes, the CD-9 test, and the funnel core -/

/-- The cooldown-on-event attribute bit. -/
theorem attrCooldownOnEvent_eq : attrCooldownOnEvent = 0x02000000 :=
  rfl

/-- Mode codes are the C++ `AuraRemoveMode` ordinals
(`UnitDefines.h:313-325`, JEF-538/EXC-AUR-22 mapping pin). -/
theorem modeCode_pins :
    modeCode .default = 0 ∧ modeCode .stack = 1 ∧
      modeCode .cancel = 2 ∧ modeCode .dispel = 3 ∧
      modeCode .death = 4 ∧ modeCode .delete = 5 ∧
      modeCode .shieldBreak = 6 ∧ modeCode .expire = 7 ∧
      modeCode .channel = 8 ∧ modeCode .range = 9 ∧
      modeCode .group = 10 := by
  decide

/-- Mode codes name one mode each. -/
theorem modeCode_injective : Function.Injective modeCode := by
  intro a b h
  cases a <;> cases b <;> simp_all [modeCode]

/-- The CD-9 fade test needs the spell in the store with the
bit set. -/
theorem cooldownOnEventOf_pins :
    cooldownOnEventOf
        [{ buffR1 with attributes := attrCooldownOnEvent }] 100 =
      true ∧
    cooldownOnEventOf [buffR1] 100 = false ∧
    cooldownOnEventOf
        [{ buffR1 with attributes := attrCooldownOnEvent }] 999 =
      false ∧
    cooldownOnEventOf [] 100 = false := by
  decide

/-- CD-9 conversions are exactly the removed on-event holders,
as `(caster, spell)` pairs in removal order. -/
theorem eventConversions_mem {rem : List Held}
    {onEvent : Nat → Bool} {q : Nat × Nat} :
    q ∈ eventConversions rem onEvent ↔
      ∃ h ∈ rem, onEvent h.base.spellId = true ∧
        q = (h.base.caster, h.base.spellId) := by
  simp only [eventConversions, List.mem_filterMap]
  constructor
  · rintro ⟨h, hm, hh⟩
    by_cases hoe : onEvent h.base.spellId = true
    · rw [hoe] at hh
      simp only [reduceIte, Option.some.injEq] at hh
      exact ⟨h, hm, hoe, hh.symm⟩
    · have hof : onEvent h.base.spellId = false := by
        cases h2 : onEvent h.base.spellId with
        | false => rfl
        | true => exact absurd h2 hoe
      rw [hof] at hh
      simp at hh
  · rintro ⟨h, hm, hoe, rfl⟩
    exact ⟨h, hm, by rw [hoe]; rfl⟩

/-- With no on-event spells, no removal converts anything. -/
theorem eventConversions_of_none {rem : List Held}
    {onEvent : Nat → Bool}
    (h : ∀ s, onEvent s = false) :
    eventConversions rem onEvent = [] := by
  simp [eventConversions, h]

/-- With every spell on-event, conversions are the removed
pairs in order. -/
theorem eventConversions_of_all (rem : List Held) :
    eventConversions rem allEvent =
      rem.map (fun h => (h.base.caster, h.base.spellId)) := by
  simp [eventConversions, allEvent]

/-- Never more conversions than removed holders. -/
theorem eventConversions_length_le (rem : List Held)
    (onEvent : Nat → Bool) :
    (eventConversions rem onEvent).length ≤ rem.length :=
  List.length_filterMap_le _ _

/-- Conversion order pin: fades fire in removal order, skipping
non-event holders. -/
theorem eventConversions_pin :
    eventConversions [mkHeld 100 7, mkHeld 101 8, mkHeld 100 9]
        onEvent100 = [(7, 100), (9, 100)] := by
  decide

/-- The funnel core records mode, survivors, and removed as
given, and derives conversions from the removed list — the
single CD-9 point of the model. -/
theorem removeCore_fields (m : RemoveMode) (onEvent : Nat → Bool)
    (s : List Held × List Held) :
    (removeCore m onEvent s).mode = m ∧
      (removeCore m onEvent s).survivors = s.1 ∧
      (removeCore m onEvent s).removed = s.2 ∧
      (removeCore m onEvent s).conversions =
        eventConversions s.2 onEvent :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- EXC-AUR-22 observable (modeled Rust side): the mode changes
nothing about survivors, removed holders, or CD-9 conversions —
it is recorded for the script seams only. -/
theorem removeCore_mode_blind (m1 m2 : RemoveMode)
    (onEvent : Nat → Bool) (s : List Held × List Held) :
    (removeCore m1 onEvent s).survivors =
        (removeCore m2 onEvent s).survivors ∧
      (removeCore m1 onEvent s).removed =
        (removeCore m2 onEvent s).removed ∧
      (removeCore m1 onEvent s).conversions =
        (removeCore m2 onEvent s).conversions :=
  ⟨rfl, rfl, rfl⟩

/-! ## Enumerate plumbing for index removals -/

/-- The holder list of an enumeration is the list itself. -/
theorem enumerate_go_snd (i : Nat) (xs : List α) :
    (Aura.enumerate.go i xs).map Prod.snd = xs := by
  induction xs generalizing i with
  | nil => rfl
  | cons x xs ih => simp [Aura.enumerate.go, ih]

/-- See `enumerate_go_snd`. -/
theorem enumerate_snd (xs : List α) :
    (Aura.enumerate xs).map Prod.snd = xs :=
  enumerate_go_snd 0 xs

/-- Membership in a started enumeration: index `k` names
`xs[k - j]` exactly. -/
theorem enumerate_go_mem_iff {j k : Nat} {x : α} {xs : List α} :
    (k, x) ∈ Aura.enumerate.go j xs ↔
      j ≤ k ∧ xs[k - j]? = some x := by
  induction xs generalizing j with
  | nil => simp [Aura.enumerate.go]
  | cons y ys ih =>
      simp only [Aura.enumerate.go, List.mem_cons, ih]
      constructor
      · intro h
        cases h with
        | inl h =>
            injection h with h1 h2
            subst h1
            subst h2
            simp
        | inr h =>
            obtain ⟨h1, h2⟩ := h
            have hkj : k - j = (k - (j + 1)) + 1 := by omega
            refine ⟨by omega, ?_⟩
            rw [hkj]
            simpa using h2
      · intro h
        obtain ⟨h1, h2⟩ := h
        by_cases hkj : k = j
        · subst hkj
          simp at h2
          exact Or.inl (Prod.ext rfl h2.symm)
        · right
          have hkj2 : k - j = (k - (j + 1)) + 1 := by omega
          refine ⟨by omega, ?_⟩
          rw [hkj2] at h2
          simpa using h2

/-- Membership in `enumerate`: index `i` names `xs[i]`. -/
theorem enumerate_mem_iff {i : Nat} {x : α} {xs : List α} :
    (i, x) ∈ Aura.enumerate xs ↔ xs[i]? = some x := by
  constructor
  · intro h
    have h2 := (enumerate_go_mem_iff (j := 0) (k := i) (x := x)
      (xs := xs)).mp h
    simpa using h2.2
  · intro h
    apply (enumerate_go_mem_iff (j := 0) (k := i) (x := x)
      (xs := xs)).mpr
    exact ⟨Nat.zero_le _, by simpa using h⟩

/-- Keeping every enumerated holder except index `i` is the
take/drop split at `i`. -/
theorem enumerate_go_filterMap_ne (j i : Nat) (xs : List α) :
    (Aura.enumerate.go j xs).filterMap
        (fun p => if p.1 = i then none else some p.2) =
      if i < j then xs else xs.take (i - j) ++ xs.drop (i - j + 1) := by
  induction xs generalizing j with
  | nil => simp [Aura.enumerate.go]
  | cons y ys ih =>
      by_cases hlt : i < j
      · have hne : j ≠ i := by omega
        simp [Aura.enumerate.go, hne, hlt,
          show i < j + 1 by omega, ih]
      · by_cases heq : j = i
        · simp [Aura.enumerate.go, heq, ih]
        · have h1 : i - j = (i - (j + 1)) + 1 := by omega
          simp only [Aura.enumerate.go, List.filterMap_cons]
          rw [ite_eq_right heq]
          simp only [ih]
          by_cases hlt2 : i < j + 1
          · omega
          · rw [ite_eq_right hlt, ite_eq_right hlt2, h1]
            simp

/-- Keeping only enumerated index `i` is the singleton (or
empty) lookup. -/
theorem enumerate_go_filterMap_eq (j i : Nat) (xs : List α) :
    (Aura.enumerate.go j xs).filterMap
        (fun p => if p.1 = i then some p.2 else none) =
      if i < j then [] else (xs[i - j]?).toList := by
  induction xs generalizing j with
  | nil => simp [Aura.enumerate.go]
  | cons y ys ih =>
      by_cases hlt : i < j
      · have hne : j ≠ i := by omega
        simp [Aura.enumerate.go, hne, hlt,
          show i < j + 1 by omega, ih]
      · by_cases heq : j = i
        · simp [Aura.enumerate.go, heq, ih]
        · have h1 : i - j = (i - (j + 1)) + 1 := by omega
          simp only [Aura.enumerate.go, List.filterMap_cons]
          rw [ite_eq_right heq]
          simp only [ih]
          by_cases hlt2 : i < j + 1
          · omega
          · rw [ite_eq_right hlt, ite_eq_right hlt2, h1]
            simp

/-! ## P-AUR-13 single-index funnel (`removeAtMode`) -/

/-- Funnel survivors at one index: everything before and after
it, order kept. -/
theorem removeAtMode_survivors (hs : List Held) (i : Nat)
    (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeAtMode hs i m onEvent).survivors =
      hs.take i ++ hs.drop (i + 1) := by
  have h := enumerate_go_filterMap_ne (α := Held) 0 i hs
  rw [ite_eq_right (show ¬ i < 0 by omega), Nat.sub_zero] at h
  exact h

/-- Funnel removed at one index: that holder alone, or nothing
past the end. -/
theorem removeAtMode_removed (hs : List Held) (i : Nat)
    (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeAtMode hs i m onEvent).removed = (hs[i]?).toList := by
  have h := enumerate_go_filterMap_eq (α := Held) 0 i hs
  rw [ite_eq_right (show ¬ i < 0 by omega), Nat.sub_zero] at h
  exact h

/-- The funnel records the mode it ran under. -/
theorem removeAtMode_mode (hs : List Held) (i : Nat)
    (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeAtMode hs i m onEvent).mode = m := rfl

/-- CD-9 at the funnel: conversions are the fades of the one
removed holder. -/
theorem removeAtMode_conversions (hs : List Held) (i : Nat)
    (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeAtMode hs i m onEvent).conversions =
      eventConversions (removeAtMode hs i m onEvent).removed
        onEvent := rfl

/-- Out-of-range indices remove nothing: everyone survives, no
conversions fire. -/
theorem removeAtMode_out_of_range {hs : List Held} {i : Nat}
    (m : RemoveMode) (onEvent : Nat → Bool) (h : hs.length ≤ i) :
    (removeAtMode hs i m onEvent).survivors = hs ∧
      (removeAtMode hs i m onEvent).removed = [] ∧
      (removeAtMode hs i m onEvent).conversions = [] := by
  have hnone : hs[i]? = none := List.getElem?_eq_none_iff.mpr h
  refine ⟨?_, ?_, ?_⟩
  · rw [removeAtMode_survivors, List.take_of_length_le h,
      List.drop_of_length_le (by omega : hs.length ≤ i + 1)]
    simp
  · rw [removeAtMode_removed, hnone]
    rfl
  · rw [removeAtMode_conversions, removeAtMode_removed, hnone]
    rfl

/-- In-range: exactly one holder is removed and the survivor
count drops by one. -/
theorem removeAtMode_in_range {hs : List Held} {i : Nat}
    (m : RemoveMode) (onEvent : Nat → Bool) (h : i < hs.length) :
    (removeAtMode hs i m onEvent).removed.length = 1 ∧
      (removeAtMode hs i m onEvent).survivors.length =
        hs.length - 1 := by
  obtain ⟨x, hx⟩ : ∃ x, hs[i]? = some x :=
    ⟨hs[i]'h, List.getElem?_eq_getElem h⟩
  refine ⟨?_, ?_⟩
  · rw [removeAtMode_removed, hx]
    rfl
  · rw [removeAtMode_survivors, List.length_append,
      List.length_take, List.length_drop]
    omega

/-- The removed holder at an in-range index is that index's
holder. -/
theorem removeAtMode_removed_get {hs : List Held} {i : Nat}
    (m : RemoveMode) (onEvent : Nat → Bool) (h : i < hs.length) :
    (removeAtMode hs i m onEvent).removed = [hs[i]'h] := by
  rw [removeAtMode_removed, List.getElem?_eq_getElem h]
  rfl

/-- EXC-AUR-22 at the funnel: every mode removes identically. -/
theorem removeAtMode_mode_blind (hs : List Held) (i : Nat)
    (m1 m2 : RemoveMode) (onEvent : Nat → Bool) :
    (removeAtMode hs i m1 onEvent).survivors =
        (removeAtMode hs i m2 onEvent).survivors ∧
      (removeAtMode hs i m1 onEvent).removed =
        (removeAtMode hs i m2 onEvent).removed ∧
      (removeAtMode hs i m1 onEvent).conversions =
        (removeAtMode hs i m2 onEvent).conversions :=
  ⟨rfl, rfl, rfl⟩

/-- `removeAt` is the funnel at Default (EXC-AUR-22: every
displacement and strip makes this call). -/
theorem removeAt_eq (hs : List Held) (i : Nat)
    (onEvent : Nat → Bool) :
    removeAt hs i onEvent = removeAtMode hs i .default onEvent :=
  rfl

/-- Funnel pins: head, middle, and past-the-end removals, with
the CD-9 fade of the removed on-event holder. -/
theorem removeAtMode_pins :
    removeAtMode [mkHeld 100 7, mkHeld 101 8, mkHeld 102 9] 0
        .expire onEvent100 =
      { mode := .expire
        survivors := [mkHeld 101 8, mkHeld 102 9]
        removed := [mkHeld 100 7]
        conversions := [(7, 100)] } ∧
    removeAtMode [mkHeld 100 7, mkHeld 101 8, mkHeld 102 9] 1
        .dispel onEvent100 =
      { mode := .dispel
        survivors := [mkHeld 100 7, mkHeld 102 9]
        removed := [mkHeld 101 8]
        conversions := [] } ∧
    removeAtMode [mkHeld 100 7] 5 .default onEvent100 =
      { mode := .default
        survivors := [mkHeld 100 7]
        removed := []
        conversions := [] } := by
  decide

/-! ## Index-set sweeps (`removeByIndices`) -/

/-- A filter that keeps everything is a map. -/
theorem filterMap_some_eq_map {f : α → β} (l : List α) :
    l.filterMap (fun a => some (f a)) = l.map f := by
  induction l with
  | nil => rfl
  | cons a as ih => simp [ih]

/-- Sweep survivors, as a filter over holder indices. -/
theorem removeByIndices_survivors (hs : List Held)
    (indices : List Nat) (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeByIndices hs indices m onEvent).survivors =
      (Aura.enumerate hs).filterMap (fun p =>
        if indices.contains p.1 then none else some p.2) := rfl

/-- Sweep removals run over the indices in descending order. -/
theorem removeByIndices_removed (hs : List Held)
    (indices : List Nat) (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeByIndices hs indices m onEvent).removed =
      (indices.mergeSort (fun a b => b ≤ a)).filterMap
        (fun i => hs[i]?) := rfl

/-- The sweep records its mode; conversions follow its removed
list (CD-9 through `removeCore`). -/
theorem removeByIndices_mode_conversions (hs : List Held)
    (indices : List Nat) (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeByIndices hs indices m onEvent).mode = m ∧
      (removeByIndices hs indices m onEvent).conversions =
        eventConversions
          (removeByIndices hs indices m onEvent).removed onEvent :=
  ⟨rfl, rfl⟩

/-- Sweep survivors are exactly the holders at unlisted
indices. -/
theorem removeByIndices_survivor_mem {hs : List Held}
    {indices : List Nat} {m : RemoveMode} {onEvent : Nat → Bool}
    {h : Held} :
    h ∈ (removeByIndices hs indices m onEvent).survivors ↔
      ∃ i, hs[i]? = some h ∧ i ∉ indices := by
  rw [removeByIndices_survivors, List.mem_filterMap]
  constructor
  · rintro ⟨p, hp, hh⟩
    rw [enumerate_mem_iff] at hp
    cases hc : indices.contains p.1 with
    | true => rw [hc] at hh; simp at hh
    | false =>
        have hpi : p.2 = h := by
          rw [hc] at hh
          exact Option.some.inj hh
        refine ⟨p.1, ?_, ?_⟩
        · rwa [hpi] at hp
        · intro hmem
          have hct := List.contains_iff_mem.mpr hmem
          rw [hc] at hct
          cases hct
  · rintro ⟨i, hi, hni⟩
    exact ⟨(i, h), enumerate_mem_iff.mpr hi, by simp [hni]⟩

/-- Sweep removals are exactly the holders at listed indices
(in descending index order). -/
theorem removeByIndices_removed_mem {hs : List Held}
    {indices : List Nat} {m : RemoveMode} {onEvent : Nat → Bool}
    {h : Held} :
    h ∈ (removeByIndices hs indices m onEvent).removed ↔
      ∃ i ∈ indices, hs[i]? = some h := by
  rw [removeByIndices_removed, List.mem_filterMap]
  have hperm := List.mergeSort_perm indices (fun a b => b ≤ a)
  constructor
  · rintro ⟨i, hi, hh⟩
    exact ⟨i, hperm.mem_iff.mp hi, hh⟩
  · rintro ⟨i, hi, hh⟩
    exact ⟨i, hperm.mem_iff.mpr hi, hh⟩

/-- A sweep removes at most one holder per listed index. -/
theorem removeByIndices_removed_length_le (hs : List Held)
    (indices : List Nat) (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeByIndices hs indices m onEvent).removed.length ≤
      indices.length := by
  rw [removeByIndices_removed]
  calc ((indices.mergeSort (fun a b => b ≤ a)).filterMap
          (fun i => hs[i]?)).length
      ≤ (indices.mergeSort (fun a b => b ≤ a)).length :=
        List.length_filterMap_le _ _
    _ = indices.length := List.length_mergeSort _

/-- A sweep never grows the holder list. -/
theorem removeByIndices_survivors_length_le (hs : List Held)
    (indices : List Nat) (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeByIndices hs indices m onEvent).survivors.length ≤
      hs.length := by
  rw [removeByIndices_survivors]
  calc ((Aura.enumerate hs).filterMap (fun p =>
          if indices.contains p.1 then none else some p.2)).length
      ≤ (Aura.enumerate hs).length := List.length_filterMap_le _ _
    _ = hs.length := Aura.enumerate_length hs

/-- An empty index sweep removes nothing. -/
theorem removeByIndices_nil (hs : List Held) (m : RemoveMode)
    (onEvent : Nat → Bool) :
    (removeByIndices hs [] m onEvent).survivors = hs ∧
      (removeByIndices hs [] m onEvent).removed = [] := by
  refine ⟨?_, ?_⟩
  · rw [removeByIndices_survivors]
    have hfun : (fun p : Nat × Held =>
        if [].contains p.1 then (none : Option Held)
        else some p.2) = (fun p => some p.2) := rfl
    rw [hfun, filterMap_some_eq_map, enumerate_snd]
  · rw [removeByIndices_removed]
    simp

/-- A sweep listing every index leaves no survivors. -/
theorem removeByIndices_all {hs : List Held} {indices : List Nat}
    (m : RemoveMode) (onEvent : Nat → Bool)
    (h : ∀ i < hs.length, i ∈ indices) :
    (removeByIndices hs indices m onEvent).survivors = [] := by
  apply List.eq_nil_iff_forall_not_mem.mpr
  intro x hx
  rw [removeByIndices_survivor_mem] at hx
  obtain ⟨i, hi, hni⟩ := hx
  have hlt : i < hs.length :=
    (List.getElem?_eq_some_iff.mp hi).choose
  exact hni (h i hlt)

/-- Sweep pin: back-to-front removal order (index 2 before
index 0), the middle holder survives. -/
theorem removeByIndices_pin :
    removeByIndices [mkHeld 100 7, mkHeld 101 8, mkHeld 102 9]
        [0, 2] .expire noEvent =
      { mode := .expire
        survivors := [mkHeld 101 8]
        removed := [mkHeld 102 9, mkHeld 100 7]
        conversions := [] } := by
  simp [removeByIndices, removeCore, Aura.enumerate,
    Aura.enumerate.go, eventConversions, noEvent]

/-! ## Predicate removals (`removeMatching`) -/

/-- Predicate-removal fields over the split. -/
theorem removeMatching_fields (hs : List Held)
    (gone : Held → Bool) (desc : Bool) (m : RemoveMode)
    (onEvent : Nat → Bool) :
    (removeMatching hs gone desc m onEvent).mode = m ∧
      (removeMatching hs gone desc m onEvent).survivors =
        (splitRemove hs gone).1 ∧
      (removeMatching hs gone desc m onEvent).removed =
        (if desc then (splitRemove hs gone).2.reverse
          else (splitRemove hs gone).2) ∧
      (removeMatching hs gone desc m onEvent).conversions =
        eventConversions
          (removeMatching hs gone desc m onEvent).removed onEvent :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- Predicate-removal survivors are the kept holders. -/
theorem removeMatching_survivor_mem {hs : List Held}
    {gone : Held → Bool} {desc : Bool} {m : RemoveMode}
    {onEvent : Nat → Bool} {h : Held} :
    h ∈ (removeMatching hs gone desc m onEvent).survivors ↔
      h ∈ hs ∧ gone h = false := by
  rw [(removeMatching_fields hs gone desc m onEvent).2.1]
  exact splitRemove_survivor_mem

/-- Predicate-removal removed are the dropped holders, in
either funnel order. -/
theorem removeMatching_removed_mem {hs : List Held}
    {gone : Held → Bool} {desc : Bool} {m : RemoveMode}
    {onEvent : Nat → Bool} {h : Held} :
    h ∈ (removeMatching hs gone desc m onEvent).removed ↔
      h ∈ hs ∧ gone h = true := by
  rw [(removeMatching_fields hs gone desc m onEvent).2.2.1]
  cases desc <;> simp [splitRemove_removed_mem]

/-- A predicate removal partitions the holder list. -/
theorem removeMatching_lengths (hs : List Held)
    (gone : Held → Bool) (desc : Bool) (m : RemoveMode)
    (onEvent : Nat → Bool) :
    (removeMatching hs gone desc m onEvent).survivors.length +
        (removeMatching hs gone desc m onEvent).removed.length =
      hs.length := by
  rw [(removeMatching_fields hs gone desc m onEvent).2.1,
    (removeMatching_fields hs gone desc m onEvent).2.2.1]
  cases desc <;> simp [splitRemove_lengths hs gone]

/-! ## P-AUR-11/P-AUR-12 displacement primitives -/

/-- Pair and spell displacement run at Default mode
(EXC-AUR-22). -/
theorem displacement_modes_default (hs : List Held) (sid caster : Nat)
    (onEvent : Nat → Bool) :
    (removeByCasterSpell hs sid caster onEvent).mode = .default ∧
      (removeAllBySpell hs sid onEvent).mode = .default ∧
      (removeAllHolders hs onEvent).mode = .default :=
  ⟨rfl, rfl, rfl⟩

/-- P-AUR-11: pair removal drops exactly the `(spell, caster)`
holders; same-spell holders from other casters stay. -/
theorem removeByCasterSpell_mem {hs : List Held}
    {sid caster : Nat} {onEvent : Nat → Bool} {h : Held} :
    (h ∈ (removeByCasterSpell hs sid caster onEvent).survivors ↔
      h ∈ hs ∧
        ¬ (h.base.spellId = sid ∧ h.base.caster = caster)) ∧
    (h ∈ (removeByCasterSpell hs sid caster onEvent).removed ↔
      h ∈ hs ∧ h.base.spellId = sid ∧ h.base.caster = caster) := by
  simp [removeByCasterSpell, removeMatching_survivor_mem,
    removeMatching_removed_mem]

/-- P-AUR-11 cross-model agreement: the funnel's pair-removal
survivors are the timer seam's channel-end survivors
(`Aura.removeHoldersByCasterSpell`, CS-4) under the base
projection. -/
theorem removeByCasterSpell_survivors_base (hs : List Held)
    (sid caster : Nat) (onEvent : Nat → Bool) :
    (removeByCasterSpell hs sid caster onEvent).survivors.map
        Held.base =
      Aura.removeHoldersByCasterSpell (hs.map Held.base) sid
        caster := by
  simp only [removeByCasterSpell, removeMatching, removeCore,
    splitRemove, Aura.removeHoldersByCasterSpell]
  rw [List.filter_map]
  congr 1

/-- P-AUR-12: spell removal drops every holder of the spell,
any caster, cancelable or not. -/
theorem removeAllBySpell_mem {hs : List Held} {sid : Nat}
    {onEvent : Nat → Bool} {h : Held} :
    (h ∈ (removeAllBySpell hs sid onEvent).survivors ↔
      h ∈ hs ∧ h.base.spellId ≠ sid) ∧
    (h ∈ (removeAllBySpell hs sid onEvent).removed ↔
      h ∈ hs ∧ h.base.spellId = sid) := by
  simp [removeAllBySpell, removeMatching_survivor_mem,
    removeMatching_removed_mem]

/-- Displacement pins with CD-9 fades: pair removal converts
the displaced caster's on-event hold; spell removal takes a
non-cancelable holder too. -/
theorem displacement_pins :
    removeByCasterSpell [mkHeld 100 7, mkHeld 100 8, mkHeld 101 7]
        100 7 onEvent100 =
      { mode := .default
        survivors := [mkHeld 100 8, mkHeld 101 7]
        removed := [mkHeld 100 7]
        conversions := [(7, 100)] } ∧
    removeAllBySpell
        [{ mkHeld 100 7 with cancelable := false }, mkHeld 100 8,
          mkHeld 101 7] 100 onEvent100 =
      { mode := .default
        survivors := [mkHeld 101 7]
        removed := [{ mkHeld 100 7 with cancelable := false },
          mkHeld 100 8]
        conversions := [(7, 100), (8, 100)] } := by
  decide

/-- Remove-all back-to-front: no survivors, removals reversed,
fades in that order. -/
theorem removeAllHolders_fields (hs : List Held)
    (onEvent : Nat → Bool) :
    (removeAllHolders hs onEvent).survivors = [] ∧
      (removeAllHolders hs onEvent).removed = hs.reverse ∧
      (removeAllHolders hs onEvent).conversions =
        eventConversions hs.reverse onEvent :=
  ⟨rfl, rfl, rfl⟩

/-- Remove-all pin. -/
theorem removeAllHolders_pin :
    removeAllHolders [mkHeld 100 7, mkHeld 101 8] onEvent100 =
      { mode := .default
        survivors := []
        removed := [mkHeld 101 8, mkHeld 100 7]
        conversions := [(7, 100)] } := by
  decide

/-! ## Cancel -/

/-- Cancel interrupts the channel exactly when the cancelled
spell is channeled and is the open channel. -/
theorem cancelInterruptsChannel_iff {ch : Bool}
    {cs : Option Nat} {sid : Nat} :
    cancelInterruptsChannel ch cs sid = true ↔
      ch = true ∧ cs = some sid := by
  simp [cancelInterruptsChannel]

/-- Cancel-channel pins. -/
theorem cancelInterruptsChannel_pins :
    cancelInterruptsChannel true (some 5) 5 = true ∧
    cancelInterruptsChannel true (some 5) 6 = false ∧
    cancelInterruptsChannel false (some 5) 5 = false ∧
    cancelInterruptsChannel true none 5 = false := by
  decide

/-- Cancel removes exactly the cancelable holders of the spell,
at Cancel mode; non-cancelable holders of the same spell stay. -/
theorem cancelBySpell_mem {hs : List Held} {sid : Nat}
    {onEvent : Nat → Bool} {h : Held} :
    (h ∈ (cancelBySpell hs sid onEvent).survivors ↔
      h ∈ hs ∧ ¬ (h.base.spellId = sid ∧ h.cancelable = true)) ∧
    (h ∈ (cancelBySpell hs sid onEvent).removed ↔
      h ∈ hs ∧ h.base.spellId = sid ∧ h.cancelable = true) ∧
    (cancelBySpell hs sid onEvent).mode = .cancel := by
  refine ⟨?_, ?_, rfl⟩ <;>
    simp [cancelBySpell, removeMatching_survivor_mem,
      removeMatching_removed_mem]

/-- Cancel pin. -/
theorem cancelBySpell_pin :
    cancelBySpell [mkHeld 100 7,
        { mkHeld 100 8 with cancelable := false }, mkHeld 101 7]
        100 noEvent =
      { mode := .cancel
        survivors := [{ mkHeld 100 8 with cancelable := false },
          mkHeld 101 7]
        removed := [mkHeld 100 7]
        conversions := [] } := by
  decide

/-! ## Dispel -/

/-- Dispel masks: negative or 7 means the all-mask `0x1E`
(MAGIC/CURSE/DISEASE/POISON), a small misc value is its
single bit, 31 and above is nothing. -/
theorem dispelMask_pins :
    dispelMask (-1) = 0x1E ∧ dispelMask 7 = 0x1E ∧
      dispelMask 0 = 1 ∧ dispelMask 1 = 2 ∧ dispelMask 4 = 16 ∧
      dispelMask 30 = 1073741824 ∧ dispelMask 31 = 0 ∧
      dispelMask 100 = 0 := by
  decide

/-- The dispel candidate test, arm by arm. -/
theorem dispelCandidate_iff {friendly : Bool} {mask dispel : Nat}
    {positive resisted : Bool} :
    dispelCandidate friendly mask dispel positive resisted = true ↔
      dispel < 32 ∧ hasBit mask (2 ^ dispel) = true ∧
        ¬ ((dispel = 1 ∨ dispel = 4) ∧ positive = friendly) ∧
        resisted = false := by
  simp [dispelCandidate]
  tauto

/-- A resisted holder is never a dispel candidate. -/
theorem dispelCandidate_of_resisted {friendly : Bool}
    {mask dispel : Nat} {positive : Bool} :
    dispelCandidate friendly mask dispel positive true = false := by
  simp [dispelCandidate]

/-- A dispel type at or above 32 is never a candidate. -/
theorem dispelCandidate_of_ge32 {friendly : Bool} {mask : Nat}
    {dispel : Nat} {positive resisted : Bool} (h : 32 ≤ dispel) :
    dispelCandidate friendly mask dispel positive resisted =
      false := by
  have hlt : ¬ dispel < 32 := by omega
  simp [dispelCandidate, hlt]

/-- The MAGIC/POISON friendly skip: a positive holder stays on a
friendly target and a negative holder on a hostile one; other
dispel types ignore the polarity. -/
theorem dispelCandidate_skip_pins :
    dispelCandidate true 0x1E 1 true false = false ∧
    dispelCandidate true 0x1E 1 false false = true ∧
    dispelCandidate false 0x1E 1 false false = false ∧
    dispelCandidate false 0x1E 1 true false = true ∧
    dispelCandidate true 0x1E 4 true false = false ∧
    dispelCandidate true 0x1E 2 true false = true ∧
    dispelCandidate true 0 1 false false = false := by
  decide

/-- At most `count` dispel attempts are picked (zero clamps
to one). -/
theorem dispelCandidates_length_le (hs : List Held) (count : Nat)
    (misc : Int) (friendly : Bool) (dispelOf : Nat → Option Nat)
    (resistedAt : Nat → Bool) :
    (dispelCandidates hs count misc friendly dispelOf
      resistedAt).length ≤ if count == 0 then 1 else count := by
  unfold dispelCandidates
  dsimp only
  exact le_trans (List.length_filter_le _ _)
    (by rw [List.length_take]; exact Nat.min_le_left _ _)

/-- Count zero clamps to a single attempt (C++ `if (!damage)
damage = 1`, SpellEffects.cpp:2443-2444). -/
theorem dispelCandidates_zero (hs : List Held) (misc : Int)
    (friendly : Bool) (dispelOf : Nat → Option Nat)
    (resistedAt : Nat → Bool) :
    dispelCandidates hs 0 misc friendly dispelOf resistedAt =
      dispelCandidates hs 1 misc friendly dispelOf resistedAt := by
  unfold dispelCandidates
  rfl

/-- A picked index names a real holder whose dispel test
passed (on the unresisted verdict — resisted picks never
survive the attempt filter). -/
theorem dispelCandidates_mem {hs : List Held} {count : Nat}
    {misc : Int} {friendly : Bool} {dispelOf : Nat → Option Nat}
    {resistedAt : Nat → Bool} {i : Nat}
    (hm : i ∈ dispelCandidates hs count misc friendly dispelOf
      resistedAt) :
    ∃ h, hs[i]? = some h ∧ ∃ d, dispelOf h.base.spellId = some d ∧
      dispelCandidate friendly (dispelMask misc) d h.positive
        (resistedAt i) = true := by
  unfold dispelCandidates at hm
  dsimp only at hm
  rw [List.mem_filter] at hm
  obtain ⟨hmem_take, hres⟩ := hm
  have hres' : resistedAt i = false := by
    cases h : resistedAt i with
    | true => simp [h] at hres
    | false => rfl
  have hm2 : i ∈ (Aura.enumerate hs).filterMap (fun p =>
      match dispelOf p.2.base.spellId with
      | none => none
      | some d =>
        if dispelCandidate friendly (dispelMask misc) d p.2.positive
            false then some p.1 else none) :=
    List.mem_of_mem_take hmem_take
  rw [List.mem_filterMap] at hm2
  obtain ⟨p, hp, hh⟩ := hm2
  rw [enumerate_mem_iff] at hp
  cases hd : dispelOf p.2.base.spellId with
  | none => rw [hd] at hh; cases hh
  | some d =>
      rw [hd] at hh
      dsimp only at hh
      by_cases hcand : dispelCandidate friendly (dispelMask misc) d
          p.2.positive false = true
      · rw [hcand] at hh
        simp only [reduceIte, Option.some.injEq] at hh
        subst hh
        rw [hres']
        exact ⟨p.2, hp, d, hd, hcand⟩
      · have hcf : dispelCandidate friendly (dispelMask misc) d
            p.2.positive false = false := by
          cases hc2 : dispelCandidate friendly (dispelMask misc) d
              p.2.positive false with
          | false => rfl
          | true => exact absurd hc2 hcand
        rw [hcf] at hh
        simp at hh

/-- Candidate pins: stored order, the resisted middle holder
skipped, the count cap, the resist-consumes arm (a resisted
first pick spends the single attempt, so nothing lands),
and the zero-count clamp. -/
theorem dispelCandidates_pins :
    dispelCandidates [mkHeld 100 7, mkHeld 101 7, mkHeld 102 7] 5
        (-1) false (fun _ => some 1) (fun i => i = 1) = [0, 2] ∧
    dispelCandidates [mkHeld 100 7, mkHeld 101 7, mkHeld 102 7] 1
        (-1) false (fun _ => some 1) (fun _ => false) = [0] ∧
    dispelCandidates [mkHeld 100 7, mkHeld 101 7, mkHeld 102 7] 1
        (-1) false (fun _ => some 1) (fun _ => true) = [] ∧
    dispelCandidates [mkHeld 100 7, mkHeld 101 7, mkHeld 102 7] 0
        (-1) false (fun _ => some 1) (fun _ => false) = [0] := by
  decide

/-- Dispel runs at Dispel mode; count zero clamps to the
single-attempt removal. -/
theorem dispelByMask_mode_zero (hs : List Held) (misc : Int)
    (friendly : Bool) (dispelOf : Nat → Option Nat)
    (resistedAt : Nat → Bool) (stackCapOf : Nat → Nat)
    (onEvent : Nat → Bool) :
    (dispelByMask hs 0 misc friendly dispelOf resistedAt
        stackCapOf onEvent).mode = .dispel ∧
      dispelByMask hs 0 misc friendly dispelOf resistedAt
        stackCapOf onEvent =
      dispelByMask hs 1 misc friendly dispelOf resistedAt
        stackCapOf onEvent := by
  have hc : dispelCandidates hs 0 misc friendly dispelOf
      resistedAt =
      dispelCandidates hs 1 misc friendly dispelOf resistedAt :=
    dispelCandidates_zero hs misc friendly dispelOf resistedAt
  unfold dispelByMask
  rw [hc]
  exact ⟨rfl, rfl⟩

/-- EXC-AUR-21 pin (modeled Rust side, stack-1 arm): one
dispel hit removes the whole single-stack two-effect
holder — there is no per-effect dispel, and at stack 1 the
narrow has no survivor arm. -/
theorem dispelByMask_whole_holder_pin :
    dispelByMask [mkHeld2 100 7, mkHeld 101 7] 1 (-1) false
        (fun _ => some 1) (fun _ => false) (fun _ => 5)
        noEvent =
      { mode := .dispel
        survivors := [mkHeld 101 7]
        removed := [mkHeld2 100 7]
        conversions := [] } := by
  decide

/-- JEF-537 arm 2 pin (modeled Rust side): one count-1
dispel hit on a stack-3 holder of a stacking spell
decrements to stack 2 — the holder survives, nothing is
removed, no fade fires. -/
theorem dispelByMask_stack_narrow_pin :
    dispelByMask [{ mkHeld 100 7 with stack := 3 }] 1 (-1) false
        (fun _ => some 1) (fun _ => false) (fun _ => 5)
        noEvent =
      { mode := .dispel
        survivors := [{ mkHeld 100 7 with stack := 2 }]
        removed := []
        conversions := [] } := by
  decide

/-- JEF-537 arm 2 pin (modeled Rust side): a stacked holder
of a non-stacking spell (`stackCapOf` zero) still removes
whole — C++ `ModStackAmount` returns true when
`StackAmount` is zero. -/
theorem dispelByMask_zero_cap_removes_pin :
    dispelByMask [{ mkHeld 100 7 with stack := 3 }] 1 (-1) false
        (fun _ => some 1) (fun _ => false) (fun _ => 0)
        noEvent =
      { mode := .dispel
        survivors := []
        removed := [{ mkHeld 100 7 with stack := 3 }]
        conversions := [] } := by
  decide

/-! ## Interrupt strips, aura-kind removal, sweeps -/

/-- Every interrupt-strip removal carried a flagged spell other
than the excepted one (EXC-AUR-26: no further guard exists in
the modeled strip). -/
theorem removeWithInterruptFlags_removed_mem {hs : List Held}
    {flags exceptSpell : Nat} {iflags : Nat → Nat}
    {onEvent : Nat → Bool} {h : Held}
    (hm : h ∈ (removeWithInterruptFlags hs flags exceptSpell
      iflags onEvent).removed) :
    h.base.spellId ≠ exceptSpell ∧
      hasBit (iflags h.base.spellId) flags = true := by
  rw [removeWithInterruptFlags] at hm
  rw [removeByIndices_removed_mem] at hm
  obtain ⟨i, hi, hget⟩ := hm
  rw [List.mem_filterMap] at hi
  obtain ⟨p, hp, hh⟩ := hi
  rw [enumerate_mem_iff] at hp
  cases hc : (decide (p.2.base.spellId ≠ exceptSpell) &&
      hasBit (iflags p.2.base.spellId) flags) with
  | false => rw [hc] at hh; simp at hh
  | true =>
      rw [hc] at hh
      simp only [reduceIte, Option.some.injEq] at hh
      simp only [Bool.and_eq_true] at hc
      obtain ⟨h1, h2⟩ := hc
      have hpe : p.2 = h := by
        rw [hh] at hp
        rw [hp] at hget
        exact Option.some.inj hget
      exact ⟨hpe ▸ (of_decide_eq_true h1), hpe ▸ h2⟩

/-- Interrupt strip pin: the excepted spell survives flagged,
the flagged spell goes, the unflagged spell stays. -/
theorem removeWithInterruptFlags_pin :
    removeWithInterruptFlags [mkHeld 100 7, mkHeld 101 7,
        mkHeld 102 7] 0x4 100
        (fun s => if s = 102 then 0 else 0x4) noEvent =
      { mode := .default
        survivors := [mkHeld 100 7, mkHeld 102 7]
        removed := [mkHeld 101 7]
        conversions := [] } := by
  have hi : (Aura.enumerate [mkHeld 100 7, mkHeld 101 7,
      mkHeld 102 7]).filterMap (fun p =>
      if p.2.base.spellId ≠ 100 &&
          hasBit ((fun s => if s = 102 then 0 else 0x4)
            p.2.base.spellId) 0x4 then some p.1 else none) =
      [1] := by
    decide
  unfold removeWithInterruptFlags
  rw [hi]
  simp [removeByIndices, removeCore, Aura.enumerate,
    Aura.enumerate.go, eventConversions, noEvent]

/-- Aura-kind removal drops exactly the holders carrying a
present effect of the kind. -/
theorem removeSpellsCausingAura_mem {hs : List Held} {kind : Nat}
    {onEvent : Nat → Bool} {h : Held} :
    (h ∈ (removeSpellsCausingAura hs kind onEvent).survivors ↔
      h ∈ hs ∧ (h.base.effects.any (fun oe =>
        match oe with
        | some e => e.auraType = kind
        | none => false)) = false) ∧
    (h ∈ (removeSpellsCausingAura hs kind onEvent).removed ↔
      h ∈ hs ∧ (h.base.effects.any (fun oe =>
        match oe with
        | some e => e.auraType = kind
        | none => false)) = true) ∧
    (removeSpellsCausingAura hs kind onEvent).mode = .default := by
  refine ⟨?_, ?_, rfl⟩
  · exact removeMatching_survivor_mem
  · exact removeMatching_removed_mem

/-- Aura-kind pins: matching kind removed (back-to-front),
other kinds and effect-less holders survive. -/
theorem removeSpellsCausingAura_pins :
    removeSpellsCausingAura [mkHeld 100 7, mkHeld 101 8]
        Aura.auraPeriodicDamage noEvent =
      { mode := .default
        survivors := []
        removed := [mkHeld 101 8, mkHeld 100 7]
        conversions := [] } ∧
    removeSpellsCausingAura [mkHeld 100 7,
        { mkHeld 101 8 with
          base := ⟨101, 8, 500, 1000, [none]⟩ }]
        Aura.auraPeriodicDamage noEvent =
      { mode := .default
        survivors := [{ mkHeld 101 8 with
          base := ⟨101, 8, 500, 1000, [none]⟩ }]
        removed := [mkHeld 100 7]
        conversions := [] } ∧
    removeSpellsCausingAura [mkHeld 100 7] 99 noEvent =
      { mode := .default
        survivors := [mkHeld 100 7]
        removed := []
        conversions := [] } := by
  decide

/-- The sweep adapter is the index sweep under the caller's
mode (Default for orphans, Expire for expiry). -/
theorem sweepRemove_eq (hs : List Held) (indices : List Nat)
    (m : RemoveMode) (onEvent : Nat → Bool) :
    sweepRemove hs indices m onEvent =
      removeByIndices hs indices m onEvent := rfl

/-- Sweep pin: expiry removal of holder 0 converts its caster's
on-event hold (CD-9 on the Expire path). -/
theorem sweepRemove_pin :
    sweepRemove [mkHeld 100 7, mkHeld 101 8] [0] .expire
        onEvent100 =
      { mode := .expire
        survivors := [mkHeld 101 8]
        removed := [mkHeld 100 7]
        conversions := [(7, 100)] } := by
  simp [sweepRemove, removeByIndices, removeCore, Aura.enumerate,
    Aura.enumerate.go, eventConversions, onEvent100, mkHeld]

/-! ## CD-9 coupling: every path through the funnel -/

/-- Sweep and predicate removals are mode-blind in survivors,
removed, and conversions (EXC-AUR-22 observable). -/
theorem sweep_and_matching_mode_blind (hs : List Held)
    (indices : List Nat) (gone : Held → Bool) (desc : Bool)
    (m1 m2 : RemoveMode) (onEvent : Nat → Bool) :
    (removeByIndices hs indices m1 onEvent).survivors =
        (removeByIndices hs indices m2 onEvent).survivors ∧
      (removeByIndices hs indices m1 onEvent).conversions =
        (removeByIndices hs indices m2 onEvent).conversions ∧
      (removeMatching hs gone desc m1 onEvent).survivors =
        (removeMatching hs gone desc m2 onEvent).survivors ∧
      (removeMatching hs gone desc m1 onEvent).conversions =
        (removeMatching hs gone desc m2 onEvent).conversions :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- CD-9 totality: every public removal's conversions are
exactly the event conversions of its own removed list — no path
removes a holder without the fade test, and no path invents a
fade. Expiry, dispel, cancel, displacement, strips, and sweeps
all convert the same way. -/
theorem funnel_conversions_all (hs : List Held)
    (sid caster i : Nat) (indices : List Nat)
    (count : Nat) (misc : Int) (friendly : Bool)
    (dispelOf : Nat → Option Nat) (resistedAt : Nat → Bool)
    (stackCapOf : Nat → Nat)
    (flags exceptSpell : Nat) (iflags : Nat → Nat) (kind : Nat)
    (m : RemoveMode) (onEvent : Nat → Bool) :
    (removeAt hs i onEvent).conversions =
        eventConversions (removeAt hs i onEvent).removed onEvent ∧
      (removeByCasterSpell hs sid caster onEvent).conversions =
        eventConversions
          (removeByCasterSpell hs sid caster onEvent).removed
          onEvent ∧
      (removeAllBySpell hs sid onEvent).conversions =
        eventConversions (removeAllBySpell hs sid onEvent).removed
          onEvent ∧
      (removeAllHolders hs onEvent).conversions =
        eventConversions (removeAllHolders hs onEvent).removed
          onEvent ∧
      (cancelBySpell hs sid onEvent).conversions =
        eventConversions (cancelBySpell hs sid onEvent).removed
          onEvent ∧
      (dispelByMask hs count misc friendly dispelOf resistedAt
          stackCapOf onEvent).conversions =
        eventConversions
          (dispelByMask hs count misc friendly dispelOf resistedAt
            stackCapOf onEvent).removed onEvent ∧
      (removeWithInterruptFlags hs flags exceptSpell iflags
          onEvent).conversions =
        eventConversions
          (removeWithInterruptFlags hs flags exceptSpell iflags
            onEvent).removed onEvent ∧
      (removeSpellsCausingAura hs kind onEvent).conversions =
        eventConversions
          (removeSpellsCausingAura hs kind onEvent).removed
          onEvent ∧
      (sweepRemove hs indices m onEvent).conversions =
        eventConversions (sweepRemove hs indices m onEvent).removed
          onEvent :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-! ## P-AUR-16 save filter -/

/-- Effect-mask pins: bit `i` for each present effect slot,
gaps included. -/
theorem effectMaskOf_pins :
    effectMaskOf { mkHeld 100 7 with
        base := ⟨100, 7, 500, 1000, []⟩ } = 0 ∧
    effectMaskOf (mkHeld 100 7) = 1 ∧
    effectMaskOf { mkHeld 100 7 with
        base := ⟨100, 7, 500, 1000,
          [none, some ⟨3, 10, 0, 100, 100, 0⟩]⟩ } = 2 ∧
    effectMaskOf { mkHeld 100 7 with
        base := ⟨100, 7, 500, 1000,
          [some ⟨3, 10, 0, 100, 100, 0⟩, none,
           some ⟨8, 5, 0, 200, 200, 0⟩]⟩ } = 5 := by
  decide

/-- A holder with no effect slots has mask zero (and so fails
the save filter's present-effect test). -/
theorem effectMaskOf_of_no_effects {h : Held}
    (h0 : h.base.effects = []) : effectMaskOf h = 0 := by
  simp [effectMaskOf, h0, Aura.enumerate, Aura.enumerate.go]

/-- The single-target shape heuristic (EXC-AUR-25): some
nonempty effect slot targets the caster. Save-side only — no
apply-side displacement reads it. -/
theorem singleTargetShape_iff {s : SpellInfo} :
    singleTargetShape s = true ↔
      ∃ eff ∈ s.effects, eff.effect ≠ 0 ∧
        eff.implicitTargetA = targetUnitCaster := by
  simp [singleTargetShape]

/-- Shape pins. -/
theorem singleTargetShape_pins :
    singleTargetShape buffR1 = true ∧
    singleTargetShape dotSpell = false ∧
    singleTargetShape (baseSpell 1
      [⟨0, auraModStat, 0, 0, targetUnitCaster, 0, 0⟩]) = false ∧
    singleTargetShape (baseSpell 1 []) = false := by
  decide

/-- The sight/charm skip list, five aura types. -/
theorem saveSkipAuraTypes_record :
    saveSkipAuraTypes = [1, 2, 6, 76, 177] ∧
      saveSkipAuraTypes.length = 5 :=
  ⟨rfl, rfl⟩

/-- A holder whose spell is not in the store is never savable. -/
theorem savable_of_missing {store : List SpellInfo} {owner : Nat}
    {h : Held} (hLook : lookupSpell store h.base.spellId = none) :
    savable store owner h = false := by
  simp [savable, hLook]

/-- The save verdict, conjunct by conjunct, for a stored spell. -/
theorem savable_eq {store : List SpellInfo} {owner : Nat}
    {h : Held} {proto : SpellInfo}
    (hLook : lookupSpell store h.base.spellId = some proto) :
    savable store owner h =
      (!hasBit proto.attributes attrPassive
        && !isChanneled proto
        && !(singleTargetShape proto && h.base.caster ≠ owner)
        && !proto.effects.any (fun eff =>
          saveSkipAuraTypes.contains eff.applyAuraName)
        && effectMaskOf h ≠ 0) := by
  simp [savable, hLook]

/-- Save pins: an ordinary own-cast buff saves; the same holder
from another caster does not (single-target shape, EXC-AUR-25),
while a non-single-target spell from another caster does. -/
theorem savable_caster_pins :
    savable [buffR1] 7 (mkHeld 100 7) = true ∧
    savable [buffR1] 8 (mkHeld 100 7) = false ∧
    savable [dotSpell] 8 (mkHeld 200 7) = true := by
  decide

/-- Save pins: passive and channeled spells never save;
DO_NOT_DISPLAY alone is not passive for the save filter
(although the gate's held-side passive test,
`hasBit attrs (attrPassive ||| attrDoNotDisplay)`, counts it). -/
theorem savable_passive_channel_pins :
    savable [{ buffR1 with attributes := attrPassive }] 7
        (mkHeld 100 7) = false ∧
    savable [{ buffR1 with attributesEx := 0x4 }] 7
        (mkHeld 100 7) = false ∧
    savable [{ buffR1 with attributes := attrDoNotDisplay }] 7
        (mkHeld 100 7) = true ∧
    hasBit attrDoNotDisplay (attrPassive ||| attrDoNotDisplay) =
      true := by
  decide

/-- Save pins: a sight/charm aura type on any spell effect slot
vetoes the save, present on the holder or not; a holder with no
present effect and a holder of an unknown spell never save. -/
theorem savable_veto_pins :
    savable [baseSpell 100 [aaEff 6 0 0]] 7 (mkHeld 100 7) =
      false ∧
    savable [buffR1] 7
        { mkHeld 100 7 with
          base := ⟨100, 7, 500, 1000, [none]⟩ } = false ∧
    savable [] 7 (mkHeld 100 7) = false := by
  decide

/-- Every emitted row comes from a savable holder, with the
holder's own caster, spell, stack, mask, and durations. -/
theorem savableRows_mem {store : List SpellInfo} {owner : Nat}
    {hs : List Held} {r : SavableRow}
    (hm : r ∈ savableRows store owner hs) :
    ∃ h ∈ hs, savable store owner h = true ∧
      r = { caster := h.base.caster
            spell := h.base.spellId
            stack := h.stack
            effectMask := effectMaskOf h
            durationMs := h.base.durationMs
            maxDurationMs := h.base.maxDurationMs } := by
  simp only [savableRows, List.mem_filterMap] at hm
  obtain ⟨h, hm, hh⟩ := hm
  by_cases hsav : savable store owner h = true
  · rw [hsav] at hh
    simp only [reduceIte, Option.some.injEq] at hh
    exact ⟨h, hm, hsav, hh.symm⟩
  · have hsf : savable store owner h = false := by
      cases h2 : savable store owner h with
      | false => rfl
      | true => exact absurd h2 hsav
    rw [hsf] at hh
    simp at hh

/-- Never more rows than holders. -/
theorem savableRows_length_le (store : List SpellInfo)
    (owner : Nat) (hs : List Held) :
    (savableRows store owner hs).length ≤ hs.length := by
  simp only [savableRows]
  exact List.length_filterMap_le _ _

/-- With nothing savable, no rows are emitted. -/
theorem savableRows_nil_of_none_savable {store : List SpellInfo}
    {owner : Nat} {hs : List Held}
    (h : ∀ x ∈ hs, savable store owner x = false) :
    savableRows store owner hs = [] := by
  apply List.eq_nil_iff_forall_not_mem.mpr
  intro r hr
  obtain ⟨x, hx, hsav, _⟩ := savableRows_mem hr
  rw [h x hx] at hsav
  cases hsav

/-- Row pin: one savable holder emits its exact row; the
unsavable holder beside it emits nothing. -/
theorem savableRows_pin :
    savableRows [buffR1] 7 [mkHeld 100 7, mkHeld 100 8] =
      [{ caster := 7
         spell := 100
         stack := 1
         effectMask := 1
         durationMs := 500
         maxDurationMs := 1000 }] := by
  decide

end AzerothSpec.RemovalFunnel


