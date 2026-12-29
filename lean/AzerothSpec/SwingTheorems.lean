import Mathlib.Tactic
import AzerothSpec.Swing
import AzerothSpec.TimerTheorems

/-!
Swing timer theorems (timers seam, slice W3-s3) — proven
properties of the model in `AzerothSpec.Swing` (reqs SW-1..SW-4,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result assumes
anything about Rust or C++ code: fidelity of the model is
established by the slice-W3-s4 golden traces, not by extra
assumptions in this file. The audit for every theorem below lives
in `AzerothSpec.TimerAxiomAudit` (`#print axioms`).

Named exceptions stay named, never closed — with one exception
closed by its fix: EXC-TMR-2 (at `updateMelee_both_separate`) now
pins the C++ separation itself (main swings, ready off-hand
pushed to 200, no same-tick double swing), closed by JEF-542.
EXC-TMR-5 was pinned at `attackStart` and is closed for fresh
entry by JEF-495 (off-hand delay, main untouched); the
switch-victim off-hand delay is closed by JEF-542 (unconditional
oracle tail).
The W3-s2 off-hand gating parity candidate (the off-hand could
only swing on a main-swing tick) was fixed by JEF-321: Rust now
fires the hands independently like C++, proven at
`updateMelee_offhand_independent` below. JEF-561 adds the
weapon-swap reset (`swapReset`), main/off only; the ranged arm
stays EXC-TMR-1 (no third countdown).
-/
namespace AzerothSpec.Swing

/-- Fixture: every melee gate passes, dual-wielding, with distinct
main/off attack-time fields. Branch theorems specialize it by
flipping one field. -/
def readyInputs : MeleeInputs where
  hasVictim := true
  attackerAlive := true
  victimAlive := true
  castOccupied := false
  meleeBlocked := false
  canReach := true
  badFacing := false
  haveOffhand := true
  mainField := 2000
  offField := 1500

/-! ## Recorded constants -/

/-- The default swing interval stays 2000 ms. -/
theorem defaultAttackTimeMs_eq : defaultAttackTimeMs = 2000 := rfl

/-- The EXC-TMR-2 separation value stays exactly the named 200 ms
record (C++ only; never applied by the model). -/
theorem excTmr2AttackDisplayDelayMs_eq :
    excTmr2AttackDisplayDelayMs = 200 := rfl

/-- The JEF-496 push-out delay stays exactly the 100 ms floor
(C++ `max(batch, 100)` with the batching interval unmodeled). -/
theorem delayAutoAttacksMs_eq : delayAutoAttacksMs = 100 := rfl

/-- The four haste aura-type ids and the HASTE spell-mod op id. -/
theorem haste_ids :
    auraModAttackSpeed = 9 ∧ auraModMeleeHaste = 138 ∧
      auraModRangedHaste = 140 ∧ auraModRangedAmmoHaste = 141 ∧
      spellmodHaste = 23 := ⟨rfl, rfl, rfl, rfl, rfl⟩

/-! ## SW-1 decrement (`tickTimers`) -/

/-- SW-1 main component: the saturating decrement. -/
theorem tickTimers_main (s : SwingTimers) (d : Nat) :
    (tickTimers s d).main = Timer.tickNat s.main d := rfl

/-- SW-1 off component. -/
theorem tickTimers_off (s : SwingTimers) (d : Nat) :
    (tickTimers s d).off = Timer.tickNat s.off d := rfl

/-- A zero-length tick changes neither timer. -/
theorem tickTimers_zero_diff (s : SwingTimers) :
    tickTimers s 0 = s := by
  cases s
  rfl

/-- Successive ticks compose into one tick of the summed length,
for both timers at once. -/
theorem tickTimers_add (s : SwingTimers) (a b : Nat) :
    tickTimers (tickTimers s a) b = tickTimers s (a + b) := by
  cases s
  simp [tickTimers, Timer.tickNat_add]

/-- Neither timer ever grows under a tick. -/
theorem tickTimers_le (s : SwingTimers) (d : Nat) :
    (tickTimers s d).main ≤ s.main ∧ (tickTimers s d).off ≤ s.off :=
  ⟨Timer.tickNat_le _ _, Timer.tickNat_le _ _⟩

/-- Main readiness after a tick is exactly the boundary test. -/
theorem mainReady_tickTimers_iff {s : SwingTimers} {d : Nat} :
    mainReady (tickTimers s d) = true ↔ s.main ≤ d := by
  simp only [mainReady, tickTimers_main, Timer.readyNat_tickNat_iff]

/-- Off readiness after a tick is exactly the boundary test. -/
theorem offReady_tickTimers_iff {s : SwingTimers} {d : Nat} :
    offReady (tickTimers s d) = true ↔ s.off ≤ d := by
  simp only [offReady, tickTimers_off, Timer.readyNat_tickNat_iff]

/-- Exact schedule: ticking by exactly the main remainder makes
the main hand ready on this tick. -/
theorem tickTimers_exact_main (s : SwingTimers) :
    mainReady (tickTimers s s.main) = true := by
  rw [mainReady_tickTimers_iff]

/-- One millisecond short of the main schedule leaves exactly one
millisecond and no readiness. -/
theorem tickTimers_pred_main {s : SwingTimers} (h : 0 < s.main) :
    (tickTimers s (s.main - 1)).main = 1 ∧
      mainReady (tickTimers s (s.main - 1)) = false := by
  have hm1 : (tickTimers s (s.main - 1)).main = 1 :=
    Timer.tickNat_pred h
  exact ⟨hm1, by simp [mainReady, Timer.readyNat, hm1]⟩

/-- Duration monotonicity across the pair: componentwise longer
timers stay componentwise longer under the same tick. -/
theorem tickTimers_mono {s t : SwingTimers} {d : Nat}
    (hm : s.main ≤ t.main) (ho : s.off ≤ t.off) :
    (tickTimers s d).main ≤ (tickTimers t d).main ∧
      (tickTimers s d).off ≤ (tickTimers t d).off :=
  ⟨Timer.tickNat_mono_t hm, Timer.tickNat_mono_t ho⟩

/-! ## Combat entry (`attackStart`, EXC-TMR-5 closed for fresh
entry by JEF-495; switch-victim delay closed by JEF-542) -/

