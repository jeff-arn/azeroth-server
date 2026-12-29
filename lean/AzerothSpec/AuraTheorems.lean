import Mathlib.Tactic
import AzerothSpec.Aura
import AzerothSpec.TimerTheorems

/-!
Aura timer theorems (timers seam, slice W3-s3) — proven properties
of the model in `AzerothSpec.Aura` (reqs AU-1..AU-6 plus the holder
half of CS-9, `agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result assumes
anything about Rust or C++ code: fidelity of the model is
established by the slice-W3-s4 golden traces, not by extra
assumptions in this file. The audit for every theorem below lives
in `AzerothSpec.TimerAxiomAudit` (`#print axioms`).

Named exceptions `EXC-TMR-18..27` stay named at their model
definitions; EXC-TMR-19 is CLOSED here (JEF-497a) and EXC-TMR-21
is CLOSED here (JEF-498) while the rest are never closed here.
Where a theorem pins one — a suppressed application
(EXC-TMR-25) — it asserts the modeled Rust side only and says
so; the refresh-phase pin below and the zero-duration pins
assert the closed oracle-matching behavior.
-/
namespace AzerothSpec.Aura

/-- Fixture: one periodic damage effect with a 100 ms period at a
full period. -/
def periodicEffect : EffectState where
  auraType := 3
  amount := 10
  miscValue := 0
  periodMs := 100
  periodicTimer := 100
  periodicTicks := 0

/-- Fixture: a holder carrying `periodicEffect` with 100 ms of
duration left, so at a 100 ms diff it ticks once and expires on
the same update. -/
def expiringHolder : Holder where
  spellId := 42
  caster := 9
  durationMs := 100
  maxDurationMs := 1000
  effects := [some periodicEffect]

/-- Fixture: a channel holder of spell 9815 from caster 0 (the
JEF-323 removal target; mirrors `cs9Holder`). -/
def chanHolder : Holder :=
  ⟨9815, 0, 5000, 5000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩

/-- Fixture: same caster, different spell — a channel-end
removal must leave it untouched (mirrors `cs9Decoy`). -/
def chanDecoy : Holder :=
  ⟨9000, 0, 5000, 5000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩

/-- Fixture: same spell, different caster — survives removal
too. -/
def chanOtherCaster : Holder :=
  ⟨9815, 1, 5000, 5000,
    [some ⟨3, 10, 0, 2000, 2000, 0⟩, none, none]⟩

/-! ## Recorded constants -/

/-- The periodic aura-type ids and spell-mod op ids. -/
theorem aura_ids :
    auraPeriodicDamage = 3 ∧ auraDummy = 4 ∧ auraPeriodicHeal = 8 ∧
      auraPeriodicEnergize = 24 ∧ auraPeriodicLeech = 53 ∧
      spellmodActivationTime = 19 ∧ spellmodDuration = 1 :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- EXC-TMR-26 stays a named record: fifteen timer-zero spells,
headed by 8145. The model applies none of them. -/
theorem excTmr26_record :
    excTmr26TimerZeroSpells.length = 15 ∧
      8145 ∈ excTmr26TimerZeroSpells := by
  decide

/-! ## List plumbing (`enumerate`) -/

/-- The index-annotated scan preserves length at any start index. -/
theorem enumerate_go_length (i : Nat) (xs : List α) :
    (enumerate.go i xs).length = xs.length := by
  induction xs generalizing i with
  | nil => rfl
  | cons x xs ih => simp [enumerate.go, ih]

/-- `enumerate` preserves length. -/
theorem enumerate_length (xs : List α) :
    (enumerate xs).length = xs.length :=
  enumerate_go_length 0 xs

/-- Every index the scan produces lies in the scanned window. -/
theorem enumerate_go_fst_bounds {i k : Nat} {x : α} {xs : List α}
    (h : (k, x) ∈ enumerate.go i xs) :
    i ≤ k ∧ k < i + xs.length := by
  induction xs generalizing i with
  | nil => simp [enumerate.go] at h
  | cons y ys ih =>
      simp only [enumerate.go, List.mem_cons] at h
      rcases h with h | h
      · injection h with h₁ _
        subst h₁
        simp
      · obtain ⟨h₁, h₂⟩ := ih h
        refine ⟨by omega, ?_⟩
        simp only [List.length_cons]
        omega

/-- Every `enumerate` index is below the list length: the sweep
only ever names real holder slots. -/
theorem enumerate_fst_lt {k : Nat} {x : α} {xs : List α}
    (h : (k, x) ∈ enumerate xs) : k < xs.length := by
  have hb := enumerate_go_fst_bounds h
  omega

/-! ## Periodicity predicates and AU-3 construction -/

/-- Damage is on both periodicity lists; DUMMY is tick-side only,
so an apply-side DUMMY earns no period. Food (`MOD_REGEN`)
is on both lists with the 0-to-5000 default at construction. -/
theorem periodic_type_pins :
    isPeriodicTickType auraPeriodicDamage = true ∧
      isPeriodicTickType auraDummy = true ∧
      isPeriodicApplyType auraPeriodicDamage = true ∧
      isPeriodicApplyType auraDummy = false ∧
      isPeriodicTickType auraModRegen = true ∧
      isPeriodicApplyType auraModRegen = true := by
  decide

/-- The full periodic predicate is the positive-period and
tick-side-type conjunction. -/
theorem isPeriodic_iff {e : EffectState} :
    isPeriodic e = true ↔ 0 < e.periodMs ∧
      isPeriodicTickType e.auraType = true := by
  simp [isPeriodic, Bool.and_eq_true]

/-- A zero period is never periodic, whatever the type. -/
theorem isPeriodic_of_period_zero {e : EffectState}
    (h : e.periodMs = 0) : isPeriodic e = false := by
  simp [isPeriodic, h]

/-- The fixture effect is periodic. -/
theorem periodicEffect_isPeriodic : isPeriodic periodicEffect = true := by
  decide

/-- AU-3 haunt arm: the script effect gets a 5000 ms period. -/
theorem newEffectState_haunt (t : Nat) (amt misc : Int) (per : Nat) :
    (newEffectState t amt misc true per).periodMs = 5000 ∧
      (newEffectState t amt misc true per).periodicTimer = 5000 ∧
      (newEffectState t amt misc true per).periodicTicks = 0 := by
  simp [newEffectState]

/-- AU-3 periodic arm: the countdown starts at a full period.
Food with a zero input takes the 0-to-5000 default instead,
so the arm needs food to carry a nonzero input. -/
theorem newEffectState_periodic {t : Nat} (amt misc : Int)
    (per : Nat) (h : isPeriodicApplyType t = true)
    (h84 : t = auraModRegen → per ≠ 0) :
    (newEffectState t amt misc false per).periodMs = per ∧
      (newEffectState t amt misc false per).periodicTimer =
        (per : Int) ∧
      (newEffectState t amt misc false per).periodicTicks = 0 := by
  simp only [newEffectState, h, ite_true]
  by_cases ht : t = auraModRegen
  · by_cases hp : per = 0
    · exact False.elim (h84 ht hp)
    · simp [ht, hp]
  · simp [ht]

/-- AU-3 food arm: `MOD_REGEN` takes the raw amplitude with
the 0-to-5000 default (C++ `HandleModRegen`). -/
theorem newEffectState_mod_regen (amt misc : Int) (per : Nat) :
    (newEffectState auraModRegen amt misc false per).periodMs =
      (if per = 0 then 5000 else per) ∧
      (newEffectState auraModRegen amt misc false per).periodicTimer =
        ((if per = 0 then 5000 else per : Nat) : Int) ∧
      (newEffectState auraModRegen amt misc false per).periodicTicks
        = 0 := by
  simp [newEffectState]

/-- AU-3 inert arm: no period, no countdown, never periodic. -/
theorem newEffectState_inert {t : Nat} (amt misc : Int) (per : Nat)
    (h : isPeriodicApplyType t = false) :
    (newEffectState t amt misc false per).periodMs = 0 ∧
      isPeriodic (newEffectState t amt misc false per) = false := by
  have hne : t ≠ auraModRegen := by
    intro heq
    have htrue : isPeriodicApplyType auraModRegen = true := by decide
    simp [heq, htrue] at h
  have hper : (newEffectState t amt misc false per).periodMs = 0 := by
    simp [newEffectState, h, hne]
  constructor
  · exact hper
  · apply isPeriodic_of_period_zero
    exact hper

/-- Every freshly built effect starts its countdown at a full
period with zero ticks (the uniform start EXC-TMR-26 records the
missing C++ exception against). -/
theorem newEffectState_timer_eq_period (t : Nat) (amt misc : Int)
    (haunt : Bool) (per : Nat) :
    (newEffectState t amt misc haunt per).periodicTimer =
      ((newEffectState t amt misc haunt per).periodMs : Int) ∧
    (newEffectState t amt misc haunt per).periodicTicks = 0 := by
  simp [newEffectState]

/-! ## Duration normalization and holder construction -/

/-- EXC-TMR-20 CLOSED pin (JEF-548b): a zero raw duration
becomes `300` on the modeled Rust side (the ctor clamp fires
after the permanence gate, which needs max `-1` or the
passive-visual shape, mapped before this function) — the old
JEF-497a zero-stays-`0` shape is invalidated by the clamp. -/
theorem initialDuration_zero_raw (m : Int) :
    initialDuration 0 m = some 300 := by
  simp [initialDuration]

/-- A negative raw duration is kept as-is. -/
theorem initialDuration_neg_raw {r m : Int} (h : r < 0) :
    initialDuration r m = some r := by
  unfold initialDuration
  simp [h, ne_of_lt h]

/-- EXC-TMR-25 pin: a positive raw duration modded to zero or
below suppresses the application entirely. -/
theorem initialDuration_suppressed {r m : Int} (hr : 0 < r)
    (hm : m ≤ 0) : initialDuration r m = none := by
  unfold initialDuration
  have hne : r ≠ 0 := ne_of_gt hr
  have hnl : ¬ r < 0 := by omega
  simp [hne, hnl, hm]

/-- EXC-TMR-20 CLOSED pin (JEF-548b): a positive raw duration
with a modded value under 200 ms clamps to `300` at
construction. -/
theorem initialDuration_clamped {r m : Int} (hr : 0 < r) (hm : 0 < m)
    (h200 : m < 200) : initialDuration r m = some 300 := by
  unfold initialDuration
  have hne : r ≠ 0 := ne_of_gt hr
  have hnl : ¬ r < 0 := by omega
  have hnm : ¬ m ≤ 0 := by omega
  simp [hne, hnl, hnm, h200]

/-- A positive raw duration with a modded value at or above
200 ms applies at the modded value (below 200 ms the ctor
clamp fires instead). -/
theorem initialDuration_modded {r m : Int} (hr : 0 < r) (hm : 200 ≤ m) :
    initialDuration r m = some m := by
  unfold initialDuration
  have hne : r ≠ 0 := ne_of_gt hr
  have hnl : ¬ r < 0 := by omega
  have hnm : ¬ m ≤ 0 := by omega
  have h200 : ¬ m < 200 := by omega
  simp [hne, hnl, hnm, h200]

/-! ## Combo-point duration scaling (`comboScaledDuration`) -/

/-- EXC-TMR-22 pin (JEF-497 arm 2): 0 combo points is identity. -/
theorem comboScaledDuration_of_zero_combo (r m : Int) :
    comboScaledDuration r m 0 = r := by
  unfold comboScaledDuration
  by_cases h1 : r = -1 ∨ r < 0
  · simp [h1]
  · simp [h1]

/-- EXC-TMR-22 pin: an equal row never scales. -/
theorem comboScaledDuration_of_equal (r m c : Int) (h : r = m) :
    comboScaledDuration r m c = r := by
  unfold comboScaledDuration
  by_cases h1 : r = -1 ∨ r < 0
  · simp [h1]
  · have h2 : r = m ∨ c = 0 := Or.inl h
    simp [h1, h2]

/-- EXC-TMR-22 pin: a negative raw keeps the pinned passthrough
(`-1` included, since `-1 < 0`). -/
theorem comboScaledDuration_of_neg_raw {r m c : Int} (h : r < 0) :
    comboScaledDuration r m c = r := by
  unfold comboScaledDuration
  have h1 : r = -1 ∨ r < 0 := Or.inr h
  simp [h1]

/-- EXC-TMR-22 pin: a full 5-combo reaches max duration. -/
theorem comboScaledDuration_of_full_combo {r m : Int} (hr : 0 ≤ r)
    (hm : 0 ≤ m) (hne : r ≠ m) :
    comboScaledDuration r m 5 = m := by
  unfold comboScaledDuration
  have h1 : ¬ (r = -1 ∨ r < 0) := by
    rintro (ha | hb) <;> omega
  have h2 : ¬ (r = m ∨ (5 : Int) = 0) := by simp [hne]
  simp only [h1, h2, ite_false]
  have h3 : (m - r) * 5 / 5 = m - r := by omega
  have h5 : r + (m - r) = m := by omega
  rw [h3, h5]
  exact max_eq_right hm

/-- EXC-TMR-22 pin: the staged 497b shape (12s base, 20s max,
5 combo) applies at exactly 20s. -/
theorem comboScaledDuration_probe_497b :
    comboScaledDuration 12000 20000 5 = 20000 := by decide

/-- EXC-TMR-22 pin: a mid-combo scales linearly (2 of 5 of the
8s gap applies at 15.2s). -/
theorem comboScaledDuration_probe_mid :
    comboScaledDuration 12000 20000 2 = 15200 := by decide

/-- EXC-TMR-22 pin: scaling that lands below zero clamps to
zero (the `:741-742` clamp). -/
theorem comboScaledDuration_clamp_to_zero :
    comboScaledDuration 12000 0 5 = 0 := by decide

/-- A suppressed duration builds no holder. -/
theorem newHolder_of_none (sid caster : Nat)
    (effs : List (Option EffectState)) :
    newHolder sid caster none effs = none := rfl

/-- An application with no present effect builds no holder. -/
theorem newHolder_of_all_none (sid caster : Nat) (d : Int)
    (effs : List (Option EffectState))
    (h : effs.all Option.isNone = true) :
    newHolder sid caster (some d) effs = none := by
  simp [newHolder, h]

/-- A built holder starts with duration and max duration both at
the normalized value, effects as supplied. -/
theorem newHolder_of_some {sid caster : Nat} {d : Int}
    {effs : List (Option EffectState)}
    (h : effs.all Option.isNone = false) {hd : Holder}
    (hdh : newHolder sid caster (some d) effs = some hd) :
    hd.durationMs = d ∧ hd.maxDurationMs = d ∧ hd.effects = effs ∧
      hd.spellId = sid ∧ hd.caster = caster := by
  simp only [newHolder, h, Bool.false_eq_true, ite_false,
    Option.some.injEq] at hdh
  subst hdh
  exact ⟨rfl, rfl, rfl, rfl, rfl⟩

/-! ## AU-5 refresh (`refreshHolder`, `refreshFirst`) -/

/-- Refresh restores exactly the holder's own max duration. -/
theorem refreshHolder_duration (h : Holder) :
    (refreshHolder h).durationMs = h.maxDurationMs := rfl

/-- EXC-TMR-21 CLOSED (JEF-498): refresh restarts the periodic
phase — every held effect restarts with zero ticks and a
full-period timer, keeping type/amount/misc/period; max
duration and spell identity ride along unchanged. -/
theorem refreshHolder_effects (h : Holder) :
    (refreshHolder h).effects = h.effects.map (Option.map refreshEffect) ∧
      (refreshHolder h).maxDurationMs = h.maxDurationMs ∧
      (refreshHolder h).spellId = h.spellId := ⟨rfl, rfl, rfl⟩

/-- Refreshing twice is refreshing once (the restart is a fixed
point: ticks already zero, timer already full). -/
theorem refreshHolder_idem (h : Holder) :
    refreshHolder (refreshHolder h) = refreshHolder h := by
  obtain ⟨spellId, caster, durationMs, maxDurationMs, effects⟩ := h
  simp only [refreshHolder]
  congr 1
  induction effects with
  | nil => rfl
  | cons hd tl ih =>
    cases hd with
    | none =>
      simp only [List.map_cons, Option.map_none, ih]
    | some e =>
      have he : refreshEffect (refreshEffect e) = refreshEffect e := by
        cases e; rfl
      simp only [List.map_cons, Option.map_some, he, ih]

/-- From below the max, refresh never shortens a holder. -/
theorem refreshHolder_ge_of_le {h : Holder}
    (hle : h.durationMs ≤ h.maxDurationMs) :
    h.durationMs ≤ (refreshHolder h).durationMs := by
  rw [refreshHolder_duration]
  exact hle

/-- Refresh on the empty list finds nothing. -/
theorem refreshFirst_nil (sid caster : Nat) :
    refreshFirst [] sid caster = none := rfl

/-- A matching head refreshes in place, tail untouched. -/
theorem refreshFirst_head_match {h : Holder} {rest : List Holder}
    {sid caster : Nat}
    (hs : h.spellId = sid) (hc : h.caster = caster) :
    refreshFirst (h :: rest) sid caster =
      some (refreshHolder h :: rest) := by
  unfold refreshFirst
  simp [hs, hc]

/-- A non-matching head is kept and the search continues. -/
theorem refreshFirst_head_no_match {h : Holder}
    {rest : List Holder} {sid caster : Nat}
    (hm : ¬ (h.spellId = sid ∧ h.caster = caster)) :
    refreshFirst (h :: rest) sid caster =
      (refreshFirst rest sid caster).map (fun tail => h :: tail) := by
  have hcond : ¬ ((decide (h.spellId = sid) &&
      decide (h.caster = caster)) = true) := by
    simpa using hm
  rw [refreshFirst.eq_2, ite_eq_right hcond]

/-- If no holder matches, refresh finds nothing (the caller then
takes the fresh-apply path). -/
theorem refreshFirst_none_of_no_match {hs : List Holder}
    {sid caster : Nat}
    (h : ∀ x ∈ hs, ¬ (x.spellId = sid ∧ x.caster = caster)) :
    refreshFirst hs sid caster = none := by
  induction hs with
  | nil => rfl
  | cons y ys ih =>
      rw [refreshFirst_head_no_match (h y (by simp))]
      rw [ih (fun x hx => h x (by simp [hx]))]
      rfl

/-- A successful refresh preserves the holder count. -/
theorem refreshFirst_length {hs out : List Holder} {sid caster : Nat}
    (h : refreshFirst hs sid caster = some out) :
    out.length = hs.length := by
  induction hs generalizing out with
  | nil => simp [refreshFirst] at h
  | cons y ys ih =>
      by_cases hm : y.spellId = sid ∧ y.caster = caster
      · rw [refreshFirst_head_match hm.1 hm.2] at h
        injection h with h
        subst h
        simp
      · rw [refreshFirst_head_no_match hm] at h
        cases hrec : refreshFirst ys sid caster with
        | none => simp [hrec] at h
        | some tail =>
            simp only [hrec, Option.map_some, Option.some.injEq] at h
            subst h
            have := ih hrec
            simp [this]

/-- First-match pin: with two matching holders only the first is
refreshed; the second keeps its remaining duration. -/
theorem refreshFirst_first_only_pin :
    refreshFirst
        [{ expiringHolder with durationMs := 5 },
         { expiringHolder with durationMs := 7 }] 42 9 =
      some [{ expiringHolder with durationMs := 1000 },
            { expiringHolder with durationMs := 7 }] := by
  decide

/-! ## AU-1 effect step (`tickEffect`) -/

/-- A non-periodic effect passes through untouched. -/
theorem tickEffect_of_not_periodic {tgt : Nat} {h : Holder}
    {idx : Nat} {e : EffectState} (d : Nat)
    (hp : isPeriodic e = false) :
    tickEffect tgt h idx e d = (e, none) := by
  simp [tickEffect, hp]

/-- A periodic effect ticks exactly when the tick reaches its
countdown (boundary included). -/
theorem tickEffect_ticked_iff {tgt : Nat} {h : Holder} {idx : Nat}
    {e : EffectState} {d : Nat} (hp : isPeriodic e = true) :
    (tickEffect tgt h idx e d).2.isSome ↔
      e.periodicTimer ≤ (d : Int) := by
  have hs : (Timer.periodicStep e.periodicTimer
      (e.periodMs : Int) d).2 = true ↔
        e.periodicTimer ≤ (d : Int) :=
    Timer.periodicStep_ticked_iff _ _ _
  by_cases hf : e.periodicTimer ≤ (d : Int)
  · have hstep : (Timer.periodicStep e.periodicTimer
        (e.periodMs : Int) d).2 = true := hs.mpr hf
    simp [tickEffect, hp, hstep, hf]
  · have hstep : (Timer.periodicStep e.periodicTimer
        (e.periodMs : Int) d).2 = false := by
      cases hb : (Timer.periodicStep e.periodicTimer
          (e.periodMs : Int) d).2
      · rfl
      · exact absurd (hs.mp hb) hf
    simp [tickEffect, hp, hstep, hf]

/-- Fired: the tick counts once, the timer rearms by the shared
periodic step, and the tick payload carries this holder and
effect. -/
theorem tickEffect_of_fired {tgt : Nat} {h : Holder} {idx : Nat}
    {e : EffectState} {d : Nat} (hp : isPeriodic e = true)
    (hf : e.periodicTimer ≤ (d : Int)) :
    (tickEffect tgt h idx e d).1.periodicTicks =
        e.periodicTicks + 1 ∧
    (tickEffect tgt h idx e d).1.periodicTimer =
        (Timer.periodicStep e.periodicTimer (e.periodMs : Int) d).1 ∧
    (tickEffect tgt h idx e d).2 = some
      { target := tgt, caster := h.caster, spellId := h.spellId,
        auraType := e.auraType, amount := e.amount,
        effectIndex := idx, miscValue := e.miscValue } := by
  have hstep : (Timer.periodicStep e.periodicTimer
      (e.periodMs : Int) d).2 = true :=
    (Timer.periodicStep_ticked_iff _ _ _).mpr hf
  simp [tickEffect, hp, hstep]

/-- Not fired: the countdown decrements, nothing reports, the tick
count does not move. -/
theorem tickEffect_of_not_fired {tgt : Nat} {h : Holder}
    {idx : Nat} {e : EffectState} {d : Nat}
    (hp : isPeriodic e = true) (hf : (d : Int) < e.periodicTimer) :
    (tickEffect tgt h idx e d).2 = none ∧
    (tickEffect tgt h idx e d).1.periodicTimer =
        Timer.tickInt e.periodicTimer d ∧
    (tickEffect tgt h idx e d).1.periodicTicks =
        e.periodicTicks := by
  have hstep := Timer.periodicStep_eq_of_not_fired
    e.periodicTimer (e.periodMs : Int) d hf
  have hstep2 : (Timer.periodicStep e.periodicTimer
      (e.periodMs : Int) d).2 = false := by rw [hstep]
  have hstep1 : (Timer.periodicStep e.periodicTimer
      (e.periodMs : Int) d).1 = Timer.tickInt e.periodicTimer d := by
    rw [hstep]
  simp [tickEffect, hp, hstep2, hstep1]

/-- At most one tick per update however large the diff: the tick
count grows by at most one. -/
theorem tickEffect_ticks_le_succ (tgt : Nat) (h : Holder)
    (idx : Nat) (e : EffectState) (d : Nat) :
    (tickEffect tgt h idx e d).1.periodicTicks ≤
      e.periodicTicks + 1 := by
  by_cases hp : isPeriodic e = true
  · by_cases hf : e.periodicTimer ≤ (d : Int)
    · rw [(tickEffect_of_fired hp hf).1]
    · have hlt : (d : Int) < e.periodicTimer := by omega
      rw [(tickEffect_of_not_fired hp hlt).2.2]
      omega
  · have hpf : isPeriodic e = false := by
      cases hb : isPeriodic e
      · rfl
      · exact absurd hb hp
    rw [tickEffect_of_not_periodic d hpf]
    simp

/-- Exact schedule on a fresh periodic effect: one period after
apply it ticks and sits at a full period again. -/
theorem tickEffect_fresh_exact {tgt : Nat} {h : Holder}
    {idx : Nat} {e : EffectState} (hp : isPeriodic e = true)
    (hfresh : e.periodicTimer = (e.periodMs : Int))
    (hpos : 0 < e.periodMs) :
    (tickEffect tgt h idx e e.periodMs).2.isSome ∧
    (tickEffect tgt h idx e e.periodMs).1.periodicTimer =
        (e.periodMs : Int) ∧
    (tickEffect tgt h idx e e.periodMs).1.periodicTicks =
        e.periodicTicks + 1 := by
  have hf : e.periodicTimer ≤ ((e.periodMs : Nat) : Int) := by
    rw [hfresh]
  have hfire := tickEffect_of_fired (tgt := tgt) (h := h) (idx := idx) hp hf
  have hstep : (Timer.periodicStep e.periodicTimer
      (e.periodMs : Int) e.periodMs).1 = (e.periodMs : Int) := by
    have h1 : (Timer.periodicStep e.periodicTimer
        (e.periodMs : Int) e.periodMs).1 =
          e.periodicTimer + (e.periodMs : Int) -
            ((e.periodMs : Nat) : Int) := by
      apply Timer.periodicStep_fst_of_moderate
      · exact_mod_cast hpos
      · exact hf
      · rw [hfresh]
        have hpp : (0 : Int) ≤ (e.periodMs : Int) := by
          exact_mod_cast Nat.zero_le _
        omega
    rw [h1, hfresh]
    simp
  refine ⟨?_, ?_, hfire.1⟩
  · rw [hfire.2.2]
    simp
  · rw [hfire.2.1, hstep]

/-- One millisecond short on a fresh effect: no tick, one
millisecond remains. -/
theorem tickEffect_fresh_pred {tgt : Nat} {h : Holder} {idx : Nat}
    {e : EffectState} (hp : isPeriodic e = true)
    (hfresh : e.periodicTimer = (e.periodMs : Int))
    (hpos : 0 < e.periodMs) :
    (tickEffect tgt h idx e (e.periodMs - 1)).2 = none ∧
    (tickEffect tgt h idx e (e.periodMs - 1)).1.periodicTimer = 1 := by
  have hlt : (((e.periodMs - 1 : Nat)) : Int) < e.periodicTimer := by
    rw [hfresh]
    omega
  have hnf := tickEffect_of_not_fired (tgt := tgt) (h := h) (idx := idx) hp hlt
  refine ⟨hnf.1, ?_⟩
  rw [hnf.2.1]
  unfold Timer.tickInt
  rw [hfresh]
  omega

/-- Deep overshoot still ticks exactly once and restarts the
countdown at zero (AU-1 clamp at effect level). -/
theorem tickEffect_deep_overshoot {tgt : Nat} {h : Holder}
    {idx : Nat} {e : EffectState} {d : Nat}
    (hp : isPeriodic e = true)
    (hdeep : e.periodicTimer + (e.periodMs : Int) < (d : Int)) :
    (tickEffect tgt h idx e d).1.periodicTimer = 0 ∧
    (tickEffect tgt h idx e d).1.periodicTicks =
        e.periodicTicks + 1 ∧
    (tickEffect tgt h idx e d).2.isSome := by
  have hppos : (0 : Int) < (e.periodMs : Int) := by
    have hpp := (isPeriodic_iff.mp hp).1
    exact_mod_cast hpp
  have hf : e.periodicTimer ≤ (d : Int) := by omega
  have hfire := tickEffect_of_fired (tgt := tgt) (h := h) (idx := idx) hp hf
  have hstep : Timer.periodicStep e.periodicTimer
      (e.periodMs : Int) d = (0, true) :=
    Timer.periodicStep_of_deep hppos hdeep
  refine ⟨?_, hfire.1, ?_⟩
  · rw [hfire.2.1, hstep]
  · rw [hfire.2.2]
    simp

/-! ## AU-1 + AU-2 holder step (`tickHolder`) -/

/-- The holder step's stored duration and expiry flag are the
gated duration step, by definition. -/
theorem tickHolder_duration (tgt : Nat) (h : Holder) (d : Nat) :
    (tickHolder tgt h d).1.durationMs =
        (Timer.gatedTickInt h.durationMs d).1 ∧
    (tickHolder tgt h d).2.2 =
        (Timer.gatedTickInt h.durationMs d).2 := ⟨rfl, rfl⟩

/-- AU-2 boundaries end to end at holder level: expiry exactly
when a positive duration is reached by the tick. -/
theorem tickHolder_expired_iff {tgt : Nat} {h : Holder} {d : Nat} :
    (tickHolder tgt h d).2.2 = true ↔
      0 < h.durationMs ∧ h.durationMs ≤ (d : Int) := by
  rw [(tickHolder_duration tgt h d).2]
  by_cases hpos : 0 < h.durationMs
  · rw [Timer.gatedTickInt_expired_iff _ _ hpos]
    exact ⟨fun hh => ⟨hpos, hh⟩, fun hh => hh.2⟩
  · have hle : h.durationMs ≤ 0 := by omega
    rw [Timer.gatedTickInt_of_nonpos _ _ hle]
    simp [hpos]

/-- AU-2 boundary pair on the fixture: at 99 ms it lives with one
millisecond left, at 100 ms it expires. -/
theorem tickHolder_fixture_boundaries :
    (tickHolder 7 expiringHolder 99).2.2 = false ∧
    (tickHolder 7 expiringHolder 99).1.durationMs = 1 ∧
    (tickHolder 7 expiringHolder 100).2.2 = true ∧
    (tickHolder 7 expiringHolder 100).1.durationMs = 0 := by
  decide

/-- A permanent holder's duration never moves and never newly
expires (effects may still tick underneath). -/
theorem tickHolder_permanent {tgt : Nat} {h : Holder} (d : Nat)
    (hperm : h.durationMs = -1) :
    (tickHolder tgt h d).1.durationMs = -1 ∧
      (tickHolder tgt h d).2.2 = false := by
  rw [(tickHolder_duration tgt h d).1, (tickHolder_duration tgt h d).2]
  have hg : Timer.gatedTickInt h.durationMs d = (-1, false) := by
    rw [hperm]
    exact Timer.gatedTickInt_permanent d
  rw [hg]
  exact ⟨rfl, rfl⟩

/-- Expiry at holder level is monotone in the tick length. -/
theorem tickHolder_expired_mono_diff {tgt : Nat} {h : Holder}
    {d₁ d₂ : Nat} (hexp : (tickHolder tgt h d₁).2.2 = true)
    (hd : d₁ ≤ d₂) : (tickHolder tgt h d₂).2.2 = true := by
  rw [tickHolder_expired_iff] at hexp ⊢
  have hcast : ((d₁ : Int)) ≤ ((d₂ : Int)) := by exact_mod_cast hd
  exact ⟨hexp.1, by omega⟩

/-- Longer-lived holders expire no earlier: if the longer duration
expired, the shorter positive one did too (same effects). -/
theorem tickHolder_expired_anti_duration {tgt : Nat} {h : Holder}
    {short : Int} {d : Nat} (hpos : 0 < short)
    (hle : short ≤ h.durationMs)
    (hexp : (tickHolder tgt h d).2.2 = true) :
    (tickHolder tgt { h with durationMs := short } d).2.2 =
      true := by
  rw [tickHolder_expired_iff] at hexp ⊢
  change 0 < short ∧ short ≤ (d : Int)
  exact ⟨hpos, by omega⟩

/-- The holder step keeps identity fields and the effect-slot
count. -/
theorem tickHolder_preserves (tgt : Nat) (h : Holder) (d : Nat) :
    (tickHolder tgt h d).1.spellId = h.spellId ∧
    (tickHolder tgt h d).1.caster = h.caster ∧
    (tickHolder tgt h d).1.maxDurationMs = h.maxDurationMs ∧
    (tickHolder tgt h d).1.effects.length = h.effects.length := by
  refine ⟨rfl, rfl, rfl, ?_⟩
  simp [tickHolder, enumerate_length]

/-- A holder step collects at most one tick per effect slot. -/
theorem tickHolder_ticks_length_le (tgt : Nat) (h : Holder)
    (d : Nat) :
    (tickHolder tgt h d).2.1.length ≤ h.effects.length := by
  have h1 : (tickHolder tgt h d).2.1.length ≤
      ((enumerate h.effects).map (fun pair =>
        match pair.2 with
        | none => (none, none)
        | some e =>
          let r := tickEffect tgt h pair.1 e d
          (some r.1, r.2))).length := by
    apply List.length_filterMap_le
  have h2 : ((enumerate h.effects).map (fun pair =>
        match pair.2 with
        | none => (none, none)
        | some e =>
          let r := tickEffect tgt h pair.1 e d
          (some r.1, r.2))).length = h.effects.length := by
    rw [List.length_map, enumerate_length]
  omega

/-- Order pin inside one holder: effects tick before the duration
step decides expiry, so a holder expiring on this tick still
fires the tick due on it. -/
theorem tickHolder_expires_and_ticks_pin :
    (tickHolder 7 expiringHolder 100).2.2 = true ∧
    (tickHolder 7 expiringHolder 100).2.1.length = 1 ∧
    (tickHolder 7 expiringHolder 100).2.1.map
        PeriodicTick.spellId = [42] := by
  decide

/-! ## AU-4 sweep (`updateUnitAuras`, `orphanSweep`, `sweepOrder`) -/

/-- JEF-499b corpse-tick half, pinned: on a dead unit a
periodic effect still steps (timer advances, the due tick
collects) while the holder duration sits frozen and nothing is
removed. The frozen duration is the kept EXC-TMR-24
remainder. -/
theorem updateUnitAuras_dead :
    (updateUnitAuras 7 false [expiringHolder] 100).ticks.length = 1 ∧
    (updateUnitAuras 7 false [expiringHolder] 100).removalOrder = [] ∧
    (updateUnitAuras 7 false [expiringHolder] 100).holders =
      [{ expiringHolder with
          effects := [some { periodicEffect with
            periodicTimer := 100, periodicTicks := 1 }] }] := by
  decide

/-- No holders, no ticks, no removals. -/
theorem updateUnitAuras_nil (tgt : Nat) (d : Nat) :
    updateUnitAuras tgt true [] d =
      { holders := [], ticks := [], removalOrder := [] } := rfl

/-- Expiry-boundary pins at unit level: the fixture holder at
expiry minus one survives, at expiry it is swept as index 0. -/
theorem updateUnitAuras_fixture_boundaries :
    (updateUnitAuras 7 true [expiringHolder] 99).holders.length =
        1 ∧
    (updateUnitAuras 7 true [expiringHolder] 99).removalOrder =
        [] ∧
    (updateUnitAuras 7 true [expiringHolder] 100).holders = [] ∧
    (updateUnitAuras 7 true [expiringHolder] 100).removalOrder =
        [0] := by
  decide

/-- Back-to-front pin: two simultaneously expiring holders are
removed in descending index order. -/
theorem updateUnitAuras_removal_back_to_front_pin :
    (updateUnitAuras 7 true [expiringHolder, expiringHolder]
      100).removalOrder = [1, 0] ∧
    (updateUnitAuras 7 true [expiringHolder, expiringHolder]
      100).holders = [] := by
  decide

/-- Tick-before-sweep pin: ticks from a holder expiring on this
same update are still collected for application before removal. -/
theorem updateUnitAuras_ticks_before_sweep_pin :
    (updateUnitAuras 7 true [expiringHolder] 100).ticks.length =
        1 ∧
    (updateUnitAuras 7 true [expiringHolder] 100).removalOrder =
        [0] := by
  decide

/-- Removal order invariant on the fixture pair, kept set: the
survivor count can never grow past the input count (checked here
at a partial-expiry tick). -/
theorem updateUnitAuras_survivors_pin :
    (updateUnitAuras 7 true
      [expiringHolder, { expiringHolder with durationMs := 500 }]
      100).holders.length = 1 ∧
    (updateUnitAuras 7 true
      [expiringHolder, { expiringHolder with durationMs := 500 }]
      100).removalOrder = [0] := by
  decide

/-- EXC-TMR-19 CLOSED pin (JEF-497a, restated JEF-548b): a
non-permanent holder diminished to duration 0 of a positive
max is swept on its next update, and its due tick still
fires first (tick-before-sweep for the zero case, matching
the Rust `update_auras` zero arm and C++
`Objects/Unit.cpp:2929-2932`). A 0/0 holder is
unconstructible post-clamp (the 0-row builds 300/300), so
the fixture carries the diminished modded-to-0 state. -/
theorem updateUnitAuras_zero_swept :
    (updateUnitAuras 7 true
      [{ expiringHolder with durationMs := 0 }]
      100).holders = [] ∧
    (updateUnitAuras 7 true
      [{ expiringHolder with durationMs := 0 }]
      100).removalOrder = [0] ∧
    (updateUnitAuras 7 true
      [{ expiringHolder with durationMs := 0 }]
      100).ticks.length = 1 := by
  decide

/-- The orphan pre-pass on the empty list. -/
theorem orphanSweep_nil : orphanSweep [] = ([], []) := rfl

/-- Orphan removal is back-to-front and leaves unflagged holders
before any ticking (mixed pin). -/
theorem orphanSweep_pins :
    orphanSweep [(expiringHolder, false), (expiringHolder, true),
        (expiringHolder, false)] =
      ([expiringHolder, expiringHolder], [1]) ∧
    orphanSweep [(expiringHolder, true), (expiringHolder, true)] =
      ([], [1, 0]) ∧
    orphanSweep [(expiringHolder, false)] =
      ([expiringHolder], []) := by
  decide

/-- The global sweep is a permutation of its input: nothing is
dropped or duplicated by sorting. -/
theorem sweepOrder_perm (l : List (Nat × Nat)) :
    (sweepOrder l).Perm l :=
  List.mergeSort_perm _ _

/-- Sorting preserves the removal count. -/
theorem sweepOrder_length (l : List (Nat × Nat)) :
    (sweepOrder l).length = l.length :=
  List.length_mergeSort _

/-- Sorting preserves membership exactly. -/
theorem sweepOrder_mem_iff {l : List (Nat × Nat)} {x : Nat × Nat} :
    x ∈ sweepOrder l ↔ x ∈ l :=
  (sweepOrder_perm l).mem_iff

/-- Descending order invariant: in the swept list every earlier
pair's index is at least every later pair's, pairwise — removals
visit higher holder indices first, across units. -/
theorem sweepOrder_pairwise_desc (l : List (Nat × Nat)) :
    List.Pairwise (fun a b => b.2 ≤ a.2) (sweepOrder l) := by
  have h := List.pairwise_mergeSort
    (l := l) (le := fun a b : Nat × Nat => decide (b.2 ≤ a.2))
    (by intro a b c hab hbc; simp_all; omega)
    (by intro a b; simp; omega)
  simpa [sweepOrder] using h

/-- Sweep pins: descending by index, and equal-index entries keep
their collection order. -/
theorem sweepOrder_pins :
    sweepOrder [(1, 0), (2, 2), (3, 1)] = [(2, 2), (3, 1), (1, 0)] ∧
    sweepOrder [(10, 1), (20, 1), (30, 0)] =
      [(10, 1), (20, 1), (30, 0)] ∧
    sweepOrder [] = [] := by
  refine ⟨?_, ?_, ?_⟩ <;> simp [sweepOrder, List.mergeSort]

/-! ## AU-4 + AU-6 global update (`updateAuras`, `mapTickPhaseOrder`) -/

/-- No units: no per-unit results, ticks, or removals. -/
theorem updateAuras_nil (d : Nat) :
    updateAuras [] d = { perUnit := [], ticks := [], removals := [] } := by
  simp [updateAuras, sweepOrder]

/-- Fixture: a holder carrying no effect (nothing to step on
the corpse arm). -/
def idleHolder : Holder :=
  { expiringHolder with effects := [(none : Option EffectState)] }

/-- A single dead unit carrying no periodic effect passes
through whole with no ticks or removals (JEF-499b corpse arm:
nothing steps; durations frozen). -/
theorem updateAuras_dead_unit :
    (updateAuras [(7, false, [idleHolder])] 100).ticks = [] ∧
      (updateAuras [(7, false, [idleHolder])] 100).removals = [] ∧
      (updateAuras [(7, false, [idleHolder])] 100).perUnit =
        [(7, UnitStep.mk [idleHolder] [] [])] := by
  -- `decide` evaluates the tick/holder projections, but the kernel
  -- cannot reduce `mergeSort` inside a `removals = []` decision,
  -- so that arm goes through the `sweepOrder` simp lemmas
  -- (`sweepOrder_pins` precedent).
  refine ⟨?_, ?_, ?_⟩
  · decide
  · simp [updateAuras, updateUnitAuras, tickCorpseHolder, sweepOrder,
      List.mergeSort_nil]
  · decide

/-- JEF-499b corpse-tick half at map level: a dead unit's due
tick collects globally with no removals. -/
theorem updateAuras_dead_unit_ticks :
    (updateAuras [(7, false, [expiringHolder])] 100).ticks.length = 1 ∧
    (updateAuras [(7, false, [expiringHolder])] 100).removals = [] := by
  -- Same split as `updateAuras_dead_unit`: `decide` for the tick
  -- count, simp lemmas for the `mergeSort` arm.
  refine ⟨?_, ?_⟩
  · decide
  · simp [updateAuras, updateUnitAuras, tickCorpseHolder, sweepOrder,
      List.mergeSort_nil]

/-- Global removal count: sorting interleaves but the total number
of removals is exactly the sum over units. -/
theorem updateAuras_removals_length
    (units : List (Nat × Bool × List Holder)) (d : Nat) :
    (updateAuras units d).removals.length =
      ((updateAuras units d).perUnit.map
        (fun p => p.2.removalOrder.length)).sum := by
  unfold updateAuras
  simp [sweepOrder_length, List.length_flatMap, List.length_map,
    List.length_reverse]

/-- Global interleave pin: two units each expiring a holder at
index 0 sweep in collection order, and both ticks land. -/
theorem updateAuras_two_units_pin :
    (updateAuras [(7, true, [expiringHolder]),
        (8, true, [expiringHolder])] 100).removals.length = 2 ∧
    (updateAuras [(7, true, [expiringHolder]),
        (8, true, [expiringHolder])] 100).ticks.length = 2 := by
  have hlen := updateAuras_removals_length
    [(7, true, [expiringHolder]), (8, true, [expiringHolder])] 100
  constructor
  · rw [hlen]
    decide
  · decide

/-- AU-6: the map-tick phase order is swings, then casts, then
auras. -/
theorem mapTickPhaseOrder_eq :
    mapTickPhaseOrder =
      [TickPhase.swing, TickPhase.casts, TickPhase.auras] := rfl

/-! ## CS-9 holder half (`shortenHolder`, `delayAuraHolders`) -/

/-- The shortened duration is the floored cut. -/
theorem shortenHolder_duration (h : Holder) (delay : Int) :
    (shortenHolder h delay).durationMs =
      (Timer.shortenFloored h.durationMs delay).1 := rfl

/-- Shortening keeps identity and max duration fields. -/
theorem shortenHolder_preserves (h : Holder) (delay : Int) :
    (shortenHolder h delay).spellId = h.spellId ∧
    (shortenHolder h delay).caster = h.caster ∧
    (shortenHolder h delay).maxDurationMs = h.maxDurationMs ∧
    (shortenHolder h delay).effects.length = h.effects.length := by
  refine ⟨rfl, rfl, rfl, ?_⟩
  simp [shortenHolder]

/-- A shortened duration never goes below zero. -/
theorem shortenHolder_duration_nonneg (h : Holder) (delay : Int) :
    0 ≤ (shortenHolder h delay).durationMs := by
  rw [shortenHolder_duration]
  exact Timer.shortenFloored_nonneg _ _

/-- With non-negative duration and delay, shortening never adds
time; and a larger delay never leaves more (duration
antitonicity in the cut). -/
theorem shortenHolder_duration_anti_delay {h : Holder}
    {d₁ d₂ : Int} (hle : d₁ ≤ d₂) :
    (shortenHolder h d₂).durationMs ≤
      (shortenHolder h d₁).durationMs := by
  rw [shortenHolder_duration, shortenHolder_duration]
  exact Timer.shortenFloored_anti_delay hle

/-- From a non-negative duration and delay, the shortened holder
has no more time than it started with. -/
theorem shortenHolder_duration_le {h : Holder} {delay : Int}
    (h0 : 0 ≤ h.durationMs) (hd : 0 ≤ delay) :
    (shortenHolder h delay).durationMs ≤ h.durationMs := by
  rw [shortenHolder_duration]
  exact Timer.shortenFloored_le _ _ h0 hd

/-- A non-periodic effect is left exactly as it was by holder
shortening. -/
theorem shortenHolder_nonperiodic_single {h : Holder}
    {e : EffectState} (heff : h.effects = [some e])
    (hp : isPeriodic e = false) (delay : Int) :
    (shortenHolder h delay).effects = [some e] := by
  simp [shortenHolder, heff, hp]

/-- A periodic effect's countdown realigns to the new duration by
the shared modulo rule. -/
theorem shortenHolder_periodic_single {h : Holder}
    {e : EffectState} (heff : h.effects = [some e])
    (hp : isPeriodic e = true) (delay : Int) :
    (shortenHolder h delay).effects =
      [some { e with periodicTimer := (Timer.realignTimer
          (Timer.shortenFloored h.durationMs delay).1
          (e.periodMs : Int)) }] := by
  simp [shortenHolder, heff, hp]

/-- Shortened to zero, a periodic timer realigns to a full period
(the holder is swept before it could fire). -/
theorem shortenHolder_to_zero_periodic_timer {h : Holder}
    {e : EffectState} (heff : h.effects = [some e])
    (hp : isPeriodic e = true) {delay : Int}
    (hz : (Timer.shortenFloored h.durationMs delay).1 = 0)
    {e' : EffectState}
    (he' : (shortenHolder h delay).effects = [some e']) :
    e'.periodicTimer = (e.periodMs : Int) := by
  rw [shortenHolder_periodic_single heff hp] at he'
  injection he' with he'
  have hX := Option.some.inj he'
  have hpt : e'.periodicTimer = Timer.realignTimer
      (Timer.shortenFloored h.durationMs delay).1
      (e.periodMs : Int) := by
    rw [← hX]
  rw [hpt, hz, Timer.realignTimer_zero_duration]

/-- Holder shortening preserves the holder count. -/
theorem delayAuraHolders_length (hs : List Holder) (sid caster : Nat)
    (delay : Int) :
    (delayAuraHolders hs sid caster delay).length = hs.length := by
  simp [delayAuraHolders]

/-- Holders failing the match (wrong spell, wrong caster, or a
non-positive duration — permanent holders included) are skipped
whole. -/
theorem delayAuraHolders_of_no_match {hs : List Holder}
    {sid caster : Nat} (delay : Int)
    (hmatch : ∀ x ∈ hs,
      x.spellId ≠ sid ∨ x.caster ≠ caster ∨ x.durationMs ≤ 0) :
    delayAuraHolders hs sid caster delay = hs := by
  unfold delayAuraHolders
  induction hs with
  | nil => rfl
  | cons y ys ih =>
      have hy := hmatch y (by simp)
      have hcond : (y.spellId ≠ sid || y.caster ≠ caster ||
          decide (y.durationMs ≤ 0)) = true := by
        rcases hy with h | h | h <;> simp [h]
      have ih' := ih (fun x hx => hmatch x (by simp [hx]))
      rw [List.map_cons, ih']
      congr 1
      exact ite_eq_left hcond

/-- A matching positive holder is shortened by exactly the shared
rule. -/
theorem delayAuraHolders_match_single {h : Holder}
    {sid caster : Nat} (delay : Int) (hs : h.spellId = sid)
    (hc : h.caster = caster) (hpos : 0 < h.durationMs) :
    delayAuraHolders [h] sid caster delay =
      [shortenHolder h delay] := by
  simp [delayAuraHolders, hs, hc, hpos]

/-- A permanent matching holder is skipped: no duration cut and,
because the skip is whole-holder, no periodic realign either. -/
theorem delayAuraHolders_permanent_skipped (delay : Int) :
    delayAuraHolders [{ expiringHolder with durationMs := -1 }]
        42 9 delay =
      [{ expiringHolder with durationMs := -1 }] := by
  apply delayAuraHolders_of_no_match
  intro x hx
  simp only [List.mem_singleton] at hx
  subst hx
  exact Or.inr (Or.inr (by decide))

/-! ## CS-4 interrupted-end removal (`removeHoldersByCasterSpell`) -/

/-- Membership characterization: exactly the non-matching
holders survive. -/
theorem removeHoldersByCasterSpell_mem {hs : List Holder}
    {sid caster : Nat} {h : Holder} :
    h ∈ removeHoldersByCasterSpell hs sid caster ↔
      h ∈ hs ∧ ¬(h.spellId = sid ∧ h.caster = caster) := by
  unfold removeHoldersByCasterSpell
  rw [List.mem_filter]
  by_cases hm : h.spellId = sid ∧ h.caster = caster
  · simp [hm]
  · simp [hm]

/-- Removal never adds holders. -/
theorem removeHoldersByCasterSpell_length_le (hs : List Holder)
    (sid caster : Nat) :
    (removeHoldersByCasterSpell hs sid caster).length ≤ hs.length := by
  unfold removeHoldersByCasterSpell
  exact List.length_filter_le _ _

/-- Removing from the empty unit is empty. -/
theorem removeHoldersByCasterSpell_nil (sid caster : Nat) :
    removeHoldersByCasterSpell [] sid caster = [] := rfl

/-- With no matching holder the unit is unchanged. -/
theorem removeHoldersByCasterSpell_of_no_match {hs : List Holder}
    {sid caster : Nat}
    (hmatch : ∀ x ∈ hs, ¬(x.spellId = sid ∧ x.caster = caster)) :
    removeHoldersByCasterSpell hs sid caster = hs := by
  rw [removeHoldersByCasterSpell, List.filter_eq_self]
  intro x hx
  simp [hmatch x hx]

/-- Pin: the matching holder is removed. -/
theorem removeHoldersByCasterSpell_single_match :
    removeHoldersByCasterSpell [chanHolder] 9815 0 = [] := by
  decide

/-- Pin: the decoy (other spell) and the other-caster holder
survive, in unit order. -/
theorem removeHoldersByCasterSpell_keeps_nonmatching :
    removeHoldersByCasterSpell
        [chanHolder, chanDecoy, chanOtherCaster] 9815 0 =
      [chanDecoy, chanOtherCaster] := by
  decide

/-- End-to-end pin: shorten-then-remove on the ending cut. The
matching holder shortens first (5000 → 4000) and is then
removed; the decoy passes both steps untouched. -/
theorem shortenThenRemove_ended_pin :
    removeHoldersByCasterSpell
        (delayAuraHolders [chanHolder, chanDecoy] 9815 0 1000)
        9815 0 = [chanDecoy] := by
  decide

end AzerothSpec.Aura
