import Mathlib.Tactic
import AzerothSpec.Regen
import AzerothSpec.TimerTheorems

/-!
Regeneration theorems (regen seam JEF-334, slice
JEF-460) — proven properties of the model in
`AzerothSpec.Regen` (reqs P-REG-1..P-REG-25 and
C-REG-1..C-REG-6, `agent-docs/spec-mapping.md`), reusing the
shared countdown results of `AzerothSpec.TimerTheorems`
by reference, never re-proving them.

Every theorem here is about the Lean model only. No
result assumes anything about Rust or C++ code:
fidelity of the model to the Rust regen paths is
established by the JEF-461 mixed trace/vector DRT, not
by extra assumptions in this file. The audit for
every result below lives in `AzerothSpec.RegenAxiomAudit`
(`#print axioms`); this file contains zero stub
proofs.

Centerpieces, per the slice brief:

* Five-second boundary, exact: the countdown runs
  BEFORE the tick reads it (`playerRegenStep`
  P-REG-1 order), so the first full-rate mana tick is
  the tick whose diff clears the countdown — not the
  tick after it. `underLastManaUse_fiveSecClear_iff`
  proves the armed predicate after one step is
  exactly `diff < timer`, and the pin pair
  `fiveSecond_first_full_rate_at_expiry_pin` /
  `fiveSecond_interrupt_one_ms_before_pin` shows the
  two sides 1 ms apart on one fixture: timer 100
  with diff 100 pays the full 37 on that same tick,
  timer 101 with diff 100 leaves 1 ms armed and pays
  the interrupted 18.
* Tick scheduling and rearm phase: the signed player
  gate fires exactly when the summed diff reaches
  the timer (`regenFired_tickInt_iff`, over the
  Timer core), one millisecond less leaves exactly
  one, and `rearmRegen` keeps the overshoot
  (-2500 rearms to -500, still fired) where
  `Timer.periodicRearm` clamps to 0 — the two agree
  exactly on moderate overshoot. The creature stub
  instead discards overshoot with a flat reset.
* Per-tick gains: the fresh-priest pin set (health
  16 with carry 2/5, mana 37, energy 20, rage 80,
  timer 1900), rage decay 20 per tick at default
  rates, energy +20, and the creature thirds.
* Modifier order: health runs spirit base, then the
  out-of-combat percent fold or the in-combat total
  scale (exclusive arms), then sitting, then food,
  then the always-on bonus — sitting provably scales
  only the spirit part. Mana runs percent product,
  then MP5 fifths, then the capped interrupt
  percent. Percent products are fold-order
  independent over exact `Rat` (the P-REG-23
  idealization, proven as append multiplicativity).
* Rounding at the truncation points: health heals
  only the toward-zero whole part and carries the
  signed fraction (always in (-1, 1), joined BEFORE
  the negative clamp, so a negative tick still moves
  the carry); power stores truncate once through
  `Timer.truncToNat` (75/2 lands as 37; negatives
  saturate to a no-op — EXC-REG-4 contrast); the
  creature thirds and the EXC-REG-8 controlled form
  truncate in integer division, the latter BEFORE
  its quadrupling.
* Cap pins: health and gaining powers never pass
  their maxima, rage decay floors at 0, the
  interrupt percent caps at 100 (top only; negative
  sums pass through), and spirit health floors at 0.

Named exceptions stay named, except EXC-REG-1,
which the JEF-463 fresh-food period fix closes.
Where Rust and the C++ oracle diverge
(EXC-REG-2..EXC-REG-11), the theorems pin the
modeled Rust side only and say so at the theorem;
the unapplied C++ contrast definitions get contrast
pins showing the two sides differ on reachable
inputs: EXC-REG-2 (the channeled hold), EXC-REG-3
(polymorph overlap), EXC-REG-4 (negative
truncation), EXC-REG-5 (no anger rage), EXC-REG-6
(1000 vs 5000 cadence), EXC-REG-7 (combat creature
mana), EXC-REG-8 (controlled formula), EXC-REG-9
(totem skip, no flag gates, no evade arm),
EXC-REG-10 (gate interval records), EXC-REG-11
(negative rates unclamped). The closed EXC-REG-1
keeps its reference (`excReg1CppFoodAdd`) with
equality pins (fresh food feeds 40 on both sides).

Proof methods are decidable/Nat automation (`omega`,
`split_ifs`) plus `norm_num`/`linarith`/`nlinarith`
for the `Rat` arithmetic (precedent:
`AzerothSpec.DerivedTheorems`). The model file stays
Mathlib-free; only this proofs file depends on
Mathlib tactics. Concrete pins are proven by
`reg_eval` below (`norm_num` over the model
definitions), never by kernel evaluation shortcuts.
-/
namespace AzerothSpec.Regen

/-- MP5/mana-percent test effects (the model probes:
modifier total 6, multiplier 3, interrupt total 30). -/
def fxSums : List AuraEffectLite :=
  [ { auraType := 85, amount := 10, miscValue := 0, periodMs := 0 }
  , { auraType := 85, amount := -4, miscValue := 0, periodMs := 0 }
  , { auraType := 29, amount := 99, miscValue := 0, periodMs := 0 }
  , { auraType := 110, amount := 50, miscValue := 0, periodMs := 0 }
  , { auraType := 110, amount := 100, miscValue := 0, periodMs := 0 }
  , { auraType := 110, amount := 100, miscValue := 1, periodMs := 0 }
  , { auraType := 134, amount := 30, miscValue := 0, periodMs := 0 } ]

/-- Health test effects: +50 percent, food 5 per
2000 ms, in-combat bonus total 10. -/
def fxHealth : List AuraEffectLite :=
  [ { auraType := 88, amount := 50, miscValue := 0, periodMs := 0 }
  , { auraType := 84, amount := 5, miscValue := 0, periodMs := 2000 }
  , { auraType := 161, amount := 10, miscValue := 0, periodMs := 0 } ]

/-- One during-combat effect, amount 50. -/
def fxDuring : List AuraEffectLite :=
  [ { auraType := 116, amount := 50, miscValue := 0, periodMs := 0 } ]

/-- Two during-combat effects, 50 each (sum form). -/
def fxDuringPair : List AuraEffectLite :=
  [ { auraType := 116, amount := 50, miscValue := 0, periodMs := 0 }
  , { auraType := 116, amount := 50, miscValue := 0, periodMs := 0 } ]

/-- During-combat plus live food (food must stay out
of the in-combat arm). -/
def fxDuringFood : List AuraEffectLite :=
  [ { auraType := 116, amount := 50, miscValue := 0, periodMs := 0 }
  , { auraType := 84, amount := 5, miscValue := 0, periodMs := 2000 } ]

/-- Fresh food post-apply: the 0-to-5000 default
has run (EXC-REG-1 closed). -/
def fxFoodFresh : List AuraEffectLite :=
  [ { auraType := 84, amount := 100, miscValue := 0, periodMs := 5000 } ]

/-- Rage percent effect (misc = rage), amount 100. -/
def fxRagePct : List AuraEffectLite :=
  [ { auraType := 110, amount := 100, miscValue := 1, periodMs := 0 } ]

/-- Interrupt-percent effect, amount 50. -/
def fxInterrupt50 : List AuraEffectLite :=
  [ { auraType := 134, amount := 50, miscValue := 0, periodMs := 0 } ]

/-- MP5 with rage misc (EXC-REG-5: never read on the
rage arm). -/
def fxMp5Rage : List AuraEffectLite :=
  [ { auraType := 85, amount := 17, miscValue := 1, periodMs := 0 } ]

/-- Polymorph-shaped spell row (mage, confuse,
silence, no armor flags). -/
def rowPoly : SpellLite :=
  { familyName := 3, familyFlags := 0, effect0AuraName := 5,
    preventionType := 1 }

/-- The same row carrying mage-armor flags
(EXC-REG-3 row split). -/
def rowArmorPoly : SpellLite :=
  { familyName := 3, familyFlags := 0x12000000,
    effect0AuraName := 5, preventionType := 1 }

/-- Transform holder of the polymorph row. -/
def holderPoly : PolyHolder :=
  { spellId := 118, hasTransform := true, spellRow := some rowPoly }

/-- Transform holder of the armor-flagged row. -/
def holderArmor : PolyHolder :=
  { spellId := 118, hasTransform := true,
    spellRow := some rowArmorPoly }

/-- Non-transform holder of the polymorph row. -/
def holderNoT : PolyHolder :=
  { spellId := 118, hasTransform := false, spellRow := some rowPoly }

/-- Transform holder with a missing spell row. -/
def holderMiss : PolyHolder :=
  { spellId := 118, hasTransform := true, spellRow := none }

/-- Fresh living priest (model probes: spirit 100,
empty pools, full rage, fresh timers). -/
def priest : PlayerRegenState where
  alive := true
  inCombat := false
  classId := 5
  spirit := 100
  standState := 0
  polyHolders := []
  effects := []
  health := 0
  maxHealth := 1000
  mana := 0
  maxMana := 1000
  rage := 100
  maxRage := 1000
  energy := 0
  maxEnergy := 100
  regenTimerMs := 0
  carryHealthRegen := 0
  fiveSecTimerMs := 0
  fiveSecSpell := 0
  rates := defaultRates

/-- The fresh priest, dead, five-second armed. -/
def deadPriest : PlayerRegenState :=
  { priest with
    alive := false
    fiveSecTimerMs := 5000
    fiveSecSpell := 7
    regenTimerMs := 500 }

/-- The fresh priest with a full 2000 ms timer. -/
def holdPriest : PlayerRegenState :=
  { priest with regenTimerMs := 2000 }

/-- Interrupt-aware priest whose countdown (50 ms)
a 100 ms diff overshoots. -/
def flipPriest : PlayerRegenState :=
  { priest with
    effects := fxInterrupt50
    fiveSecTimerMs := 50
    fiveSecSpell := 9 }

/-- Interrupt-aware priest freshly armed at 5000 ms. -/
def armedPriest : PlayerRegenState :=
  { priest with
    effects := fxInterrupt50
    fiveSecTimerMs := 5000
    fiveSecSpell := 9 }

/-- Countdown exactly at the 100 ms diff. -/
def priest5sAt : PlayerRegenState :=
  { priest with
    effects := fxInterrupt50
    fiveSecTimerMs := 100
    fiveSecSpell := 7 }

/-- Countdown one millisecond past the 100 ms diff. -/
def priest5sPred : PlayerRegenState :=
  { priest with
    effects := fxInterrupt50
    fiveSecTimerMs := 101
    fiveSecSpell := 7 }

/-- The fresh priest in combat. -/
def combatPriest : PlayerRegenState :=
  { priest with inCombat := true }

/-- Out-of-combat creature (thirds 30 and 20). -/
def beast : CreatureRegenState where
  timerMs := 1000
  inCombat := false
  health := 0
  maxHealth := 90
  mana := 0
  maxMana := 60

/-- The same creature in combat, timer mid-flight. -/
def beastCombat : CreatureRegenState :=
  { beast with inCombat := true, timerMs := 500 }

/-- Rates with a negative health rate (EXC-REG-11). -/
def ratesNegHealth : RegenRates :=
  { defaultRates with health := -2 }