/-- Switching victims with an off-hand equipped delays the
off-hand to a full interval (JEF-542 scope-add closes the 495
residual: the `Unit.cpp:4741-4744` tail is unconditional). -/
theorem attackStart_of_hadVictim_armed (s : SwingTimers)
    (offField : Rat) :
    attackStart s true true offField
      = { s with off := swingTimeMs offField } := by
  simp [attackStart]

/-- Switching victims without an off-hand weapon keeps both
timers (nothing to delay). -/
theorem attackStart_of_hadVictim_unarmed (s : SwingTimers)
    (offField : Rat) :
    attackStart s true false offField = s := by
  simp [attackStart]

/-- Fresh entry without an off-hand weapon keeps both timers
(main untouched, nothing to delay). -/
theorem attackStart_of_noVictim_unarmed (s : SwingTimers)
    (offField : Rat) :
    attackStart s false false offField = s := by
  simp [attackStart]

/-- Fresh entry with an off-hand weapon delays the off-hand to a
full interval and leaves the main timer alone (JEF-495 pin:
C++ `Unit.cpp:4742-4744`). -/
theorem attackStart_of_noVictim_armed (s : SwingTimers)
    (offField : Rat) :
    attackStart s false true offField
      = { s with off := swingTimeMs offField } ∧
      (attackStart s false true offField).main = s.main := by
  simp [attackStart]

/-! ## SW-2 swing interval (`swingTimeMs`) -/

/-- A non-positive attack-time field takes the 2000 ms default. -/
theorem swingTimeMs_of_nonpos {field : Rat} (h : field ≤ 0) :
    swingTimeMs field = defaultAttackTimeMs := by
  unfold swingTimeMs
  rw [ite_eq_right (by linarith)]

/-- A positive field truncates to whole milliseconds. -/
theorem swingTimeMs_of_pos {field : Rat} (h : 0 < field) :
    swingTimeMs field = Timer.truncToNat field := by
  unfold swingTimeMs
  rw [ite_eq_left h]

/-- Pins: the default itself, a zero field, and truncation of a
fractional field. -/
theorem swingTimeMs_pins :
    swingTimeMs 2000 = 2000 ∧ swingTimeMs 0 = 2000 ∧
      swingTimeMs (3 / 2 : Rat) = 1 := by
  refine ⟨?_, ?_, ?_⟩ <;>
    norm_num [swingTimeMs, Timer.truncToNat, Timer.ratFloor,
      defaultAttackTimeMs]

/-! ## SW-3 haste (`hasteFactor`, `hastePcts`, `refreshAttackTimes`) -/

/-- A zero haste amount is neutral. -/
theorem hasteFactor_zero : hasteFactor 0 = 1 := by
  simp [hasteFactor]

/-- Positive branch equation. -/
theorem hasteFactor_of_pos {amt : Int} (h : 0 < amt) :
    hasteFactor amt = 100 / (100 + (amt : Rat)) := by
  unfold hasteFactor
  rw [ite_eq_left h]

/-- Negative branch equation. -/
theorem hasteFactor_of_neg {amt : Int} (h : amt < 0) :
    hasteFactor amt = (100 - (amt : Rat)) / 100 := by
  unfold hasteFactor
  rw [ite_eq_right (by omega), ite_eq_left h]

/-- Haste speeds swings up: a positive amount gives a multiplier
strictly inside `(0, 1)`. -/
theorem hasteFactor_pos_bounds {amt : Int} (h : 0 < amt) :
    0 < hasteFactor amt ∧ hasteFactor amt < 1 := by
  rw [hasteFactor_of_pos h]
  have hamt : (0 : Rat) < (amt : Rat) := by exact_mod_cast h
  have hden : (0 : Rat) < 100 + (amt : Rat) := by linarith
  constructor
  · positivity
  · rw [div_lt_one hden]
    linarith

/-- A negative amount is a slow: the multiplier is strictly above
`1`. -/
theorem hasteFactor_neg_gt_one {amt : Int} (h : amt < 0) :
    1 < hasteFactor amt := by
  rw [hasteFactor_of_neg h]
  have hamt : ((amt : Rat)) < 0 := by exact_mod_cast h
  rw [one_lt_div (by norm_num : (0 : Rat) < 100)]
  linarith

/-- The multiplier is positive at every amount, so folding haste
effects can never zero or negate a swing interval through the pct
triple. -/
theorem hasteFactor_pos (amt : Int) : 0 < hasteFactor amt := by
  rcases lt_trichotomy amt 0 with h | h | h
  · have h1 := hasteFactor_neg_gt_one h
    linarith
  · subst h
    rw [hasteFactor_zero]
    norm_num
  · exact (hasteFactor_pos_bounds h).1

/-- More haste is monotone the right way on the positive branch: a
larger positive amount gives a smaller (faster) multiplier. -/
theorem hasteFactor_anti_of_pos {a b : Int} (ha : 0 < a)
    (hab : a ≤ b) : hasteFactor b ≤ hasteFactor a := by
  have hb : 0 < b := by omega
  rw [hasteFactor_of_pos ha, hasteFactor_of_pos hb]
  have haR : (0 : Rat) < 100 + (a : Rat) := by
    have : (0 : Rat) < (a : Rat) := by exact_mod_cast ha
    linarith
  have hbR : (0 : Rat) < 100 + (b : Rat) := by
    have : (0 : Rat) < (b : Rat) := by exact_mod_cast hb
    linarith
  have hle : (a : Rat) ≤ (b : Rat) := by exact_mod_cast hab
  gcongr

/-- No held effects means the neutral pct triple. -/
theorem hastePcts_nil : hastePcts [] = neutralPct := rfl

/-- One attack-speed effect hastes all three slots by its factor. -/
theorem hastePcts_single_attackSpeed (amt : Int) :
    hastePcts [(auraModAttackSpeed, amt)] =
      { main := hasteFactor amt, off := hasteFactor amt,
        ranged := hasteFactor amt } := by
  simp [hastePcts, hasteStep, neutralPct, auraModAttackSpeed,
    auraModMeleeHaste, auraModRangedHaste, auraModRangedAmmoHaste]

/-- Melee haste never touches the ranged slot. -/
theorem hasteStep_melee_ranged (p : AttackSpeedPct) (amt : Int) :
    (hasteStep p auraModMeleeHaste amt).ranged = p.ranged := by
  simp [hasteStep, auraModAttackSpeed, auraModMeleeHaste,
    auraModRangedHaste, auraModRangedAmmoHaste]

/-- An aura type routed nowhere leaves the triple untouched. -/
theorem hasteStep_of_unrouted {p : AttackSpeedPct} {t : Nat}
    (amt : Int)
    (h9 : t ≠ auraModAttackSpeed) (h138 : t ≠ auraModMeleeHaste)
    (h140 : t ≠ auraModRangedHaste) (h141 : t ≠ auraModRangedAmmoHaste) :
    hasteStep p t amt = p := by
  cases p
  simp [hasteStep, h9, h138, h140, h141]