/-- Evaluation tactic for concrete pins: `norm_num`
with every definition of the regen model, the shared
Timer atoms it reuses, and the fixtures above. -/
macro "reg_eval" : tactic =>
  `(tactic| norm_num [regenDiffScope, truncRatToInt, powerMana,
    powerRage, powerFocus, powerEnergy, powerHappiness,
    defaultRates, excReg11CppClampedRates, classWarrior,
    classPaladin, classHunter, classRogue, classPriest,
    classShaman, classMage, classWarlock, classDruid,
    spiritOfStatWord, regenHpPerSpirit, regenMpPerSpirit,
    auraModRegen, auraModPowerRegen, auraModHealthRegenPercent,
    auraInterruptRegen, auraModPowerRegenPercent,
    auraModRegenDuringCombat, auraModManaRegenInterrupt,
    auraModHealthRegenInCombat, hasAuraType, totalAuraModifier,
    totalAuraModifierByMisc, pctFactor, totalAuraMultiplierByMisc,
    manaRegenInterruptPct, manaRegenPair, manaTickAdd,
    standStateStand, standStateDead, isStandingUp, polyHealthAdd,
    healthPctFold, duringCombatScale, sittingScale, foodAdd,
    excReg1CppFoodAdd, healthInCombatBonus, healthAddValue,
    applyHealthRegen, regenerateHealthStep, powerBaseAdd,
    nonManaPctFold, applyPowerRegen, excReg4CppPowerValue,
    regeneratePower, excReg5AngerPeriodMs,
    excReg5CppAngerTickAmount, regenTimePlayerFullMs, regenFired,
    rearmRegen, healthGate, rageGate, fiveSecondMs,
    underLastManaUse, armFiveSec, fiveSecClear,
    excReg2CppFiveSecClear, attrEx2DontBlockManaRegen,
    takePowerArmsFiveSec, spellFamilyMage, preventionTypeSilence,
    auraTransform, auraModConfuse, mageArmorFamilyMask, rustPolyRow,
    isPolymorphed, excReg3CppPolyRow, excReg3CppTransformApply,
    excReg3CppTransformRemove, updatePlayersDiffDefaultMs,
    excReg10CppUpdatePlayersDiffMinMs,
    excReg10CppUpdatePlayersDiffMaxMs, playersGateStep,
    regenerateAll, playerRegenStep, creatureRegenTimeRustMs,
    excReg6CppCreatureRegenTimeMs, excReg6CppCreatureRegenInitMs,
    creatureRearm, creatureStaticFlagNoAutomaticRegen,
    creatureRegenCalled, creatureThirdApply, creatureRegenStep,
    excReg7RoundFloatChance, excReg7CppManaRegen,
    excReg7CppCombatManaAdd, excReg8CppControlledHealthAdd,
    Timer.tickNat, Timer.readyNat, Timer.tickInt, Timer.firedInt,
    Timer.truncToNat, Timer.ratFloor, Timer.periodicRearm,
    Timer.diffScope, fxSums, fxHealth, fxDuring, fxDuringPair,
    fxDuringFood, fxFoodFresh, fxRagePct, fxInterrupt50,
    fxMp5Rage, rowPoly, rowArmorPoly, holderPoly, holderArmor,
    holderNoT, holderMiss, priest, deadPriest, holdPriest,
    flipPriest, armedPriest, priest5sAt, priest5sPred,
    combatPriest, beast, beastCombat, ratesNegHealth])

/-! ## Substrate: floor and truncations

The regen casts (`Timer.ratFloor`, `truncRatToInt`,
`Timer.truncToNat`) characterized once; health carry
and power stores below cite these, in the style of
the derived-stats substrate. -/

/-- The shared floor is the rational floor. -/
theorem ratFloor_eq_floor (q : Rat) :
    Timer.ratFloor q = Rat.floor q := by
  unfold Timer.ratFloor Rat.floor
  split_ifs with h
  · rw [h]; simp
  · rfl

/-- Floor lower bound: the floor never exceeds its
input. -/
theorem ratFloor_le (q : Rat) : (Timer.ratFloor q : Rat) ≤ q := by
  rw [ratFloor_eq_floor]; exact Rat.floor_le q

/-- Floor upper bound: the input is below floor plus
one. -/
theorem lt_ratFloor_add_one (q : Rat) :
    q < (Timer.ratFloor q : Rat) + 1 := by
  rw [ratFloor_eq_floor]
  have h := Rat.lt_floor_add_one q
  push_cast at h
  exact h

/-- The floor of a non-negative input is
non-negative. -/
theorem ratFloor_nonneg {q : Rat} (h : 0 ≤ q) :
    0 ≤ Timer.ratFloor q := by
  by_contra hc
  have h1 : Timer.ratFloor q ≤ -1 := by omega
  have h2 : (Timer.ratFloor q : Rat) ≤ -1 := by exact_mod_cast h1
  have h3 := lt_ratFloor_add_one q
  linarith

/-- The floor is monotone. -/
theorem ratFloor_mono {a b : Rat} (h : a ≤ b) :
    Timer.ratFloor a ≤ Timer.ratFloor b := by
  have h1 : (Timer.ratFloor a : Rat)
      < (Timer.ratFloor b : Rat) + 1 :=
    lt_of_le_of_lt (ratFloor_le a)
      (lt_of_le_of_lt h (lt_ratFloor_add_one b))
  by_contra hc
  have h2 : Timer.ratFloor b + 1 ≤ Timer.ratFloor a := by omega
  have h3 : (Timer.ratFloor b : Rat) + 1
      ≤ (Timer.ratFloor a : Rat) := by exact_mod_cast h2
  linarith

/-- The floor of an integer is that integer. -/
theorem ratFloor_intCast (n : Int) :
    Timer.ratFloor (n : Rat) = n := by
  have h1 : (Timer.ratFloor (n : Rat) : Rat) ≤ (n : Rat) :=
    ratFloor_le _
  have h2 : (n : Rat) < (Timer.ratFloor (n : Rat) : Rat) + 1 :=
    lt_ratFloor_add_one _
  have h3 : Timer.ratFloor (n : Rat) ≤ n := by exact_mod_cast h1
  have h4 : n < Timer.ratFloor (n : Rat) + 1 := by
    have h5 : (n : Rat)
        < ((Timer.ratFloor (n : Rat) + 1 : Int) : Rat) := by
      push_cast
      exact h2
    exact_mod_cast h5
  omega

/-- The floor of a natural is that natural as an
integer. -/
theorem ratFloor_natCast (n : Nat) :
    Timer.ratFloor (n : Rat) = (n : Int) := by
  rw [← Int.cast_natCast]
  exact ratFloor_intCast (n : Int)

/-- Truncation of a non-negative input is its
floor. -/
theorem truncRatToInt_of_nonneg {q : Rat} (h : 0 ≤ q) :
    truncRatToInt q = Timer.ratFloor q := by
  unfold truncRatToInt; rw [ite_eq_left h]

/-- Truncation of a negative input negates the
mirrored floor (toward zero, not down). -/
theorem truncRatToInt_of_neg {q : Rat} (h : q < 0) :
    truncRatToInt q = -Timer.ratFloor (-q) := by
  unfold truncRatToInt
  rw [ite_eq_right (by linarith : ¬ q ≥ 0)]

/-- Truncation is odd: negating the input negates
the truncation. This toward-zero symmetry is what
the health carry relies on below zero. -/
theorem truncRatToInt_neg (q : Rat) :
    truncRatToInt (-q) = -truncRatToInt q := by
  rcases lt_trichotomy q 0 with h | h | h
  · rw [truncRatToInt_of_nonneg (by linarith : 0 ≤ -q),
      truncRatToInt_of_neg h]
    simp
  · rw [h]; norm_num [truncRatToInt, Timer.ratFloor]
  · rw [truncRatToInt_of_neg (by linarith : -q < 0),
      truncRatToInt_of_nonneg (by linarith : 0 ≤ q)]
    simp

/-- On non-negative input the truncation never
exceeds the input. -/
theorem truncRatToInt_le_of_nonneg {q : Rat} (h : 0 ≤ q) :
    (truncRatToInt q : Rat) ≤ q := by
  rw [truncRatToInt_of_nonneg h]; exact ratFloor_le q

/-- On negative input the truncation never drops
below the input. -/
theorem le_truncRatToInt_of_neg {q : Rat} (h : q < 0) :
    q ≤ (truncRatToInt q : Rat) := by
  have h1 : (truncRatToInt (-q) : Rat) ≤ -q :=
    truncRatToInt_le_of_nonneg (by linarith)
  rw [truncRatToInt_neg] at h1
  have h2 : (-(truncRatToInt q) : Rat) ≤ -q := by
    push_cast at h1; exact h1
  have h3 : q ≤ (truncRatToInt q : Rat) := by linarith
  exact h3

/-- Carry bounds, non-negative side: the fractional
remainder after truncation lies in [0, 1). -/
theorem truncRatToInt_frac_bounds_nonneg {q : Rat}
    (h : 0 ≤ q) :
    0 ≤ q - (truncRatToInt q : Rat)
      ∧ q - (truncRatToInt q : Rat) < 1 := by
  rw [truncRatToInt_of_nonneg h]
  exact ⟨by linarith [ratFloor_le q],
    by linarith [lt_ratFloor_add_one q]⟩

/-- Carry bounds, negative side: the remainder lies
in (-1, 0] (toward zero keeps the sign). -/
theorem truncRatToInt_frac_bounds_neg {q : Rat}
    (h : q < 0) :
    -1 < q - (truncRatToInt q : Rat)
      ∧ q - (truncRatToInt q : Rat) ≤ 0 := by
  have h1 := truncRatToInt_frac_bounds_nonneg
    (show 0 ≤ -q by linarith)
  rw [truncRatToInt_neg] at h1
  constructor
  · have h2 : (-q) - (-(truncRatToInt q) : Rat) < 1 := by
      have h3 := h1.2
      push_cast at h3
      linarith
    linarith
  · have h2 := le_truncRatToInt_of_neg h
    linarith

/-- Truncation is monotone. -/
theorem truncRatToInt_mono {a b : Rat} (h : a ≤ b) :
    truncRatToInt a ≤ truncRatToInt b := by
  by_cases ha : 0 ≤ a
  · by_cases hb : 0 ≤ b
    · rw [truncRatToInt_of_nonneg ha, truncRatToInt_of_nonneg hb]
      exact ratFloor_mono h
    · have hb : b < 0 := lt_of_not_ge hb; linarith
  · have ha : a < 0 := lt_of_not_ge ha
    by_cases hb : 0 ≤ b
    · have h1 : truncRatToInt a ≤ 0 := by
        have h2 := le_truncRatToInt_of_neg ha
        rw [truncRatToInt_of_neg ha]
        have h3 : 0 ≤ Timer.ratFloor (-a) :=
          ratFloor_nonneg (by linarith)
        omega
      have h2 : 0 ≤ truncRatToInt b := by
        rw [truncRatToInt_of_nonneg hb]
        exact ratFloor_nonneg hb
      omega
    · have hb : b < 0 := lt_of_not_ge hb
      rw [truncRatToInt_of_neg ha, truncRatToInt_of_neg hb]
      have h1 : Timer.ratFloor (-b) ≤ Timer.ratFloor (-a) :=
        ratFloor_mono (by linarith)
      omega

/-- The truncation of an integer is that integer. -/
theorem truncRatToInt_intCast (n : Int) :
    truncRatToInt (n : Rat) = n := by
  by_cases h : 0 ≤ n
  · rw [truncRatToInt_of_nonneg (by exact_mod_cast h),
      ratFloor_intCast]
  · have h : n < 0 := lt_of_not_ge h
    have h1 : ((n : Rat)) < 0 := by exact_mod_cast h
    rw [truncRatToInt_of_neg h1]
    have h2 : (-(n : Rat)) = ((-n : Int) : Rat) := by push_cast; ring
    rw [h2, ratFloor_intCast]; omega

/-- The truncation of a natural is that natural as
an integer. -/
theorem truncRatToInt_natCast (n : Nat) :
    truncRatToInt (n : Rat) = (n : Int) := by
  rw [← Int.cast_natCast]
  exact truncRatToInt_intCast (n : Int)

/-- Sub-one inputs truncate to zero on either side
(the carry-accumulation range). -/
theorem truncRatToInt_eq_zero_of_nonneg_lt_one {q : Rat}
    (h0 : 0 ≤ q) (h1 : q < 1) : truncRatToInt q = 0 := by
  rw [truncRatToInt_of_nonneg h0]
  have h2 : Timer.ratFloor q ≥ 0 := ratFloor_nonneg h0
  have h3 : (Timer.ratFloor q : Rat) ≤ q := ratFloor_le q
  by_contra hc
  have h4 : 1 ≤ Timer.ratFloor q := by omega
  have h5 : (1 : Rat) ≤ (Timer.ratFloor q : Rat) := by
    exact_mod_cast h4
  linarith

/-- Truncation pins (model probes), including the
toward-zero negative side. -/
theorem truncRatToInt_pins :
    truncRatToInt (13 / 10 : Rat) = 1
      ∧ truncRatToInt (-13 / 10 : Rat) = -1
      ∧ truncRatToInt (-1 / 2 : Rat) = 0
      ∧ truncRatToInt (0 : Rat) = 0 := by
  reg_eval

/-- The power cast is the floored natural. -/
theorem truncToNat_eq_floor_toNat (q : Rat) :
    Timer.truncToNat q = (Rat.floor q).toNat := by
  unfold Timer.truncToNat
  rw [ratFloor_eq_floor]

/-- Non-positive power amounts cast to zero: a
negative tick is a no-op on the Rust side
(EXC-REG-4 names the C++ split at its contrast). -/
theorem truncToNat_of_nonpos {q : Rat} (h : q ≤ 0) :
    Timer.truncToNat q = 0 := by
  rw [truncToNat_eq_floor_toNat]
  have h1 : (Rat.floor q : Rat) ≤ q := Rat.floor_le q
  have h2 : Rat.floor q ≤ 0 := by
    by_contra hc
    have h3 : 1 ≤ Rat.floor q := by omega
    have h4 : (1 : Rat) ≤ (Rat.floor q : Rat) := by exact_mod_cast h3
    linarith
  exact Int.toNat_of_nonpos h2

/-- On non-negative input the cast value never
exceeds the exact amount. -/
theorem truncToNat_cast_le_of_nonneg {q : Rat} (h : 0 ≤ q) :
    (Timer.truncToNat q : Rat) ≤ q := by
  rw [truncToNat_eq_floor_toNat]
  have h1 : 0 ≤ Rat.floor q := by
    rw [← ratFloor_eq_floor]; exact ratFloor_nonneg h
  have h2 : ((Rat.floor q).toNat : Rat) = (Rat.floor q : Rat) := by
    exact_mod_cast Int.toNat_of_nonneg h1
  rw [h2]
  exact Rat.floor_le q

/-- On non-negative input the exact amount is below
the cast value plus one (the truncation loses less
than one whole point). -/
theorem lt_truncToNat_add_one_of_nonneg {q : Rat}
    (h : 0 ≤ q) : q < (Timer.truncToNat q : Rat) + 1 := by
  rw [truncToNat_eq_floor_toNat]
  have h1 : 0 ≤ Rat.floor q := by
    rw [← ratFloor_eq_floor]; exact ratFloor_nonneg h
  have h2 : ((Rat.floor q).toNat : Rat) = (Rat.floor q : Rat) := by
    exact_mod_cast Int.toNat_of_nonneg h1
  rw [h2]
  have h3 := Rat.lt_floor_add_one q
  push_cast at h3
  linarith

/-- The power cast is monotone. -/
theorem truncToNat_mono {a b : Rat} (h : a ≤ b) :
    Timer.truncToNat a ≤ Timer.truncToNat b := by
  unfold Timer.truncToNat
  have h1 := ratFloor_mono h
  omega

/-- The cast of a natural is itself. -/
theorem truncToNat_natCast (n : Nat) :
    Timer.truncToNat (n : Rat) = n := by
  unfold Timer.truncToNat
  rw [ratFloor_natCast]
  exact Int.toNat_natCast n

/-- Sub-one non-negative power amounts cast to
zero. -/
theorem truncToNat_eq_zero_of_nonneg_lt_one {q : Rat}
    (h0 : 0 ≤ q) (h1 : q < 1) : Timer.truncToNat q = 0 := by
  unfold Timer.truncToNat
  have h2 : Timer.ratFloor q = 0 := by
    have h3 := truncRatToInt_eq_zero_of_nonneg_lt_one h0 h1
    rwa [truncRatToInt_of_nonneg h0] at h3
  rw [h2]; rfl

/-- Power-cast pins: the half point truncates down,
negatives saturate to zero. -/
theorem truncToNat_pins :
    Timer.truncToNat (75 / 2 : Rat) = 37
      ∧ Timer.truncToNat (259 / 10 : Rat) = 25
      ∧ Timer.truncToNat (-5 : Rat) = 0 := by
  reg_eval

/-! ## Records: power, class, and aura ids; scope -/

/-- The five power indices stay at their wire
values. -/
theorem power_ids :
    powerMana = 0 ∧ powerRage = 1 ∧ powerFocus = 2
      ∧ powerEnergy = 3 ∧ powerHappiness = 4 := by
  reg_eval

/-- The regen-relevant power indices are pairwise
distinct, so the per-power arms below never
overlap. -/
theorem power_ids_distinct :
    powerMana ≠ powerRage ∧ powerMana ≠ powerEnergy
      ∧ powerRage ≠ powerEnergy ∧ powerFocus ≠ powerRage
      ∧ powerHappiness ≠ powerRage := by
  reg_eval

/-- The nine DBC class bytes of the spirit tables. -/
theorem class_ids :
    classWarrior = 1 ∧ classPaladin = 2 ∧ classHunter = 3
      ∧ classRogue = 4 ∧ classPriest = 5 ∧ classShaman = 7
      ∧ classMage = 8 ∧ classWarlock = 9 ∧ classDruid = 11 := by
  reg_eval

/-- The eight aura type ids the regen bodies scan. -/
theorem aura_ids :
    auraModRegen = 84 ∧ auraModPowerRegen = 85
      ∧ auraModHealthRegenPercent = 88 ∧ auraInterruptRegen = 94
      ∧ auraModPowerRegenPercent = 110
      ∧ auraModRegenDuringCombat = 116
      ∧ auraModManaRegenInterrupt = 134
      ∧ auraModHealthRegenInCombat = 161 := by
  reg_eval

/-- The signed-diff scope of the player timer is
the shared Timer scope, 2^31 ms. -/
theorem regenDiffScope_eq : regenDiffScope = 2 ^ 31 := by
  unfold regenDiffScope
  exact Timer.diffScope_eq

/-! ## Rates (P-REG-25) and EXC-REG-11 -/

/-- Default rates are all one. -/
theorem defaultRates_fields :
    defaultRates.health = 1 ∧ defaultRates.mana = 1
      ∧ defaultRates.rageLoss = 1 ∧ defaultRates.rageIncome = 1
      ∧ defaultRates.energy = 1 := by
  reg_eval

/-- EXC-REG-11 contrast: the C++ load clamp sends a
negative health rate to the 1.0 default. -/
theorem excReg11_clamp_neg_health {r : RegenRates}
    (h : r.health < 0) :
    (excReg11CppClampedRates r).health = 1 := by
  unfold excReg11CppClampedRates
  rw [ite_eq_left h]

/-- EXC-REG-11 contrast: the mana rate clamps the
same way. -/
theorem excReg11_clamp_neg_mana {r : RegenRates}
    (h : r.mana < 0) :
    (excReg11CppClampedRates r).mana = 1 := by
  unfold excReg11CppClampedRates
  rw [ite_eq_left h]

/-- EXC-REG-11 contrast: the rage-loss rate clamps
the same way. -/
theorem excReg11_clamp_neg_rageLoss {r : RegenRates}
    (h : r.rageLoss < 0) :
    (excReg11CppClampedRates r).rageLoss = 1 := by
  unfold excReg11CppClampedRates
  rw [ite_eq_left h]

/-- EXC-REG-11 contrast: non-negative clamped rates
pass through untouched. -/
theorem excReg11_clamp_nonneg {r : RegenRates}
    (hh : 0 ≤ r.health) (hm : 0 ≤ r.mana)
    (hr : 0 ≤ r.rageLoss) :
    (excReg11CppClampedRates r).health = r.health
      ∧ (excReg11CppClampedRates r).mana = r.mana
      ∧ (excReg11CppClampedRates r).rageLoss = r.rageLoss := by
  unfold excReg11CppClampedRates
  rw [ite_eq_right (by linarith : ¬ r.health < 0),
    ite_eq_right (by linarith : ¬ r.mana < 0),
    ite_eq_right (by linarith : ¬ r.rageLoss < 0)]
  exact ⟨rfl, rfl, rfl⟩

/-- EXC-REG-11 contrast: rage income and energy are
never clamped, on either side. -/
theorem excReg11_income_energy_passthrough (r : RegenRates) :
    (excReg11CppClampedRates r).rageIncome = r.rageIncome
      ∧ (excReg11CppClampedRates r).energy = r.energy := by
  exact ⟨rfl, rfl⟩

/-- The C++ clamp output is non-negative on all
three clamped rates, whatever was configured. -/
theorem excReg11_clamp_fields_nonneg (r : RegenRates) :
    0 ≤ (excReg11CppClampedRates r).health
      ∧ 0 ≤ (excReg11CppClampedRates r).mana
      ∧ 0 ≤ (excReg11CppClampedRates r).rageLoss := by
  refine ⟨?_, ?_, ?_⟩ <;> unfold excReg11CppClampedRates
    <;> split_ifs <;> linarith

/-- The clamp leaves the defaults alone. -/
theorem excReg11_clamp_default :
    excReg11CppClampedRates defaultRates = defaultRates := by
  reg_eval

/-- EXC-REG-11 contrast pins (model probes): a
configured -2 health rate clamps to 1 in C++, while
the -2 energy rate passes through on both sides.
The modeled Rust tick reads both unclamped; named,
not closed. -/
theorem excReg11_contrast_pins :
    (excReg11CppClampedRates ratesNegHealth).health = 1
      ∧ (excReg11CppClampedRates
          { defaultRates with energy := -2 }).energy = -2 := by
  reg_eval

/-- EXC-REG-11 on the modeled side: a negative
configured health rate reaches the tick math
verbatim, so the spirit arm goes negative (spirit
10 at rate -2 out of combat is -20 before the
bonus, which is 0 with no effects). -/
theorem excReg11_rust_negative_rate_pin :
    healthAddValue false false true 1000 10 []
        ratesNegHealth = -20 := by
  reg_eval

/-! ## Spirit tables (P-REG-11/12) -/

/-- The spirit read is the stat word itself. -/
theorem spiritOfStatWord_eq (w : Nat) :
    spiritOfStatWord w = (w : Rat) := rfl

/-- Spirit is non-negative by construction (the
unsigned read), so every table input below is. -/
theorem spiritOfStatWord_nonneg (w : Nat) :
    0 ≤ spiritOfStatWord w := by
  unfold spiritOfStatWord
  exact Rat.natCast_nonneg

/-- The spirit read is monotone in the word. -/
theorem spiritOfStatWord_mono {a b : Nat} (h : a ≤ b) :
    spiritOfStatWord a ≤ spiritOfStatWord b := by
  unfold spiritOfStatWord
  exact_mod_cast h

/-- Druid health branch. -/
theorem regenHpPerSpirit_druid (s : Rat) :
    regenHpPerSpirit classDruid s
      = max (s * (11 / 100 : Rat) + 1) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- Mage health branch (shares the druid line). -/
theorem regenHpPerSpirit_mage (s : Rat) :
    regenHpPerSpirit classMage s
      = max (s * (11 / 100 : Rat) + 1) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- Hunter health branch. -/
theorem regenHpPerSpirit_hunter (s : Rat) :
    regenHpPerSpirit classHunter s
      = max (s * (43 / 100 : Rat) - (11 / 2 : Rat)) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- Paladin health branch. -/
theorem regenHpPerSpirit_paladin (s : Rat) :
    regenHpPerSpirit classPaladin s
      = max (s * (1 / 4 : Rat)) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- On reachable (non-negative) spirit the paladin
floor never bites. -/
theorem regenHpPerSpirit_paladin_of_nonneg {s : Rat}
    (h : 0 ≤ s) :
    regenHpPerSpirit classPaladin s = s * (1 / 4 : Rat) := by
  rw [regenHpPerSpirit_paladin]
  exact max_eq_left (by linarith [h])

/-- Priest health branch. -/
theorem regenHpPerSpirit_priest (s : Rat) :
    regenHpPerSpirit classPriest s
      = max (s * (3 / 20 : Rat) + (7 / 5 : Rat)) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- Rogue health branch. -/
theorem regenHpPerSpirit_rogue (s : Rat) :
    regenHpPerSpirit classRogue s
      = max (s * (21 / 25 : Rat) - 13) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- Shaman health branch. -/
theorem regenHpPerSpirit_shaman (s : Rat) :
    regenHpPerSpirit classShaman s
      = max (s * (7 / 25 : Rat) - (18 / 5 : Rat)) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- Warlock health branch. -/
theorem regenHpPerSpirit_warlock (s : Rat) :
    regenHpPerSpirit classWarlock s
      = max (s * (3 / 25 : Rat) + (3 / 2 : Rat)) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- Warrior health branch (steepest slope, deepest
intercept). -/
theorem regenHpPerSpirit_warrior (s : Rat) :
    regenHpPerSpirit classWarrior s
      = max (s * (63 / 50 : Rat) - (113 / 5 : Rat)) 0 := by
  unfold regenHpPerSpirit classDruid classMage classHunter
    classPaladin classPriest classRogue classShaman
    classWarlock classWarrior
  norm_num

/-- Classes without a case regenerate no health
from spirit. -/
theorem regenHpPerSpirit_unknown {c : Nat}
    (h11 : c ≠ classDruid) (h8 : c ≠ classMage)
    (h3 : c ≠ classHunter) (h2 : c ≠ classPaladin)
    (h5 : c ≠ classPriest) (h4 : c ≠ classRogue)
    (h7 : c ≠ classShaman) (h9 : c ≠ classWarlock)
    (h1 : c ≠ classWarrior) (s : Rat) :
    regenHpPerSpirit c s = 0 := by
  unfold regenHpPerSpirit
  simp [h11, h8, h3, h2, h5, h4, h7, h9, h1]

/-- Health per spirit is floored at zero for every
class and spirit. -/
theorem regenHpPerSpirit_nonneg (c : Nat) (s : Rat) :
    0 ≤ regenHpPerSpirit c s := by
  unfold regenHpPerSpirit
  exact le_max_right _ _

/-- Health per spirit is monotone in spirit: every
branch slope is non-negative and the floor
preserves the order. -/
theorem regenHpPerSpirit_mono_spirit {c : Nat}
    {s1 s2 : Rat} (h : s1 ≤ s2) :
    regenHpPerSpirit c s1 ≤ regenHpPerSpirit c s2 := by
  unfold regenHpPerSpirit
  apply max_le_max _ (le_refl 0)
  split_ifs <;> linarith

/-- Health table pins at spirit 100 (Rust unit-test
oracles), plus the floored low-spirit cases. -/
theorem regenHpPerSpirit_pins :
    regenHpPerSpirit classPriest 100 = 82 / 5
      ∧ regenHpPerSpirit classWarrior 100 = 517 / 5
      ∧ regenHpPerSpirit classMage 100 = 12
      ∧ regenHpPerSpirit classDruid 100 = 12
      ∧ regenHpPerSpirit classPaladin 100 = 25
      ∧ regenHpPerSpirit classHunter 100 = 75 / 2
      ∧ regenHpPerSpirit classWarlock 100 = 27 / 2
      ∧ regenHpPerSpirit classShaman 100 = 122 / 5
      ∧ regenHpPerSpirit classRogue 10 = 0
      ∧ regenHpPerSpirit classWarrior 10 = 0
      ∧ regenHpPerSpirit 0 100 = 0
      ∧ regenHpPerSpirit 6 100 = 0 := by
  reg_eval

/-- Warrior zero-crossing boundary: the raw line
63s/50 - 113/5 is still negative at spirit 17
(floored to 0) and first positive at 18. -/
theorem regenHpPerSpirit_warrior_threshold :
    regenHpPerSpirit classWarrior 17 = 0
      ∧ regenHpPerSpirit classWarrior 18 = 2 / 25 := by
  reg_eval

/-- Druid-group mana branch (per-tick value halved
to per-second). -/
theorem regenMpPerSpirit_druidGroup (s : Rat) :
    regenMpPerSpirit classDruid s = (s / 5 + 15) / 2
      ∧ regenMpPerSpirit classHunter s = (s / 5 + 15) / 2
      ∧ regenMpPerSpirit classPaladin s = (s / 5 + 15) / 2
      ∧ regenMpPerSpirit classWarlock s = (s / 5 + 15) / 2 := by
  unfold regenMpPerSpirit classDruid classHunter classPaladin
    classWarlock classMage classPriest classShaman
  norm_num

/-- Mage/priest mana branch. -/
theorem regenMpPerSpirit_magePriest (s : Rat) :
    regenMpPerSpirit classMage s = (s / 4 + (25 / 2 : Rat)) / 2
      ∧ regenMpPerSpirit classPriest s
        = (s / 4 + (25 / 2 : Rat)) / 2 := by
  unfold regenMpPerSpirit classDruid classHunter classPaladin
    classWarlock classMage classPriest classShaman
  norm_num

/-- Shaman mana branch. -/
theorem regenMpPerSpirit_shaman (s : Rat) :
    regenMpPerSpirit classShaman s = (s / 5 + 17) / 2 := by
  unfold regenMpPerSpirit classDruid classHunter classPaladin
    classWarlock classMage classPriest classShaman
  norm_num

/-- Warrior and rogue have no mana case. -/
theorem regenMpPerSpirit_noManaClasses (s : Rat) :
    regenMpPerSpirit classWarrior s = 0
      ∧ regenMpPerSpirit classRogue s = 0 := by
  unfold regenMpPerSpirit classWarrior classRogue classDruid
    classHunter classPaladin classWarlock classMage
    classPriest classShaman
  norm_num

/-- Classes without any mana case give zero. -/
theorem regenMpPerSpirit_unknown {c : Nat}
    (h11 : c ≠ classDruid) (h3 : c ≠ classHunter)
    (h2 : c ≠ classPaladin) (h9 : c ≠ classWarlock)
    (h8 : c ≠ classMage) (h5 : c ≠ classPriest)
    (h7 : c ≠ classShaman) (s : Rat) :
    regenMpPerSpirit c s = 0 := by
  unfold regenMpPerSpirit
  simp [h11, h3, h2, h9, h8, h5, h7]

/-- Mana per spirit has no floor, but on reachable
(non-negative) spirit it is non-negative anyway. -/
theorem regenMpPerSpirit_nonneg {c : Nat} {s : Rat}
    (h : 0 ≤ s) : 0 ≤ regenMpPerSpirit c s := by
  unfold regenMpPerSpirit
  split_ifs <;> linarith

/-- Mana per spirit is monotone in spirit. -/
theorem regenMpPerSpirit_mono_spirit {c : Nat}
    {s1 s2 : Rat} (h : s1 ≤ s2) :
    regenMpPerSpirit c s1 ≤ regenMpPerSpirit c s2 := by
  unfold regenMpPerSpirit
  split_ifs <;> linarith

/-- The halving is exact: twice the per-second
priest value is the per-tick table value. -/
theorem regenMpPerSpirit_priest_halved (s : Rat) :
    regenMpPerSpirit classPriest s * 2
      = s / 4 + (25 / 2 : Rat) := by
  rw [(regenMpPerSpirit_magePriest s).2]
  ring

/-- Mana table pins at spirit 100 (Rust unit-test
oracles). -/
theorem regenMpPerSpirit_pins :
    regenMpPerSpirit classPriest 100 = 75 / 4
      ∧ regenMpPerSpirit classMage 100 = 75 / 4
      ∧ regenMpPerSpirit classShaman 100 = 37 / 2
      ∧ regenMpPerSpirit classHunter 100 = 35 / 2
      ∧ regenMpPerSpirit classPaladin 100 = 35 / 2
      ∧ regenMpPerSpirit classWarrior 100 = 0
      ∧ regenMpPerSpirit classRogue 100 = 0 := by
  reg_eval

/-- Zero-spirit mana pins: the intercepts alone,
halved. -/
theorem regenMpPerSpirit_zero_spirit_pins :
    regenMpPerSpirit classPriest 0 = 25 / 4
      ∧ regenMpPerSpirit classDruid 0 = 15 / 2
      ∧ regenMpPerSpirit classShaman 0 = 17 / 2 := by
  reg_eval

/-! ## Aura sums (P-REG-23)

The raw folds are characterized through accumulator
shift lemmas: running a sum fold from `init` adds
`init` to running it from 0 (multiplies, for the
percent product). Cons, append, and skip laws all
follow. -/

/-- Presence over no effects is false. -/
theorem hasAuraType_nil (w : Nat) :
    hasAuraType [] w = false := rfl

/-- Presence unfolds one holder at a time, in held
order. -/
theorem hasAuraType_cons (e : AuraEffectLite)
    (l : List AuraEffectLite) (w : Nat) :
    hasAuraType (e :: l) w
      = (decide (e.auraType = w) || hasAuraType l w) := by
  simp [hasAuraType]

/-- Presence is exactly existence of a matching
held effect. -/
theorem hasAuraType_eq_true_iff
    (l : List AuraEffectLite) (w : Nat) :
    hasAuraType l w = true
      ↔ ∃ e ∈ l, e.auraType = w := by
  simp [hasAuraType, List.any_eq_true]

/-- A matching held effect makes the test true. -/
theorem hasAuraType_of_mem {e : AuraEffectLite}
    {l : List AuraEffectLite} (hm : e ∈ l)
    (ht : e.auraType = w) : hasAuraType l w = true := by
  rw [hasAuraType_eq_true_iff]
  exact ⟨e, hm, ht⟩

/-- Presence over appended holder lists is the
disjunction. -/
theorem hasAuraType_append (a b : List AuraEffectLite)
    (w : Nat) :
    hasAuraType (a ++ b) w
      = (hasAuraType a w || hasAuraType b w) := by
  simp [hasAuraType, List.any_append]

/-- Absence is exactly no matching held effect. -/
theorem hasAuraType_eq_false_iff
    (l : List AuraEffectLite) (w : Nat) :
    hasAuraType l w = false
      ↔ ∀ e ∈ l, e.auraType ≠ w := by
  simp [hasAuraType, List.any_eq_false]

/-- Accumulator shift for the raw amount sum. -/
theorem totalAuraModifier_foldl_add (init : Int)
    (l : List AuraEffectLite) (w : Nat) :
    l.foldl
        (fun acc e =>
          if e.auraType = w then acc + e.amount else acc)
        init
      = init + totalAuraModifier l w := by
  induction l generalizing init with
  | nil => simp [totalAuraModifier]
  | cons e l ih =>
    have htotal : totalAuraModifier (e :: l) w
        = (if e.auraType = w then (0 : Int) + e.amount
            else 0)
          + totalAuraModifier l w := by
      have h2 : totalAuraModifier (e :: l) w
          = l.foldl
              (fun acc e =>
                if e.auraType = w then acc + e.amount
                else acc)
              (if e.auraType = w then (0 : Int) + e.amount
                else 0) := rfl
      rw [h2]
      exact ih _
    simp only [List.foldl_cons]
    rw [ih, htotal]
    split_ifs <;> omega

/-- The empty sum is zero. -/
theorem totalAuraModifier_nil (w : Nat) :
    totalAuraModifier [] w = 0 := rfl

/-- One cons step of the raw sum, before the match
test resolves. -/
theorem totalAuraModifier_cons_step (e : AuraEffectLite)
    (l : List AuraEffectLite) (w : Nat) :
    totalAuraModifier (e :: l) w
      = (if e.auraType = w then e.amount else 0)
        + totalAuraModifier l w := by
  have h1 := totalAuraModifier_foldl_add
    (if e.auraType = w then (0 : Int) + e.amount else 0) l w
  have h2 : totalAuraModifier (e :: l) w
      = l.foldl
          (fun acc e =>
            if e.auraType = w then acc + e.amount else acc)
          (if e.auraType = w then (0 : Int) + e.amount
            else 0) := rfl
  rw [h2, h1]
  split_ifs <;> omega

/-- A matching head adds its raw amount (no stack
multiplier on either side). -/
theorem totalAuraModifier_cons_match
    {e : AuraEffectLite} {l : List AuraEffectLite}
    {w : Nat} (h : e.auraType = w) :
    totalAuraModifier (e :: l) w
      = e.amount + totalAuraModifier l w := by
  rw [totalAuraModifier_cons_step]
  simp [h]

/-- A non-matching head is skipped. -/
theorem totalAuraModifier_cons_skip
    {e : AuraEffectLite} {l : List AuraEffectLite}
    {w : Nat} (h : e.auraType ≠ w) :
    totalAuraModifier (e :: l) w
      = totalAuraModifier l w := by
  rw [totalAuraModifier_cons_step]
  simp [h]

/-- Sums split over appended holder lists. -/
theorem totalAuraModifier_append
    (a b : List AuraEffectLite) (w : Nat) :
    totalAuraModifier (a ++ b) w
      = totalAuraModifier a w
        + totalAuraModifier b w := by
  unfold totalAuraModifier
  rw [List.foldl_append]
  exact totalAuraModifier_foldl_add _ _ _

/-- If nothing held matches, the sum is zero. -/
theorem totalAuraModifier_eq_zero_of_nonmatch
    {l : List AuraEffectLite} {w : Nat}
    (h : ∀ e ∈ l, e.auraType ≠ w) :
    totalAuraModifier l w = 0 := by
  induction l with
  | nil => rfl
  | cons e l ih =>
    rw [totalAuraModifier_cons_skip (h e (by simp))]
    exact ih (fun x hx => h x (List.mem_cons_of_mem e hx))

/-- Raw-sum pins on the probe effects (total 6 for
type 85; the type-29 amount is invisible to it). -/
theorem totalAuraModifier_pins :
    totalAuraModifier fxSums 85 = 6
      ∧ totalAuraModifier fxSums 29 = 99
      ∧ totalAuraModifier fxSums 134 = 30
      ∧ totalAuraModifier fxSums 116 = 0 := by
  reg_eval

/-- Accumulator shift for the misc-filtered sum. -/
theorem totalAuraModifierByMisc_foldl_add (init : Int)
    (l : List AuraEffectLite) (w : Nat) (m : Int) :
    l.foldl
        (fun acc e =>
          if e.auraType = w ∧ e.miscValue = m then
            acc + e.amount
          else acc)
        init
      = init + totalAuraModifierByMisc l w m := by
  induction l generalizing init with
  | nil => simp [totalAuraModifierByMisc]
  | cons e l ih =>
    have htotal : totalAuraModifierByMisc (e :: l) w m
        = (if e.auraType = w ∧ e.miscValue = m then
            (0 : Int) + e.amount
            else 0)
          + totalAuraModifierByMisc l w m := by
      have h2 : totalAuraModifierByMisc (e :: l) w m
          = l.foldl
              (fun acc e =>
                if e.auraType = w ∧ e.miscValue = m then
                  acc + e.amount
                else acc)
              (if e.auraType = w ∧ e.miscValue = m then
                (0 : Int) + e.amount else 0) := rfl
      rw [h2]
      exact ih _
    simp only [List.foldl_cons]
    rw [ih, htotal]
    split_ifs <;> omega

/-- One cons step of the misc-filtered sum. -/
theorem totalAuraModifierByMisc_cons_step
    (e : AuraEffectLite) (l : List AuraEffectLite)
    (w : Nat) (m : Int) :
    totalAuraModifierByMisc (e :: l) w m
      = (if e.auraType = w ∧ e.miscValue = m then
          e.amount
          else 0)
        + totalAuraModifierByMisc l w m := by
  have h1 := totalAuraModifierByMisc_foldl_add
    (if e.auraType = w ∧ e.miscValue = m then
      (0 : Int) + e.amount else 0) l w m
  have h2 : totalAuraModifierByMisc (e :: l) w m
      = l.foldl
          (fun acc e =>
            if e.auraType = w ∧ e.miscValue = m then
              acc + e.amount
            else acc)
          (if e.auraType = w ∧ e.miscValue = m then
            (0 : Int) + e.amount else 0) := rfl
  rw [h2, h1]
  split_ifs <;> omega

/-- A head matching type and misc adds its
amount. -/
theorem totalAuraModifierByMisc_cons_match
    {e : AuraEffectLite} {l : List AuraEffectLite}
    {w : Nat} {m : Int} (ht : e.auraType = w)
    (hm : e.miscValue = m) :
    totalAuraModifierByMisc (e :: l) w m
      = e.amount + totalAuraModifierByMisc l w m := by
  rw [totalAuraModifierByMisc_cons_step]
  simp [ht, hm]

/-- A type-matching head with a different misc
value is skipped (the misc filter is exact). -/
theorem totalAuraModifierByMisc_cons_skip_misc
    {e : AuraEffectLite} {l : List AuraEffectLite}
    {w : Nat} {m : Int} (hm : e.miscValue ≠ m) :
    totalAuraModifierByMisc (e :: l) w m
      = totalAuraModifierByMisc l w m := by
  rw [totalAuraModifierByMisc_cons_step]
  simp [hm]

/-- Misc-filtered sums split over appended lists. -/
theorem totalAuraModifierByMisc_append
    (a b : List AuraEffectLite) (w : Nat) (m : Int) :
    totalAuraModifierByMisc (a ++ b) w m
      = totalAuraModifierByMisc a w m
        + totalAuraModifierByMisc b w m := by
  unfold totalAuraModifierByMisc
  rw [List.foldl_append]
  exact totalAuraModifierByMisc_foldl_add _ _ _ _

/-- Misc-sum pins: MP5 at misc 0 is 6; nothing has
misc 1 at type 85. -/
theorem totalAuraModifierByMisc_pins :
    totalAuraModifierByMisc fxSums 85 0 = 6
      ∧ totalAuraModifierByMisc fxSums 85 1 = 0 := by
  reg_eval

/-- One per-aura percent factor. -/
theorem pctFactor_eq (a : Int) :
    pctFactor a = ((100 + a : Int) : Rat) / 100 := rfl

/-- Factor pins: neutral at 0, doubled at +100,
zeroed at -100, halved at -50. -/
theorem pctFactor_pins :
    pctFactor 0 = 1 ∧ pctFactor 100 = 2
      ∧ pctFactor (-100) = 0 ∧ pctFactor (-50) = 1 / 2 := by
  reg_eval

/-- Factors are monotone in the amount. -/
theorem pctFactor_mono {a b : Int} (h : a ≤ b) :
    pctFactor a ≤ pctFactor b := by
  unfold pctFactor
  have h1 : ((100 + a : Int) : Rat) ≤ ((100 + b : Int) : Rat) := by
    exact_mod_cast (by omega : 100 + a ≤ 100 + b)
  linarith

/-- A factor is positive exactly above -100: at or
below -100 a percent aura zeroes or negates its
arm (reachability is the U-REG-1 data question). -/
theorem pctFactor_pos_iff {a : Int} :
    0 < pctFactor a ↔ -100 < a := by
  unfold pctFactor
  constructor
  · intro h
    by_contra hc
    have h1 : a ≤ -100 := by omega
    have h2 : ((100 + a : Int) : Rat) ≤ 0 := by
      have h3 : (100 + a : Int) ≤ 0 := by omega
      exact_mod_cast h3
    linarith
  · intro h
    have h1 : (0 : Rat) < ((100 + a : Int) : Rat) := by
      have h2 : (0 : Int) < 100 + a := by omega
      exact_mod_cast h2
    linarith

/-- At -100 and below the factor is non-positive. -/
theorem pctFactor_nonpos_of_le {a : Int} (h : a ≤ -100) :
    pctFactor a ≤ 0 := by
  unfold pctFactor
  have h1 : ((100 + a : Int) : Rat) ≤ 0 := by
    have h2 : (100 + a : Int) ≤ 0 := by omega
    exact_mod_cast h2
  linarith

/-- Accumulator shift for the percent product. -/
theorem totalAuraMultiplierByMisc_foldl_mul (init : Rat)
    (l : List AuraEffectLite) (w : Nat) (m : Int) :
    l.foldl
        (fun acc e =>
          if e.auraType = w ∧ e.miscValue = m then
            acc * pctFactor e.amount
          else acc)
        init
      = init * totalAuraMultiplierByMisc l w m := by
  induction l generalizing init with
  | nil => simp [totalAuraMultiplierByMisc]
  | cons e l ih =>
    have htotal : totalAuraMultiplierByMisc (e :: l) w m
        = (if e.auraType = w ∧ e.miscValue = m then
            (1 : Rat) * pctFactor e.amount
            else 1)
          * totalAuraMultiplierByMisc l w m := by
      have h2 : totalAuraMultiplierByMisc (e :: l) w m
          = l.foldl
              (fun acc e =>
                if e.auraType = w ∧ e.miscValue = m then
                  acc * pctFactor e.amount
                else acc)
              (if e.auraType = w ∧ e.miscValue = m then
                (1 : Rat) * pctFactor e.amount else 1) := rfl
      rw [h2]
      exact ih _
    simp only [List.foldl_cons]
    rw [ih, htotal]
    split_ifs <;> ring

/-- The empty product is one. -/
theorem totalAuraMultiplierByMisc_nil (w : Nat) (m : Int) :
    totalAuraMultiplierByMisc [] w m = 1 := rfl

/-- One cons step of the percent product. -/
theorem totalAuraMultiplierByMisc_cons_step
    (e : AuraEffectLite) (l : List AuraEffectLite)
    (w : Nat) (m : Int) :
    totalAuraMultiplierByMisc (e :: l) w m
      = (if e.auraType = w ∧ e.miscValue = m then
          pctFactor e.amount
          else 1)
        * totalAuraMultiplierByMisc l w m := by
  have h1 := totalAuraMultiplierByMisc_foldl_mul
    (if e.auraType = w ∧ e.miscValue = m then
      (1 : Rat) * pctFactor e.amount else 1) l w m
  have h2 : totalAuraMultiplierByMisc (e :: l) w m
      = l.foldl
          (fun acc e =>
            if e.auraType = w ∧ e.miscValue = m then
              acc * pctFactor e.amount
            else acc)
          (if e.auraType = w ∧ e.miscValue = m then
            (1 : Rat) * pctFactor e.amount else 1) := rfl
  rw [h2, h1]
  split_ifs <;> ring

/-- A matching head multiplies by its factor,
ahead of the rest of the product. -/
theorem totalAuraMultiplierByMisc_cons_match
    {e : AuraEffectLite} {l : List AuraEffectLite}
    {w : Nat} {m : Int} (ht : e.auraType = w)
    (hm : e.miscValue = m) :
    totalAuraMultiplierByMisc (e :: l) w m
      = pctFactor e.amount
        * totalAuraMultiplierByMisc l w m := by
  rw [totalAuraMultiplierByMisc_cons_step]
  simp [ht, hm]

/-- A non-matching head leaves the product. -/
theorem totalAuraMultiplierByMisc_cons_skip
    {e : AuraEffectLite} {l : List AuraEffectLite}
    {w : Nat} {m : Int}
    (h : ¬ (e.auraType = w ∧ e.miscValue = m)) :
    totalAuraMultiplierByMisc (e :: l) w m
      = totalAuraMultiplierByMisc l w m := by
  rw [totalAuraMultiplierByMisc_cons_step]
  simp [h]

/-- Products split multiplicatively over appended
lists: under exact `Rat` the held order cannot
change the value (the P-REG-23 fold-order
idealization, as a theorem). -/
theorem totalAuraMultiplierByMisc_append
    (a b : List AuraEffectLite) (w : Nat) (m : Int) :
    totalAuraMultiplierByMisc (a ++ b) w m
      = totalAuraMultiplierByMisc a w m
        * totalAuraMultiplierByMisc b w m := by
  unfold totalAuraMultiplierByMisc
  rw [List.foldl_append]
  exact totalAuraMultiplierByMisc_foldl_mul _ _ _ _

/-- Two matching percent auras commute in the
product. -/
theorem totalAuraMultiplierByMisc_pair_comm
    {x y : AuraEffectLite} {w : Nat} {m : Int}
    (hx : x.auraType = w ∧ x.miscValue = m)
    (hy : y.auraType = w ∧ y.miscValue = m) :
    totalAuraMultiplierByMisc [x, y] w m
      = totalAuraMultiplierByMisc [y, x] w m := by
  rw [totalAuraMultiplierByMisc_cons_match hx.1 hx.2,
    totalAuraMultiplierByMisc_cons_match hy.1 hy.2,
    totalAuraMultiplierByMisc_cons_match hy.1 hy.2,
    totalAuraMultiplierByMisc_cons_match hx.1 hx.2]
  ring

/-- Product pins on the probe effects: 3/2 * 2 = 3
at misc 0; the stray misc-1 factor alone is 2. -/
theorem totalAuraMultiplierByMisc_pins :
    totalAuraMultiplierByMisc fxSums 110 0 = 3
      ∧ totalAuraMultiplierByMisc fxSums 110 1 = 2
      ∧ totalAuraMultiplierByMisc fxSums 85 0 = 132 / 125 := by
  reg_eval

/-- With every amount above -100 the product is
positive (matching factors positive, the rest
skipped). -/
theorem totalAuraMultiplierByMisc_pos
    {l : List AuraEffectLite} {w : Nat} {m : Int}
    (h : ∀ e ∈ l, -100 < e.amount) :
    0 < totalAuraMultiplierByMisc l w m := by
  induction l with
  | nil => rw [totalAuraMultiplierByMisc_nil]; norm_num
  | cons e l ih =>
    by_cases hc : e.auraType = w ∧ e.miscValue = m
    · rw [totalAuraMultiplierByMisc_cons_match hc.1 hc.2]
      exact mul_pos (pctFactor_pos_iff.mpr (h e (by simp)))
        (ih (fun x hx => h x (List.mem_cons_of_mem e hx)))
    · rw [totalAuraMultiplierByMisc_cons_skip hc]
      exact ih (fun x hx => h x (List.mem_cons_of_mem e hx))

/-! ## Mana update (P-REG-8) and mana tick (P-REG-7) -/

/-- The interrupt cap is exactly a top-side min. -/
theorem manaRegenInterruptPct_eq_min (raw : Int) :
    manaRegenInterruptPct raw = min raw 100 := by
  unfold manaRegenInterruptPct
  split_ifs with h
  · exact (min_eq_right (by omega)).symm
  · exact (min_eq_left (by omega)).symm

/-- The capped interrupt percent never exceeds
100. -/
theorem manaRegenInterruptPct_le (raw : Int) :
    manaRegenInterruptPct raw ≤ 100 := by
  rw [manaRegenInterruptPct_eq_min]
  exact min_le_right _ _

/-- At or below 100 the cap passes the raw sum
through. -/
theorem manaRegenInterruptPct_of_le {raw : Int}
    (h : raw ≤ 100) : manaRegenInterruptPct raw = raw := by
  rw [manaRegenInterruptPct_eq_min]
  exact min_eq_left h

/-- Above 100 the cap is exactly 100. -/
theorem manaRegenInterruptPct_of_gt {raw : Int}
    (h : 100 < raw) : manaRegenInterruptPct raw = 100 := by
  rw [manaRegenInterruptPct_eq_min]
  exact min_eq_right (by omega)

/-- The cap is monotone. -/
theorem manaRegenInterruptPct_mono {a b : Int}
    (h : a ≤ b) :
    manaRegenInterruptPct a ≤ manaRegenInterruptPct b := by
  rw [manaRegenInterruptPct_eq_min, manaRegenInterruptPct_eq_min]
  exact min_le_min h (le_refl 100)

/-- Cap pins: only the top is capped — a negative
sum passes through uncapped (U-REG-1 data
question). -/
theorem manaRegenInterruptPct_pins :
    manaRegenInterruptPct 150 = 100
      ∧ manaRegenInterruptPct 100 = 100
      ∧ manaRegenInterruptPct 30 = 30
      ∧ manaRegenInterruptPct (-20) = -20 := by
  reg_eval

/-- Full-rate component of the pair: MP5 fifths
plus the percent-scaled spirit part (modifier
order: product first, MP5 added after). -/
theorem manaRegenPair_fst (s : Rat)
    (fx : List AuraEffectLite) :
    (manaRegenPair s fx).1
      = (totalAuraModifierByMisc fx auraModPowerRegen 0 : Rat)
          / 5
        + s * totalAuraMultiplierByMisc fx
            auraModPowerRegenPercent 0 := rfl

/-- Interrupt component: the same MP5 fifths plus
the capped percent of the spirit part. -/
theorem manaRegenPair_snd (s : Rat)
    (fx : List AuraEffectLite) :
    (manaRegenPair s fx).2
      = (totalAuraModifierByMisc fx auraModPowerRegen 0 : Rat)
          / 5
        + s * totalAuraMultiplierByMisc fx
            auraModPowerRegenPercent 0
          * (manaRegenInterruptPct
              (totalAuraModifier fx
                auraModManaRegenInterrupt) : Rat)
          / 100 := rfl

/-- With no effects the pair is the bare spirit
value at full rate and zero under the five-second
rule: the interrupt percent defaults to 0, not to
the full rate. -/
theorem manaRegenPair_no_effects (s : Rat) :
    manaRegenPair s [] = (s, 0) := by
  unfold manaRegenPair
  simp [totalAuraMultiplierByMisc, totalAuraModifierByMisc,
    totalAuraModifier, manaRegenInterruptPct]

/-- Pair pins on the probe effects at spirit base
20 (model probes: 306/5 full, 96/5 interrupted at
the raw 30 percent). -/
theorem manaRegenPair_pins :
    (manaRegenPair 20 fxSums).1 = 306 / 5
      ∧ (manaRegenPair 20 fxSums).2 = 96 / 5 := by
  reg_eval

/-- Once the interrupt sum reaches 100 the two
rates coincide: the five-second branch then changes
nothing. -/
theorem manaRegenPair_snd_eq_fst_of_pct_full (s : Rat)
    (fx : List AuraEffectLite)
    (h : 100 ≤ totalAuraModifier fx
      auraModManaRegenInterrupt) :
    (manaRegenPair s fx).2 = (manaRegenPair s fx).1 := by
  rw [manaRegenPair_fst, manaRegenPair_snd]
  have hcap : manaRegenInterruptPct
        (totalAuraModifier fx auraModManaRegenInterrupt)
      = 100 := by
    by_cases hg : 100 < totalAuraModifier fx
        auraModManaRegenInterrupt
    · exact manaRegenInterruptPct_of_gt hg
    · have hle : totalAuraModifier fx
          auraModManaRegenInterrupt ≤ 100 := by omega
      rw [manaRegenInterruptPct_of_le hle]
      omega
  rw [hcap]
  ring

/-- The full-minus-interrupt gap is exactly the
spirit part times the unkept fraction. -/
theorem manaRegenPair_fst_sub_snd (s : Rat)
    (fx : List AuraEffectLite) :
    (manaRegenPair s fx).1 - (manaRegenPair s fx).2
      = s * totalAuraMultiplierByMisc fx
            auraModPowerRegenPercent 0
          * (1 - (manaRegenInterruptPct
              (totalAuraModifier fx
                auraModManaRegenInterrupt) : Rat)
            / 100) := by
  rw [manaRegenPair_fst, manaRegenPair_snd]
  ring

/-- On sane inputs (non-negative spirit part and a
non-negative interrupt sum) the interrupted rate
never exceeds the full rate. -/
theorem manaRegenPair_snd_le_fst (s : Rat)
    (fx : List AuraEffectLite) (hs : 0 ≤ s)
    (hm : 0 ≤ totalAuraMultiplierByMisc fx
      auraModPowerRegenPercent 0)
    (hp : 0 ≤ totalAuraModifier fx
      auraModManaRegenInterrupt) :
    (manaRegenPair s fx).2 ≤ (manaRegenPair s fx).1 := by
  have hgap := manaRegenPair_fst_sub_snd s fx
  have hcap0 : (0 : Rat) ≤ (manaRegenInterruptPct
      (totalAuraModifier fx auraModManaRegenInterrupt) : Rat) := by
    have h1 : 0 ≤ manaRegenInterruptPct
        (totalAuraModifier fx auraModManaRegenInterrupt) := by
      rw [manaRegenInterruptPct_eq_min]
      exact le_min hp (by norm_num)
    exact_mod_cast h1
  have hcap100 : (manaRegenInterruptPct
        (totalAuraModifier fx auraModManaRegenInterrupt) : Rat)
      ≤ 100 := by
    have h1 := manaRegenInterruptPct_le
      (totalAuraModifier fx auraModManaRegenInterrupt)
    exact_mod_cast h1
  have hprod : 0 ≤ s * totalAuraMultiplierByMisc fx
      auraModPowerRegenPercent 0 := mul_nonneg hs hm
  have hfrac : (0 : Rat) ≤ 1 - (manaRegenInterruptPct
      (totalAuraModifier fx auraModManaRegenInterrupt) : Rat)
      / 100 := by linarith
  have h2 : 0 ≤ (manaRegenPair s fx).1
      - (manaRegenPair s fx).2 := by
    rw [hgap]
    exact mul_nonneg hprod hfrac
  linarith

/-- Full-rate mana tick amount: rate times mana
rate times the 2-second period. -/
theorem manaTickAdd_full (f i : Rat) (r : RegenRates) :
    manaTickAdd false f i r = f * r.mana * 2 := rfl

/-- Interrupted mana tick amount. -/
theorem manaTickAdd_interrupt (f i : Rat)
    (r : RegenRates) :
    manaTickAdd true f i r = i * r.mana * 2 := rfl

/-- Mana tick pins at default rates. -/
theorem manaTickAdd_pins :
    manaTickAdd false 10 4 defaultRates = 20
      ∧ manaTickAdd true 10 4 defaultRates = 8 := by
  reg_eval

/-- A zero mana rate zeroes both branches. -/
theorem manaTickAdd_zero_rate (b : Bool) (f i : Rat)
    (r : RegenRates) :
    manaTickAdd b f i { r with mana := 0 } = 0 := by
  cases b <;> simp [manaTickAdd]

/-- The tick amount is monotone in the chosen
per-second rate at a non-negative mana rate. -/
theorem manaTickAdd_mono {x y : Rat} {r : RegenRates}
    (hxy : x ≤ y) (hr : 0 ≤ r.mana) (b : Bool) :
    manaTickAdd b x x r ≤ manaTickAdd b y y r := by
  cases b <;> simp only [manaTickAdd_full, manaTickAdd_interrupt]
    <;> exact mul_le_mul_of_nonneg_right
      (mul_le_mul_of_nonneg_right hxy hr) (by norm_num)

/-- When the interrupted rate is the smaller one,
the five-second branch pays no more than the full
branch. -/
theorem manaTickAdd_interrupt_le_full {f i : Rat}
    {r : RegenRates} (hfi : i ≤ f) (hr : 0 ≤ r.mana) :
    manaTickAdd true f i r ≤ manaTickAdd false f i r := by
  rw [manaTickAdd_interrupt, manaTickAdd_full]
  exact mul_le_mul_of_nonneg_right
    (mul_le_mul_of_nonneg_right hfi hr) (by norm_num)

/-! ## Health apply (P-REG-13..18) -/

/-- Standing is exactly stand states 0 and 7. -/
theorem isStandingUp_iff {s : Nat} :
    isStandingUp s = true ↔ s = 0 ∨ s = 7 := by
  unfold isStandingUp standStateStand standStateDead
  simp

/-- Standing pins across the stand-state byte
range. -/
theorem isStandingUp_pins :
    isStandingUp 0 = true ∧ isStandingUp 7 = true
      ∧ isStandingUp 1 = false ∧ isStandingUp 2 = false
      ∧ isStandingUp 6 = false ∧ isStandingUp 8 = false := by
  reg_eval

/-- Polymorph pays a tenth of max health. -/
theorem polyHealthAdd_eq (mx : Nat) :
    polyHealthAdd mx = (mx : Rat) / 10 := rfl

/-- The polymorph amount is non-negative and at
most the max itself. -/
theorem polyHealthAdd_bounds (mx : Nat) :
    0 ≤ polyHealthAdd mx ∧ polyHealthAdd mx ≤ (mx : Rat) := by
  unfold polyHealthAdd
  have h : (0 : Rat) ≤ (mx : Rat) := Rat.natCast_nonneg
  constructor <;> linarith

/-- The polymorph amount is monotone in max
health. -/
theorem polyHealthAdd_mono {a b : Nat} (h : a ≤ b) :
    polyHealthAdd a ≤ polyHealthAdd b := by
  unfold polyHealthAdd
  have h1 : (a : Rat) ≤ (b : Rat) := by exact_mod_cast h
  linarith

/-- Polymorph amount pin. -/
theorem polyHealthAdd_pin : polyHealthAdd 1000 = 100 := by
  reg_eval

/-- Accumulator shift for the health percent fold:
folding from `base` is `base` times folding from
1. -/
theorem healthPctFold_foldl_mul (base : Rat)
    (l : List AuraEffectLite) :
    l.foldl
        (fun acc e =>
          if e.auraType = auraModHealthRegenPercent then
            acc * pctFactor e.amount
          else acc)
        base
      = base * l.foldl
          (fun acc e =>
            if e.auraType = auraModHealthRegenPercent then
              acc * pctFactor e.amount
            else acc)
          1 := by
  induction l generalizing base with
  | nil => simp
  | cons e l ih =>
    simp only [List.foldl_cons]
    rw [ih (base := (if e.auraType
          = auraModHealthRegenPercent then
          base * pctFactor e.amount else base)),
      ih (base := (if e.auraType
          = auraModHealthRegenPercent then
          (1 : Rat) * pctFactor e.amount else 1))]
    split_ifs <;> ring

/-- The health fold factors through its base. -/
theorem healthPctFold_eq_mul (l : List AuraEffectLite)
    (base : Rat) :
    healthPctFold l base = base * healthPctFold l 1 := by
  unfold healthPctFold
  exact healthPctFold_foldl_mul base l

/-- The empty health fold is the base. -/
theorem healthPctFold_nil (base : Rat) :
    healthPctFold [] base = base := rfl

/-- One cons step of the health fold. -/
theorem healthPctFold_cons_step (e : AuraEffectLite)
    (l : List AuraEffectLite) (base : Rat) :
    healthPctFold (e :: l) base
      = healthPctFold l
          (if e.auraType = auraModHealthRegenPercent then
            base * pctFactor e.amount
            else base) := rfl

/-- Folds compose over appended lists (later
holders fold over the earlier result). -/
theorem healthPctFold_append (a b : List AuraEffectLite)
    (base : Rat) :
    healthPctFold (a ++ b) base
      = healthPctFold b (healthPctFold a base) := by
  simp only [healthPctFold, List.foldl_append]

/-- Health fold pin: only the type-88 effect
scales (10 by 3/2); food and bonus types are
invisible here. -/
theorem healthPctFold_pin :
    healthPctFold fxHealth 10 = 15 := by
  reg_eval

/-- In-combat scale: raw total over 100. -/
theorem duringCombatScale_eq (l : List AuraEffectLite)
    (base : Rat) :
    duringCombatScale l base
      = base * (totalAuraModifier l
            auraModRegenDuringCombat : Rat) / 100 := rfl

/-- With no during-combat aura the scale is zero:
the spirit arm contributes nothing in combat. -/
theorem duringCombatScale_no_effects (base : Rat) :
    duringCombatScale [] base = 0 := by
  simp [duringCombatScale, totalAuraModifier]

/-- During-combat pin at the probe amount. -/
theorem duringCombatScale_pin :
    duringCombatScale fxDuring 10 = 5 := by
  reg_eval

/-- The in-combat scale uses the amount SUM, not a
per-aura product: two +50 effects scale by 100/100,
where a product would give (3/2)^2. -/
theorem duringCombatScale_sum_not_product_pin :
    duringCombatScale fxDuringPair 10 = 10 := by
  reg_eval

/-- Standing leaves the value. -/
theorem sittingScale_standing (v : Rat) :
    sittingScale true v = v := rfl

/-- Sitting scales by 3/2. -/
theorem sittingScale_sitting (v : Rat) :
    sittingScale false v = v * (3 / 2 : Rat) := rfl

/-- Sitting pins. -/
theorem sittingScale_pins :
    sittingScale false 10 = 15
      ∧ sittingScale true 10 = 10 := by
  reg_eval

/-- Sitting never pays less than standing on a
non-negative spirit value. -/
theorem sittingScale_ge_of_nonneg {v : Rat} (h : 0 ≤ v) :
    v ≤ sittingScale false v := by
  rw [sittingScale_sitting]
  linarith

/-- Accumulator shift for the food sum. -/
theorem foodAdd_foldl_add (init : Rat)
    (l : List AuraEffectLite) :
    l.foldl
        (fun acc e =>
          if e.auraType = auraModRegen ∧ e.periodMs > 0 then
            acc + (e.amount : Rat)
              * (2000 / (e.periodMs : Rat))
          else acc)
        init
      = init + foodAdd l := by
  induction l generalizing init with
  | nil => simp [foodAdd]
  | cons e l ih =>
    have htotal : foodAdd (e :: l)
        = (if e.auraType = auraModRegen ∧ e.periodMs > 0
            then (0 : Rat) + (e.amount : Rat)
              * (2000 / (e.periodMs : Rat))
            else 0)
          + foodAdd l := by
      have h2 : foodAdd (e :: l)
          = l.foldl
              (fun acc e =>
                if e.auraType = auraModRegen
                    ∧ e.periodMs > 0 then
                  acc + (e.amount : Rat)
                    * (2000 / (e.periodMs : Rat))
                else acc)
              (if e.auraType = auraModRegen ∧ e.periodMs > 0
                then (0 : Rat) + (e.amount : Rat)
                  * (2000 / (e.periodMs : Rat))
                else 0) := rfl
      rw [h2]
      exact ih _
    simp only [List.foldl_cons]
    rw [ih, htotal]
    split_ifs <;> ring

/-- One cons step of the food sum. -/
theorem foodAdd_cons_step (e : AuraEffectLite)
    (l : List AuraEffectLite) :
    foodAdd (e :: l)
      = (if e.auraType = auraModRegen ∧ e.periodMs > 0 then
          (e.amount : Rat) * (2000 / (e.periodMs : Rat))
          else 0)
        + foodAdd l := by
  have h1 := foodAdd_foldl_add
    (if e.auraType = auraModRegen ∧ e.periodMs > 0 then
      (0 : Rat) + (e.amount : Rat)
        * (2000 / (e.periodMs : Rat))
      else 0) l
  have h2 : foodAdd (e :: l)
      = l.foldl
          (fun acc e =>
            if e.auraType = auraModRegen ∧ e.periodMs > 0
              then
              acc + (e.amount : Rat)
                * (2000 / (e.periodMs : Rat))
            else acc)
          (if e.auraType = auraModRegen ∧ e.periodMs > 0
            then (0 : Rat) + (e.amount : Rat)
              * (2000 / (e.periodMs : Rat))
            else 0) := rfl
  rw [h2, h1]
  split_ifs <;> ring

/-- The empty food sum is zero. -/
theorem foodAdd_nil : foodAdd [] = 0 := rfl

/-- The totality guard: a food effect with
period 0 contributes nothing on the Rust side.
Unreachable from the pipeline post-fix (apply and
reload both guarantee nonzero food periods), so
this pins the degenerate direct input only. -/
theorem foodAdd_cons_fresh_skips
    {e : AuraEffectLite} {l : List AuraEffectLite}
    (hp : e.periodMs = 0) :
    foodAdd (e :: l) = foodAdd l := by
  rw [foodAdd_cons_step]
  simp [hp]

/-- A live food effect contributes amount times
2000 over period. -/
theorem foodAdd_cons_live
    {e : AuraEffectLite} {l : List AuraEffectLite}
    (ht : e.auraType = auraModRegen) (hp : 0 < e.periodMs) :
    foodAdd (e :: l)
      = (e.amount : Rat) * (2000 / (e.periodMs : Rat))
        + foodAdd l := by
  rw [foodAdd_cons_step]
  simp [ht, hp]

/-- Food sums split over appended lists. -/
theorem foodAdd_append (a b : List AuraEffectLite) :
    foodAdd (a ++ b) = foodAdd a + foodAdd b := by
  unfold foodAdd
  rw [List.foldl_append]
  exact foodAdd_foldl_add _ _

/-- EXC-REG-1 fix pin (CLOSED): fresh food
(amount 100, seeded period 5000) feeds exactly 40. -/
theorem foodAdd_fresh_pin : foodAdd fxFoodFresh = 40 := by
  reg_eval

/-- Period scaling pins: amount 100 feeds 200 at
period 1000, 100 at 2000, 50 at 4000. -/
theorem foodAdd_period_scaling_pins :
    foodAdd [⟨84, 100, 0, 1000⟩] = 200
      ∧ foodAdd [⟨84, 100, 0, 2000⟩] = 100
      ∧ foodAdd [⟨84, 100, 0, 4000⟩] = 50
      ∧ foodAdd fxHealth = 5 := by
  reg_eval

/-- Accumulator shift for the EXC-REG-1 C++ food
reference. -/
theorem excReg1CppFoodAdd_foldl_add (init : Rat)
    (l : List AuraEffectLite) :
    l.foldl
        (fun acc e =>
          if e.auraType = auraModRegen then
            let period : Rat :=
              if e.periodMs = 0 then 5000
              else (e.periodMs : Rat)
            acc + (e.amount : Rat) * (2000 / period)
          else acc)
        init
      = init + excReg1CppFoodAdd l := by
  induction l generalizing init with
  | nil => simp [excReg1CppFoodAdd]
  | cons e l ih =>
    have htotal : excReg1CppFoodAdd (e :: l)
        = (if e.auraType = auraModRegen then
            let period : Rat :=
              if e.periodMs = 0 then 5000
              else (e.periodMs : Rat)
            (0 : Rat) + (e.amount : Rat) * (2000 / period)
            else 0)
          + excReg1CppFoodAdd l := by
      have h2 : excReg1CppFoodAdd (e :: l)
          = l.foldl
              (fun acc e =>
                if e.auraType = auraModRegen then
                  let period : Rat :=
                    if e.periodMs = 0 then 5000
                    else (e.periodMs : Rat)
                  acc + (e.amount : Rat) * (2000 / period)
                else acc)
              (if e.auraType = auraModRegen then
                let period : Rat :=
                  if e.periodMs = 0 then 5000
                  else (e.periodMs : Rat)
                (0 : Rat) + (e.amount : Rat)
                  * (2000 / period)
                else 0) := rfl
      rw [h2]
      exact ih _
    simp only [List.foldl_cons]
    rw [ih, htotal]
    split_ifs <;> ring

/-- EXC-REG-1 contrast pin, now an equality
(CLOSED): the C++ reference feeds 40 on fresh food
and the Rust sum feeds the same 40. -/
theorem excReg1_contrast_pin :
    excReg1CppFoodAdd fxFoodFresh = 40
      ∧ foodAdd fxFoodFresh = excReg1CppFoodAdd fxFoodFresh := by
  reg_eval

/-- EXC-REG-1 agreement side (CLOSED; subsumes the
old contrast): once every held food effect carries
a positive period, the two sums coincide exactly.
The fix discharges the hypothesis pipeline-wide —
apply seeds the default and reload re-applies it —
so this is now the closure theorem, not a
conditional. -/
theorem excReg1_agree_of_periods_pos
    {l : List AuraEffectLite}
    (h : ∀ e ∈ l, e.auraType = auraModRegen
      → 0 < e.periodMs) :
    excReg1CppFoodAdd l = foodAdd l := by
  induction l with
  | nil => rfl
  | cons e l ih =>
    have htail : ∀ x ∈ l, x.auraType = auraModRegen
        → 0 < x.periodMs :=
      fun x hx => h x (List.mem_cons_of_mem e hx)
    have hstep : excReg1CppFoodAdd (e :: l)
        = (if e.auraType = auraModRegen then
            let period : Rat :=
              if e.periodMs = 0 then 5000
              else (e.periodMs : Rat)
            (0 : Rat) + (e.amount : Rat) * (2000 / period)
            else 0)
          + excReg1CppFoodAdd l := by
      have h2 : excReg1CppFoodAdd (e :: l)
          = l.foldl
              (fun acc e =>
                if e.auraType = auraModRegen then
                  let period : Rat :=
                    if e.periodMs = 0 then 5000
                    else (e.periodMs : Rat)
                  acc + (e.amount : Rat) * (2000 / period)
                else acc)
              (if e.auraType = auraModRegen then
                let period : Rat :=
                  if e.periodMs = 0 then 5000
                  else (e.periodMs : Rat)
                (0 : Rat) + (e.amount : Rat)
                  * (2000 / period)
                else 0) := rfl
      rw [h2]
      exact excReg1CppFoodAdd_foldl_add _ _
    rw [hstep, foodAdd_cons_step, ih htail]
    by_cases ht : e.auraType = auraModRegen
    · have hp : 0 < e.periodMs := h e (by simp) ht
      simp [ht, hp, Nat.pos_iff_ne_zero.mp hp]
    · simp [ht]

/-- Always-on bonus equation: health rate times 2
times the in-combat-bonus total over 5. -/
theorem healthInCombatBonus_eq (l : List AuraEffectLite)
    (r : RegenRates) :
    healthInCombatBonus l r
      = r.health * 2
        * ((totalAuraModifier l
            auraModHealthRegenInCombat : Rat) / 5) := rfl

/-- No bonus aura, no bonus. -/
theorem healthInCombatBonus_no_effects (r : RegenRates) :
    healthInCombatBonus [] r = 0 := by
  simp [healthInCombatBonus, totalAuraModifier]

/-- Bonus pin on the health fixture (total 10 at
default rate: 1 * 2 * 2). -/
theorem healthInCombatBonus_pin :
    healthInCombatBonus fxHealth defaultRates = 4 := by
  reg_eval

/-- Polymorph arm of the health amount: a tenth of
max plus the bonus; sitting and food stay out. -/
theorem healthAddValue_poly (ic st : Bool) (mx : Nat)
    (hp : Rat) (fx : List AuraEffectLite) (r : RegenRates) :
    healthAddValue true ic st mx hp fx r
      = polyHealthAdd mx + healthInCombatBonus fx r := by
  rfl

/-- Out-of-combat arm in source order: percent
fold over spirit times rate, then sitting, then
food, then the bonus. -/
theorem healthAddValue_ooc (st : Bool) (mx : Nat)
    (hp : Rat) (fx : List AuraEffectLite) (r : RegenRates) :
    healthAddValue false false st mx hp fx r
      = sittingScale st
            (healthPctFold fx (hp * r.health))
          + foodAdd fx
        + healthInCombatBonus fx r := by
  rfl

/-- In-combat arm with the during-combat aura:
total scale instead of the fold, and no food. -/
theorem healthAddValue_combat_during (st : Bool) (mx : Nat)
    (hp : Rat) (fx : List AuraEffectLite) (r : RegenRates)
    (h116 : hasAuraType fx auraModRegenDuringCombat
      = true) :
    healthAddValue false true st mx hp fx r
      = sittingScale st
            (duringCombatScale fx (hp * r.health))
        + healthInCombatBonus fx r := by
  unfold healthAddValue
  simp [h116]

/-- Plain in-combat arm: the spirit part is zero
and only the always-on bonus remains. -/
theorem healthAddValue_combat_plain (st : Bool) (mx : Nat)
    (hp : Rat) (fx : List AuraEffectLite) (r : RegenRates)
    (h116 : hasAuraType fx auraModRegenDuringCombat
      = false) :
    healthAddValue false true st mx hp fx r
      = healthInCombatBonus fx r := by
  unfold healthAddValue
  simp [h116]

/-- Health amount pins (model probes): standing
out of combat 24, sitting 63/2, polymorphed in
combat 104 on the same fixture. -/
theorem healthAddValue_pins :
    healthAddValue false false true 1000 10 fxHealth
        defaultRates = 24
      ∧ healthAddValue false false false 1000 10 fxHealth
          defaultRates = 63 / 2
      ∧ healthAddValue true true true 1000 10 fxHealth
          defaultRates = 104 := by
  reg_eval

/-- Sitting scales only the spirit part: the
standing-to-sitting gain on the fixture is exactly
half the folded spirit value (15/2), with food 5
and bonus 4 untouched in both. -/
theorem healthAddValue_sitting_scales_spirit_only_pin :
    healthAddValue false false false 1000 10 fxHealth
          defaultRates
        - healthAddValue false false true 1000 10 fxHealth
            defaultRates
      = 15 / 2 := by
  reg_eval

/-- The polymorph arm ignores sitting: same amount
standing or seated. -/
theorem healthAddValue_poly_ignores_sitting_pin :
    healthAddValue true false false 1000 10 fxHealth
        defaultRates
      = healthAddValue true false true 1000 10 fxHealth
          defaultRates := by
  reg_eval

/-- Food is out-of-combat only: with a live food
effect present, the in-combat during arm pays 5
(scale only) where out of combat pays 15 (spirit
10 plus food 5). -/
theorem healthAddValue_food_ooc_only_pins :
    healthAddValue false true true 1000 10 fxDuringFood
        defaultRates = 5
      ∧ healthAddValue false false true 1000 10 fxDuringFood
          defaultRates = 15 := by
  reg_eval

/-! ## Health carry apply (P-REG-18) -/

/-- The new carry is the signed fraction of
carry-plus-amount after truncating toward zero,
computed before any clamp. -/
theorem applyHealthRegen_snd (cur mx : Nat) (a c : Rat) :
    (applyHealthRegen cur mx a c).2
      = (a + c) - (truncRatToInt (a + c) : Rat) := rfl

/-- Carry bounds, non-negative total: the stored
fraction lies in [0, 1). -/
theorem applyHealthRegen_carry_bounds_nonneg
    (cur mx : Nat) {a c : Rat} (h : 0 ≤ a + c) :
    0 ≤ (applyHealthRegen cur mx a c).2
      ∧ (applyHealthRegen cur mx a c).2 < 1 := by
  rw [applyHealthRegen_snd]
  exact truncRatToInt_frac_bounds_nonneg h

/-- Carry bounds, negative total: the stored
fraction lies in (-1, 0]. -/
theorem applyHealthRegen_carry_bounds_neg
    (cur mx : Nat) {a c : Rat} (h : a + c < 0) :
    -1 < (applyHealthRegen cur mx a c).2
      ∧ (applyHealthRegen cur mx a c).2 ≤ 0 := by
  rw [applyHealthRegen_snd]
  exact truncRatToInt_frac_bounds_neg h

/-- Unconditionally, the carry stays inside
(-1, 1): it can never drift across ticks. -/
theorem applyHealthRegen_carry_abs_bounds
    (cur mx : Nat) (a c : Rat) :
    -1 < (applyHealthRegen cur mx a c).2
      ∧ (applyHealthRegen cur mx a c).2 < 1 := by
  by_cases h : 0 ≤ a + c
  · have h1 := applyHealthRegen_carry_bounds_nonneg cur mx h
    exact ⟨by linarith, h1.2⟩
  · have h1 := applyHealthRegen_carry_bounds_neg cur mx
      (lt_of_not_ge h)
    exact ⟨h1.1, by linarith⟩

/-- Below one whole point nothing heals this tick:
health is untouched while the fraction carries
(includes every negative total). -/
theorem applyHealthRegen_fst_of_total_lt_one
    {cur mx : Nat} {a c : Rat} (h : a + c < 1) :
    (applyHealthRegen cur mx a c).1 = cur := by
  unfold applyHealthRegen
  have hclamp : truncRatToInt
        (if a + c < 0 then 0 else a + c) = 0 := by
    split_ifs with hn
    · exact truncRatToInt_intCast 0
    · exact truncRatToInt_eq_zero_of_nonneg_lt_one
        (by linarith) h
  simp [hclamp]

/-- On a non-negative total the heal is exactly
the truncated whole points, capped at max. -/
theorem applyHealthRegen_fst_of_nonneg_total
    {cur mx : Nat} {a c : Rat} (hcur : cur ≤ mx)
    (h : 0 ≤ a + c) :
    (applyHealthRegen cur mx a c).1
      = min (cur + (truncRatToInt (a + c)).toNat) mx := by
  have hclamp : truncRatToInt
        (if a + c < 0 then (0 : Rat) else a + c)
      = truncRatToInt (a + c) := by
    rw [ite_eq_right (by linarith : ¬ a + c < 0)]
  unfold applyHealthRegen
  by_cases hw : truncRatToInt (a + c) > 0
  · simp [hclamp, hw]
  · have hz : truncRatToInt (a + c) = 0 := by
      have hge : 0 ≤ truncRatToInt (a + c) := by
        have hgt : (-1 : Rat)
            < (truncRatToInt (a + c) : Rat) := by
          have h2 := truncRatToInt_frac_bounds_nonneg h
          linarith
        by_contra hc
        have hlt : truncRatToInt (a + c) < 0 := lt_of_not_ge hc
        have hle : (truncRatToInt (a + c) : Rat) ≤ -1 := by
          have h6 : truncRatToInt (a + c) ≤ -1 := by omega
          exact_mod_cast h6
        linarith
      omega
    simp [hclamp, hz, hcur]

/-- Cap pin, general form: from at-or-below max,
the apply never passes max. -/
theorem applyHealthRegen_fst_le_max {cur mx : Nat}
    (hcur : cur ≤ mx) (a c : Rat) :
    (applyHealthRegen cur mx a c).1 ≤ mx := by
  by_cases h : a + c < 1
  · rw [applyHealthRegen_fst_of_total_lt_one h]
    exact hcur
  · rw [applyHealthRegen_fst_of_nonneg_total hcur
      (by linarith)]
    exact min_le_right _ _

/-- The apply never damages: from at-or-below max,
health never decreases, even on a negative tick
amount. -/
theorem applyHealthRegen_fst_ge_cur {cur mx : Nat}
    (hcur : cur ≤ mx) (a c : Rat) :
    cur ≤ (applyHealthRegen cur mx a c).1 := by
  by_cases h : a + c < 1
  · rw [applyHealthRegen_fst_of_total_lt_one h]
  · rw [applyHealthRegen_fst_of_nonneg_total hcur
      (by linarith)]
    exact le_min (Nat.le_add_right _ _) hcur

/-- Carry-before-clamp pin, general form: a
negative total heals nothing yet still rewrites
the carry to its (negative) fraction — the clamp
does not reach back into the stored carry. -/
theorem applyHealthRegen_neg_total (cur mx : Nat)
    {a c : Rat} (h : a + c < 0) :
    (applyHealthRegen cur mx a c).1 = cur
      ∧ (applyHealthRegen cur mx a c).2
        = (a + c) - (truncRatToInt (a + c) : Rat) := by
  exact ⟨applyHealthRegen_fst_of_total_lt_one (by linarith),
    applyHealthRegen_snd cur mx a c⟩

/-- Carry apply pins (model probes): whole-plus-
fraction split, negative no-heal with carry kept,
and the max cap. -/
theorem applyHealthRegen_pins :
    (applyHealthRegen 50 100 (103 / 10) (1 / 2)).1 = 60
      ∧ (applyHealthRegen 50 100 (103 / 10) (1 / 2)).2 = 4 / 5
      ∧ (applyHealthRegen 50 100 (-3 / 10) 0).1 = 50
      ∧ (applyHealthRegen 50 100 (-3 / 10) 0).2 = -3 / 10
      ∧ (applyHealthRegen 50 100 (-13 / 10) 0).1 = 50
      ∧ (applyHealthRegen 50 100 (-13 / 10) 0).2 = -3 / 10
      ∧ (applyHealthRegen 95 100 10 0).1 = 100
      ∧ (applyHealthRegen 95 100 10 0).2 = 0 := by
  reg_eval

/-- At full health the fired regen returns before
touching health or carry. -/
theorem regenerateHealthStep_full {cur mx : Nat}
    (h : mx ≤ cur) (c : Rat) (poly ic : Bool)
    (st : Nat) (hp : Rat) (fx : List AuraEffectLite)
    (r : RegenRates) :
    regenerateHealthStep cur mx c poly ic st hp fx r
      = (cur, c) := by
  unfold regenerateHealthStep
  rw [ite_eq_left h]

/-- Below max the step is the carry apply of the
composed amount. -/
theorem regenerateHealthStep_below {cur mx : Nat}
    (h : cur < mx) (c : Rat) (poly ic : Bool)
    (st : Nat) (hp : Rat) (fx : List AuraEffectLite)
    (r : RegenRates) :
    regenerateHealthStep cur mx c poly ic st hp fx r
      = applyHealthRegen cur mx
          (healthAddValue poly ic (isStandingUp st) mx
            hp fx r) c := by
  unfold regenerateHealthStep
  rw [ite_eq_right (by omega : ¬ cur ≥ mx)]

/-- Full-health pin: health and carry pass through
untouched. -/
theorem regenerateHealthStep_full_pin :
    (regenerateHealthStep 100 100 (1 / 3) false false 0 10
      [] defaultRates).1 = 100
      ∧ (regenerateHealthStep 100 100 (1 / 3) false false
          0 10 [] defaultRates).2 = 1 / 3 := by
  reg_eval

/-- The fired health step respects the cap from
at-or-below max. -/
theorem regenerateHealthStep_fst_le_max {cur mx : Nat}
    (hcur : cur ≤ mx) (c : Rat) (poly ic : Bool)
    (st : Nat) (hp : Rat) (fx : List AuraEffectLite)
    (r : RegenRates) :
    (regenerateHealthStep cur mx c poly ic st hp fx r).1
      ≤ mx := by
  by_cases h : cur < mx
  · rw [regenerateHealthStep_below h]
    exact applyHealthRegen_fst_le_max hcur _ _
  · rw [regenerateHealthStep_full (by omega)]
    exact hcur

/-- The fired health step never damages. -/
theorem regenerateHealthStep_fst_ge_cur {cur mx : Nat}
    (hcur : cur ≤ mx) (c : Rat) (poly ic : Bool)
    (st : Nat) (hp : Rat) (fx : List AuraEffectLite)
    (r : RegenRates) :
    cur ≤ (regenerateHealthStep cur mx c poly ic st hp
      fx r).1 := by
  by_cases h : cur < mx
  · rw [regenerateHealthStep_below h]
    exact applyHealthRegen_fst_ge_cur hcur _ _
  · rw [regenerateHealthStep_full (by omega)]

/-! ## Power apply (P-REG-5/6/9/10) -/

/-- Mana base is the P-REG-7 amount itself. -/
theorem powerBaseAdd_mana (m : Rat) (r : RegenRates) :
    powerBaseAdd powerMana m r = m := rfl

/-- Rage base decays 20 tenths at the loss rate. -/
theorem powerBaseAdd_rage (m : Rat) (r : RegenRates) :
    powerBaseAdd powerRage m r = 20 * r.rageLoss := rfl

/-- Energy base gains 20 at the energy rate. -/
theorem powerBaseAdd_energy (m : Rat) (r : RegenRates) :
    powerBaseAdd powerEnergy m r = 20 * r.energy := rfl

/-- Focus and happiness base at zero: no regen body
reads their rates (P-REG-25, focus dead on both
sides). -/
theorem powerBaseAdd_dead_powers (m : Rat)
    (r : RegenRates) :
    powerBaseAdd powerFocus m r = 0
      ∧ powerBaseAdd powerHappiness m r = 0 := by
  reg_eval

/-- Every other power index bases at zero. -/
theorem powerBaseAdd_other {p : Nat}
    (h0 : p ≠ powerMana) (h1 : p ≠ powerRage)
    (h3 : p ≠ powerEnergy) (m : Rat) (r : RegenRates) :
    powerBaseAdd p m r = 0 := by
  unfold powerBaseAdd
  simp [h0, h1, h3]

/-- Per-tick base pins at default rates: both live
non-mana powers move exactly 20. -/
theorem powerBaseAdd_default_pins :
    powerBaseAdd powerRage 99 defaultRates = 20
      ∧ powerBaseAdd powerEnergy 99 defaultRates = 20 := by
  reg_eval

/-- Mana skips the generic percent fold (its
percent already folded into the pair). -/
theorem nonManaPctFold_mana (fx : List AuraEffectLite)
    (base : Rat) :
    nonManaPctFold powerMana fx base = base := rfl

/-- Off mana, the fold is exactly base times the
misc-filtered percent product for that power. -/
theorem nonManaPctFold_eq_mul {p : Nat}
    (h : p ≠ powerMana) (fx : List AuraEffectLite)
    (base : Rat) :
    nonManaPctFold p fx base
      = base * totalAuraMultiplierByMisc fx
          auraModPowerRegenPercent (p : Int) := by
  unfold nonManaPctFold
  rw [ite_eq_right h]
  exact totalAuraMultiplierByMisc_foldl_mul base fx
    auraModPowerRegenPercent (p : Int)

/-- With no effects the fold is the base on every
power. -/
theorem nonManaPctFold_no_effects (p : Nat) (base : Rat) :
    nonManaPctFold p [] base = base := by
  by_cases h : p = powerMana
  · rw [h]; exact nonManaPctFold_mana [] base
  · rw [nonManaPctFold_eq_mul h,
      totalAuraMultiplierByMisc_nil]
    ring

/-- Misc routing pins: the rage-misc double hits
rage only; energy and mana pass through. -/
theorem nonManaPctFold_misc_pins :
    nonManaPctFold powerRage fxRagePct 20 = 40
      ∧ nonManaPctFold powerEnergy fxRagePct 20 = 20
      ∧ nonManaPctFold powerMana fxSums 7 = 7 := by
  reg_eval

/-- Gaining store: truncate once, then cap at
max. -/
theorem applyPowerRegen_gain {p : Nat}
    (h : p ≠ powerRage) (cur mx : Nat) (a : Rat) :
    applyPowerRegen p cur mx a
      = min (cur + Timer.truncToNat a) mx := by
  unfold applyPowerRegen
  simp [h]

/-- Rage store: truncate once, then subtract with
the zero floor (P-REG-5 store half). -/
theorem applyPowerRegen_rage (cur mx : Nat) (a : Rat) :
    applyPowerRegen powerRage cur mx a
      = cur - Timer.truncToNat a := by
  unfold applyPowerRegen
  rw [ite_eq_right (by simp : ¬ powerRage ≠ powerRage)]
  split_ifs with h
  · omega
  · omega

/-- Cap pin: a gaining power never passes max. -/
theorem applyPowerRegen_gain_le_max {p : Nat}
    (h : p ≠ powerRage) (cur mx : Nat) (a : Rat) :
    applyPowerRegen p cur mx a ≤ mx := by
  rw [applyPowerRegen_gain h]
  exact min_le_right _ _

/-- A gaining power never loses from at-or-below
max. -/
theorem applyPowerRegen_gain_ge_cur {p : Nat}
    (h : p ≠ powerRage) {cur mx : Nat} (hcur : cur ≤ mx)
    (a : Rat) :
    cur ≤ applyPowerRegen p cur mx a := by
  rw [applyPowerRegen_gain h]
  exact le_min (Nat.le_add_right _ _) hcur

/-- Rage decay never gains and floors at zero. -/
theorem applyPowerRegen_rage_le_cur (cur mx : Nat)
    (a : Rat) :
    applyPowerRegen powerRage cur mx a ≤ cur := by
  rw [applyPowerRegen_rage]
  exact Nat.sub_le _ _

/-- A non-positive amount is a no-op on the gain
arm (the Rust saturating cast; EXC-REG-4 names the
C++ side at its contrast below). -/
theorem applyPowerRegen_nonpos_gain {p : Nat}
    (h : p ≠ powerRage) {cur mx : Nat} (hcur : cur ≤ mx)
    {a : Rat} (ha : a ≤ 0) :
    applyPowerRegen p cur mx a = cur := by
  rw [applyPowerRegen_gain h, truncToNat_of_nonpos ha]
  simp [hcur]

/-- A non-positive amount is a no-op on rage too:
negative decay never grants rage. -/
theorem applyPowerRegen_nonpos_rage (cur mx : Nat)
    {a : Rat} (ha : a ≤ 0) :
    applyPowerRegen powerRage cur mx a = cur := by
  rw [applyPowerRegen_rage, truncToNat_of_nonpos ha]
  simp

/-- Sub-one amounts move nothing on either arm
(the truncation point). -/
theorem applyPowerRegen_subone_noop {cur mx : Nat}
    (hcur : cur ≤ mx) {a : Rat} (h0 : 0 ≤ a) (h1 : a < 1) :
    applyPowerRegen powerEnergy cur mx a = cur
      ∧ applyPowerRegen powerRage cur mx a = cur := by
  have hz : Timer.truncToNat a = 0 :=
    truncToNat_eq_zero_of_nonneg_lt_one h0 h1
  constructor
  · rw [applyPowerRegen_gain (by reg_eval), hz]
    simp [hcur]
  · rw [applyPowerRegen_rage, hz]
    simp

/-- Power store pins (model probes): cap, rage
floor and partial decay, negative no-op. -/
theorem applyPowerRegen_pins :
    applyPowerRegen powerMana 90 100 (259 / 10) = 100
      ∧ applyPowerRegen powerRage 10 1000 20 = 0
      ∧ applyPowerRegen powerRage 25 1000 20 = 5
      ∧ applyPowerRegen powerEnergy 50 100 (-5) = 50 := by
  reg_eval

/-- EXC-REG-4 agreement side: on non-negative
amounts the C++ reading and the Rust store
coincide. -/
theorem excReg4_agree_nonneg (p cur mx : Nat) {a : Rat}
    (h : 0 ≤ a) :
    excReg4CppPowerValue p cur mx a
      = applyPowerRegen p cur mx a := by
  unfold excReg4CppPowerValue
  rw [ite_eq_right (by linarith : ¬ a < 0)]

/-- EXC-REG-4 contrast arms on a negative amount:
the C++ reading wraps — gain lands on max, rage
zeroes. -/
theorem excReg4_neg_arms (cur mx : Nat) {a : Rat}
    (h : a < 0) :
    excReg4CppPowerValue powerMana cur mx a = mx
      ∧ excReg4CppPowerValue powerEnergy cur mx a = mx
      ∧ excReg4CppPowerValue powerRage cur mx a = 0 := by
  unfold excReg4CppPowerValue
  simp [h, powerMana, powerEnergy, powerRage]

/-- EXC-REG-4 contrast on the gain arm: below max,
a negative tick is a Rust no-op but a C++ fill to
max. Named, not closed (reachability U-REG-1). -/
theorem excReg4_contrast_ne_gain {cur mx : Nat}
    (hcur : cur < mx) :
    excReg4CppPowerValue powerMana cur mx (-5)
      ≠ applyPowerRegen powerMana cur mx (-5) := by
  rw [(excReg4_neg_arms cur mx (by norm_num)).1,
    applyPowerRegen_nonpos_gain (by reg_eval) (by omega)
      (by norm_num)]
  omega

/-- EXC-REG-4 contrast on rage: holding rage, a
negative tick keeps it in Rust and zeroes it in
the C++ reading. -/
theorem excReg4_contrast_ne_rage {cur mx : Nat}
    (hcur : 0 < cur) :
    excReg4CppPowerValue powerRage cur mx (-5)
      ≠ applyPowerRegen powerRage cur mx (-5) := by
  rw [(excReg4_neg_arms cur mx (by norm_num)).2.2,
    applyPowerRegen_nonpos_rage cur mx (by norm_num)]
  omega

/-- One fired power regen is base, fold, store —
in that order. -/
theorem regeneratePower_eq (p cur mx : Nat) (m : Rat)
    (fx : List AuraEffectLite) (r : RegenRates) :
    regeneratePower p cur mx m fx r
      = applyPowerRegen p cur mx
          (nonManaPctFold p fx (powerBaseAdd p m r)) := rfl

/-- Rage per-tick pin at default rates: 100 decays
to 80. -/
theorem regeneratePower_rage_default_pin :
    regeneratePower powerRage 100 1000 0 [] defaultRates
      = 80 := by
  reg_eval

/-- Energy per-tick pins: +20, capped at max. -/
theorem regeneratePower_energy_pins :
    regeneratePower powerEnergy 0 100 0 [] defaultRates = 20
      ∧ regeneratePower powerEnergy 95 100 0 []
          defaultRates = 100 := by
  reg_eval

/-- Mana truncation pin: 75/2 lands as 37 whole
points. -/
theorem regeneratePower_mana_trunc_pin :
    regeneratePower powerMana 0 1000 (75 / 2) []
        defaultRates = 37 := by
  reg_eval

/-- Rage percent-fold pin: the misc-routed double
makes the decay 40, so 50 drops to 10. -/
theorem regeneratePower_rage_pct_pin :
    regeneratePower powerRage 50 1000 0 fxRagePct
        defaultRates = 10 := by
  reg_eval

/-- The mana amount input is consumed only on the
mana arm: rage regen is identical for any mana
input. -/
theorem regeneratePower_rage_manaAdd_irrel (cur mx : Nat)
    (m1 m2 : Rat) (fx : List AuraEffectLite)
    (r : RegenRates) :
    regeneratePower powerRage cur mx m1 fx r
      = regeneratePower powerRage cur mx m2 fx r := by
  simp [regeneratePower, powerBaseAdd, powerMana, powerRage]

/-- Energy regen likewise ignores the mana
input. -/
theorem regeneratePower_energy_manaAdd_irrel (cur mx : Nat)
    (m1 m2 : Rat) (fx : List AuraEffectLite)
    (r : RegenRates) :
    regeneratePower powerEnergy cur mx m1 fx r
      = regeneratePower powerEnergy cur mx m2 fx r := by
  simp [regeneratePower, powerBaseAdd, powerMana, powerRage,
    powerEnergy]

/-- Focus is dead end to end: even with percent
auras held, a focus tick from at-or-below max
changes nothing (zero base folds to zero). -/
theorem regeneratePower_focus_dead {cur mx : Nat}
    (hcur : cur ≤ mx) (m : Rat) (fx : List AuraEffectLite)
    (r : RegenRates) :
    regeneratePower powerFocus cur mx m fx r = cur := by
  have hz : Timer.truncToNat
        (0 * totalAuraMultiplierByMisc fx
          auraModPowerRegenPercent (powerFocus : Int)) = 0 := by
    rw [zero_mul]
    exact truncToNat_of_nonpos (le_refl 0)
  rw [regeneratePower_eq,
    nonManaPctFold_eq_mul (p := powerFocus) (by reg_eval),
    (powerBaseAdd_dead_powers m r).1,
    applyPowerRegen_gain (p := powerFocus) (by reg_eval), hz]
  simp [hcur]

/-- Happiness is dead the same way. -/
theorem regeneratePower_happiness_dead {cur mx : Nat}
    (hcur : cur ≤ mx) (m : Rat) (fx : List AuraEffectLite)
    (r : RegenRates) :
    regeneratePower powerHappiness cur mx m fx r = cur := by
  have hz : Timer.truncToNat
        (0 * totalAuraMultiplierByMisc fx
          auraModPowerRegenPercent (powerHappiness : Int))
      = 0 := by
    rw [zero_mul]
    exact truncToNat_of_nonpos (le_refl 0)
  rw [regeneratePower_eq,
    nonManaPctFold_eq_mul (p := powerHappiness) (by reg_eval),
    (powerBaseAdd_dead_powers m r).2,
    applyPowerRegen_gain (p := powerHappiness) (by reg_eval),
    hz]
  simp [hcur]

/-- EXC-REG-5 record: the C++ anger period is
3000 ms; no Rust timer consumes it. -/
theorem excReg5_anger_period : excReg5AngerPeriodMs = 3000 := by
  rfl

/-- EXC-REG-5 contrast amounts: amount times 3
over 5 in integer arithmetic (multiply first: 4
grants 2, where dividing first would grant 0). -/
theorem excReg5_anger_amount_pins :
    excReg5CppAngerTickAmount 17 = 10
      ∧ excReg5CppAngerTickAmount 4 = 2
      ∧ excReg5CppAngerTickAmount 5 = 3
      ∧ excReg5CppAngerTickAmount 0 = 0 := by
  reg_eval

/-- EXC-REG-5 on the modeled side: an MP5 effect
with rage misc changes nothing on the rage arm —
decay stays the plain 20 (100 to 80). The C++
periodic rage grant has no arm here; named, not
closed. -/
theorem excReg5_rust_rage_no_periodic_grant_pin :
    regeneratePower powerRage 100 1000 0 fxMp5Rage
        defaultRates = 80 := by
  reg_eval

/-! ## Gates (P-REG-2/4/19/20/21/22/24) -/

/-- The player period stays 2000 ms. -/
theorem regenTimePlayerFullMs_eq :
    regenTimePlayerFullMs = 2000 := rfl

/-- The tick fires exactly at or below zero (the
shared Timer predicate, by reference). -/
theorem regenFired_iff {t : Int} :
    regenFired t = true ↔ t ≤ 0 := by
  unfold regenFired
  exact Timer.firedInt_eq_true_iff

/-- Fire pins at the boundary. -/
theorem regenFired_pins :
    regenFired 0 = true ∧ regenFired 1 = false
      ∧ regenFired (-100) = true := by
  reg_eval

/-- Scheduling exactness: after a diff the tick
has fired exactly when the diff reached the timer
(Timer core boundary, composed). -/
theorem regenFired_tickInt_iff (t : Int) (d : Nat) :
    regenFired (Timer.tickInt t d) = true
      ↔ t ≤ (d : Int) := by
  rw [regenFired_iff]
  exact Timer.tickInt_nonpos_iff t d

/-- Boundary pair at the full period: 2000 ms of
diffs fire, 1999 leave exactly one millisecond. -/
theorem regen_tick_boundary_pair :
    Timer.tickInt 2000 1999 = 1
      ∧ regenFired (Timer.tickInt 2000 1999) = false
      ∧ regenFired (Timer.tickInt 2000 2000) = true := by
  reg_eval

/-- Fire monotonicity in the diff: once fired at
some diff, every larger diff fires too. -/
theorem regenFired_tickInt_mono_diff {t : Int}
    {d1 d2 : Nat} (h : d1 ≤ d2)
    (hf : regenFired (Timer.tickInt t d1) = true) :
    regenFired (Timer.tickInt t d2) = true := by
  rw [regenFired_tickInt_iff] at hf ⊢
  have h1 : (d1 : Int) ≤ (d2 : Int) := by exact_mod_cast h
  linarith

/-- The rearm adds exactly one period to the
(possibly negative) remainder. -/
theorem rearmRegen_eq (t : Int) :
    rearmRegen t = t + 2000 := rfl

/-- Rearm pins, including the deep overshoot that
stays fired. -/
theorem rearmRegen_pins :
    rearmRegen (-500) = 1500 ∧ rearmRegen (-2500) = -500
      ∧ rearmRegen 0 = 2000 := by
  reg_eval

/-- Rearm phase: rearmed after a tick is start
minus diff plus one period — the overshoot carries
into the next cycle. -/
theorem rearmRegen_phase (t : Int) (d : Nat) :
    rearmRegen (Timer.tickInt t d) = t - (d : Int) + 2000 := by
  unfold rearmRegen regenTimePlayerFullMs Timer.tickInt
  ring

/-- Moderate overshoot rearms into (0, 2000]: the
next fire is a genuine future tick. -/
theorem rearmRegen_bounds_of_moderate {t : Int}
    (h1 : -2000 < t) (h2 : t ≤ 0) :
    0 < rearmRegen t ∧ rearmRegen t ≤ 2000 := by
  rw [rearmRegen_eq]
  constructor <;> omega

/-- Deep overshoot (more than a full period past
zero) rearms still fired: the next gate diff fires
again immediately. This is the phase the periodic
clamp would discard. -/
theorem rearmRegen_still_fired_of_deep {t : Int}
    (h : t ≤ -2000) :
    regenFired (rearmRegen t) = true := by
  rw [regenFired_iff, rearmRegen_eq]
  omega

/-- Rearm contrast pin: at -2500 the regen rearm
keeps -500 where `Timer.periodicRearm` clamps to
0 — same input, different atoms, by design. -/
theorem rearmRegen_vs_periodicRearm_pin :
    rearmRegen (-2500) = -500
      ∧ Timer.periodicRearm (-2500) 2000 = 0
      ∧ rearmRegen (-2500) ≠ Timer.periodicRearm (-2500) 2000 := by
  reg_eval

/-- On moderate overshoot the two rearms agree
exactly (Timer core result, by reference). -/
theorem rearmRegen_agrees_periodic_of_moderate {t : Int}
    (h : -2000 ≤ t) :
    rearmRegen t = Timer.periodicRearm t 2000 := by
  rw [rearmRegen_eq,
    Timer.periodicRearm_of_not_deep (by omega : ¬ t < -2000)]

/-- Health-arm routing is exactly the four-way
disjunction. -/
theorem healthGate_iff {ic hd hb pm : Bool} :
    healthGate ic hd hb pm = true
      ↔ ic = false ∨ hd = true ∨ hb = true ∨ pm = true := by
  cases ic <;> cases hd <;> cases hb <;> cases pm
    <;> simp [healthGate]

/-- Routing pins: plain in-combat closes the arm;
either aura or polymorph reopens it. -/
theorem healthGate_pins :
    healthGate true false false false = false
      ∧ healthGate true true false false = true
      ∧ healthGate true false true false = true
      ∧ healthGate true false false true = true
      ∧ healthGate false false false false = true := by
  reg_eval

/-- Nested rage routing is exactly out-of-combat
without the interrupt aura. -/
theorem rageGate_iff {ic hi : Bool} :
    rageGate ic hi = true ↔ ic = false ∧ hi = false := by
  cases ic <;> cases hi <;> simp [rageGate]

/-- Rage routing pins. -/
theorem rageGate_pins :
    rageGate false false = true
      ∧ rageGate false true = false
      ∧ rageGate true false = false := by
  reg_eval

/-- The five-second duration stays 5000 ms. -/
theorem fiveSecondMs_eq : fiveSecondMs = 5000 := rfl

/-- Armed is exactly a nonzero countdown (the
Timer readiness complement). -/
theorem underLastManaUse_iff {t : Nat} :
    underLastManaUse t = true ↔ t ≠ 0 := by
  by_cases h : t = 0
  · simp [underLastManaUse, Timer.readyNat, h]
  · simp [underLastManaUse, Timer.readyNat, h]

/-- Armed pins. -/
theorem underLastManaUse_pins :
    underLastManaUse 1 = true ∧ underLastManaUse 0 = false
      ∧ underLastManaUse 5000 = true := by
  reg_eval

/-- Arming writes 5000 and the spending spell. -/
theorem armFiveSec_eq (sp : Nat) :
    armFiveSec sp = (5000, sp) := rfl

/-- A freshly armed rule is armed. -/
theorem underLastManaUse_arm (sp : Nat) :
    underLastManaUse (armFiveSec sp).1 = true := by
  rw [armFiveSec_eq]
  reg_eval

/-- An unarmed countdown is untouched — timer and
(inert) spell id both pass through. -/
theorem fiveSecClear_unarmed (sp d : Nat) :
    fiveSecClear 0 sp d = (0, sp) := by
  unfold fiveSecClear
  simp

/-- Below the remainder the countdown just counts
down and keeps its spell. -/
theorem fiveSecClear_of_diff_lt {t sp d : Nat}
    (ht : 0 < t) (h : d < t) :
    fiveSecClear t sp d = (t - d, sp) := by
  unfold fiveSecClear Timer.tickNat Timer.readyNat
  have h1 : t ≠ 0 := by omega
  simp [h1, show t - d ≠ 0 by omega]

/-- At or past the remainder both fields clear. -/
theorem fiveSecClear_of_diff_ge {t sp d : Nat}
    (ht : 0 < t) (h : t ≤ d) :
    fiveSecClear t sp d = (0, 0) := by
  unfold fiveSecClear
  have h1 : t ≠ 0 := by omega
  have h2 : Timer.readyNat (Timer.tickNat t d) = true := by
    rw [Timer.readyNat_eq_true_iff]
    exact (Timer.tickNat_eq_zero_iff t d).mpr h
  simp [h1, h2]

/-- Boundary, one short: a diff of t-1 leaves
exactly 1 ms, still armed. -/
theorem fiveSecClear_pred_boundary {t sp : Nat}
    (ht : 0 < t) :
    fiveSecClear t sp (t - 1) = (1, sp) := by
  rw [fiveSecClear_of_diff_lt ht (by omega)]
  rw [show t - (t - 1) = 1 by omega]

/-- Boundary, exact: a diff of exactly t clears
both fields. -/
theorem fiveSecClear_at_boundary {t sp : Nat}
    (ht : 0 < t) :
    fiveSecClear t sp t = (0, 0) :=
  fiveSecClear_of_diff_ge ht (le_refl t)

/-- A zero diff leaves an armed countdown
untouched. -/
theorem fiveSecClear_zero_diff {t sp : Nat}
    (ht : 0 < t) :
    fiveSecClear t sp 0 = (t, sp) := by
  rw [fiveSecClear_of_diff_lt ht ht]
  simp

/-- Countdown pins (unit-test oracle shape: 5000
counts to 1 at 4999, clears at the next 1 and on
overshoot). -/
theorem fiveSecClear_pins :
    fiveSecClear 5000 12345 4999 = (1, 12345)
      ∧ fiveSecClear 1 12345 1 = (0, 0)
      ∧ fiveSecClear 5000 7 6000 = (0, 0)
      ∧ fiveSecClear 0 7 100 = (0, 7) := by
  reg_eval

/-- THE five-second boundary: after one countdown
step the rule is still armed exactly when the diff
fell short of the timer. At diff = timer it is
already clear — so a regen tick landing on that
same diff (the countdown runs first, P-REG-1)
already pays the full rate; see the tick pins. -/
theorem underLastManaUse_fiveSecClear_iff
    (t sp d : Nat) :
    underLastManaUse (fiveSecClear t sp d).1 = true
      ↔ d < t := by
  rw [underLastManaUse_iff]
  by_cases ht : t = 0
  · rw [ht, fiveSecClear_unarmed]
    simp
  · have htp : 0 < t := Nat.pos_of_ne_zero ht
    by_cases h : d < t
    · rw [fiveSecClear_of_diff_lt htp h]
      simp [show t - d ≠ 0 by omega, h]
    · have hge : t ≤ d := by omega
      rw [fiveSecClear_of_diff_ge htp hge]
      simp [h]

/-- The cleared side as a value: still-armed
timers are exactly the positive remainders. -/
theorem fiveSecClear_fst_pos_iff (t sp d : Nat) :
    0 < (fiveSecClear t sp d).1 ↔ d < t := by
  have h1 := underLastManaUse_fiveSecClear_iff t sp d
  rw [underLastManaUse_iff] at h1
  omega

/-- Spell companion below expiry: kept verbatim. -/
theorem fiveSecClear_snd_of_diff_lt {t sp d : Nat}
    (h : d < t) :
    (fiveSecClear t sp d).2 = sp := by
  rw [fiveSecClear_of_diff_lt (by omega) h]

/-- Spell companion at expiry: zeroed with the
timer — but an unarmed timer keeps its stale spell
id forever (both fields only ever move
together while armed). -/
theorem fiveSecClear_snd_of_diff_ge {t sp d : Nat}
    (ht : 0 < t) (h : t ≤ d) :
    (fiveSecClear t sp d).2 = 0 := by
  rw [fiveSecClear_of_diff_ge ht h]

/-- Two sub-expiry steps compose into the summed
diff (Timer countdown composition, through the
companion). -/
theorem fiveSecClear_compose_of_lt {t sp d1 d2 : Nat}
    (h : d1 + d2 < t) :
    fiveSecClear (fiveSecClear t sp d1).1
        (fiveSecClear t sp d1).2 d2
      = fiveSecClear t sp (d1 + d2) := by
  rw [fiveSecClear_of_diff_lt (by omega : 0 < t)
      (by omega : d1 < t),
    fiveSecClear_of_diff_lt (by omega : 0 < t - d1)
      (by omega : d2 < t - d1),
    fiveSecClear_of_diff_lt (by omega : 0 < t) h,
    Nat.sub_sub]

/-- EXC-REG-2 contrast pin: at expiry while still
channeling the arming spell, C++ holds both fields
exactly; the Rust step clears. Named, not
closed. -/
theorem excReg2_hold_pin :
    excReg2CppFiveSecClear 100 7 100 (some 7) = (100, 7)
      ∧ fiveSecClear 100 7 100 = (0, 0) := by
  reg_eval

/-- EXC-REG-2 contrast pins off the hold: another
channeled spell (or none) clears like Rust, and
below expiry the channel does not matter. -/
theorem excReg2_cpp_clear_pins :
    excReg2CppFiveSecClear 100 7 100 (some 8) = (0, 0)
      ∧ excReg2CppFiveSecClear 100 7 100 none = (0, 0)
      ∧ excReg2CppFiveSecClear 100 7 99 (some 7) = (1, 7) := by
  reg_eval

/-- EXC-REG-2 agreement below expiry: both sides
just count down. -/
theorem excReg2_agree_below {t sp d : Nat}
    (ch : Option Nat) (h : d < t) :
    excReg2CppFiveSecClear t sp d ch
      = fiveSecClear t sp d := by
  rw [fiveSecClear_of_diff_lt (by omega) h]
  unfold excReg2CppFiveSecClear Timer.tickNat
  simp [show t ≠ 0 by omega, show ¬ d ≥ t by omega]

/-- EXC-REG-2 agreement unarmed: both sides pass
the pair through. -/
theorem excReg2_agree_unarmed (sp d : Nat)
    (ch : Option Nat) :
    excReg2CppFiveSecClear 0 sp d ch
      = fiveSecClear 0 sp d := by
  rw [fiveSecClear_unarmed]
  unfold excReg2CppFiveSecClear
  simp

/-- EXC-REG-2 hold, general form: at or past
expiry while channeling the arming spell, the C++
pair is the pre-tick pair. -/
theorem excReg2_cpp_hold {t sp d : Nat} (ht : 0 < t)
    (h : t ≤ d) :
    excReg2CppFiveSecClear t sp d (some sp) = (t, sp) := by
  unfold excReg2CppFiveSecClear
  simp [show t ≠ 0 by omega, h]

/-- The dont-block flag stays at its wire bit. -/
theorem attrEx2DontBlockManaRegen_eq :
    attrEx2DontBlockManaRegen = 0x02000000 := rfl

/-- Take-power arms exactly on a positive mana
spend without the dont-block bit. -/
theorem takePowerArmsFiveSec_iff {p cost attrs : Nat} :
    takePowerArmsFiveSec p cost attrs = true
      ↔ p = powerMana ∧ 0 < cost
        ∧ (attrs &&& attrEx2DontBlockManaRegen) = 0 := by
  simp [takePowerArmsFiveSec]

/-- Take-power pins. -/
theorem takePowerArmsFiveSec_pins :
    takePowerArmsFiveSec 0 10 0 = true
      ∧ takePowerArmsFiveSec 0 0 0 = false
      ∧ takePowerArmsFiveSec 1 10 0 = false
      ∧ takePowerArmsFiveSec 0 10 0x02000000 = false := by
  reg_eval

/-- Neighboring attribute bits do not block; the
flag bit blocks even among others. -/
theorem takePowerArmsFiveSec_bit_pins :
    takePowerArmsFiveSec 0 10 0x01000000 = true
      ∧ takePowerArmsFiveSec 0 10 0x02000001 = false
      ∧ takePowerArmsFiveSec 0 10 0xFFFFFFFF = false := by
  reg_eval

/-- Polymorph scan ids stay at their values. -/
theorem poly_ids :
    spellFamilyMage = 3 ∧ preventionTypeSilence = 1
      ∧ auraTransform = 56 ∧ auraModConfuse = 5
      ∧ mageArmorFamilyMask = 0x12000000 := by
  reg_eval

/-- The Rust row test is the three-field match;
family flags are never read. -/
theorem rustPolyRow_iff {row : SpellLite} :
    rustPolyRow row = true
      ↔ row.familyName = spellFamilyMage
        ∧ row.effect0AuraName = auraModConfuse
        ∧ row.preventionType = preventionTypeSilence := by
  simp [rustPolyRow]

/-- No holders, not polymorphed. -/
theorem isPolymorphed_nil : isPolymorphed [] = false := rfl

/-- The scan unfolds holder by holder. -/
theorem isPolymorphed_cons (h : PolyHolder)
    (l : List PolyHolder) :
    isPolymorphed (h :: l)
      = ((h.hasTransform
          && match h.spellRow with
            | some row => rustPolyRow row
            | none => false)
        || isPolymorphed l) := by
  cases hr : h.spellRow with
  | none => simp [isPolymorphed, hr]
  | some row => simp [isPolymorphed, hr]

/-- Polymorphed is exactly some transform holder
with a present polymorph row. -/
theorem isPolymorphed_eq_true_iff
    (l : List PolyHolder) :
    isPolymorphed l = true
      ↔ ∃ h ∈ l, ∃ row, h.hasTransform = true
        ∧ h.spellRow = some row
        ∧ rustPolyRow row = true := by
  simp only [isPolymorphed, List.any_eq_true, Bool.and_eq_true]
  constructor
  · rintro ⟨h, hm, ht, hrow⟩
    cases hr : h.spellRow with
    | none => simp [hr] at hrow
    | some row =>
      exact ⟨h, hm, row, ht, hr, by simpa [hr] using hrow⟩
  · rintro ⟨h, hm, row, ht, hr, hrow⟩
    exact ⟨h, hm, ht, by simp [hr, hrow]⟩

/-- Polymorph pins: transform plus row required;
missing rows and non-transforms fail; the armor
row still reads polymorphed in Rust (EXC-REG-3). -/
theorem isPolymorphed_pins :
    isPolymorphed [holderPoly] = true
      ∧ isPolymorphed [holderNoT] = false
      ∧ isPolymorphed [holderMiss] = false
      ∧ isPolymorphed [holderArmor] = true
      ∧ isPolymorphed [holderNoT, holderPoly] = true := by
  reg_eval

/-- The scan splits over appended holder lists. -/
theorem isPolymorphed_append (a b : List PolyHolder) :
    isPolymorphed (a ++ b)
      = (isPolymorphed a || isPolymorphed b) := by
  simp [isPolymorphed, List.any_append]

/-- EXC-REG-3 row contrast: the armor flags turn
the C++ row test off while Rust still classifies
polymorph. Named, not closed. -/
theorem excReg3_row_contrast_pin :
    excReg3CppPolyRow rowArmorPoly = false
      ∧ rustPolyRow rowArmorPoly = true
      ∧ excReg3CppPolyRow rowPoly = true := by
  reg_eval

/-- EXC-REG-3 agreement side: with no armor bits
set, the two row tests coincide on every row. -/
theorem excReg3_row_agree_no_flags (row : SpellLite)
    (h : (row.familyFlags &&& mageArmorFamilyMask) = 0) :
    excReg3CppPolyRow row = rustPolyRow row := by
  unfold excReg3CppPolyRow rustPolyRow
  simp [h]

/-- EXC-REG-3 slot contrast pins: the single C++
transform slot yields to empty, to non-positive
newcomers, and over positive incumbents only. -/
theorem excReg3_transformApply_pins :
    excReg3CppTransformApply 0 118 true false = 118
      ∧ excReg3CppTransformApply 999 118 true false = 999
      ∧ excReg3CppTransformApply 999 118 false false = 118
      ∧ excReg3CppTransformApply 999 118 true true = 118 := by
  reg_eval

/-- EXC-REG-3 slot keep, general form: a positive
newcomer never displaces a non-positive incumbent. -/
theorem excReg3_transformApply_keeps {cur nw : Nat}
    (h : cur ≠ 0) :
    excReg3CppTransformApply cur nw true false = cur := by
  unfold excReg3CppTransformApply
  simp [h]

/-- EXC-REG-3 removal pins: only the incumbent's
removal clears the slot. -/
theorem excReg3_transformRemove_pins :
    excReg3CppTransformRemove 118 118 = 0
      ∧ excReg3CppTransformRemove 118 999 = 118 := by
  reg_eval

/-- Below the interval the players gate just
accumulates. -/
theorem playersGateStep_below {cur iv d : Nat}
    (h : cur + d < iv) :
    playersGateStep cur iv d = (cur + d, none) := by
  unfold playersGateStep
  rw [ite_eq_right (by omega : ¬ cur + d ≥ iv)]

/-- At or past the interval the gate fires once
with the whole accumulated diff and keeps the
remainder past one interval. -/
theorem playersGateStep_at_or_above {cur iv d : Nat}
    (h : iv ≤ cur + d) :
    playersGateStep cur iv d
      = (cur + d - iv, some (cur + d)) := by
  unfold playersGateStep
  rw [ite_eq_left h]

/-- Gate boundary pins: 99 accumulates, 100
fires. -/
theorem playersGateStep_boundary_pins :
    playersGateStep 90 100 9 = (99, none)
      ∧ playersGateStep 90 100 10 = (0, some 100)
      ∧ playersGateStep 0 100 100 = (0, some 100) := by
  reg_eval

/-- Overshoot pin: a 250 ms diff fires once with
the whole 340 and banks a 240 remainder — no
per-interval splitting. -/
theorem playersGateStep_overshoot_pin :
    playersGateStep 90 100 250 = (240, some 340) := by
  reg_eval

/-- Cadence invariant at sane diffs: starting
below the interval with a diff of at most one
interval, the accumulator stays below it. -/
theorem playersGateStep_remainder_lt {cur iv d : Nat}
    (hcur : cur < iv) (hd : d ≤ iv) :
    (playersGateStep cur iv d).1 < iv := by
  by_cases h : cur + d < iv
  · rw [playersGateStep_below h]
    exact h
  · rw [playersGateStep_at_or_above (by omega)]
    omega

/-- Gate interval records (EXC-REG-10: the C++
config range; the Rust gate is hard 100 in
practice and has no inactive-skip repayment —
harness level, named at the model). -/
theorem gate_interval_records :
    updatePlayersDiffDefaultMs = 100
      ∧ excReg10CppUpdatePlayersDiffMinMs = 1
      ∧ excReg10CppUpdatePlayersDiffMaxMs = 10000 := by
  reg_eval

/-! ## Tick steps (P-REG-1/2/3/4) -/

/-- The fired routing always writes mana from the
five-second state AS THE STEP LEFT IT: full rate
off the rule, interrupted rate on it. -/
theorem regenerateAll_mana (s : PlayerRegenState) :
    (regenerateAll s).mana
      = regeneratePower powerMana s.mana s.maxMana
          (manaTickAdd (underLastManaUse s.fiveSecTimerMs)
            (manaRegenPair
              (regenMpPerSpirit s.classId s.spirit)
              s.effects).1
            (manaRegenPair
              (regenMpPerSpirit s.classId s.spirit)
              s.effects).2
            s.rates)
          s.effects s.rates := by
  unfold regenerateAll
  split_ifs <;> rfl

/-- Energy always runs too, on the same mana
amount (which its arm ignores). -/
theorem regenerateAll_energy (s : PlayerRegenState) :
    (regenerateAll s).energy
      = regeneratePower powerEnergy s.energy s.maxEnergy
          (manaTickAdd (underLastManaUse s.fiveSecTimerMs)
            (manaRegenPair
              (regenMpPerSpirit s.classId s.spirit)
              s.effects).1
            (manaRegenPair
              (regenMpPerSpirit s.classId s.spirit)
              s.effects).2
            s.rates)
          s.effects s.rates := by
  unfold regenerateAll
  split_ifs <;> rfl

/-- With the health gate closed, health, rage, and
carry pass through untouched (energy and mana
still run, per the two theorems above). -/
theorem regenerateAll_health_gate_false
    (s : PlayerRegenState)
    (h : healthGate s.inCombat
        (hasAuraType s.effects auraModRegenDuringCombat)
        (hasAuraType s.effects auraModHealthRegenInCombat)
        (isPolymorphed s.polyHolders) = false) :
    (regenerateAll s).health = s.health
      ∧ (regenerateAll s).rage = s.rage
      ∧ (regenerateAll s).carryHealthRegen
        = s.carryHealthRegen := by
  unfold regenerateAll
  simp [h]

/-- With the rage gate closed (health arm open),
rage is untouched. -/
theorem regenerateAll_rage_gate_false
    (s : PlayerRegenState)
    (hr : rageGate s.inCombat
        (hasAuraType s.effects auraInterruptRegen)
      = false) :
    (regenerateAll s).rage = s.rage := by
  by_cases hg : healthGate s.inCombat
      (hasAuraType s.effects auraModRegenDuringCombat)
      (hasAuraType s.effects auraModHealthRegenInCombat)
      (isPolymorphed s.polyHolders) = true
  · unfold regenerateAll
    simp [hg, hr]
  · have hf : healthGate s.inCombat
        (hasAuraType s.effects auraModRegenDuringCombat)
        (hasAuraType s.effects auraModHealthRegenInCombat)
        (isPolymorphed s.polyHolders) = false := by
      cases hb : healthGate s.inCombat
          (hasAuraType s.effects auraModRegenDuringCombat)
          (hasAuraType s.effects auraModHealthRegenInCombat)
          (isPolymorphed s.polyHolders) with
      | false => rfl
      | true => exact absurd hb hg
    exact (regenerateAll_health_gate_false s hf).2.1

/-- The fired routing never moves the countdowns,
timers, identity, or maxima: those belong to the
gate step around it. -/
theorem regenerateAll_keeps (s : PlayerRegenState) :
    (regenerateAll s).regenTimerMs = s.regenTimerMs
      ∧ (regenerateAll s).fiveSecTimerMs = s.fiveSecTimerMs
      ∧ (regenerateAll s).fiveSecSpell = s.fiveSecSpell
      ∧ (regenerateAll s).maxHealth = s.maxHealth
      ∧ (regenerateAll s).maxMana = s.maxMana
      ∧ (regenerateAll s).maxEnergy = s.maxEnergy
      ∧ (regenerateAll s).classId = s.classId
      ∧ (regenerateAll s).alive = s.alive := by
  by_cases hg : healthGate s.inCombat
      (hasAuraType s.effects auraModRegenDuringCombat)
      (hasAuraType s.effects auraModHealthRegenInCombat)
      (isPolymorphed s.polyHolders) = true
  · by_cases hr2 : rageGate s.inCombat
        (hasAuraType s.effects auraInterruptRegen) = true
    · unfold regenerateAll
      simp [hg, hr2]
    · have hf2 : rageGate s.inCombat
          (hasAuraType s.effects auraInterruptRegen)
        = false := by
        cases hb : rageGate s.inCombat
            (hasAuraType s.effects auraInterruptRegen) with
        | false => rfl
        | true => exact absurd hb hr2
      unfold regenerateAll
      simp [hg, hf2]
  · have hf : healthGate s.inCombat
        (hasAuraType s.effects auraModRegenDuringCombat)
        (hasAuraType s.effects auraModHealthRegenInCombat)
        (isPolymorphed s.polyHolders) = false := by
      cases hb : healthGate s.inCombat
          (hasAuraType s.effects auraModRegenDuringCombat)
          (hasAuraType s.effects auraModHealthRegenInCombat)
          (isPolymorphed s.polyHolders) with
      | false => rfl
      | true => exact absurd hb hg
    unfold regenerateAll
    simp [hf]

/-- Fired health respects the composed caps: from
at-or-below max it stays there and never
decreases, gate open or closed. -/
theorem regenerateAll_health_bounds (s : PlayerRegenState)
    (hcur : s.health ≤ s.maxHealth) :
    (regenerateAll s).health ≤ s.maxHealth
      ∧ s.health ≤ (regenerateAll s).health := by
  by_cases h : healthGate s.inCombat
      (hasAuraType s.effects auraModRegenDuringCombat)
      (hasAuraType s.effects auraModHealthRegenInCombat)
      (isPolymorphed s.polyHolders) = true
  · have hstep : (regenerateAll s).health
        = (regenerateHealthStep s.health s.maxHealth
            s.carryHealthRegen
            (isPolymorphed s.polyHolders) s.inCombat
            s.standState
            (regenHpPerSpirit s.classId s.spirit)
            s.effects s.rates).1 := by
      unfold regenerateAll
      simp [h]
      split_ifs <;> rfl
    rw [hstep]
    exact ⟨regenerateHealthStep_fst_le_max hcur _ _ _ _ _ _ _,
      regenerateHealthStep_fst_ge_cur hcur _ _ _ _ _ _ _⟩
  · have hf : healthGate s.inCombat
        (hasAuraType s.effects auraModRegenDuringCombat)
        (hasAuraType s.effects auraModHealthRegenInCombat)
        (isPolymorphed s.polyHolders) = false := by
      cases hg : healthGate s.inCombat
          (hasAuraType s.effects auraModRegenDuringCombat)
          (hasAuraType s.effects auraModHealthRegenInCombat)
          (isPolymorphed s.polyHolders) with
      | false => rfl
      | true => exact absurd hg h
    have h1 := (regenerateAll_health_gate_false s hf).1
    rw [h1]
    exact ⟨hcur, le_refl _⟩

/-- Dead arm: no regen and the timer zeroes — but
the five-second countdown has already advanced
(P-REG-1 order, next theorem). -/
theorem playerRegenStep_dead (s : PlayerRegenState)
    (h : s.alive = false) (d : Nat) :
    (playerRegenStep s d).2 = false
      ∧ (playerRegenStep s d).1.regenTimerMs = 0
      ∧ (playerRegenStep s d).1.health = s.health
      ∧ (playerRegenStep s d).1.mana = s.mana
      ∧ (playerRegenStep s d).1.rage = s.rage
      ∧ (playerRegenStep s d).1.energy = s.energy := by
  unfold playerRegenStep
  simp [h]

/-- The fired step, whole: regen over the counted
state, timer rearmed from the decremented value. -/
theorem playerRegenStep_fired_state (s : PlayerRegenState)
    (d : Nat) (ha : s.alive = true)
    (hf : regenFired (Timer.tickInt s.regenTimerMs d)
      = true) :
    playerRegenStep s d
      = ({ regenerateAll
            { s with
              fiveSecTimerMs :=
                (fiveSecClear s.fiveSecTimerMs
                  s.fiveSecSpell d).1
              fiveSecSpell :=
                (fiveSecClear s.fiveSecTimerMs
                  s.fiveSecSpell d).2 }
            with
            regenTimerMs :=
              rearmRegen (Timer.tickInt s.regenTimerMs d) },
          true) := by
  unfold playerRegenStep
  simp [ha, hf]

/-- P-REG-1 order in general form: whatever arm
runs, the outgoing five-second pair is exactly one
countdown step of the incoming pair. -/
theorem playerRegenStep_fiveSec_first (s : PlayerRegenState)
    (d : Nat) :
    (playerRegenStep s d).1.fiveSecTimerMs
        = (fiveSecClear s.fiveSecTimerMs s.fiveSecSpell d).1
      ∧ (playerRegenStep s d).1.fiveSecSpell
        = (fiveSecClear s.fiveSecTimerMs
            s.fiveSecSpell d).2 := by
  by_cases ha : s.alive = true
  · by_cases hf : regenFired
        (Timer.tickInt s.regenTimerMs d) = true
    · have hs := playerRegenStep_fired_state s d ha hf
      have hk := regenerateAll_keeps
        { s with
          fiveSecTimerMs :=
            (fiveSecClear s.fiveSecTimerMs
              s.fiveSecSpell d).1
          fiveSecSpell :=
            (fiveSecClear s.fiveSecTimerMs
              s.fiveSecSpell d).2 }
      rw [hs]
      exact ⟨hk.2.1, hk.2.2.1⟩
    · have hf2 : regenFired
          (Timer.tickInt s.regenTimerMs d) = false := by
        cases hb : regenFired
            (Timer.tickInt s.regenTimerMs d) with
        | false => rfl
        | true => exact absurd hb hf
      unfold playerRegenStep
      simp [ha, hf2]
  · have hf : s.alive = false := by
      cases hb : s.alive with
      | false => rfl
      | true => exact absurd hb ha
    unfold playerRegenStep
    simp [hf]

/-- The unfired living step moves only the two
timers. -/
theorem playerRegenStep_not_fired (s : PlayerRegenState)
    (d : Nat) (ha : s.alive = true)
    (hf : regenFired (Timer.tickInt s.regenTimerMs d)
      = false) :
    (playerRegenStep s d).2 = false
      ∧ (playerRegenStep s d).1.regenTimerMs
        = Timer.tickInt s.regenTimerMs d
      ∧ (playerRegenStep s d).1.health = s.health
      ∧ (playerRegenStep s d).1.mana = s.mana
      ∧ (playerRegenStep s d).1.carryHealthRegen
        = s.carryHealthRegen := by
  unfold playerRegenStep
  simp [ha, hf]

/-- The fired flag and rearm value on a fired
step. -/
theorem playerRegenStep_fired_timer (s : PlayerRegenState)
    (d : Nat) (ha : s.alive = true)
    (hf : regenFired (Timer.tickInt s.regenTimerMs d)
      = true) :
    (playerRegenStep s d).2 = true
      ∧ (playerRegenStep s d).1.regenTimerMs
        = rearmRegen (Timer.tickInt s.regenTimerMs d) := by
  rw [playerRegenStep_fired_state s d ha hf]
  exact ⟨rfl, rfl⟩

/-- A fresh timer of 0 fires on the first living
step, at any diff including zero. -/
theorem playerRegenStep_fresh_fires (s : PlayerRegenState)
    (d : Nat) (ha : s.alive = true)
    (ht : s.regenTimerMs = 0) :
    (playerRegenStep s d).2 = true := by
  have hf : regenFired (Timer.tickInt s.regenTimerMs d)
      = true := by
    rw [regenFired_tickInt_iff, ht]
    have h1 : (0 : Int) ≤ (d : Int) := by exact_mod_cast Nat.zero_le d
    exact h1
  exact (playerRegenStep_fired_timer s d ha hf).1

/-- Schedule boundary, one short: a living player
with t ms on the timer does not fire at diff t-1
and holds exactly 1 ms. -/
theorem playerRegenStep_boundary_pred
    (s : PlayerRegenState) (ha : s.alive = true)
    {t : Nat} (ht : s.regenTimerMs = (t : Int)) (htp : 0 < t) :
    (playerRegenStep s (t - 1)).2 = false
      ∧ (playerRegenStep s (t - 1)).1.regenTimerMs = 1 := by
  have hf : regenFired (Timer.tickInt s.regenTimerMs (t - 1))
      = false := by
    by_cases hb : regenFired
        (Timer.tickInt s.regenTimerMs (t - 1)) = true
    · rw [regenFired_tickInt_iff, ht] at hb
      have h1 : (t : Int) ≤ ((t - 1 : Nat) : Int) := hb
      have h2 : t ≤ t - 1 := by exact_mod_cast h1
      omega
    · cases hb' : regenFired
          (Timer.tickInt s.regenTimerMs (t - 1)) with
      | false => rfl
      | true => exact absurd hb' hb
  have h1 := playerRegenStep_not_fired s (t - 1) ha hf
  refine ⟨h1.1, ?_⟩
  rw [h1.2.1, ht]
  unfold Timer.tickInt
  have h2 : ((t - 1 : Nat) : Int) = (t : Int) - 1 := by
    rw [Nat.cast_sub (by omega)]
    simp
  rw [h2]
  ring

/-- Schedule boundary, exact: at diff t the tick
fires and rearms to the full 2000. -/
theorem playerRegenStep_boundary_at
    (s : PlayerRegenState) (ha : s.alive = true)
    {t : Nat} (ht : s.regenTimerMs = (t : Int)) :
    (playerRegenStep s t).2 = true
      ∧ (playerRegenStep s t).1.regenTimerMs = 2000 := by
  have hf : regenFired (Timer.tickInt s.regenTimerMs t)
      = true := by
    rw [regenFired_tickInt_iff, ht]
  have h1 := playerRegenStep_fired_timer s t ha hf
  refine ⟨h1.1, ?_⟩
  rw [h1.2, ht]
  unfold rearmRegen regenTimePlayerFullMs Timer.tickInt
  simp

/-- General full-rate side of the flip: when the
step's own countdown clears (or was never armed)
and the tick fires, mana is stored from the FULL
rate — the clearing diff itself pays full. -/
theorem playerRegenStep_mana_full_of_cleared
    (s : PlayerRegenState) (d : Nat) (ha : s.alive = true)
    (hf : regenFired (Timer.tickInt s.regenTimerMs d)
      = true)
    (hc : (fiveSecClear s.fiveSecTimerMs s.fiveSecSpell d).1
      = 0) :
    (playerRegenStep s d).1.mana
      = regeneratePower powerMana s.mana s.maxMana
          (manaTickAdd false
            (manaRegenPair
              (regenMpPerSpirit s.classId s.spirit)
              s.effects).1
            (manaRegenPair
              (regenMpPerSpirit s.classId s.spirit)
              s.effects).2
            s.rates)
          s.effects s.rates := by
  rw [playerRegenStep_fired_state s d ha hf]
  have hm := regenerateAll_mana
    { s with
      fiveSecTimerMs :=
        (fiveSecClear s.fiveSecTimerMs s.fiveSecSpell d).1
      fiveSecSpell :=
        (fiveSecClear s.fiveSecTimerMs s.fiveSecSpell d).2 }
  simpa [hc, underLastManaUse, Timer.readyNat] using hm

/-- General interrupted side: while the countdown
survives the step's diff, a firing tick stores mana
from the INTERRUPTED rate. -/
theorem playerRegenStep_mana_interrupt_of_armed
    (s : PlayerRegenState) (d : Nat) (ha : s.alive = true)
    (hf : regenFired (Timer.tickInt s.regenTimerMs d)
      = true)
    (hc : (fiveSecClear s.fiveSecTimerMs s.fiveSecSpell d).1
      ≠ 0) :
    (playerRegenStep s d).1.mana
      = regeneratePower powerMana s.mana s.maxMana
          (manaTickAdd true
            (manaRegenPair
              (regenMpPerSpirit s.classId s.spirit)
              s.effects).1
            (manaRegenPair
              (regenMpPerSpirit s.classId s.spirit)
              s.effects).2
            s.rates)
          s.effects s.rates := by
  rw [playerRegenStep_fired_state s d ha hf]
  have hm := regenerateAll_mana
    { s with
      fiveSecTimerMs :=
        (fiveSecClear s.fiveSecTimerMs s.fiveSecSpell d).1
      fiveSecSpell :=
        (fiveSecClear s.fiveSecTimerMs s.fiveSecSpell d).2 }
  have hu : underLastManaUse
        (fiveSecClear s.fiveSecTimerMs s.fiveSecSpell d).1
      = true := by
    rw [underLastManaUse_iff]
    exact hc
  simpa [hu] using hm

/-- Fresh-priest tick pins (model probes): first
living step pays health 16 with carry 2/5, mana
37, energy 20, rage decays to 80, timer rearms to
1900 after a 100 ms diff. -/
theorem playerRegenStep_fresh_priest_pins :
    (playerRegenStep priest 100).2 = true
      ∧ (playerRegenStep priest 100).1.health = 16
      ∧ (playerRegenStep priest 100).1.carryHealthRegen
        = 2 / 5
      ∧ (playerRegenStep priest 100).1.mana = 37
      ∧ (playerRegenStep priest 100).1.energy = 20
      ∧ (playerRegenStep priest 100).1.rage = 80
      ∧ (playerRegenStep priest 100).1.regenTimerMs
        = 1900 := by
  reg_eval

/-- Dead-step pins: the countdown still advances
(5000 to 4900) while nothing regenerates and the
regen timer zeroes. -/
theorem playerRegenStep_dead_pins :
    (playerRegenStep deadPriest 100).2 = false
      ∧ (playerRegenStep deadPriest 100).1.regenTimerMs = 0
      ∧ (playerRegenStep deadPriest 100).1.fiveSecTimerMs
        = 4900
      ∧ (playerRegenStep deadPriest 100).1.health = 0 := by
  reg_eval

/-- Hold pins from a full timer: 100 ms holds at
1900, 1999 holds at 1, 2000 fires. -/
theorem playerRegenStep_hold_pins :
    (playerRegenStep holdPriest 100).2 = false
      ∧ (playerRegenStep holdPriest 100).1.regenTimerMs
        = 1900
      ∧ (playerRegenStep holdPriest 1999).2 = false
      ∧ (playerRegenStep holdPriest 1999).1.regenTimerMs
        = 1
      ∧ (playerRegenStep holdPriest 2000).2 = true := by
  reg_eval

/-- THE flip, exact side: countdown 100 with diff
100 clears inside this step, so THIS tick already
pays the full 37. The first full-rate tick is the
expiring tick, not the next one. -/
theorem fiveSecond_first_full_rate_at_expiry_pin :
    (playerRegenStep priest5sAt 100).1.mana = 37
      ∧ (playerRegenStep priest5sAt 100).1.fiveSecTimerMs
        = 0 := by
  reg_eval

/-- THE flip, one millisecond earlier: countdown
101 with diff 100 leaves 1 ms armed, and this tick
pays the interrupted 18. -/
theorem fiveSecond_interrupt_one_ms_before_pin :
    (playerRegenStep priest5sPred 100).1.mana = 18
      ∧ (playerRegenStep priest5sPred 100).1.fiveSecTimerMs
        = 1 := by
  reg_eval

/-- Flip pins at the probe spacings: a 50 ms
countdown under a 100 ms diff pays full; a fresh
5000 pays interrupted. -/
theorem fiveSecond_flip_probe_pins :
    (playerRegenStep flipPriest 100).1.mana = 37
      ∧ (playerRegenStep armedPriest 100).1.mana = 18 := by
  reg_eval

/-- Combat pins: the health gate closes health
and rage, but energy and mana still tick. -/
theorem playerRegenStep_combat_pins :
    (playerRegenStep combatPriest 100).1.health = 0
      ∧ (playerRegenStep combatPriest 100).1.rage = 100
      ∧ (playerRegenStep combatPriest 100).1.energy = 20
      ∧ (playerRegenStep combatPriest 100).1.mana = 37 := by
  reg_eval

/-- Deep-overshoot phase pin: one 2500 ms step
from a fresh timer fires and rearms to -500, so
the very next step fires again even at diff 0. -/
theorem playerRegenStep_deep_overshoot_phase_pin :
    (playerRegenStep priest 2500).2 = true
      ∧ (playerRegenStep priest 2500).1.regenTimerMs = -500
      ∧ (playerRegenStep
          (playerRegenStep priest 2500).1 0).2 = true := by
  reg_eval

/-! ## Creature stub (C-REG-1..6) -/

/-- EXC-REG-6 records: Rust ticks the thirds every
1000 ms where C++ uses 5000 from an initial 200 —
same formula, five times the cadence. Named, not
closed. -/
theorem creature_period_records :
    creatureRegenTimeRustMs = 1000
      ∧ excReg6CppCreatureRegenTimeMs = 5000
      ∧ excReg6CppCreatureRegenInitMs = 200
      ∧ excReg6CppCreatureRegenTimeMs
        = 5 * creatureRegenTimeRustMs := by
  reg_eval

/-- The creature rearm is a flat reset: every
overshoot is discarded (contrast the player
phase-keeping `rearmRegen_phase`). -/
theorem creatureRearm_const (t : Nat) :
    creatureRearm t = 1000 := rfl

/-- Call-site routing: regen runs exactly for pets
and for plain non-totem, non-null creatures. -/
theorem creatureRegenCalled_iff
    {pet totem nullk : Bool} :
    creatureRegenCalled pet totem nullk = true
      ↔ pet = true ∨ (totem = false ∧ nullk = false) := by
  cases pet <;> cases totem <;> cases nullk
    <;> simp [creatureRegenCalled]

/-- Routing pins (EXC-REG-9 totem arm: a non-pet
totem skips regen entirely, where C++ totems
regenerate through `Creature::Update`). -/
theorem creatureRegenCalled_pins :
    creatureRegenCalled true true true = true
      ∧ creatureRegenCalled false true false = false
      ∧ creatureRegenCalled false false true = false
      ∧ creatureRegenCalled false false false = true := by
  reg_eval

/-- Below max, the third store gains a truncated
third of max, capped. -/
theorem creatureThirdApply_below {cur mx : Nat}
    (h : cur < mx) :
    creatureThirdApply cur mx = min (cur + mx / 3) mx := by
  unfold creatureThirdApply
  rw [ite_eq_left h]

/-- At or above max the value passes through. -/
theorem creatureThirdApply_at_above {cur mx : Nat}
    (h : mx ≤ cur) :
    creatureThirdApply cur mx = cur := by
  unfold creatureThirdApply
  rw [ite_eq_right (by omega : ¬ cur < mx)]

/-- Cap: from at-or-below max the store stays
there. -/
theorem creatureThirdApply_le_max {cur mx : Nat}
    (h : cur ≤ mx) :
    creatureThirdApply cur mx ≤ mx := by
  by_cases h1 : cur < mx
  · rw [creatureThirdApply_below h1]
    exact min_le_right _ _
  · rw [creatureThirdApply_at_above (by omega)]
    exact h

/-- The store never loses from at-or-below max. -/
theorem creatureThirdApply_ge_cur {cur mx : Nat}
    (h : cur ≤ mx) :
    cur ≤ creatureThirdApply cur mx := by
  by_cases h1 : cur < mx
  · rw [creatureThirdApply_below h1]
    exact le_min (Nat.le_add_right _ _) h
  · rw [creatureThirdApply_at_above (by omega)]

/-- The store is monotone in the current value. -/
theorem creatureThirdApply_mono_cur {a b mx : Nat}
    (h : a ≤ b) :
    creatureThirdApply a mx ≤ creatureThirdApply b mx := by
  unfold creatureThirdApply
  split_ifs <;> omega

/-- Third pins, including integer-division
truncation (100 pays 33, not 33.3). -/
theorem creatureThirdApply_pins :
    creatureThirdApply 0 90 = 30
      ∧ creatureThirdApply 0 60 = 20
      ∧ creatureThirdApply 80 90 = 90
      ∧ creatureThirdApply 90 90 = 90
      ∧ creatureThirdApply 0 100 = 33
      ∧ creatureThirdApply 50 100 = 83 := by
  reg_eval

/-- In combat the step is the identity, timer
frozen included (C-REG-6 health half; EXC-REG-7
names the mana and phase split at the
contrast). -/
theorem creatureRegenStep_combat_frozen
    (s : CreatureRegenState) (h : s.inCombat = true)
    (d : Nat) :
    creatureRegenStep s d = (s, false) := by
  unfold creatureRegenStep
  rw [ite_eq_left h]

/-- Out of combat below the timer, only the
countdown moves. -/
theorem creatureRegenStep_ooc_hold
    (s : CreatureRegenState) (hc : s.inCombat = false)
    {d : Nat} (h : d < s.timerMs) :
    (creatureRegenStep s d).2 = false
      ∧ (creatureRegenStep s d).1.timerMs
        = s.timerMs - d
      ∧ (creatureRegenStep s d).1.health = s.health
      ∧ (creatureRegenStep s d).1.mana = s.mana := by
  unfold creatureRegenStep
  have h1 : Timer.readyNat (s.timerMs - d) = false := by
    unfold Timer.readyNat
    simp [show s.timerMs - d ≠ 0 by omega]
  simp [hc, Timer.tickNat, h1]

/-- Out of combat at or past the timer, both
thirds pay and the timer resets flat. -/
theorem creatureRegenStep_ooc_fired
    (s : CreatureRegenState) (hc : s.inCombat = false)
    {d : Nat} (h : s.timerMs ≤ d) :
    (creatureRegenStep s d).2 = true
      ∧ (creatureRegenStep s d).1.timerMs = 1000
      ∧ (creatureRegenStep s d).1.health
        = creatureThirdApply s.health s.maxHealth
      ∧ (creatureRegenStep s d).1.mana
        = creatureThirdApply s.mana s.maxMana := by
  unfold creatureRegenStep
  have h1 : Timer.readyNat (Timer.tickNat s.timerMs d)
      = true := by
    rw [Timer.readyNat_eq_true_iff]
    exact (Timer.tickNat_eq_zero_iff _ _).mpr h
  simp [hc, h1, creatureRearm, creatureRegenTimeRustMs]

/-- Out of combat, the step pays exactly when the
diff reaches the timer. -/
theorem creatureRegenStep_fired_iff
    (s : CreatureRegenState) (hc : s.inCombat = false)
    (d : Nat) :
    (creatureRegenStep s d).2 = true ↔ s.timerMs ≤ d := by
  by_cases h : s.timerMs ≤ d
  · rw [(creatureRegenStep_ooc_fired s hc h).1]
    simp [h]
  · have hlt : d < s.timerMs := by omega
    rw [(creatureRegenStep_ooc_hold s hc hlt).1]
    simp [h]

/-- Cadence invariant: from a timer within one
period, an out-of-combat step keeps it there. -/
theorem creatureRegenStep_timer_le
    (s : CreatureRegenState) (hc : s.inCombat = false)
    (ht : s.timerMs ≤ 1000) (d : Nat) :
    (creatureRegenStep s d).1.timerMs ≤ 1000 := by
  by_cases h : s.timerMs ≤ d
  · rw [(creatureRegenStep_ooc_fired s hc h).2.1]
  · have hlt : d < s.timerMs := by omega
    rw [(creatureRegenStep_ooc_hold s hc hlt).2.1]
    omega

/-- Creature boundary pair: 999 ms holds at 1
with nothing paid; 1000 pays both thirds and
resets. -/
theorem creatureRegenStep_boundary_pins :
    (creatureRegenStep beast 999).2 = false
      ∧ (creatureRegenStep beast 999).1.timerMs = 1
      ∧ (creatureRegenStep beast 999).1.health = 0
      ∧ (creatureRegenStep beast 1000).2 = true
      ∧ (creatureRegenStep beast 1000).1.health = 30
      ∧ (creatureRegenStep beast 1000).1.mana = 20
      ∧ (creatureRegenStep beast 1000).1.timerMs
        = 1000 := by
  reg_eval

/-- Combat pins: the timer and pools are frozen
mid-flight. -/
theorem creatureRegenStep_combat_pins :
    (creatureRegenStep beastCombat 499).2 = false
      ∧ (creatureRegenStep beastCombat 499).1.timerMs
        = 500
      ∧ (creatureRegenStep beastCombat 499).1.health
        = 0 := by
  reg_eval

/-- EXC-REG-9 evade arm: no input makes an
in-combat step pay — the evade force-through has
no Rust counterpart (the frozen theorem above is
the whole behavior). -/
theorem excReg9_no_combat_pay (s : CreatureRegenState)
    (h : s.inCombat = true) (d : Nat) :
    (creatureRegenStep s d).2 = false := by
  rw [creatureRegenStep_combat_frozen s h d]

/-- EXC-REG-9 flag record: the no-automatic-regen
static flag value; no modeled body reads it, and
the step above pays on schedule regardless. -/
theorem excReg9_flag_record_pin :
    creatureStaticFlagNoAutomaticRegen = 0x400
      ∧ (creatureRegenStep beast 1000).2 = true := by
  reg_eval

/-- EXC-REG-7 rounding helper on whole values:
no fraction, no roll-up at any roll. -/
theorem excReg7RoundFloatChance_intCast (n : Int)
    (roll : Rat) :
    excReg7RoundFloatChance (n : Rat) roll = n.toNat := by
  unfold excReg7RoundFloatChance
  rw [ratFloor_intCast]
  simp

/-- EXC-REG-7 rounding pins, with the strict
boundary: fraction 3/10 rounds up at roll 29 but
not at roll 30. -/
theorem excReg7RoundFloatChance_pins :
    excReg7RoundFloatChance (103 / 10) 29 = 11
      ∧ excReg7RoundFloatChance (103 / 10) 30 = 10
      ∧ excReg7RoundFloatChance (103 / 10) 10 = 11
      ∧ excReg7RoundFloatChance 10 0 = 10 := by
  reg_eval

/-- EXC-REG-7 cached-rate equation and probe. -/
theorem excReg7CppManaRegen_pin :
    excReg7CppManaRegen 10 2 10 10 1 = 116 := by
  reg_eval

/-- EXC-REG-7/8 mana arms: five-second blocks the
combat/controlled rate entirely; off the rule it
pays the chance-rounded rate; uncontrolled pays
the third. -/
theorem excReg7CppCombatManaAdd_pins :
    excReg7CppCombatManaAdd true false true 50 0 90 = 0
      ∧ excReg7CppCombatManaAdd false true true 50 0 90
        = 0
      ∧ excReg7CppCombatManaAdd true false false
          (103 / 10) 10 90 = 11
      ∧ excReg7CppCombatManaAdd false false false 50 0 90
        = 30 := by
  reg_eval

/-- EXC-REG-7 contrast: the modeled combat step
pays no mana at all (state frozen) where the C++
arm pays the rounded rate off the five-second
rule. Named, not closed. -/
theorem excReg7_contrast_combat_mana_pin :
    (creatureRegenStep beastCombat 499).1.mana
        = beastCombat.mana
      ∧ excReg7CppCombatManaAdd true false false
          (103 / 10) 10 60 = 11 := by
  reg_eval

/-- EXC-REG-8 controlled health pins: polymorph
pays the integer tenth; the spirit form truncates
BEFORE quadrupling (109/10 pays 40, and 59/10 pays
20 where quadruple-first would pay 23). -/
theorem excReg8_controlled_health_pins :
    excReg8CppControlledHealthAdd false 90 (109 / 10) 1
        = 40
      ∧ excReg8CppControlledHealthAdd false 90 (59 / 10) 1
        = 20
      ∧ excReg8CppControlledHealthAdd true 95 10 1
        = 9 := by
  reg_eval

/-- EXC-REG-8 contrast: the modeled step has no
controlled input and pays the uncontrolled third
(30) where the C++ controlled form pays its spirit
amount (40 on this input). Named, not closed. -/
theorem excReg8_contrast_pin :
    (creatureRegenStep beast 1000).1.health = 30
      ∧ excReg8CppControlledHealthAdd false 90 (109 / 10) 1
        = 40
      ∧ (creatureRegenStep beast 1000).1.health
        ≠ excReg8CppControlledHealthAdd false 90
            (109 / 10) 1 := by
  reg_eval

end AzerothSpec.Regen