/-- The neutral triple really is all ones. -/
theorem neutralPct_fields :
    neutralPct.main = 1 ∧ neutralPct.off = 1 ∧ neutralPct.ranged = 1 :=
  ⟨rfl, rfl, rfl⟩

/-- Rescale skips: equal pcts, a zero old pct, and a zero field
each leave the slot alone. -/
theorem rescaleSlot_skips (cur old new : Rat) :
    rescaleSlot cur old old = cur ∧ rescaleSlot cur 0 new = cur ∧
      rescaleSlot 0 old new = 0 := by
  simp [rescaleSlot]

/-- Rescale active branch: the old-to-new ratio. -/
theorem rescaleSlot_of_active {cur old new : Rat}
    (h1 : old ≠ 0) (h2 : old ≠ new) (h3 : cur ≠ 0) :
    rescaleSlot cur old new = cur / old * new := by
  unfold rescaleSlot
  simp [h1, h2, h3]

/-- An unchanged pct triple leaves every attack-time field alone. -/
theorem refreshAttackTimes_of_eq (fields : AttackTimeFields)
    (p : AttackSpeedPct) : refreshAttackTimes fields p p = fields := by
  simp [refreshAttackTimes]

/-- A changed triple rescales the main field through the slot
ratio. -/
theorem refreshAttackTimes_main {fields : AttackTimeFields}
    {old new : AttackSpeedPct} (h : old ≠ new) :
    (refreshAttackTimes fields old new).main =
      rescaleSlot fields.main old.main new.main := by
  simp [refreshAttackTimes, h]

/-! ## SW-2 + SW-4 melee step (`updateMelee`) -/

/-- The idle outcome keeps the timers and reports nothing. -/
theorem meleeIdle_fields (s : SwingTimers) :
    (meleeIdle s).timers = s ∧ (meleeIdle s).mainSwung = false ∧
      (meleeIdle s).offSwung = false ∧ (meleeIdle s).stopped = false :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- No victim: idle, timers untouched. -/
theorem updateMelee_of_noVictim {s : SwingTimers}
    {inp : MeleeInputs} (h : inp.hasVictim = false) :
    updateMelee s inp = meleeIdle s := by
  simp [updateMelee, h]

/-- Either side dead: stopped, and the timers are untouched
(`attack_stop` never writes them). -/
theorem updateMelee_of_dead {s : SwingTimers} {inp : MeleeInputs}
    (hv : inp.hasVictim = true)
    (hd : inp.attackerAlive = false ∨ inp.victimAlive = false) :
    updateMelee s inp = { meleeIdle s with stopped := true } := by
  rcases hd with h | h <;> simp [updateMelee, hv, h]

/-- SW-4: a cast in the current-cast slot blocks every swing, and
the step itself writes no timer (SW-1 keeps ticking underneath, so
the held swing is due the tick the cast ends). -/
theorem updateMelee_of_castOccupied {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = true) :
    updateMelee s inp = meleeIdle s := by
  simp [updateMelee, hv, ha, hva, hc]

/-- The script/fleeing block is likewise a pure idle. -/
theorem updateMelee_of_meleeBlocked {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = true) :
    updateMelee s inp = meleeIdle s := by
  simp [updateMelee, hv, ha, hva, hc, hb]

/-- Out of reach with a ready main timer: no swing, and the
ready main timer is pushed out to `delayAutoAttacksMs` (JEF-496:
`DelayAutoAttacks`, `Unit.cpp:378-386`, called at :433; the
batching interval is unmodeled, 100 ms floor). EXC-TMR-6 narrowed:
only the cant-attack (`:447`) arm stays unmodeled; the facing
(`:440`) arm is modeled below (JEF-543 arm 1). -/
theorem updateMelee_of_not_canReach {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hr : inp.canReach = false) (hm : s.main = 0) :
    (updateMelee s inp).timers.main = delayAutoAttacksMs ∧
      (updateMelee s inp).mainSwung = false ∧
      (updateMelee s inp).offSwung = false ∧
      (updateMelee s inp).stopped = false := by
  have hmr : mainReady s = true := by
    simp [mainReady, Timer.readyNat, hm]
  simp [updateMelee, hv, ha, hva, hc, hb, hr, hmr, meleeIdle]

/-- Out of reach with a ready off-hand (dual-wielding): no swing,
and the ready off timer is pushed out to `delayAutoAttacksMs`
(JEF-496, same oracle arms as the main-hand pin). -/
theorem updateMelee_of_not_canReach_off {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hr : inp.canReach = false) (hof : inp.haveOffhand = true)
    (ho : s.off = 0) :
    (updateMelee s inp).timers.off = delayAutoAttacksMs ∧
      (updateMelee s inp).mainSwung = false ∧
      (updateMelee s inp).offSwung = false ∧
      (updateMelee s inp).stopped = false := by
  have hor : offReady s = true := by
    simp [offReady, Timer.readyNat, ho]
  simp [updateMelee, hv, ha, hva, hc, hb, hr, hof, hor, meleeIdle]

/-- Unfaced with a ready main timer: no swing, and the ready main
timer is pushed out to `delayAutoAttacksMs` (JEF-543 arm 1:
BAD_FACING arm, `Unit.cpp:438-444`, same `DelayAutoAttacks`
push-out as the reach arm; EXC-TMR-7 CLOSED for suppression).
The reach arm fires first: this pin takes a reachable victim. -/
theorem updateMelee_of_badFacing {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hre : inp.canReach = true) (hbf : inp.badFacing = true)
    (hm : s.main = 0) :
    (updateMelee s inp).timers.main = delayAutoAttacksMs ∧
      (updateMelee s inp).mainSwung = false ∧
      (updateMelee s inp).offSwung = false ∧
      (updateMelee s inp).stopped = false := by
  have hmr : mainReady s = true := by
    simp [mainReady, Timer.readyNat, hm]
  simp [updateMelee, hv, ha, hva, hc, hb, hre, hbf, hmr, meleeIdle]

/-- Unfaced with a ready off-hand (dual-wielding): no swing, and
the ready off timer is pushed out to `delayAutoAttacksMs`
(JEF-543 arm 1, same oracle arms as the main-hand pin). -/
theorem updateMelee_of_badFacing_off {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hre : inp.canReach = true) (hbf : inp.badFacing = true)
    (hof : inp.haveOffhand = true)
    (ho : s.off = 0) :
    (updateMelee s inp).timers.off = delayAutoAttacksMs ∧
      (updateMelee s inp).mainSwung = false ∧
      (updateMelee s inp).offSwung = false ∧
      (updateMelee s inp).stopped = false := by
  have hor : offReady s = true := by
    simp [offReady, Timer.readyNat, ho]
  simp [updateMelee, hv, ha, hva, hc, hb, hre, hbf, hof, hor, meleeIdle]

/-- JEF-321 (closed): the off-hand swings on its own while the
main hand is on cooldown — with the main timer unready, an
off-hand weapon present, the off-hand timer at zero, and the
victim in reach, the off-hand resets to its own field interval
and reports, and the main timer is left untouched. C++ fires
the hands independently (`Unit.cpp:395-428`); the pre-fix gated
behavior is history in `updateMelee`'s doc comment. -/
theorem updateMelee_offhand_independent {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hre : inp.canReach = true) (hbf : inp.badFacing = false)
    (hof : inp.haveOffhand = true)
    (hm : s.main ≠ 0) (ho : s.off = 0) :
    (updateMelee s inp).offSwung = true ∧
      (updateMelee s inp).mainSwung = false ∧
      (updateMelee s inp).timers.off = swingTimeMs inp.offField ∧
      (updateMelee s inp).timers.main =
        if s.main < 200 then 200 else s.main := by
  have hmr : mainReady s = false := by
    simp [mainReady, Timer.readyNat, hm]
  have hor : offReady s = true := by
    simp [offReady, Timer.readyNat, ho]
  by_cases hlt : s.main < 200 <;>
    simp [updateMelee, hv, ha, hva, hc, hb, hre, hbf, hof, hmr, hor,
      hlt, ho]

/-- Both hands unready: idle, timers untouched (the C++
`Unit.cpp:395-396` early-out shape). Reach is irrelevant here:
the unready arm fires before the reach check (JEF-496 split the
old combined arm). -/
theorem updateMelee_of_both_unready {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hm : s.main ≠ 0) (ho : s.off ≠ 0) :
    updateMelee s inp = meleeIdle s := by
  have hmr : mainReady s = false := by
    simp [mainReady, Timer.readyNat, hm]
  have hor : offReady s = false := by
    simp [offReady, Timer.readyNat, ho]
  simp [updateMelee, hv, ha, hva, hc, hb, hmr, hor]

/-- A ready off-hand with no weapon equipped never swings alone:
main on cooldown, off timer at zero, unarmed — idle. Reach is
irrelevant: without an off-hand weapon the off arm stays unready,
so the unready arm fires first (JEF-496 split). -/
theorem updateMelee_of_unarmed_off_ready {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hof : inp.haveOffhand = false)
    (hm : s.main ≠ 0) (ho : s.off = 0) :
    updateMelee s inp = meleeIdle s := by
  have hmr : mainReady s = false := by
    simp [mainReady, Timer.readyNat, hm]
  have hor : offReady s = true := by
    simp [offReady, Timer.readyNat, ho]
  simp [updateMelee, hv, ha, hva, hc, hb, hof, hmr, hor]

/-- Main swing: with every gate open and the main timer ready, the
main timer resets to the field interval and the swing reports. -/
theorem updateMelee_main_swing {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hre : inp.canReach = true) (hbf : inp.badFacing = false)
    (hm : s.main = 0) :
    (updateMelee s inp).mainSwung = true ∧
      (updateMelee s inp).timers.main = swingTimeMs inp.mainField ∧
      (updateMelee s inp).stopped = false := by
  have hmr : mainReady s = true := by
    simp [mainReady, Timer.readyNat, hm]
  cases hofh : inp.haveOffhand <;> cases hor : offReady s <;>
    simp [updateMelee, hv, ha, hva, hc, hb, hre, hbf, hmr, hofh, hor]

/-- Both-ready with an off-hand equipped: the main hand swings
and resets, and the ready off-hand is pushed to the 200 ms
display floor instead of swinging (JEF-542 closes EXC-TMR-2:
same-tick double swing is impossible — the push-out plus the
re-check suppress the second hand). -/
theorem updateMelee_both_separate {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hre : inp.canReach = true) (hbf : inp.badFacing = false)
    (hof : inp.haveOffhand = true)
    (hm : s.main = 0) (ho : s.off = 0) :
    (updateMelee s inp).mainSwung = true ∧
      (updateMelee s inp).offSwung = false ∧
      (updateMelee s inp).timers.main = swingTimeMs inp.mainField ∧
      (updateMelee s inp).timers.off = 200 := by
  have hmr : mainReady s = true := by
    simp [mainReady, Timer.readyNat, hm]
  have hor : offReady s = true := by
    simp [offReady, Timer.readyNat, ho]
  simp [updateMelee, hv, ha, hva, hc, hb, hre, hbf, hof, hmr, hor, ho]

/-- Without an off-hand weapon the off timer is never reset by a
main swing and never reports. -/
theorem updateMelee_no_offhand {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hre : inp.canReach = true) (hbf : inp.badFacing = false)
    (hof : inp.haveOffhand = false)
    (hm : s.main = 0) :
    (updateMelee s inp).offSwung = false ∧
      (updateMelee s inp).timers.off = s.off := by
  have hmr : mainReady s = true := by
    simp [mainReady, Timer.readyNat, hm]
  simp [updateMelee, hv, ha, hva, hc, hb, hre, hbf, hof, hmr]

/-- An unready off timer likewise stays untouched on a main
swing. -/
theorem updateMelee_off_not_ready {s : SwingTimers}
    {inp : MeleeInputs} (hv : inp.hasVictim = true)
    (ha : inp.attackerAlive = true) (hva : inp.victimAlive = true)
    (hc : inp.castOccupied = false) (hb : inp.meleeBlocked = false)
    (hre : inp.canReach = true) (hbf : inp.badFacing = false)
    (hof : inp.haveOffhand = true)
    (hm : s.main = 0) (ho : s.off ≠ 0) :
    (updateMelee s inp).offSwung = false ∧
      (updateMelee s inp).timers.off =
        if s.off < 200 then 200 else s.off := by
  have hmr : mainReady s = true := by
    simp [mainReady, Timer.readyNat, hm]
  have hor : offReady s = false := by
    simp [offReady, Timer.readyNat, ho]
  by_cases hlt : s.off < 200 <;>
    simp [updateMelee, hv, ha, hva, hc, hb, hre, hbf, hof, hmr, hor,
      hlt, ho]

/-! ## Full AI tick (`updateAiStep`): scheduling exactness -/

/-- The full tick is decrement-then-melee by definition. -/
theorem updateAiStep_eq (s : SwingTimers) (d : Nat)
    (inp : MeleeInputs) :
    updateAiStep s d inp = updateMelee (tickTimers s d) inp := rfl

/-- Exact schedule end to end: a tick of exactly the main
remainder decrements to zero and swings on that same tick. -/
theorem updateAiStep_exact_schedule (s : SwingTimers) :
    (updateAiStep s s.main readyInputs).mainSwung = true := by
  have hm0 : (tickTimers s s.main).main = 0 := Timer.tickNat_self _
  have h := updateMelee_main_swing (s := tickTimers s s.main)
    (inp := readyInputs) rfl rfl rfl rfl rfl rfl rfl hm0
  exact h.1

/-- One millisecond short end to end: the main hand does not
swing. A ready off-hand swings on its own (JEF-321) and pushes
the nearly-ready main timer to the 200 ms display floor
(JEF-542); otherwise the main timer sits at exactly one. -/
theorem updateAiStep_pred_schedule {s : SwingTimers}
    (h : 0 < s.main) :
    (updateAiStep s (s.main - 1) readyInputs).mainSwung = false ∧
      (updateAiStep s (s.main - 1) readyInputs).timers.main =
        if offReady (tickTimers s (s.main - 1)) then 200 else 1 := by
  have hp := tickTimers_pred_main h
  cases hor : offReady (tickTimers s (s.main - 1))
  · simp [updateAiStep, updateMelee, readyInputs, hp.2, hp.1, hor,
      meleeIdle]
  · have hoff : (tickTimers s (s.main - 1)).off = 0 := by
      simpa [offReady, Timer.readyNat] using hor
    simp [updateAiStep, updateMelee, readyInputs, hp.2, hp.1, hor,
      hoff]

/-! ## Weapon-swap swing reset (JEF-561) -/

/-- JEF-561 mainhand probe pin: an in-combat mainhand equip of a
2000-Delay weapon restarts the main countdown to 2000 and keeps
the off countdown. -/
theorem swapReset_main_reset :
    swapReset ⟨1500, 1200⟩ 0 true 2000 1 = ⟨2000, 1200⟩ := by
  norm_num [swapReset, Timer.truncToNat, Timer.ratFloor]

/-- JEF-561 offhand probe pin: an in-combat offhand equip of a
1500-Delay weapon restarts the off countdown to 1500 and keeps
the main countdown. -/
theorem swapReset_off_reset :
    swapReset ⟨1500, 1200⟩ 1 true 1500 1 = ⟨1500, 1500⟩ := by
  norm_num [swapReset, Timer.truncToNat, Timer.ratFloor]

/-- Out-of-combat equips leave both countdowns untouched
(JEF-475 PIN: `RESET_ATTACK_TIME` is `IsInCombat()`). -/
theorem swapReset_of_outOfCombat (s : SwingTimers) (slot delay : Nat)
    (pct : Rat) :
    swapReset s slot false delay pct = s := by
  simp [swapReset]

/-- `Delay`-zero equips (non-weapons) leave both countdowns
untouched (the C++ `if (proto->Delay)` guard). -/
theorem swapReset_of_zeroDelay (s : SwingTimers) (slot : Nat)
    (pct : Rat) :
    swapReset s slot true 0 pct = s := by
  simp [swapReset]

/-- The ranged slot never resets: Rust models only two
countdowns (EXC-TMR-1, the JEF-561 ranged residual). -/
theorem swapReset_of_ranged (s : SwingTimers) (delay : Nat)
    (pct : Rat) (h : delay ≠ 0) :
    swapReset s 2 true delay pct = s := by
  simp [swapReset, h]

/-- Any other slot (bags, armor, ammo) leaves both countdowns
untouched. -/
theorem swapReset_of_otherSlot (s : SwingTimers) (delay : Nat)
    (pct : Rat) (h : delay ≠ 0) :
    swapReset s 5 true delay pct = s := by
  simp [swapReset, h]

/-- Hasted reset scales by the stored pct (the C++
`ResetAttackTimer` product): a 2000-Delay weapon at pct `1/2`
restarts the main countdown to 1000. -/
theorem swapReset_hasted_scales :
    swapReset ⟨1500, 1200⟩ 0 true 2000 (1 / 2) = ⟨1000, 1200⟩ := by
  norm_num [swapReset, Timer.truncToNat, Timer.ratFloor]

end AzerothSpec.Swing
