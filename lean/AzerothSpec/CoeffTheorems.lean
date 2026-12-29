import Mathlib.Tactic
import AzerothSpec.CoeffCore
import AzerothSpec.BonusCombine
import AzerothSpec.ProcChance
import AzerothSpec.Gen

/-!
Spell coefficient theorems (coeff seam JEF-332, slice
JEF-427) — proven properties of the model in
`AzerothSpec.CoeffCore`, `AzerothSpec.BonusCombine`, and
`AzerothSpec.ProcChance` (reqs P-COE-1..P-COE-35,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to the Rust coefficient paths is established by the
JEF-428 vector DRT, not by extra assumptions in this file.
The audit for every theorem below lives in
`AzerothSpec.CoeffAxiomAudit` (`#print axioms`); this file
contains zero stub proofs.

Centerpieces, per the slice brief:

* Coefficient bounds: the bonus cast time never exceeds
  7000 (`castTimeForBonus_le_7000`, through the clamp, the
  PtOT split, both halvings, and the 0.95 penalty loop),
  so the direct default coefficient lies in `[0, 2]`
  (`defaultCoefficient_direct_bounds`); the level penalty
  lies in `[23/80, 1]` and is 1 exactly at level 0 or
  level 20 and above.
* Split sums: the PtOT shares sum exactly at the `Rat`
  level (`ptOt_add_complement`), and their truncating
  casts lose at most one millisecond between them
  (`splitShares_sum_bounds`: the sum lies in
  `[N - 1, N]`), pinned on a combined spell at 3500 with
  both the exact-3500 and the lossy-3499 outcomes; the
  per-tick DoT shares multiply back to the unsplit total
  (`ticks_mul_defaultCoefficient`).
* Instant and channeled boundaries, exact: an instant
  plain spell floors at 1500, hence coefficient `3/7`; a
  cast of 7000 or more saturates at coefficient 2;
  channeled spells base on duration through the same
  clamp (1000 to 1500, 3500 to 3500, 8000 to 7000), and a
  channeled DoT does not take the non-channeled 3500 arm.
* PPM monotonicity in weapon speed:
  `ppmProcChance_mono_speed` for every PPM rate, strict
  when the rate is positive, composed through the
  dealer-side aura ladder arm.

Named exceptions stay named, except EXC-COE-4 and
EXC-COE-8, which the fixed PPM speed read and the
owner-resolved spell-mod gate close. Where Rust and the
C++ oracle diverge (EXC-COE-1..EXC-COE-3, EXC-COE-5,
EXC-COE-6, EXC-COE-9, EXC-COE-10), the theorems pin the
modeled Rust side only and say so at the theorem: the
channeled infinite-duration base (EXC-COE-1, contrast
pin against the unapplied C++ contrast definition), the
absent Seal of Righteousness arm (EXC-COE-2), the chain
arm dead at its wired caller (EXC-COE-3), the fixed PPM
speed decode with its no-auto-pass pin (EXC-COE-4,
closed) and the missing de-haste and ranged field
(EXC-COE-5, EXC-COE-6), the owner-resolved spell-mod
gate (EXC-COE-8, closed), the proto school mask
(EXC-COE-9), and the
absent paladin fallthrough (EXC-COE-10). The item and
enchant ladders are
EXC-COE-7: they have no Rust runtime until JEF-436
lands, so their theorems are theorems-only pins of the
modeled C++ math, marked as such at every theorem.

Proof methods are decidable/Nat automation (`omega`,
`split_ifs`, `interval_cases`) plus
`norm_num`/`linarith` for the `Rat` arithmetic that kernel
reduction cannot evaluate (precedent:
`AzerothSpec.HonorTheorems`). The model files stay
import-free; only this proofs file depends on Mathlib
tactics. Concrete pins are proven by `coe_eval` below
(`norm_num` over the model definitions), never by kernel
evaluation shortcuts.
-/
namespace AzerothSpec.Coeff

open AzerothSpec.CoeffCore AzerothSpec.BonusCombine
  AzerothSpec.ProcChance AzerothSpec.Gen

/-- Test effect slot with the given effect/aura ids. -/
def eff (effect aura : Nat) : SpellEffectLite :=
  { zeroEffect with effect := effect, applyAuraName := aura }

/-- Plain single-target direct spell (one SCHOOL_DAMAGE
effect, magic class, no flags). -/
def spellPlain : CoeffSpell :=
  { id := 1, school := 2, attributes := 0, attributesEx := 0,
    attributesEx3 := 0, attributesEx4 := 0, baseLevel := 1,
    spellLevel := 60, procChance := 0, spellIconId := 0,
    spellFamilyName := 0, spellFamilyFlags := 0,
    dmgClass := dmgClassMagic, custom := 0,
    effects := [eff effectSchoolDamage 0] }

/-- Pure periodic spell (one PERIODIC_DAMAGE apply-aura
effect, 3000 ms amplitude). -/
def dotSpell : CoeffSpell :=
  { spellPlain with effects :=
      [{ eff effectApplyAura auraPeriodicDamage with
         amplitude := 3000 }] }

/-- Combined direct + periodic spell. -/
def combinedSpell : CoeffSpell :=
  { spellPlain with effects :=
      [eff effectSchoolDamage 0,
       { eff effectApplyAura auraPeriodicDamage with
         amplitude := 3000 }] }

/-- The zero spell-mod bundle. -/
def noMods : ModSums := ⟨0, 0⟩

/-- Damage-done bundle of the model probes: damage 100,
flat 10, stack 2, everything else neutral. -/
def ddBase : DamageDoneInputs :=
  { damage := 100, creatureRankApplies := false,
    creatureRankMod := 1, schoolPctDone := 1,
    versusMultiplier := 1, doneCreatureFlat := 10,
    overrideMods := [], isHunterPet := false, happiness := 0,
    benefit := 0, stack := 2, dot := false,
    casterIsPlayer := true, bonusDamageMods := noMods,
    damageMods := noMods, dotMods := noMods }

/-- Damage-taken bundle: damage 100, neutral percent. -/
def dtBase : DamageTakenInputs :=
  { damage := 100, takenFlatSum := 0, takenTotalMod := 1,
    stack := 1, dot := false, victimIsPlayer := true,
    bonusDamageMods := noMods }

/-- Melee-taken bundle: melee flat 10, school flat 5. -/
def mtBase : MeleeTakenInputs :=
  { damage := 100, meleeFlat := 10, rangedFlat := 0,
    schoolFlat := 5, schoolPct := 1, meleePct := 1,
    rangedPct := 1, stack := 1, dot := false,
    victimIsPlayer := true, bonusDamageMods := noMods }

/-- Healing-done bundle: heal 100, neutral. -/
def hdBase : HealDoneInputs :=
  { heal := 100, overrideMods := [], benefit := 0,
    doneTotalMod := 1, stack := 1, dot := false,
    casterIsPlayer := true, bonusDamageMods := noMods,
    damageMods := noMods, dotMods := noMods }

/-- Healing-taken bundle: heal 100, flat 10. -/
def htBase : HealTakenInputs :=
  { heal := 100, healingPctMin := 0, healingPctMax := 0,
    healingWayAmounts := [], takenFlatSum := 10,
    blessingDummies := [], stack := 1, dot := false,
    victimIsPlayer := true, bonusDamageMods := noMods }

/-- Stamp a template bonus coefficient on every slot. -/
def withTemplate (s : CoeffSpell) (c : Rat) : CoeffSpell :=
  { s with effects :=
      s.effects.map fun e => { e with bonusCoefficient := c } }

/-- Evaluation tactic for concrete pins: `norm_num` with
every model definition of the three coeff families plus
the test bundles below unfolded. -/
macro "coe_eval" : tactic =>
  `(tactic| norm_num [castTimeForBonus, defaultCoefficient,
    dotFactor, auraMaxTicks, firstPeriodicTicks, castTimeMs,
    clampBonusCastTime, durationMsOf, overTimeMs,
    hasDirectDamageEffect, hasSchoolDamageEffect,
    isDirectDamageEffect, areaEffect, hasLeechEffect,
    penaltyEffectCount, penaltyOfEffect, applyEffectPenalty,
    effectPenaltyStep, truncRatToNat, ratTrunc, ratFloor,
    ptOt, isChanneled, bitTest, isAreaEffectTarget,
    isPeriodicAuraName, levelPenalty, spellModApply,
    moddedValue, subjectReadsMods, modSubjectOfPlayer,
    ignoresCasterModifiers, effectAt,
    schoolMask, isMeleeDamageClass, excCoe1CppChanneledBase,
    bonusCoefficientColumn, customCoefficient, chainScale,
    sealOfRighteousnessGate, excCoe2SealOfRighteousnessCoeff,
    spellBonusWithCoeffs, overrideDamageTerm,
    overrideDamageAdds, overrideHealTerm, overrideHealAdds,
    hunterPetHappinessFactor, bonusSubject,
    spellDamageBonusDone, spellDamageBonusTaken,
    meleeDamageBonusTaken, spellHealingBonusDone,
    spellHealingBonusTaken, healingPctFactor,
    healingWayFactor, blessingOfLightTerm,
    blessingOfLightAdds, directDamageBonus,
    applySnapshotDamageDone, applySnapshotHealingDone,
    snapshotRoute, periodicTickBonus, rollChanceF,
    ppmProcChance, unitBaseAttackTimeMs, f32ToRat,
    auraProcChance, auraProcRolls,
    wrathGateOk, wrathOfCenariusPreSection,
    omenOfClarityPreSection, itemCombatSpellChance,
    enchantProcChance, effectSchoolDamage, effectApplyAura,
    effectEnvironmentalDamage, effectPowerDrain,
    effectHealthLeech, effectHeal, effectPowerBurn,
    auraPeriodicDamage, auraDummy, auraModConfuse,
    auraPeriodicHeal, auraModStun, auraModRoot,
    auraModDecreaseSpeed, auraPeriodicLeech,
    auraPeriodicHealthFunnel, auraModIncreaseSwimSpeed,
    dmgClassNone, dmgClassMagic,
    dmgClassMelee, dmgClassRanged, familyMage,
    familyPaladin, familyShaman, attrPassive, channeledMask,
    attrEx3IgnoreCasterModifiers, attrEx4IgnoreTaken,
    customFixedDamage, spellmodDamage,
    spellmodChanceOfSuccess, spellmodEffectPastFirst,
    spellmodDot, spellmodSpellBonusDamage, sealOfCommandId,
    chainFamilyMask, sealOfRighteousnessMask, igniteFlagBit,
    attBase, attOff, attRanged, wrathOfCenariusId,
    omenOfClarityId, ppmRateColumn, customChanceColumn,
    eff, spellPlain, dotSpell, combinedSpell, noMods, ddBase,
    zeroEffect,
    dtBase, mtBase, hdBase, htBase, withTemplate])

/-! ## Substrate: floors, truncation, bit tests, spell-mods -/

/-- The core floor is the rational floor: the `den = 1`
fast path in `Rat.floor` is the same quotient. -/
theorem ratFloor_eq_floor (q : Rat) :
    ratFloor q = Rat.floor q := by
  unfold ratFloor Rat.floor
  split_ifs with h
  · rw [h]; simp
  · rfl

/-- Floor lower bound: the floor never exceeds its input. -/
theorem ratFloor_le (q : Rat) : (ratFloor q : Rat) ≤ q := by
  rw [ratFloor_eq_floor]; exact Rat.floor_le q

/-- Floor upper bound: the input is below floor plus one. -/
theorem lt_ratFloor_add_one (q : Rat) :
    q < (ratFloor q : Rat) + 1 := by
  rw [ratFloor_eq_floor]
  have h := Rat.lt_floor_add_one q
  push_cast at h
  exact h

/-- The floor of a non-negative input is non-negative. -/
theorem ratFloor_nonneg {q : Rat} (h : 0 ≤ q) :
    0 ≤ ratFloor q := by
  by_contra hc
  have h1 : ratFloor q ≤ -1 := by omega
  have h2 : (ratFloor q : Rat) ≤ -1 := by exact_mod_cast h1
  have h3 := lt_ratFloor_add_one q
  linarith

/-- The floor is monotone. -/
theorem ratFloor_mono {a b : Rat} (h : a ≤ b) :
    ratFloor a ≤ ratFloor b := by
  have h1 : (ratFloor a : Rat) < (ratFloor b : Rat) + 1 :=
    lt_of_le_of_lt (ratFloor_le a)
      (lt_of_le_of_lt h (lt_ratFloor_add_one b))
  by_contra hc
  have h2 : ratFloor b + 1 ≤ ratFloor a := by omega
  have h3 : (ratFloor b : Rat) + 1 ≤ (ratFloor a : Rat) := by
    exact_mod_cast h2
  linarith

/-- The floor of an integer is that integer. -/
theorem ratFloor_intCast (n : Int) : ratFloor (n : Rat) = n := by
  have h1 : (ratFloor (n : Rat) : Rat) ≤ (n : Rat) :=
    ratFloor_le _
  have h2 : (n : Rat) < (ratFloor (n : Rat) : Rat) + 1 :=
    lt_ratFloor_add_one _
  have h3 : ratFloor (n : Rat) ≤ n := by exact_mod_cast h1
  have h4 : n < ratFloor (n : Rat) + 1 := by
    have h5 : (n : Rat) < ((ratFloor (n : Rat) + 1 : Int) : Rat) := by
      push_cast
      exact h2
    exact_mod_cast h5
  omega

/-- Truncation of a non-negative input is its floor. -/
theorem ratTrunc_of_nonneg {q : Rat} (h : 0 ≤ q) :
    ratTrunc q = ratFloor q := by
  unfold ratTrunc; rw [ite_eq_left h]

/-- Truncation of a negative input negates the mirrored
floor. -/
theorem ratTrunc_of_neg {q : Rat} (h : q < 0) :
    ratTrunc q = -ratFloor (-q) := by
  unfold ratTrunc; rw [ite_eq_right (by linarith : ¬ q ≥ 0)]

/-- A non-positive input truncates to 0 as a `Nat` (the
saturating `as u32` cast). -/
theorem truncRatToNat_of_nonpos {q : Rat} (h : q ≤ 0) :
    truncRatToNat q = 0 := by
  unfold truncRatToNat
  rcases eq_or_lt_of_le h with rfl | hlt
  · have hz : ratFloor (0 : Rat) = 0 := by
      rw [ratFloor_eq_floor]; rfl
    rw [ratTrunc_of_nonneg le_rfl, hz]; rfl
  · rw [ratTrunc_of_neg hlt]
    have hnn : 0 ≤ ratFloor (-q) :=
      ratFloor_nonneg (by linarith)
    simp [Int.toNat_of_nonpos (by omega : -ratFloor (-q) ≤ 0)]

/-- Truncation never exceeds a non-negative input. -/
theorem truncRatToNat_cast_le {q : Rat} (h : 0 ≤ q) :
    (truncRatToNat q : Rat) ≤ q := by
  unfold truncRatToNat
  rw [ratTrunc_of_nonneg h]
  have hnn : 0 ≤ ratFloor q := ratFloor_nonneg h
  rw [← Int.cast_natCast, Int.toNat_of_nonneg hnn]
  exact_mod_cast ratFloor_le q

/-- The input is below its truncation plus one. -/
theorem lt_truncRatToNat_add_one {q : Rat} (h : 0 ≤ q) :
    q < (truncRatToNat q : Rat) + 1 := by
  unfold truncRatToNat
  rw [ratTrunc_of_nonneg h]
  have hnn : 0 ≤ ratFloor q := ratFloor_nonneg h
  rw [← Int.cast_natCast, Int.toNat_of_nonneg hnn]
  have h2 := lt_ratFloor_add_one q
  exact_mod_cast h2

/-- Truncation respects a `Nat` upper bound on the input. -/
theorem truncRatToNat_le_nat {q : Rat} {n : Nat}
    (h : q ≤ n) : truncRatToNat q ≤ n := by
  by_cases hq : q ≤ 0
  · rw [truncRatToNat_of_nonpos hq]; exact Nat.zero_le n
  · have h1 := truncRatToNat_cast_le (by linarith : (0 : Rat) ≤ q)
    have h2 : (truncRatToNat q : Rat) ≤ (n : Rat) := le_trans h1 h
    exact_mod_cast h2

/-- Truncation is monotone. -/
theorem truncRatToNat_mono {a b : Rat} (h : a ≤ b) :
    truncRatToNat a ≤ truncRatToNat b := by
  by_cases ha : a ≤ 0
  · rw [truncRatToNat_of_nonpos ha]; exact Nat.zero_le _
  · have hb : (0 : Rat) ≤ b := by linarith
    have h1 : (truncRatToNat a : Rat) ≤ a :=
      truncRatToNat_cast_le (by linarith)
    have h2 : b < (truncRatToNat b : Rat) + 1 :=
      lt_truncRatToNat_add_one hb
    have h3 : (truncRatToNat a : Rat) <
        (truncRatToNat b : Rat) + 1 := by linarith
    by_contra hc
    have h4 : truncRatToNat b + 1 ≤ truncRatToNat a := by omega
    have h5 : (truncRatToNat b : Rat) + 1 ≤
        (truncRatToNat a : Rat) := by
      have h6 : ((truncRatToNat b + 1 : Nat) : Rat) ≤
          (truncRatToNat a : Rat) := by exact_mod_cast h4
      push_cast at h6
      exact h6
    linarith

/-- Truncation toward zero is 0 exactly for inputs below 1
(the cast sign edge included). -/
theorem truncRatToNat_eq_zero_iff {q : Rat} :
    truncRatToNat q = 0 ↔ q < 1 := by
  constructor
  · intro hz
    by_cases hq : q ≤ 0
    · linarith
    · have h2 := lt_truncRatToNat_add_one (by linarith : (0 : Rat) ≤ q)
      rw [hz] at h2
      norm_num at h2 ⊢
      exact h2
  · intro hq
    by_cases hn : q ≤ 0
    · exact truncRatToNat_of_nonpos hn
    · have hle : truncRatToNat q ≤ 0 := by
        have h1 := truncRatToNat_cast_le (by linarith : (0 : Rat) ≤ q)
        by_contra hc
        have h2 : 1 ≤ truncRatToNat q := by omega
        have h3 : (1 : Rat) ≤ (truncRatToNat q : Rat) := by
          exact_mod_cast h2
        linarith
      omega

/-- Truncating a natural-valued rational is the identity. -/
theorem truncRatToNat_natCast (n : Nat) :
    truncRatToNat (n : Rat) = n := by
  unfold truncRatToNat
  rw [ratTrunc_of_nonneg (by positivity : (0 : Rat) ≤ (n : Rat))]
  rw [← Int.cast_natCast, ratFloor_intCast]
  simp

/-- Truncation is the unique natural in the unit interval
below the input. -/
theorem truncRatToNat_eq_of_bounds {q : Rat} {n : Nat}
    (h1 : (n : Rat) ≤ q) (h2 : q < (n : Rat) + 1) :
    truncRatToNat q = n := by
  have hq0 : (0 : Rat) ≤ q := le_trans (by positivity) h1
  have hle := truncRatToNat_cast_le hq0
  have hlt := lt_truncRatToNat_add_one hq0
  have h3 : (truncRatToNat q : Rat) < (n : Rat) + 1 := by
    linarith
  have h4 : (n : Rat) < (truncRatToNat q : Rat) + 1 := by
    linarith
  have h5 : truncRatToNat q < n + 1 := by
    have h6 : (truncRatToNat q : Rat) < ((n + 1 : Nat) : Rat) := by
      push_cast
      exact h3
    exact_mod_cast h6
  have h7 : n < truncRatToNat q + 1 := by
    have h8 : (n : Rat) < ((truncRatToNat q + 1 : Nat) : Rat) := by
      push_cast
      exact h4
    exact_mod_cast h8
  omega

/-- Truncation pins across the sign edge. -/
theorem truncRatToNat_pins :
    truncRatToNat (37 / 10 : Rat) = 3 ∧
      truncRatToNat (-2 : Rat) = 0 ∧
        truncRatToNat (1 / 2 : Rat) = 0 ∧
          truncRatToNat (4 : Rat) = 4 := by
  refine ⟨?_, ?_, ?_, ?_⟩
  · exact truncRatToNat_eq_of_bounds (by norm_num) (by norm_num)
  · exact truncRatToNat_of_nonpos (by norm_num)
  · exact truncRatToNat_eq_zero_iff.mpr (by norm_num)
  · exact truncRatToNat_natCast 4

/-- A zero mask never tests true. -/
theorem bitTest_zero_mask (flags : Nat) :
    bitTest flags 0 = false := by
  simp [bitTest]

/-- Zero flags never test true. -/
theorem bitTest_zero_flags (mask : Nat) :
    bitTest 0 mask = false := by
  simp [bitTest]

/-- The bit test is the nonzero-land test. -/
theorem bitTest_eq_true_iff {flags mask : Nat} :
    bitTest flags mask = true ↔ flags &&& mask ≠ 0 := by
  simp [bitTest]

/-- Setting a bit by or-ing the mask makes a nonzero mask
test true. -/
theorem bitTest_or_mask {flags mask : Nat} (h : mask ≠ 0) :
    bitTest (flags ||| mask) mask = true := by
  have hid : (flags ||| mask) &&& mask = mask := by
    apply Nat.eq_of_testBit_eq
    intro i
    rw [Nat.testBit_and, Nat.testBit_or]
    cases mask.testBit i <;> simp
  rw [bitTest_eq_true_iff, hid]
  exact h

/-- Spell-mod composition in closed form:
`(base + flat)` scaled by `(100 + pct) / 100`. -/
theorem spellModApply_closed (base : Rat) (flat pct : Int) :
    spellModApply base flat pct =
      (base + (flat : Rat)) * (100 + (pct : Rat)) / 100 := by
  unfold spellModApply; ring

/-- Zero spell-mods are the identity. -/
theorem spellModApply_zero (base : Rat) :
    spellModApply base 0 0 = base := by
  rw [spellModApply_closed]; norm_num

/-- Flat-only spell-mods add the flat. -/
theorem spellModApply_flat (base : Rat) (flat : Int) :
    spellModApply base flat 0 = base + (flat : Rat) := by
  rw [spellModApply_closed]; ring

/-- Percent-only spell-mods scale by `(100 + pct) / 100`. -/
theorem spellModApply_pct (base : Rat) (pct : Int) :
    spellModApply base 0 pct =
      base * (100 + (pct : Rat)) / 100 := by
  rw [spellModApply_closed]; norm_num

/-- Spell-mod composition is monotone in the base when the
percent factor is non-negative. -/
theorem spellModApply_mono_base {a b : Rat} (h : a ≤ b)
    (flat pct : Int) (hpct : (0 : Rat) ≤ 100 + (pct : Rat)) :
    spellModApply a flat pct ≤ spellModApply b flat pct := by
  rw [spellModApply_closed, spellModApply_closed]
  apply div_le_div_of_nonneg_right _ (by norm_num : (0 : Rat) ≤ 100)
  apply mul_le_mul_of_nonneg_right _ hpct
  linarith

/-- EXC-COE-8 CLOSED (pet/totem casters read owner
mods): a plain-creature subject gets the base value. -/
theorem excCoe8_fixed_moddedValue_creature
    (ignores : Bool) (mods : ModSums) (base : Rat) :
    moddedValue .creature ignores mods base = base := by
  simp [moddedValue, subjectReadsMods]

/-- EXC-COE-8 CLOSED: a temp-summon subject likewise
gets the base value (never redirects). -/
theorem excCoe8_fixed_moddedValue_summon (ignores : Bool)
    (mods : ModSums) (base : Rat) :
    moddedValue .summon ignores mods base = base := by
  simp [moddedValue, subjectReadsMods]

/-- EXC-COE-8 CLOSED: pet and totem subjects take the
(owner-scanned) mods. -/
theorem excCoe8_fixed_moddedValue_pet_totem
    (mods : ModSums) (base : Rat) :
    moddedValue .pet false mods base =
        spellModApply base mods.totalFlat mods.totalPct ∧
      moddedValue .totem false mods base =
        spellModApply base mods.totalFlat mods.totalPct := by
  simp [moddedValue, subjectReadsMods]

/-- The ignore-caster-modifiers bit drops the mods. -/
theorem moddedValue_ignores (subject : ModSubject)
    (mods : ModSums) (base : Rat) :
    moddedValue subject true mods base = base := by
  simp [moddedValue]

/-- A player subject on a normal spell takes the mods. -/
theorem moddedValue_player (mods : ModSums) (base : Rat) :
    moddedValue .player false mods base =
      spellModApply base mods.totalFlat mods.totalPct := by
  simp [moddedValue, subjectReadsMods]

/-- Zero mods are the identity through the gate either
way. -/
theorem moddedValue_zero_mods (subject : ModSubject)
    (ignores : Bool) (base : Rat) :
    moddedValue subject ignores ⟨0, 0⟩ base = base := by
  unfold moddedValue
  split_ifs
  · exact spellModApply_zero base
  · rfl

/-- The modded value is monotone in the base under a
non-negative percent factor. -/
theorem moddedValue_mono {a b : Rat} (h : a ≤ b)
    (subject : ModSubject) (ignores : Bool)
    (mods : ModSums)
    (hpct : (0 : Rat) ≤ 100 + (mods.totalPct : Rat)) :
    moddedValue subject ignores mods a ≤
      moddedValue subject ignores mods b := by
  unfold moddedValue
  split_ifs
  · exact spellModApply_mono_base h _ _ hpct
  · exact h

/-! ## Constants, masks, loaders (P-COE-21/26/27/28) -/

/-- P-COE-21: the effect and aura ids the coeff scans
key on, pinned. -/
theorem effect_aura_id_pins :
    effectSchoolDamage = 2 ∧ effectApplyAura = 6 ∧
      effectEnvironmentalDamage = 7 ∧ effectPowerDrain = 8 ∧
        effectHealthLeech = 9 ∧ effectHeal = 10 ∧
          effectPowerBurn = 62 ∧ auraPeriodicDamage = 3 ∧
            auraDummy = 4 ∧ auraModConfuse = 5 ∧
              auraPeriodicHeal = 8 ∧ auraModStun = 12 ∧
                auraModRoot = 26 ∧ auraModDecreaseSpeed = 33 ∧
                  auraPeriodicLeech = 53 ∧
                    auraPeriodicHealthFunnel = 62 := by
  coe_eval

/-- P-COE-36: the swim-speed aura id the `refresh_speed`
swim fold keys on, pinned. -/
theorem auraModIncreaseSwimSpeed_pin :
    auraModIncreaseSwimSpeed = 58 := by
  coe_eval

/-- P-COE-21: damage-class ids, pinned and pairwise
distinct. -/
theorem dmgClass_pins :
    dmgClassNone = 0 ∧ dmgClassMagic = 1 ∧
      dmgClassMelee = 2 ∧ dmgClassRanged = 3 ∧
        dmgClassNone ≠ dmgClassMagic ∧
          dmgClassMagic ≠ dmgClassMelee ∧
            dmgClassMelee ≠ dmgClassRanged ∧
              dmgClassNone ≠ dmgClassRanged := by
  coe_eval

/-- P-COE-21: the three family ids of the custom
dispatch, pinned and distinct. -/
theorem family_pins :
    familyMage = 3 ∧ familyPaladin = 10 ∧ familyShaman = 11 ∧
      familyMage ≠ familyPaladin ∧
        familyPaladin ≠ familyShaman ∧
          familyMage ≠ familyShaman := by
  coe_eval

/-- P-COE-21/22: spell-mod op ids and gate bits, pinned. -/
theorem spellmod_attr_pins :
    spellmodDamage = 0 ∧ spellmodChanceOfSuccess = 18 ∧
      spellmodEffectPastFirst = 20 ∧ spellmodDot = 22 ∧
        spellmodSpellBonusDamage = 24 ∧ attrPassive = 64 ∧
          channeledMask = 68 ∧
            attrEx3IgnoreCasterModifiers = 536870912 ∧
              attrEx4IgnoreTaken = 256 ∧
                customFixedDamage = 16 ∧
                  sealOfCommandId = 20424 ∧
                    chainFamilyMask = 322 ∧
                      sealOfRighteousnessMask = 134217728 ∧
                        igniteFlagBit = 134217728 ∧
                          attBase = 0 ∧ attOff = 1 ∧
                            attRanged = 2 ∧
                              wrathOfCenariusId = 25906 ∧
                                omenOfClarityId = 16864 := by
  coe_eval

/-- P-COE-26/P-COE-28: loader columns, pinned. -/
theorem loader_column_pins :
    bonusCoefficientColumn 0 = 80 ∧
      bonusCoefficientColumn 1 = 81 ∧
        bonusCoefficientColumn 2 = 82 ∧
          ppmRateColumn = 8 ∧ customChanceColumn = 9 := by
  coe_eval

/-- P-COE-26: the bonus-coefficient column is `80 + i`. -/
theorem bonusCoefficientColumn_eq (i : Nat) :
    bonusCoefficientColumn i = 80 + i := rfl

/-- P-COE-28 school mask values. EXC-COE-9 (Taken reads
the proto mask; named, not closed): this is the mask both
sides of the model consume; the live-mask divergence
surface is the value itself. -/
theorem schoolMask_pins :
    schoolMask 0 = 1 ∧ schoolMask 1 = 2 ∧ schoolMask 2 = 4 ∧
      schoolMask 5 = 32 := by
  coe_eval

/-- EXC-COE-9 (named, not closed): the school mask is
always a positive power of two. -/
theorem schoolMask_pos (school : Nat) : 0 < schoolMask school := by
  unfold schoolMask; positivity

/-- The school mask grows strictly with the school. -/
theorem schoolMask_strictMono {a b : Nat} (h : a < b) :
    schoolMask a < schoolMask b := by
  unfold schoolMask
  exact Nat.pow_lt_pow_right (by norm_num) h

/-- P-COE-27: either channeled bit alone decides the
channeled test; unrelated bits do not. -/
theorem isChanneled_pins :
    isChanneled spellPlain = false ∧
      isChanneled { spellPlain with attributesEx := 4 } = true ∧
        isChanneled { spellPlain with attributesEx := 64 } = true ∧
          isChanneled { spellPlain with attributesEx := 68 } = true ∧
            isChanneled { spellPlain with attributesEx := 2 } = false ∧
              isChanneled { spellPlain with attributesEx := 65 } = true := by
  coe_eval

/-- P-COE-27: the channeled test is the mask bit test. -/
theorem isChanneled_eq_bitTest (s : CoeffSpell) :
    isChanneled s = bitTest s.attributesEx channeledMask := rfl

/-- The melee damage-class test is melee-or-ranged
exactly. -/
theorem isMeleeDamageClass_iff {c : Nat} :
    isMeleeDamageClass c = true ↔
      c = dmgClassMelee ∨ c = dmgClassRanged := by
  simp [isMeleeDamageClass]

/-- Melee damage-class pins over the four classes. -/
theorem isMeleeDamageClass_pins :
    isMeleeDamageClass dmgClassNone = false ∧
      isMeleeDamageClass dmgClassMagic = false ∧
        isMeleeDamageClass dmgClassMelee = true ∧
          isMeleeDamageClass dmgClassRanged = true := by
  coe_eval

/-- The zero effect slot reads back at every field. -/
theorem effectAt_zero_effects (s : CoeffSpell) (i : Nat)
    (h : s.effects = []) : effectAt s i = zeroEffect := by
  simp [effectAt, h]

/-- Slot 0 of a nonempty effect list is its head. -/
theorem effectAt_zero_cons (s : CoeffSpell)
    (e : SpellEffectLite) (rest : List SpellEffectLite)
    (h : s.effects = e :: rest) : effectAt s 0 = e := by
  simp [effectAt, h]

/-! ## Cast-time and duration sources (P-COE-1) -/

/-- A missing duration row is 0. -/
theorem durationMsOf_none : durationMsOf none = 0 := rfl

/-- The infinite marker `-1` survives the duration read
(the EXC-COE-1 input edge). -/
theorem durationMsOf_neg_one : durationMsOf (some (-1)) = -1 := by
  coe_eval

/-- The duration read on a present row. -/
theorem durationMsOf_some (d : Int) :
    durationMsOf (some d) =
      if d = -1 then -1 else (d.natAbs : Int) := rfl

/-- Other durations read as absolute values. -/
theorem durationMsOf_abs {d : Int} (h : d ≠ -1) :
    durationMsOf (some d) = (d.natAbs : Int) := by
  rw [durationMsOf_some, ite_eq_right h]

/-- The duration read is never below `-1`. -/
theorem durationMsOf_ge_neg_one (c : Option Int) :
    -1 ≤ durationMsOf c := by
  cases c with
  | none => simp [durationMsOf]
  | some d =>
      rw [durationMsOf_some]
      split_ifs
      · exact le_rfl
      · have : (0 : Int) ≤ (d.natAbs : Int) := by positivity
        omega

/-- The duration read is 0 exactly for a missing or zero
row. -/
theorem durationMsOf_eq_zero_iff {c : Option Int} :
    durationMsOf c = 0 ↔ c = none ∨ c = some 0 := by
  cases c with
  | none => simp [durationMsOf]
  | some d =>
      simp only [Option.some.injEq]
      rw [durationMsOf_some]
      split_ifs with h
      · subst h; norm_num
      · constructor
        · intro hc
          right
          have : d.natAbs = 0 := by exact_mod_cast hc
          omega
        · intro hc
          rcases hc with hc | rfl
          · exact absurd hc (by simp)
          · simp

/-- Duration pins: negative rows take absolute values,
positive rows pass through. -/
theorem durationMsOf_pins :
    durationMsOf (some (-5000)) = 5000 ∧
      durationMsOf (some 5000) = 5000 ∧
        durationMsOf (some 0) = 0 ∧ durationMsOf none = 0 := by
  coe_eval

/-- P-COE-1: a missing cast-time row gives 0. -/
theorem castTimeMs_none (lvl : Nat) : castTimeMs none lvl = 0 := rfl

/-- P-COE-1: a row evaluates as cast plus the per-level
term, floored at its minimum, read unsigned (EXC-TMR-10
and EXC-TMR-12 ride along at the definition). -/
theorem castTimeMs_some (r : CastTimeRow) (lvl : Nat) :
    castTimeMs (some r) lvl =
      (max (r.castTime + r.castTimePerLevel * (-(lvl : Int)))
        r.minCastTime).toNat := rfl

/-- Instant boundary: the all-zero row is an instant cast
at every base level. -/
theorem castTimeMs_instant_row (lvl : Nat) :
    castTimeMs (some ⟨0, 0, 0⟩) lvl = 0 := by
  unfold castTimeMs; simp

/-- With no per-level term the row is level-independent. -/
theorem castTimeMs_perLevel_zero (ct mn : Int) (a b : Nat) :
    castTimeMs (some ⟨ct, 0, mn⟩) a =
      castTimeMs (some ⟨ct, 0, mn⟩) b := by
  unfold castTimeMs; simp

/-- The row minimum floors the cast source. -/
theorem castTimeMs_ge_min (r : CastTimeRow) (lvl : Nat) :
    r.minCastTime.toNat ≤ castTimeMs (some r) lvl := by
  rw [castTimeMs_some]
  apply Int.toNat_le_toNat
  exact le_max_right _ _

/-- Cast-source pins, including the minimum floor
overtaking a negative per-level term. -/
theorem castTimeMs_pins :
    castTimeMs (some ⟨3000, 100, 1500⟩) 20 = 1500 ∧
      castTimeMs (some ⟨2000, 0, 0⟩) 10 = 2000 ∧
        castTimeMs (some ⟨3000, -10, 0⟩) 10 = 3100 ∧
          castTimeMs none 20 = 0 := by
  coe_eval

/-! ## Effect scans (P-COE-5/6/7/8) -/

/-- P-COE-5: the area-effect target set is the listed 15
targets exactly. -/
theorem isAreaEffectTarget_iff {t : Nat} :
    isAreaEffectTarget t = true ↔
      t ∈ [7, 8, 15, 16, 20, 24, 28, 30, 31, 33, 34, 37, 52,
        56, 61] := by
  simp [isAreaEffectTarget, List.contains_eq_mem]

/-- Area target census pins at both sides of the set
edge. -/
theorem isAreaEffectTarget_pins :
    isAreaEffectTarget 7 = true ∧ isAreaEffectTarget 16 = true ∧
      isAreaEffectTarget 61 = true ∧ isAreaEffectTarget 6 = false ∧
        isAreaEffectTarget 0 = false ∧ isAreaEffectTarget 62 = false := by
  coe_eval

/-- P-COE-6: the direct-damage effect set is the six
listed effects exactly. -/
theorem isDirectDamageEffect_iff {e : Nat} :
    isDirectDamageEffect e = true ↔
      e = 2 ∨ e = 8 ∨ e = 9 ∨ e = 7 ∨ e = 62 ∨ e = 10 := by
  simp [isDirectDamageEffect, effectSchoolDamage,
    effectPowerDrain, effectHealthLeech,
    effectEnvironmentalDamage, effectPowerBurn, effectHeal]
  tauto

/-- P-COE-7: the periodic aura names are the three listed
auras exactly. -/
theorem isPeriodicAuraName_iff {a : Nat} :
    isPeriodicAuraName a = true ↔ a = 3 ∨ a = 8 ∨ a = 53 := by
  simp [isPeriodicAuraName, auraPeriodicDamage,
    auraPeriodicHeal, auraPeriodicLeech]
  tauto

/-- A direct-damage effect exists exactly when some slot
is one. -/
theorem hasDirectDamageEffect_iff {s : CoeffSpell} :
    hasDirectDamageEffect s = true ↔
      ∃ e ∈ s.effects, isDirectDamageEffect e.effect = true := by
  simp [hasDirectDamageEffect, List.any_eq_true]

/-- An area target exists exactly when some slot targets
one in slot A or B. -/
theorem areaEffect_iff {s : CoeffSpell} :
    areaEffect s = true ↔
      ∃ e ∈ s.effects, isAreaEffectTarget e.implicitTargetA = true ∨
        isAreaEffectTarget e.implicitTargetB = true := by
  simp [areaEffect, List.any_eq_true, Bool.or_eq_true]

/-- A leech effect exists exactly for a health-leech slot
or a periodic-leech aura slot. -/
theorem hasLeechEffect_iff {s : CoeffSpell} :
    hasLeechEffect s = true ↔
      ∃ e ∈ s.effects, e.effect = effectHealthLeech ∨
        (e.effect = effectApplyAura ∧
          e.applyAuraName = auraPeriodicLeech) := by
  simp [hasLeechEffect, List.any_eq_true, Bool.or_eq_true,
    Bool.and_eq_true]

/-- The empty effect list scans all-false. -/
theorem scans_nil (s : CoeffSpell) (h : s.effects = []) :
    hasDirectDamageEffect s = false ∧ areaEffect s = false ∧
      hasLeechEffect s = false ∧
        hasSchoolDamageEffect s = false := by
  simp [hasDirectDamageEffect, areaEffect, hasLeechEffect,
    hasSchoolDamageEffect, h]

/-- Scan pins on the test spells. -/
theorem scan_spell_pins :
    hasDirectDamageEffect spellPlain = true ∧
      hasDirectDamageEffect dotSpell = false ∧
        hasSchoolDamageEffect combinedSpell = true ∧
          areaEffect spellPlain = false ∧
            hasLeechEffect dotSpell = false := by
  coe_eval

/-- P-COE-7: a zero duration has no over-time. -/
theorem overTimeMs_of_zero (s : CoeffSpell) :
    overTimeMs s 0 = 0 := by
  simp [overTimeMs]

/-- P-COE-7: with no periodic apply-aura slot there is no
over-time. -/
theorem overTimeMs_of_no_periodic {s : CoeffSpell} {d : Int}
    (h : ∀ e ∈ s.effects, ¬ (e.effect = effectApplyAura ∧
      isPeriodicAuraName e.applyAuraName = true)) :
    overTimeMs s d = 0 := by
  have hany : (s.effects.any fun e =>
      e.effect == effectApplyAura &&
        isPeriodicAuraName e.applyAuraName) = false := by
    rw [List.any_eq_false]
    intro e he
    cases hbe : (e.effect == effectApplyAura) with
    | false => simp
    | true =>
        cases hbp : isPeriodicAuraName e.applyAuraName with
        | false => simp
        | true =>
            exfalso
            exact h e he ⟨by simpa using hbe, hbp⟩
  simp [overTimeMs, hany]

/-- P-COE-7: a periodic slot at a nonzero duration makes
the over-time the whole duration. -/
theorem overTimeMs_of_periodic {s : CoeffSpell} {d : Int}
    (hd : d ≠ 0) {e : SpellEffectLite} (he : e ∈ s.effects)
    (h1 : e.effect = effectApplyAura)
    (h2 : isPeriodicAuraName e.applyAuraName = true) :
    overTimeMs s d = d := by
  have hany : (s.effects.any fun e =>
      e.effect == effectApplyAura &&
        isPeriodicAuraName e.applyAuraName) = true := by
    rw [List.any_eq_true]
    exact ⟨e, he, by simp [h1, h2]⟩
  simp [overTimeMs, hd, hany]

/-- The over-time is always 0 or the full duration. -/
theorem overTimeMs_mem (s : CoeffSpell) (d : Int) :
    overTimeMs s d = 0 ∨ overTimeMs s d = d := by
  unfold overTimeMs
  split_ifs
  · exact Or.inr rfl
  · exact Or.inl rfl

/-- The over-time is positive exactly at a positive
duration with a periodic slot. -/
theorem overTimeMs_pos_iff {s : CoeffSpell} {d : Int} :
    0 < overTimeMs s d ↔
      0 < d ∧ ∃ e ∈ s.effects, e.effect = effectApplyAura ∧
        isPeriodicAuraName e.applyAuraName = true := by
  constructor
  · intro h
    rcases overTimeMs_mem s d with h0 | h0
    · omega
    · have hd : 0 < d := by omega
      refine ⟨hd, ?_⟩
      by_contra hc
      have hz := overTimeMs_of_no_periodic (s := s) (d := d)
        (fun e he hcon => hc ⟨e, he, hcon.1, hcon.2⟩)
      omega
  · rintro ⟨hd, e, he, h1, h2⟩
    rw [overTimeMs_of_periodic (by omega : d ≠ 0) he h1 h2]
    exact hd

/-- P-COE-8: every effect contributes at most 2 penalty
counts. -/
theorem penaltyOfEffect_le_two (e : SpellEffectLite) :
    penaltyOfEffect e ≤ 2 := by
  unfold penaltyOfEffect
  split_ifs <;> omega

/-- P-COE-8: non-apply-aura effects never contribute. -/
theorem penaltyOfEffect_of_not_apply {e : SpellEffectLite}
    (h : e.effect ≠ effectApplyAura) : penaltyOfEffect e = 0 := by
  unfold penaltyOfEffect
  rw [ite_eq_right]
  simp only [beq_iff_eq]
  exact h

/-- P-COE-8: the weight-1 auras. -/
theorem penaltyOfEffect_weight_one :
    penaltyOfEffect (eff effectApplyAura auraDummy) = 1 ∧
      penaltyOfEffect (eff effectApplyAura auraModDecreaseSpeed) = 1 := by
  coe_eval

/-- P-COE-8: the weight-2 auras. -/
theorem penaltyOfEffect_weight_two :
    penaltyOfEffect (eff effectApplyAura auraModConfuse) = 2 ∧
      penaltyOfEffect (eff effectApplyAura auraModStun) = 2 ∧
        penaltyOfEffect (eff effectApplyAura auraModRoot) = 2 := by
  coe_eval

/-- P-COE-8: periodic and direct slots have no penalty. -/
theorem penaltyOfEffect_zero_pins :
    penaltyOfEffect (eff effectApplyAura auraPeriodicDamage) = 0 ∧
      penaltyOfEffect (eff effectSchoolDamage auraDummy) = 0 ∧
        penaltyOfEffect (eff effectHeal 0) = 0 := by
  coe_eval

/-- The penalty fold is the plain sum over slots. -/
theorem penaltyFoldl_eq (l : List SpellEffectLite) (a : Nat) :
    l.foldl (fun acc e => acc + penaltyOfEffect e) a =
      a + (l.map penaltyOfEffect).sum := by
  induction l generalizing a with
  | nil => simp
  | cons e rest ih =>
      rw [List.foldl_cons, ih, List.map_cons, List.sum_cons]
      omega

/-- P-COE-8: the spell penalty count sums the per-slot
weights. -/
theorem penaltyEffectCount_eq_sum (s : CoeffSpell) :
    penaltyEffectCount s =
      (s.effects.map penaltyOfEffect).sum := by
  unfold penaltyEffectCount
  rw [penaltyFoldl_eq]
  simp

/-- The per-slot penalty sum over a list is at most twice
its length. -/
theorem penaltyListSum_le (l : List SpellEffectLite) :
    (l.map penaltyOfEffect).sum ≤ 2 * l.length := by
  induction l with
  | nil => simp
  | cons e rest ih =>
      rw [List.map_cons, List.sum_cons, List.length_cons]
      have h := penaltyOfEffect_le_two e
      omega

/-- P-COE-8: the spell penalty count is at most twice
the slot count (at most 6 over the real 3 slots). -/
theorem penaltyEffectCount_le (s : CoeffSpell) :
    penaltyEffectCount s ≤ 2 * s.effects.length := by
  rw [penaltyEffectCount_eq_sum]
  exact penaltyListSum_le _

/-- Penalty sums add over appended slot lists. -/
theorem penaltyListSum_append (l1 l2 : List SpellEffectLite) :
    ((l1 ++ l2).map penaltyOfEffect).sum =
      (l1.map penaltyOfEffect).sum +
        (l2.map penaltyOfEffect).sum := by
  simp [List.map_append, List.sum_append]

/-- Penalty count pin: dummy plus stun is 1 + 2. -/
theorem penaltyEffectCount_pin :
    penaltyEffectCount { spellPlain with effects :=
      [eff effectSchoolDamage 0, eff effectApplyAura auraDummy,
       eff effectApplyAura auraModStun] } = 3 := by
  coe_eval

/-! ## PtOT split and the 0.95 penalty loop (P-COE-9/11) -/

/-- P-COE-9: the portion to over-time, let-free. -/
theorem ptOt_eq (ov : Int) (c : Nat) :
    ptOt ov c = ((ov : Rat) / 15000) /
      (((ov : Rat) / 15000) + (c : Rat) / 3500) := rfl

/-- A non-negative over-time gives a non-negative
portion. -/
theorem ptOt_nonneg {ov : Int} (h : 0 ≤ ov) (c : Nat) :
    0 ≤ ptOt ov c := by
  rw [ptOt_eq]
  apply div_nonneg
  · exact div_nonneg (by exact_mod_cast h) (by norm_num)
  · exact add_nonneg (div_nonneg (by exact_mod_cast h)
      (by norm_num))
      (div_nonneg (by exact_mod_cast Nat.zero_le c)
        (by norm_num))

/-- A positive over-time gives a positive portion. -/
theorem ptOt_pos {ov : Int} (h : 0 < ov) (c : Nat) :
    0 < ptOt ov c := by
  rw [ptOt_eq]
  apply div_pos
  · exact div_pos (by exact_mod_cast h) (by norm_num)
  · have h1 : (0 : Rat) < (ov : Rat) / 15000 :=
      div_pos (by exact_mod_cast h) (by norm_num)
    have h2 : (0 : Rat) ≤ (c : Rat) / 3500 :=
      div_nonneg (by exact_mod_cast Nat.zero_le c) (by norm_num)
    linarith

/-- The portion never exceeds 1 (the split denominator
dominates its numerator). -/
theorem ptOt_le_one {ov : Int} (h : 0 < ov) (c : Nat) :
    ptOt ov c ≤ 1 := by
  rw [ptOt_eq]
  have ho : (0 : Rat) < (ov : Rat) / 15000 :=
    div_pos (by exact_mod_cast h) (by norm_num)
  have hc : (0 : Rat) ≤ (c : Rat) / 3500 :=
    div_nonneg (by exact_mod_cast Nat.zero_le c) (by norm_num)
  rw [div_le_one (by linarith)]
  linarith

/-- With a positive cast term the portion is strictly
below 1: the direct arm never zeroes in exact arithmetic
(the model's `p < 1` else-arm is dead, as noted at
`castTimeForBonus`). -/
theorem ptOt_lt_one {ov : Int} (h : 0 < ov) {c : Nat}
    (hc : 0 < c) : ptOt ov c < 1 := by
  rw [ptOt_eq]
  have ho : (0 : Rat) < (ov : Rat) / 15000 :=
    div_pos (by exact_mod_cast h) (by norm_num)
  have hc' : (0 : Rat) < (c : Rat) / 3500 :=
    div_pos (by exact_mod_cast hc) (by norm_num)
  rw [div_lt_one (by linarith)]
  linarith

/-- PtOT pins: the half split, the combined-probe split,
and the split-sum example below. -/
theorem ptOt_pins :
    ptOt 15000 3500 = 1 / 2 ∧ ptOt 15000 1500 = 7 / 10 ∧
      ptOt 11000 3500 = 11 / 26 ∧ ptOt 0 3500 = 0 := by
  coe_eval

/-- With no cast term the whole portion goes to the
over-time arm (reachable only off the clamped path, where
the cast term is at least 1500). -/
theorem ptOt_of_cast_zero {ov : Int} (h : 0 < ov) :
    ptOt ov 0 = 1 := by
  rw [ptOt_eq]
  have ho : (ov : Rat) / 15000 ≠ 0 := by
    have hh : (0 : Rat) < (ov : Rat) / 15000 :=
      div_pos (by exact_mod_cast h) (by norm_num)
    linarith
  simp [ho]

/-- Split sum, exact form: the over-time share and the
cast share of the same denominator sum to 1. -/
theorem ptOt_add_complement {ov : Int} (h : 0 < ov)
    (c : Nat) :
    ptOt ov c + ((c : Rat) / 3500) /
        (((ov : Rat) / 15000) + (c : Rat) / 3500) = 1 := by
  rw [ptOt_eq, ← add_div]
  apply div_self
  have ho : (0 : Rat) < (ov : Rat) / 15000 :=
    div_pos (by exact_mod_cast h) (by norm_num)
  have hc : (0 : Rat) ≤ (c : Rat) / 3500 :=
    div_nonneg (by exact_mod_cast Nat.zero_le c) (by norm_num)
  positivity

/-- The direct share `1 - ptOt` is the cast share of the
same denominator. -/
theorem one_sub_ptOt {ov : Int} (h : 0 < ov) (c : Nat) :
    1 - ptOt ov c = ((c : Rat) / 3500) /
        (((ov : Rat) / 15000) + (c : Rat) / 3500) := by
  have hsum := ptOt_add_complement h c
  linarith

/-- The portion grows with the over-time. -/
theorem ptOt_mono_over {a b : Int} (ha : 0 < a) (h : a ≤ b)
    (c : Nat) : ptOt a c ≤ ptOt b c := by
  rw [ptOt_eq, ptOt_eq]
  have oa : (0 : Rat) < (a : Rat) / 15000 :=
    div_pos (by exact_mod_cast ha) (by norm_num)
  have ob : (0 : Rat) < (b : Rat) / 15000 :=
    div_pos (by exact_mod_cast (lt_of_lt_of_le ha h)) (by norm_num)
  have hle : (a : Rat) / 15000 ≤ (b : Rat) / 15000 := by
    apply div_le_div_of_nonneg_right _ (by norm_num)
    exact_mod_cast h
  have hc : (0 : Rat) ≤ (c : Rat) / 3500 :=
    div_nonneg (by exact_mod_cast Nat.zero_le c) (by norm_num)
  rw [div_le_div_iff₀ (by linarith) (by linarith)]
  nlinarith [mul_le_mul_of_nonneg_right hle hc]

/-- Split sums under the truncating cast lose at most
one unit between the two arms: for any portion in
`[0, 1]`, the two truncated shares of `N` sum into
`[N - 1, N]`. -/
theorem splitShares_sum_bounds (N : Nat) {p : Rat}
    (hp0 : 0 ≤ p) (hp1 : p ≤ 1) :
    N - 1 ≤ truncRatToNat ((N : Rat) * p) +
        truncRatToNat ((N : Rat) * (1 - p)) ∧
      truncRatToNat ((N : Rat) * p) +
        truncRatToNat ((N : Rat) * (1 - p)) ≤ N := by
  have hN : (0 : Rat) ≤ (N : Rat) := by positivity
  have h1 : (0 : Rat) ≤ (N : Rat) * p := by positivity
  have h2 : (0 : Rat) ≤ (N : Rat) * (1 - p) := by
    apply mul_nonneg hN (by linarith)
  have ha1 := truncRatToNat_cast_le h1
  have ha2 := truncRatToNat_cast_le h2
  have hb1 := lt_truncRatToNat_add_one h1
  have hb2 := lt_truncRatToNat_add_one h2
  have hsum : (N : Rat) * p + (N : Rat) * (1 - p) = (N : Rat) := by
    ring
  have hcast : ((truncRatToNat ((N : Rat) * p) +
      truncRatToNat ((N : Rat) * (1 - p)) : Nat) : Rat) =
      (truncRatToNat ((N : Rat) * p) : Rat) +
        (truncRatToNat ((N : Rat) * (1 - p)) : Rat) := by
    push_cast; ring
  constructor
  · by_contra hc
    have h3 : truncRatToNat ((N : Rat) * p) +
        truncRatToNat ((N : Rat) * (1 - p)) + 1 ≤ N - 1 := by omega
    have h4 : truncRatToNat ((N : Rat) * p) +
        truncRatToNat ((N : Rat) * (1 - p)) + 2 ≤ N := by omega
    have h5 : ((truncRatToNat ((N : Rat) * p) +
        truncRatToNat ((N : Rat) * (1 - p)) + 2 : Nat) : Rat) ≤
        (N : Rat) := by exact_mod_cast h4
    push_cast at h5
    linarith
  · have h3 : (truncRatToNat ((N : Rat) * p) : Rat) +
        (truncRatToNat ((N : Rat) * (1 - p)) : Rat) ≤
        (N : Rat) := by linarith
    rw [← hcast] at h3
    exact_mod_cast h3

/-- One penalty step never grows the cast time. -/
theorem effectPenaltyStep_le (t : Nat) :
    effectPenaltyStep t ≤ t := by
  unfold effectPenaltyStep
  apply truncRatToNat_le_nat
  have h : (0 : Rat) ≤ (t : Rat) := by
    exact_mod_cast Nat.zero_le t
  linarith

/-- One penalty step strictly shrinks a positive cast
time. -/
theorem effectPenaltyStep_lt {t : Nat} (h : 0 < t) :
    effectPenaltyStep t < t := by
  unfold effectPenaltyStep
  have h1 := truncRatToNat_cast_le
    (show (0 : Rat) ≤ (t : Rat) * (19 / 20 : Rat) by positivity)
  have ht : (0 : Rat) < (t : Rat) := by exact_mod_cast h
  have h2 : (truncRatToNat ((t : Rat) * (19 / 20 : Rat)) : Rat) <
      (t : Rat) := by linarith
  exact_mod_cast h2

/-- The penalty step is monotone. -/
theorem effectPenaltyStep_mono {a b : Nat} (h : a ≤ b) :
    effectPenaltyStep a ≤ effectPenaltyStep b := by
  unfold effectPenaltyStep
  apply truncRatToNat_mono
  have h2 : (a : Rat) ≤ (b : Rat) := by exact_mod_cast h
  linarith [mul_le_mul_of_nonneg_right h2
    (by norm_num : (0 : Rat) ≤ 19 / 20)]

/-- Penalty step pins, including the truncation at 1. -/
theorem effectPenaltyStep_pins :
    effectPenaltyStep 0 = 0 ∧ effectPenaltyStep 100 = 95 ∧
      effectPenaltyStep 20 = 19 ∧ effectPenaltyStep 1 = 0 ∧
        effectPenaltyStep 3500 = 3325 := by
  coe_eval

/-- No penalty effects, no scaling. -/
theorem applyEffectPenalty_zero (t : Nat) :
    applyEffectPenalty t 0 = t := rfl

/-- One penalty step, then the rest. -/
theorem applyEffectPenalty_succ (t n : Nat) :
    applyEffectPenalty t (n + 1) =
      applyEffectPenalty (effectPenaltyStep t) n := rfl

/-- The penalty loop never grows its input. -/
theorem applyEffectPenalty_le :
    ∀ (n t : Nat), applyEffectPenalty t n ≤ t := by
  intro n
  induction n with
  | zero => intro t; exact le_rfl
  | succ n ih =>
      intro t
      change applyEffectPenalty (effectPenaltyStep t) n ≤ t
      exact le_trans (ih _) (effectPenaltyStep_le t)

/-- The penalty loop is monotone in the cast time. -/
theorem applyEffectPenalty_mono_t :
    ∀ (n : Nat) {a b : Nat}, a ≤ b →
      applyEffectPenalty a n ≤ applyEffectPenalty b n := by
  intro n
  induction n with
  | zero => intro a b h; exact h
  | succ n ih =>
      intro a b h
      exact ih (effectPenaltyStep_mono h)

/-- More penalty effects never help the coefficient:
each extra step shrinks (or holds). -/
theorem applyEffectPenalty_anti_step (t n : Nat) :
    applyEffectPenalty t (n + 1) ≤ applyEffectPenalty t n := by
  induction n generalizing t with
  | zero =>
      change effectPenaltyStep t ≤ t
      exact effectPenaltyStep_le t
  | succ n ih =>
      change applyEffectPenalty (effectPenaltyStep t) (n + 1) ≤
        applyEffectPenalty (effectPenaltyStep t) n
      exact ih _

/-- The penalty loop drains at least one millisecond per
step until it reaches zero. -/
theorem applyEffectPenalty_drains :
    ∀ (n t : Nat),
      applyEffectPenalty t n + n ≤ t ∨
        applyEffectPenalty t n = 0 := by
  intro n
  induction n with
  | zero => intro t; exact Or.inl le_rfl
  | succ n ih =>
      intro t
      change applyEffectPenalty (effectPenaltyStep t) n + (n + 1) ≤ t ∨
        applyEffectPenalty (effectPenaltyStep t) n = 0
      rcases ih (effectPenaltyStep t) with h | h
      · by_cases ht : t = 0
        · subst ht
          rw [effectPenaltyStep_pins.1] at h ⊢
          exact Or.inr (by omega)
        · have hlt := effectPenaltyStep_lt (by omega : 0 < t)
          exact Or.inl (by omega)
      · exact Or.inr h

/-- Enough penalty effects (one per millisecond) always
zero the bonus cast time. -/
theorem applyEffectPenalty_eq_zero_of_ge {t n : Nat}
    (h : t ≤ n) : applyEffectPenalty t n = 0 := by
  rcases applyEffectPenalty_drains n t with h1 | h1
  · omega
  · exact h1

/-- The probed two-step penalty: `10000 -> 9025` (two
truncating `0.95` steps, not `10000 * 0.9025` rounded). -/
theorem applyEffectPenalty_pin :
    applyEffectPenalty 10000 2 = 9025 := by
  coe_eval

/-! ## Clamp and cast time for bonus (P-COE-2..5/9/10/11) -/

/-- P-COE-2: the clamp lands in `[1500, 7000]`. -/
theorem clampBonusCastTime_bounds (t : Nat) :
    1500 ≤ clampBonusCastTime t ∧
      clampBonusCastTime t ≤ 7000 := by
  unfold clampBonusCastTime; omega

/-- P-COE-2: the clamp is idempotent. -/
theorem clampBonusCastTime_idem (t : Nat) :
    clampBonusCastTime (clampBonusCastTime t) =
      clampBonusCastTime t := by
  have h := clampBonusCastTime_bounds t
  unfold clampBonusCastTime at *
  omega

/-- P-COE-2: the clamp is monotone. -/
theorem clampBonusCastTime_mono {a b : Nat} (h : a ≤ b) :
    clampBonusCastTime a ≤ clampBonusCastTime b := by
  unfold clampBonusCastTime; omega

/-- P-COE-2: below the floor, at the floor exactly. -/
theorem clampBonusCastTime_of_le {t : Nat} (h : t ≤ 1500) :
    clampBonusCastTime t = 1500 := by
  unfold clampBonusCastTime; omega

/-- P-COE-2: above the ceiling, at the ceiling exactly. -/
theorem clampBonusCastTime_of_ge {t : Nat} (h : 7000 ≤ t) :
    clampBonusCastTime t = 7000 := by
  unfold clampBonusCastTime; omega

/-- P-COE-2: inside the band the clamp is the identity. -/
theorem clampBonusCastTime_of_mem {t : Nat} (h1 : 1500 ≤ t)
    (h2 : t ≤ 7000) : clampBonusCastTime t = t := by
  unfold clampBonusCastTime; omega

/-- Coefficient bound, centerpiece: the bonus cast time
never exceeds 7000, through the clamp, the 3500 DoT arm,
the `ptOt` split shares, the area and leech halvings, and
the 0.95 penalty loop. -/
theorem castTimeForBonus_le_7000 (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int)
    (dot : Bool) : castTimeForBonus s row dc dot ≤ 7000 := by
  unfold castTimeForBonus
  simp only []
  split_ifs
  all_goals
    refine le_trans (applyEffectPenalty_le _ _) ?_
    repeat (refine le_trans (Nat.div_le_self _ _) ?_)
  all_goals
    first
      | exact (clampBonusCastTime_bounds _).2
      | norm_num
  all_goals
    simp only [Bool.and_eq_true, decide_eq_true_eq] at *
    have hov : 0 < overTimeMs s (durationMsOf dc) := by tauto
    have hA1 : ((clampBonusCastTime
        (castTimeMs row s.baseLevel) : Nat) : Rat) * 1
        ≤ 7000 := by
      rw [mul_one]
      exact_mod_cast (clampBonusCastTime_bounds _).2
    have hA2 : ((clampBonusCastTime
        (max (durationMsOf dc) 0).toNat : Nat) : Rat) * 1
        ≤ 7000 := by
      rw [mul_one]
      exact_mod_cast (clampBonusCastTime_bounds _).2
    have hA3 : (3500 : Rat) * 1 ≤ 7000 := by norm_num
    have hp0 : 0 ≤ ptOt (overTimeMs s (durationMsOf dc))
        (clampBonusCastTime (castTimeMs row s.baseLevel)) :=
      ptOt_nonneg hov.le _
    have hp1 : ptOt (overTimeMs s (durationMsOf dc))
        (clampBonusCastTime (castTimeMs row s.baseLevel)) ≤ 1 :=
      ptOt_le_one hov _
    apply truncRatToNat_le_nat
    refine le_trans
      (mul_le_mul_of_nonneg_left (c := (1 : Rat)) ?_ ?_) ?_
    all_goals
      first
        | exact hp1
        | positivity
        | linarith
        | first | exact hA1 | exact hA2 | exact hA3

/-- Instant boundary: a plain instant spell floors at the
clamp's 1500. -/
theorem castTimeForBonus_instant_plain :
    castTimeForBonus spellPlain (some ⟨0, 0, 0⟩) (some 0)
      false = 1500 := by
  coe_eval

/-- Long-cast boundary: a plain 10-second cast saturates
at 7000. -/
theorem castTimeForBonus_long_plain :
    castTimeForBonus spellPlain (some ⟨10000, 0, 0⟩)
      (some 0) false = 7000 := by
  coe_eval

/-- Plain mid-cast: the row passes through the clamp. -/
theorem castTimeForBonus_plain_3000 :
    castTimeForBonus spellPlain (some ⟨3000, 0, 0⟩)
      (some 0) false = 3000 := by
  coe_eval

/-- P-COE-4: a non-channeled DoT is exactly 3500 whatever
the row says (two rows pinned). -/
theorem castTimeForBonus_dot_3500 :
    castTimeForBonus dotSpell (some ⟨2000, 0, 0⟩)
        (some 15000) true = 3500 ∧
      castTimeForBonus dotSpell (some ⟨0, 0, 0⟩)
        (some 15000) true = 3500 := by
  coe_eval

/-- Channeled boundaries (P-COE-3): duration bases
through the clamp — 1000 to the 1500 floor, 3500 exact,
8000 to the 7000 ceiling; the cast row is ignored. -/
theorem castTimeForBonus_channeled_bounds :
    castTimeForBonus { spellPlain with attributesEx := 4 }
        (some ⟨3000, 0, 0⟩) (some 1000) false = 1500 ∧
      castTimeForBonus { spellPlain with attributesEx := 4 }
          (some ⟨3000, 0, 0⟩) (some 3500) false = 3500 ∧
        castTimeForBonus { spellPlain with attributesEx := 4 }
            (some ⟨3000, 0, 0⟩) (some 8000) false = 7000 ∧
          castTimeForBonus { spellPlain with attributesEx := 4 }
              (some ⟨0, 0, 0⟩) (some 3500) false = 3500 := by
  coe_eval

/-- A channeled DoT does not take the non-channeled 3500
arm: at duration 8000 it stays at the 7000 ceiling. -/
theorem castTimeForBonus_channeled_dot_not_3500 :
    castTimeForBonus { spellPlain with attributesEx := 4 }
      (some ⟨3000, 0, 0⟩) (some 8000) true = 7000 := by
  coe_eval

/-- EXC-COE-1 (channeled infinite duration; named, not
closed): Rust bases an infinite channel at the 1500 floor
where the unapplied C++ contrast wraps to the 7000
ceiling — both sides pinned at identical inputs. -/
theorem excCoe1_channeled_infinite_contrast :
    castTimeForBonus { spellPlain with attributesEx := 4 }
        (some ⟨3000, 0, 0⟩) (some (-1)) false = 1500 ∧
      excCoe1CppChanneledBase (-1) = 7000 := by
  coe_eval

/-- EXC-COE-1 (named, not closed): the C++ contrast base
is also clamped into `[1500, 7000]`. -/
theorem excCoe1CppChanneledBase_bounds (d : Int) :
    1500 ≤ excCoe1CppChanneledBase d ∧
      excCoe1CppChanneledBase d ≤ 7000 :=
  clampBonusCastTime_bounds _

/-- Combined-spell split pins (P-COE-9): at an instant raw
cast the clamp feeds `ptOt = 7/10`, so the direct arm of
1500 prints 450 and the DoT arm of 3500 prints 2450. -/
theorem castTimeForBonus_combined_split_pins :
    castTimeForBonus combinedSpell (some ⟨0, 0, 0⟩)
        (some 15000) false = 450 ∧
      castTimeForBonus combinedSpell (some ⟨0, 0, 0⟩)
        (some 15000) true = 2450 := by
  coe_eval

/-- Split sum, exact member (P-COE-9): at raw cast 3500
both arms share the 3500 base, `ptOt = 1/2`, and the two
printed shares sum back to 3500 exactly. -/
theorem castTimeForBonus_split_sum_exact :
    castTimeForBonus combinedSpell (some ⟨3500, 0, 0⟩)
          (some 15000) false = 1750 ∧
        castTimeForBonus combinedSpell (some ⟨3500, 0, 0⟩)
            (some 15000) true = 1750 ∧
          castTimeForBonus combinedSpell (some ⟨3500, 0, 0⟩)
              (some 15000) false +
            castTimeForBonus combinedSpell (some ⟨3500, 0, 0⟩)
              (some 15000) true = 3500 := by
  coe_eval

/-- Split sum, lossy member (P-COE-9): at `ptOt = 11/26`
the truncating casts print 2019 and 1480, summing to
3499 — the `N - 1` end of `splitShares_sum_bounds`. -/
theorem castTimeForBonus_split_sum_lossy :
    castTimeForBonus combinedSpell (some ⟨3500, 0, 0⟩)
          (some 11000) false = 2019 ∧
        castTimeForBonus combinedSpell (some ⟨3500, 0, 0⟩)
            (some 11000) true = 1480 ∧
          castTimeForBonus combinedSpell (some ⟨3500, 0, 0⟩)
              (some 11000) false +
            castTimeForBonus combinedSpell (some ⟨3500, 0, 0⟩)
              (some 11000) true = 3499 := by
  coe_eval

/-- P-COE-5: an area spell halves after the split,
integer division (3001 prints 1500, not 1501). -/
theorem castTimeForBonus_area_halves :
    castTimeForBonus { spellPlain with effects :=
      [{ eff effectSchoolDamage 0 with
         implicitTargetA := 16 }] }
        (some ⟨3500, 0, 0⟩) (some 0) false = 1750 ∧
      castTimeForBonus { spellPlain with effects :=
        [{ eff effectSchoolDamage 0 with
           implicitTargetA := 16 }] }
          (some ⟨3001, 0, 0⟩) (some 0) false = 1500 := by
  coe_eval

/-- P-COE-10: a leech spell halves; area plus leech
quarters (in that order — both are plain halvings here). -/
theorem castTimeForBonus_leech_halves :
    castTimeForBonus { spellPlain with effects :=
      [eff effectHealthLeech 0] }
        (some ⟨3500, 0, 0⟩) (some 0) false = 1750 ∧
      castTimeForBonus { spellPlain with effects :=
        [{ eff effectSchoolDamage 0 with
           implicitTargetA := 16 },
         eff effectHealthLeech 0] }
          (some ⟨3500, 0, 0⟩) (some 0) false = 875 := by
  coe_eval

/-- P-COE-11: the penalty loop is the last word — a
dummy (1) plus a stun (2) walk 3500 down by three
truncating 0.95 steps to 3000. -/
theorem castTimeForBonus_penalty_pin :
    castTimeForBonus { spellPlain with effects :=
      [eff effectSchoolDamage 0,
       eff effectApplyAura auraDummy,
       eff effectApplyAura auraModStun] }
        (some ⟨3500, 0, 0⟩) (some 0) false = 3000 := by
  coe_eval

/-! ## Aura ticks, DoT factor, default coefficient
(P-COE-12/13/14) -/

/-- P-COE-13: no effects, no tick quotient. -/
theorem firstPeriodicTicks_nil (d : Int) :
    firstPeriodicTicks d [] = none := rfl

/-- P-COE-13: the scan skips non-periodic slots. -/
theorem firstPeriodicTicks_skip (d : Int)
    (rest : List SpellEffectLite) :
    firstPeriodicTicks d (eff effectSchoolDamage 0 :: rest) =
      firstPeriodicTicks d rest := by
  coe_eval

/-- P-COE-13: the first periodic slot decides even when
a later periodic slot would give a different count. -/
theorem firstPeriodicTicks_first_wins :
    firstPeriodicTicks 15000
      [{ eff effectApplyAura auraPeriodicDamage with
         amplitude := 3000 },
       { eff effectApplyAura auraPeriodicHeal with
         amplitude := 1000 }] = some 5 := by
  coe_eval

/-- P-COE-13: a zero amplitude stops the scan (the Rust
`break`): a later usable periodic slot is never reached. -/
theorem firstPeriodicTicks_zero_amp_stops :
    firstPeriodicTicks 15000
      [{ eff effectApplyAura auraPeriodicDamage with
         amplitude := 0 },
       { eff effectApplyAura auraPeriodicHeal with
         amplitude := 1000 }] = none := by
  coe_eval

/-- P-COE-13: the `u16` read bounds any computed tick
count by 65535. -/
theorem firstPeriodicTicks_some_le (d : Int)
    (l : List SpellEffectLite) (n : Nat)
    (h : firstPeriodicTicks d l = some n) : n ≤ 65535 := by
  induction l generalizing d with
  | nil => simp [firstPeriodicTicks] at h
  | cons e rest ih =>
      unfold firstPeriodicTicks at h
      split_ifs at h with h1 h2
      · simp only [Option.some.injEq] at h
        subst h
        have : (ratTrunc ((d : Rat) / (e.amplitude : Rat)) %
            65536).toNat < 65536 := by omega
        omega
      · exact ih _ h

/-- P-COE-13: duration 0 (or missing) is one tick. -/
theorem auraMaxTicks_of_duration_zero {s : CoeffSpell}
    {dc : Option Int} (h : durationMsOf dc = 0) :
    auraMaxTicks s dc = 1 := by
  simp [auraMaxTicks, h]

/-- P-COE-13: aura max ticks in one line — duration 0 is
1, else the clamped first-periodic quotient or 6. -/
theorem auraMaxTicks_eq (s : CoeffSpell) (dc : Option Int) :
    auraMaxTicks s dc =
      if durationMsOf dc == 0 then 1
      else (firstPeriodicTicks
        (if durationMsOf dc > 30000 then 30000
         else durationMsOf dc) s.effects).getD 6 := rfl

/-- P-COE-13: aura max ticks never exceeds the `u16`
range (the defaults 1 and 6 are inside it too). -/
theorem auraMaxTicks_le (s : CoeffSpell) (dc : Option Int) :
    auraMaxTicks s dc ≤ 65535 := by
  rw [auraMaxTicks_eq]
  by_cases h0 : (durationMsOf dc == 0) = true
  · rw [ite_eq_left h0]; norm_num
  · rw [ite_eq_right h0]
    cases h : firstPeriodicTicks
        (if durationMsOf dc > 30000 then 30000
         else durationMsOf dc) s.effects with
    | none =>
        change (6 : Nat) ≤ 65535
        norm_num
    | some n =>
        change n ≤ 65535
        exact firstPeriodicTicks_some_le _ _ n h

/-- P-COE-13: with no periodic slot the default is 6. -/
theorem auraMaxTicks_default_pin :
    auraMaxTicks spellPlain (some 15000) = 6 := by
  coe_eval

/-- P-COE-13: the 30000 clamp applies before the
division (45000 at amplitude 3000 is 10 ticks, not 15). -/
theorem auraMaxTicks_clamp_pin :
    auraMaxTicks dotSpell (some 45000) = 10 ∧
      auraMaxTicks dotSpell (some 15000) = 5 ∧
        auraMaxTicks dotSpell (some 0) = 1 := by
  coe_eval

/-- P-COE-13 edge, modeled as Rust computes it: at an
infinite (`-1`) duration the Rust signed division yields
0 ticks (the model records the unnumbered C++ `uint32`
contrast at `firstPeriodicTicks`; no EXC-COE number yet,
nothing closed here). -/
theorem auraMaxTicks_neg_one_rust :
    auraMaxTicks { dotSpell with effects :=
      [{ eff effectApplyAura auraPeriodicDamage with
         amplitude := 2000 }] } (some (-1)) = 0 := by
  coe_eval

/-- A direct spell's DoT factor is 1. -/
theorem dotFactor_of_not_dot (s : CoeffSpell)
    (dc : Option Int) : dotFactor s dc false = 1 := rfl

/-- P-COE-12: a channeled DoT skips the duration factor —
its per-tick share is `1 / ticks` no matter the duration. -/
theorem dotFactor_channeled {s : CoeffSpell}
    (h : isChanneled s = true) (dc : Option Int)
    (ht : auraMaxTicks s dc ≠ 0) :
    dotFactor s dc true =
      1 / (auraMaxTicks s dc : Rat) := by
  unfold dotFactor
  simp [h, ht]

/-- P-COE-12: a non-channeled DoT takes
`duration / 15000 / ticks`. -/
theorem dotFactor_nonchanneled {s : CoeffSpell}
    (h : isChanneled s = false) (dc : Option Int)
    (ht : auraMaxTicks s dc ≠ 0) :
    dotFactor s dc true =
      (durationMsOf dc : Rat) / 15000 /
        (auraMaxTicks s dc : Rat) := by
  unfold dotFactor
  simp [h, ht]

/-- Per-tick split sum at the factor level: ticks times
the DoT factor restores the unsplit duration factor. -/
theorem ticks_mul_dotFactor_nonchanneled {s : CoeffSpell}
    (h : isChanneled s = false) (dc : Option Int)
    (ht : auraMaxTicks s dc ≠ 0) :
    (auraMaxTicks s dc : Rat) * dotFactor s dc true =
      (durationMsOf dc : Rat) / 15000 := by
  rw [dotFactor_nonchanneled h dc ht]
  have ht' : (auraMaxTicks s dc : Rat) ≠ 0 := by
    exact_mod_cast ht
  field_simp

/-- A non-channeled DoT factor over a duration in
`[0, 15000]` with at least one tick lies in `[0, 1]`. -/
theorem dotFactor_bounds_nonchanneled {s : CoeffSpell}
    (h : isChanneled s = false) {dc : Option Int}
    (h1 : 0 ≤ durationMsOf dc)
    (h2 : durationMsOf dc ≤ 15000)
    (ht : auraMaxTicks s dc ≠ 0) :
    0 ≤ dotFactor s dc true ∧ dotFactor s dc true ≤ 1 := by
  rw [dotFactor_nonchanneled h dc ht]
  have ht1 : (1 : Rat) ≤ (auraMaxTicks s dc : Rat) := by
    have : 1 ≤ auraMaxTicks s dc := by omega
    exact_mod_cast this
  have hd : (0 : Rat) ≤ (durationMsOf dc : Rat) / 15000 :=
    div_nonneg (by exact_mod_cast h1) (by norm_num)
  have hd1 : (durationMsOf dc : Rat) / 15000 ≤ 1 := by
    rw [div_le_one (by norm_num)]
    exact_mod_cast h2
  constructor
  · positivity
  · calc (durationMsOf dc : Rat) / 15000 /
          (auraMaxTicks s dc : Rat)
        ≤ (durationMsOf dc : Rat) / 15000 / 1 :=
          div_le_div_of_nonneg_left hd (by norm_num) ht1
      _ ≤ 1 := by linarith

/-- P-COE-12: the default coefficient is
`castTimeForBonus / 3500 * dotFactor` by definition. -/
theorem defaultCoefficient_eq (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int)
    (dot : Bool) :
    defaultCoefficient s row dc dot =
      (castTimeForBonus s row dc dot : Rat) / 3500 *
        dotFactor s dc dot := rfl

/-- For a direct spell the default coefficient is the
plain cast ratio. -/
theorem defaultCoefficient_direct (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int) :
    defaultCoefficient s row dc false =
      (castTimeForBonus s row dc false : Rat) / 3500 := by
  rw [defaultCoefficient_eq, dotFactor_of_not_dot]
  ring

/-- Coefficient bounds for direct spells: the default
coefficient lies in `[0, 2]` (the 7000 bound over 3500). -/
theorem defaultCoefficient_direct_bounds (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int) :
    0 ≤ defaultCoefficient s row dc false ∧
      defaultCoefficient s row dc false ≤ 2 := by
  rw [defaultCoefficient_direct]
  have h := castTimeForBonus_le_7000 s row dc false
  constructor
  · positivity
  · rw [div_le_iff₀ (by norm_num : (0 : Rat) < 3500)]
    have h2 : ((castTimeForBonus s row dc false : Nat) : Rat) ≤
        7000 := by exact_mod_cast h
    linarith

/-- Coefficient bound whenever the DoT factor is a
genuine share: the default coefficient is in `[0, 2]`. -/
theorem defaultCoefficient_bounds_of_dotFactor
    (s : CoeffSpell) (row : Option CastTimeRow)
    (dc : Option Int) (dot : Bool)
    (h1 : 0 ≤ dotFactor s dc dot)
    (h2 : dotFactor s dc dot ≤ 1) :
    0 ≤ defaultCoefficient s row dc dot ∧
      defaultCoefficient s row dc dot ≤ 2 := by
  rw [defaultCoefficient_eq]
  have h := castTimeForBonus_le_7000 s row dc dot
  have hc : (0 : Rat) ≤
      (castTimeForBonus s row dc dot : Rat) / 3500 := by
    positivity
  have hc2 : (castTimeForBonus s row dc dot : Rat) / 3500 ≤
      2 := by
    rw [div_le_iff₀ (by norm_num : (0 : Rat) < 3500)]
    have h3 : ((castTimeForBonus s row dc dot : Nat) : Rat) ≤
        7000 := by exact_mod_cast h
    linarith
  constructor
  · positivity
  · calc (castTimeForBonus s row dc dot : Rat) / 3500 *
          dotFactor s dc dot
        ≤ (castTimeForBonus s row dc dot : Rat) / 3500 * 1 :=
          mul_le_mul_of_nonneg_left h2 hc
      _ ≤ 2 := by linarith

/-- Coefficient boundary pins: instant `3/7`, saturated
2, and the 3000 ms mainline `6/7`. -/
theorem defaultCoefficient_boundary_pins :
    defaultCoefficient spellPlain (some ⟨0, 0, 0⟩)
        (some 0) false = 3 / 7 ∧
      defaultCoefficient spellPlain (some ⟨10000, 0, 0⟩)
          (some 0) false = 2 ∧
        defaultCoefficient spellPlain (some ⟨3000, 0, 0⟩)
          (some 0) false = 6 / 7 := by
  coe_eval

/-- DoT and combined coefficient pins: the 15-second DoT
at 5 ticks shares `1/5` per tick; the combined spell's
arms print `9/70` (direct) and `7/50` (per tick). -/
theorem defaultCoefficient_dot_pins :
    defaultCoefficient dotSpell (some ⟨2000, 0, 0⟩)
        (some 15000) true = 1 / 5 ∧
      defaultCoefficient combinedSpell (some ⟨0, 0, 0⟩)
          (some 15000) false = 9 / 70 ∧
        defaultCoefficient combinedSpell (some ⟨0, 0, 0⟩)
          (some 15000) true = 7 / 50 := by
  coe_eval

/-- Channeled coefficient pins: a direct channel at the
ceiling reaches 2; a channeled DoT at 8 ticks pays the
duration-free `2 / 8 = 1/4` per tick. -/
theorem defaultCoefficient_channeled_pins :
    defaultCoefficient { spellPlain with attributesEx := 4 }
        (some ⟨3000, 0, 0⟩) (some 8000) false = 2 ∧
      defaultCoefficient
          { dotSpell with attributesEx := 4, effects :=
            [{ eff effectApplyAura auraPeriodicDamage with
               amplitude := 1000 }] }
          (some ⟨3000, 0, 0⟩) (some 8000) true = 1 / 4 := by
  coe_eval

/-- Per-tick split sum at the coefficient level: ticks
times the default coefficient restores the unsplit
`cast / 3500 * duration / 15000` product. -/
theorem ticks_mul_defaultCoefficient {s : CoeffSpell}
    (h : isChanneled s = false)
    (row : Option CastTimeRow) {dc : Option Int}
    (ht : auraMaxTicks s dc ≠ 0) :
    (auraMaxTicks s dc : Rat) *
        defaultCoefficient s row dc true =
      (castTimeForBonus s row dc true : Rat) / 3500 *
        ((durationMsOf dc : Rat) / 15000) := by
  rw [defaultCoefficient_eq]
  have hdf := ticks_mul_dotFactor_nonchanneled h dc ht
  have htr : ((auraMaxTicks s dc : Rat)) ≠ 0 := by
    have : (0 : Rat) < (auraMaxTicks s dc : Rat) := by
      have h1 : 1 ≤ auraMaxTicks s dc := by omega
      have h2 : (1 : Rat) ≤ (auraMaxTicks s dc : Rat) := by
        exact_mod_cast h1
      linarith
    positivity
  calc (auraMaxTicks s dc : Rat) *
        ((castTimeForBonus s row dc true : Rat) / 3500 *
          dotFactor s dc true)
      = (castTimeForBonus s row dc true : Rat) / 3500 *
          ((auraMaxTicks s dc : Rat) * dotFactor s dc true) := by
        ring
    _ = (castTimeForBonus s row dc true : Rat) / 3500 *
          ((durationMsOf dc : Rat) / 15000) := by rw [hdf]

/-- The per-tick shares of the 15-second DoT pin sum to
their total: 5 ticks at `1/5` make the full 3500-base
coefficient 1. -/
theorem ticks_mul_defaultCoefficient_pin :
    5 * defaultCoefficient dotSpell (some ⟨2000, 0, 0⟩)
      (some 15000) true = 1 := by
  coe_eval

/-- P-COE-14: level 0 and levels above 20 take no
penalty. -/
theorem levelPenalty_eq_one_of {l : Nat}
    (h : l = 0 ∨ 20 < l) : levelPenalty l = 1 := by
  unfold levelPenalty
  rw [ite_eq_left]
  simp [h]

/-- P-COE-14: the formula arm on levels 1..20. -/
theorem levelPenalty_formula {l : Nat} (h1 : 0 < l)
    (h2 : l ≤ 20) :
    levelPenalty l = 1 - (20 - (l : Rat)) * (3 / 80 : Rat) := by
  unfold levelPenalty
  rw [ite_eq_right]
  simp [show ¬ (l = 0) by omega, show ¬ (20 < l) by omega]

/-- Level penalty pins across both edges, including the
level-20 formula value 1 and the level-0 discontinuity
(level 0 pays no penalty where level 1 pays the most). -/
theorem levelPenalty_pins :
    levelPenalty 0 = 1 ∧ levelPenalty 1 = 23 / 80 ∧
      levelPenalty 10 = 5 / 8 ∧ levelPenalty 20 = 1 ∧
        levelPenalty 21 = 1 ∧ levelPenalty 60 = 1 := by
  coe_eval

/-- P-COE-14 bounds: the penalty lies in `[23/80, 1]` at
every level. -/
theorem levelPenalty_bounds (l : Nat) :
    23 / 80 ≤ levelPenalty l ∧ levelPenalty l ≤ 1 := by
  unfold levelPenalty
  split_ifs
  · constructor <;> norm_num
  · have hN : 1 ≤ l ∧ l ≤ 20 := by
      have hh : ¬ (l == 0 || 20 < l) = true := by assumption
      simp at hh
      omega
    have h1 : (l : Rat) ≤ 20 := by exact_mod_cast hN.2
    have h2 : (1 : Rat) ≤ (l : Rat) := by exact_mod_cast hN.1
    constructor <;> linarith

/-- P-COE-14: the penalty is 1 exactly at level 0 and
from level 20 up. -/
theorem levelPenalty_eq_one_iff {l : Nat} :
    levelPenalty l = 1 ↔ l = 0 ∨ 20 ≤ l := by
  constructor
  · intro h
    by_contra hc
    have h1 : 0 < l := by
      by_contra hz; exact hc (Or.inl (by omega))
    have h2 : l ≤ 19 := by
      by_contra hz; exact hc (Or.inr (by omega))
    have hf := levelPenalty_formula h1 (by omega)
    have hl : (1 : Rat) ≤ (l : Rat) := by exact_mod_cast h1
    have hl2 : (l : Rat) ≤ 19 := by exact_mod_cast h2
    rw [hf] at h
    linarith
  · intro h
    rcases h with rfl | hge
    · exact levelPenalty_eq_one_of (Or.inl rfl)
    · rcases lt_or_eq_of_le hge with hgt | rfl
      · exact levelPenalty_eq_one_of (Or.inr hgt)
      · rw [levelPenalty_formula (by norm_num) (by norm_num)]
        norm_num

/-- P-COE-14 monotonicity from level 1 on: a higher-level
spell never pays more of the level penalty (level 0 is
the pinned exception above). -/
theorem levelPenalty_mono_from_one {a b : Nat}
    (ha : 1 ≤ a) (h : a ≤ b) :
    levelPenalty a ≤ levelPenalty b := by
  by_cases hb20 : 20 ≤ b
  · rw [levelPenalty_eq_one_iff.mpr (Or.inr hb20)]
    exact (levelPenalty_bounds a).2
  · have ha20 : a ≤ 20 := by omega
    have hb20' : b ≤ 20 := by omega
    rw [levelPenalty_formula ha ha20,
      levelPenalty_formula (by omega : 0 < b) hb20']
    have hle : (a : Rat) ≤ (b : Rat) := by exact_mod_cast h
    linarith

/-- Adjacent levels 1 and 2 pin the strict step inside
the formula band. -/
theorem levelPenalty_step_pin :
    levelPenalty 1 < levelPenalty 2 ∧
      levelPenalty 2 = 13 / 40 := by
  coe_eval

/-! ## Custom dispatch and spell bonus with coefficients
(P-COE-15..20) -/

/-- P-COE-20: chain scaling at the first target is the
identity (targets 0 and 1 both leave the coefficient). -/
theorem chainScale_first (c m : Rat) :
    chainScale c m 0 = c ∧ chainScale c m 1 = c := by
  simp [chainScale]

/-- P-COE-20: each further target multiplies once more. -/
theorem chainScale_succ (c m : Rat) (n : Nat) :
    chainScale c m (n + 1) = c * m ^ n := by
  simp [chainScale]

/-- P-COE-20: with a multiplier in `[0, 1]` the chain
scale only decays a non-negative coefficient. -/
theorem chainScale_le {c m : Rat} (hc : 0 ≤ c)
    (h0 : 0 ≤ m) (h1 : m ≤ 1) (n : Nat) :
    chainScale c m n ≤ c := by
  unfold chainScale
  calc c * m ^ (n - 1) ≤ c * 1 :=
        mul_le_mul_of_nonneg_left
          (pow_le_one₀ h0 h1) hc
    _ = c := mul_one c

/-- P-COE-20: the chain scale of a non-negative
coefficient by a non-negative multiplier stays
non-negative. -/
theorem chainScale_nonneg {c m : Rat} (hc : 0 ≤ c)
    (hm : 0 ≤ m) (n : Nat) : 0 ≤ chainScale c m n := by
  unfold chainScale; positivity

/-- P-COE-20: a zero multiplier past the first target
zeroes the chain bonus. -/
theorem chainScale_zero_mult (c : Rat) {n : Nat}
    (h : 2 ≤ n) : chainScale c 0 n = 0 := by
  unfold chainScale
  have : (0 : Rat) ^ (n - 1) = 0 :=
    zero_pow (by omega : n - 1 ≠ 0)
  rw [this]; ring

/-- EXC-COE-2 (Seal of Righteousness absent; named, not
closed): the C++ gate spell shape, pinned both ways. -/
theorem excCoe2_sealOfRighteousnessGate_pins :
    sealOfRighteousnessGate
        { spellPlain with
          spellFamilyName := familyPaladin
          spellFamilyFlags := sealOfRighteousnessMask
          spellIconId := 25 } = true ∧
      sealOfRighteousnessGate
          { spellPlain with
            spellFamilyName := familyPaladin
            spellFamilyFlags := sealOfRighteousnessMask
            spellIconId := 26 } = false ∧
        sealOfRighteousnessGate spellPlain = false := by
  coe_eval

/-- EXC-COE-2 (named, not closed): the unapplied C++
contrast coefficient is one of its two values, two-handed
above one-handed. -/
theorem excCoe2_coeff_values (w : Option Bool) :
    excCoe2SealOfRighteousnessCoeff w = 1 / 10 ∨
      excCoe2SealOfRighteousnessCoeff w = 1 / 8 := by
  cases w with
  | none => exact Or.inl (by coe_eval)
  | some b => cases b with
    | false => exact Or.inr (by coe_eval)
    | true => exact Or.inl (by coe_eval)

/-- P-COE-19: Seal of Command replaces the coefficient
outright, Done and Taken at their own constants, whatever
coefficient is passed in. -/
theorem customCoefficient_soc {s : CoeffSpell}
    (hfam : s.spellFamilyName = familyPaladin)
    (hid : s.id = sealOfCommandId) (coeff : Rat)
    (targets : Nat) (mult : Option Rat) :
    customCoefficient s coeff true targets mult = 1 / 5 ∧
      customCoefficient s coeff false targets mult = 29 / 100 := by
  constructor <;> simp [customCoefficient, hfam, hid]

/-- P-COE-20: the shaman chain arm scales by the chain
multiplier past the first target. -/
theorem customCoefficient_chain {s : CoeffSpell}
    (hfam : s.spellFamilyName = familyShaman)
    (hflag : bitTest s.spellFamilyFlags chainFamilyMask = true)
    {targets : Nat} (ht : 1 < targets) (coeff : Rat)
    (donePart : Bool) (mult : Option Rat) :
    customCoefficient s coeff donePart targets mult =
      chainScale coeff
        (mult.getD (effectAt s 0).dmgMultiplier) targets := by
  unfold customCoefficient
  split_ifs <;> simp_all [familyPaladin, familyShaman]

/-- P-COE-20: without a supplied multiplier the chain arm
reads effect slot 0's `DmgMultiplier` (the index-0
quirk), pinned. -/
theorem customCoefficient_chain_slot0_pin :
    customCoefficient
      { spellPlain with
        spellFamilyName := familyShaman
        spellFamilyFlags := chainFamilyMask
        effects := [{ eff effectSchoolDamage 0 with
          dmgMultiplier := 3 / 4 },
          { eff effectHeal 0 with dmgMultiplier := 1 / 9 }] }
        1 true 2 none = 3 / 4 := by
  coe_eval

/-- Outside both custom arms the coefficient passes
through. -/
theorem customCoefficient_passthrough {s : CoeffSpell}
    (hsoc : ¬ (s.spellFamilyName = familyPaladin ∧
      s.id = sealOfCommandId))
    (targets : Nat)
    (hchain : ¬ ((s.spellFamilyName = familyShaman ∧
      bitTest s.spellFamilyFlags chainFamilyMask = true) ∧
        1 < targets)) (coeff : Rat) (donePart : Bool)
    (mult : Option Rat) :
    customCoefficient s coeff donePart targets mult = coeff := by
  have hn1 : ¬ (s.spellFamilyName == familyPaladin &&
      s.id == sealOfCommandId) = true := by
    intro hc
    apply hsoc
    simp only [Bool.and_eq_true, beq_iff_eq] at hc
    exact hc
  have hn2 : ¬ (s.spellFamilyName == familyShaman &&
      bitTest s.spellFamilyFlags chainFamilyMask &&
        decide (targets > 1)) = true := by
    intro hc
    apply hchain
    simp only [Bool.and_eq_true, beq_iff_eq,
      decide_eq_true_eq] at hc
    exact hc
  unfold customCoefficient
  rw [ite_eq_right hn1, ite_eq_right hn2]

/-- At one target only the seal arm can fire: a non-seal
spell passes through (the shape EXC-COE-3 exploits at the
wired caller). -/
theorem customCoefficient_targets_one {s : CoeffSpell}
    (h : s.spellFamilyName ≠ familyPaladin ∨
      s.id ≠ sealOfCommandId) (coeff : Rat)
    (donePart : Bool) (mult : Option Rat) :
    customCoefficient s coeff donePart 1 mult = coeff := by
  unfold customCoefficient
  split_ifs <;> simp_all

/-- EXC-COE-10 (paladin-to-shaman fallthrough absent;
named, not closed): a paladin spell that is not Seal of
Command never chain-scales, even with the chain mask and
targets past the first. -/
theorem excCoe10_paladin_no_chain (coeff : Rat) :
    customCoefficient
      { spellPlain with
        spellFamilyName := familyPaladin
        id := 999
        spellFamilyFlags := chainFamilyMask }
        coeff true 3 (some (1 / 2)) = coeff := by
  coe_eval

/-- EXC-COE-2 (named, not closed): a spell satisfying
the full Seal of Righteousness gate still falls through
the Rust dispatch with its incoming coefficient — the
contrast values at `excCoe2SealOfRighteousnessCoeff` are
never applied. -/
theorem excCoe2_sor_spell_passthrough (coeff : Rat) :
    customCoefficient
      { spellPlain with
        spellFamilyName := familyPaladin
        id := 999
        spellIconId := 25
        spellFamilyFlags := sealOfRighteousnessMask }
        coeff true 1 none = coeff := by
  coe_eval

/-- P-COE-16: a zero benefit returns the total
untouched. -/
theorem spellBonusWithCoeffs_benefit_zero (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (total : Rat) (dot donePart subj : Bool)
    (mods : ModSums) :
    spellBonusWithCoeffs s row dc eff total 0 dot
      donePart subj mods = total := by
  simp [spellBonusWithCoeffs]

/-- P-COE-15/17/18: with a non-negative template
coefficient, no custom arm, and zero spell-mods, the
bonus is `benefit * template` and the level penalty is
skipped. -/
theorem spellBonusWithCoeffs_template {s : CoeffSpell}
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (total benefit : Rat) (dot donePart
    subj : Bool) (hb : benefit ≠ 0)
    (ht : 0 ≤ (effectAt s eff).bonusCoefficient)
    (hcustom : customCoefficient s
        (effectAt s eff).bonusCoefficient donePart 1 none =
      (effectAt s eff).bonusCoefficient) :
    spellBonusWithCoeffs s row dc eff total benefit dot
        donePart subj ⟨0, 0⟩ =
      total + benefit * (effectAt s eff).bonusCoefficient := by
  simp [spellBonusWithCoeffs, hb, ht, hcustom,
    moddedValue_zero_mods]

/-- P-COE-12/14/18 via the combine: with a negative
template coefficient, no custom arm, and zero mods, the
bonus is `benefit * default * levelPenalty`. -/
theorem spellBonusWithCoeffs_default {s : CoeffSpell}
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (total benefit : Rat) (dot donePart
    subj : Bool) (hb : benefit ≠ 0)
    (ht : (effectAt s eff).bonusCoefficient < 0)
    (hcustom : customCoefficient s
        (defaultCoefficient s row dc dot) donePart 1 none =
      defaultCoefficient s row dc dot) :
    spellBonusWithCoeffs s row dc eff total benefit dot
        donePart subj ⟨0, 0⟩ =
      total + benefit * defaultCoefficient s row dc dot *
        levelPenalty s.spellLevel := by
  simp [spellBonusWithCoeffs, hb, hcustom,
    moddedValue_zero_mods, show ¬ (0 : Rat) ≤
      (effectAt s eff).bonusCoefficient by linarith]

/-- P-COE-15 boundary pins: template 0 counts as
non-negative and wins over the default (skipping the
level-10 penalty the default arm pays at the same
inputs). -/
theorem spellBonusWithCoeffs_template_boundary_pins :
    spellBonusWithCoeffs (withTemplate spellPlain 0)
        (some ⟨0, 0, 0⟩) (some 0) 0 10 140 false true true
        noMods = 10 ∧
      spellBonusWithCoeffs
          (withTemplate { spellPlain with spellLevel := 10 }
            (-1)) (some ⟨0, 0, 0⟩) (some 0) 0 10 140 false
          true true noMods = 95 / 2 := by
  coe_eval

/-- P-COE-17: the x100 sandwich — flat mods add after the
rescale (`+10` flat at coefficient 1/2 pays 60 on benefit
100), percent mods scale. -/
theorem spellBonusWithCoeffs_sandwich_pins :
    spellBonusWithCoeffs (withTemplate spellPlain (1 / 2))
        (some ⟨3000, 0, 0⟩) (some 0) 0 0 100 false true
        true ⟨10, 0⟩ = 60 ∧
      spellBonusWithCoeffs (withTemplate spellPlain (1 / 2))
          (some ⟨3000, 0, 0⟩) (some 0) 0 0 100 false true
          true ⟨0, 10⟩ = 55 := by
  coe_eval

/-- EXC-COE-8 CLOSED at the combine: with a
plain-creature mod subject the SPELL_BONUS_DAMAGE mods
are dropped wholesale — any two mod bundles agree. -/
theorem excCoe8_fixed_spellBonusWithCoeffs_creature
    (s : CoeffSpell) (row : Option CastTimeRow)
    (dc : Option Int) (eff : Nat) (total benefit : Rat)
    (dot donePart : Bool) (m1 m2 : ModSums) :
    spellBonusWithCoeffs s row dc eff total benefit dot
        donePart false m1 =
      spellBonusWithCoeffs s row dc eff total benefit dot
        donePart false m2 := by
  unfold spellBonusWithCoeffs
  simp only [modSubjectOfPlayer]
  rw [excCoe8_fixed_moddedValue_creature,
    excCoe8_fixed_moddedValue_creature]

/-- The ignore-caster-modifiers bit likewise makes the
sandwich mods irrelevant. -/
theorem spellBonusWithCoeffs_mods_irrelevant_of_ignores
    {s : CoeffSpell} (h : ignoresCasterModifiers s = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (total benefit : Rat)
    (dot donePart subj : Bool) (m1 m2 : ModSums) :
    spellBonusWithCoeffs s row dc eff total benefit dot
        donePart subj m1 =
      spellBonusWithCoeffs s row dc eff total benefit dot
        donePart subj m2 := by
  unfold spellBonusWithCoeffs
  simp only []
  rw [h, moddedValue_ignores, moddedValue_ignores]

/-- EXC-COE-3 (chain scaling dead at the wired caller;
named, not closed): through `spellBonusWithCoeffs` a
shaman chain spell's bonus is the unscaled value — the
dispatch only ever sees one target there. -/
theorem excCoe3_chain_dead_at_caller_pin :
    spellBonusWithCoeffs
        (withTemplate
          { spellPlain with
            spellFamilyName := familyShaman
            spellFamilyFlags := chainFamilyMask } (1 / 2))
          (some ⟨3000, 0, 0⟩) (some 0) 0 0 100 false true
          true noMods = 50 := by
  coe_eval

/-- P-COE-19 through the combine: Seal of Command's Done
coefficient replaces even a template coefficient. -/
theorem spellBonusWithCoeffs_soc_pin :
    spellBonusWithCoeffs
        (withTemplate
          { spellPlain with
            spellFamilyName := familyPaladin
            id := sealOfCommandId } (9 / 10))
          (some ⟨3000, 0, 0⟩) (some 0) 0 0 100 false true
          true noMods = 20 := by
  coe_eval

/-! ## Override folds, happiness, delegation
(P-COE-23 support, P-COE-24) -/

/-- An additive fold splits off its seed. -/
theorem foldlAdd_eq {α : Type} (g : α → Rat)
    (l : List α) (a : Rat) :
    l.foldl (fun acc x => acc + g x) a =
      a + l.foldl (fun acc x => acc + g x) 0 := by
  induction l generalizing a with
  | nil => simp
  | cons x rest ih =>
      change rest.foldl (fun acc x => acc + g x) (a + g x) =
        a + rest.foldl (fun acc x => acc + g x) (0 + g x)
      rw [ih (0 + g x), ih (a + g x)]
      ring

/-- A multiplicative fold splits off its seed. -/
theorem foldlMul_eq {α : Type} (g : α → Rat)
    (l : List α) (a : Rat) :
    l.foldl (fun acc x => acc * g x) a =
      a * l.foldl (fun acc x => acc * g x) 1 := by
  induction l generalizing a with
  | nil => simp
  | cons x rest ih =>
      change rest.foldl (fun acc x => acc * g x) (a * g x) =
        a * rest.foldl (fun acc x => acc * g x) (1 * g x)
      rw [ih (1 * g x), ih (a * g x)]
      ring

/-- Damage override terms: both flat scripts, the Idol
of the Moon ratio on both arms, the zero-tick divisor
skip, and an unknown script. -/
theorem overrideDamageTerm_pins :
    overrideDamageTerm 800 false 5 (4418, 30) = 30 ∧
      overrideDamageTerm 800 false 5 (4554, -20) = -20 ∧
        overrideDamageTerm 800 false 5 (4555, 100) = 100 ∧
          overrideDamageTerm 800 true 5 (4555, 100) = 160 ∧
            overrideDamageTerm 800 true 0 (4555, 100) = 0 ∧
              overrideDamageTerm 800 false 5 (9999, 100) = 0 := by
  coe_eval

/-- The damage override fold is 0 on no holders and adds
over appends in holder order. -/
theorem overrideDamageAdds_nil_append
    (l1 l2 : List (Nat × Int)) (damage : Rat) (dot : Bool)
    (ticks : Nat) :
    overrideDamageAdds [] damage dot ticks = 0 ∧
      overrideDamageAdds (l1 ++ l2) damage dot ticks =
        overrideDamageAdds l1 damage dot ticks +
          overrideDamageAdds l2 damage dot ticks := by
  constructor
  · rfl
  · unfold overrideDamageAdds
    rw [List.foldl_append,
      foldlAdd_eq (overrideDamageTerm damage dot ticks) l2
        (l1.foldl (fun acc m => acc +
          overrideDamageTerm damage dot ticks m) 0)]

/-- Healing override terms: 4415 quarters, 3736 flat. -/
theorem overrideHealTerm_pins :
    overrideHealTerm (4415, 8) = 2 ∧
      overrideHealTerm (3736, -12) = -12 ∧
        overrideHealTerm (9999, 7) = 0 := by
  coe_eval

/-- The healing override fold over appends. -/
theorem overrideHealAdds_append (l1 l2 : List (Nat × Int)) :
    overrideHealAdds (l1 ++ l2) =
      overrideHealAdds l1 + overrideHealAdds l2 := by
  unfold overrideHealAdds
  rw [List.foldl_append,
    foldlAdd_eq overrideHealTerm l2
      (l1.foldl (fun acc m => acc + overrideHealTerm m) 0)]

/-- Hunter happiness thresholds, exact at both edges:
666000 enters the `5/4` band, 333000 is still neutral. -/
theorem hunterPetHappinessFactor_thresholds :
    hunterPetHappinessFactor true 666000 = 5 / 4 ∧
      hunterPetHappinessFactor true 665999 = 1 ∧
        hunterPetHappinessFactor true 333000 = 1 ∧
          hunterPetHappinessFactor true 332999 = 3 / 4 ∧
            hunterPetHappinessFactor false 0 = 1 ∧
              hunterPetHappinessFactor false 1000000 = 1 := by
  coe_eval

/-- The happiness factor always lies in `[3/4, 5/4]`. -/
theorem hunterPetHappinessFactor_bounds (pet : Bool)
    (happiness : Nat) :
    3 / 4 ≤ hunterPetHappinessFactor pet happiness ∧
      hunterPetHappinessFactor pet happiness ≤ 5 / 4 := by
  unfold hunterPetHappinessFactor
  split_ifs <;> constructor <;> norm_num

/-- The happiness factor is monotone in happiness. -/
theorem hunterPetHappinessFactor_mono (pet : Bool)
    {x y : Nat} (h : x ≤ y) :
    hunterPetHappinessFactor pet x ≤
      hunterPetHappinessFactor pet y := by
  unfold hunterPetHappinessFactor
  split_ifs <;> first | (exfalso; omega) | norm_num

/-- P-COE-24: with a totem owner the bonus subject is
the owner. -/
theorem bonusSubject_some (o c : Nat) :
    bonusSubject (some o) c = o := rfl

/-- P-COE-24: without delegation the bonus subject is
the caster itself. -/
theorem bonusSubject_none (c : Nat) :
    bonusSubject none c = c := rfl

/-! ## The four combines and melee Taken
(P-COE-22/23/25) -/

/-- The trailing damage gate shape is non-negative. -/
theorem nonneg_ite_pos (x : Rat) :
    0 ≤ (if x > 0 then x else 0) := by
  split_ifs with h
  · linarith
  · norm_num

/-- The trailing healing gate shape is non-negative. -/
theorem nonneg_ite_neg (x : Rat) :
    0 ≤ (if x < 0 then 0 else x) := by
  split_ifs with h
  · norm_num
  · linarith

/-- P-COE-22: fixed damage returns damage at damage
Done. -/
theorem spellDamageBonusDone_of_fixed {s : CoeffSpell}
    (h : bitTest s.custom customFixedDamage = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : DamageDoneInputs) :
    spellDamageBonusDone s row dc eff inp = inp.damage := by
  simp [spellDamageBonusDone, h]

/-- P-COE-22: ignore-caster-modifiers returns damage at
damage Done. -/
theorem spellDamageBonusDone_of_ignores {s : CoeffSpell}
    (h : ignoresCasterModifiers s = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : DamageDoneInputs) :
    spellDamageBonusDone s row dc eff inp = inp.damage := by
  simp [spellDamageBonusDone, h]

/-- P-COE-22/23: an Ignite spell (mage family, flag bit
27) returns its damage — its modifiers are already
included, on both gate paths. -/
theorem spellDamageBonusDone_ignite {s : CoeffSpell}
    (hfam : s.spellFamilyName = familyMage)
    (hflag : bitTest s.spellFamilyFlags igniteFlagBit = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : DamageDoneInputs) :
    spellDamageBonusDone s row dc eff inp = inp.damage := by
  unfold spellDamageBonusDone
  by_cases hg : (bitTest s.custom customFixedDamage ||
      ignoresCasterModifiers s) = true
  · rw [ite_eq_left hg]
  · rw [ite_eq_right hg, ite_eq_left]
    simp [hfam, hflag]

/-- P-COE-23: off the gates, damage Done never returns a
negative value (the trailing `> 0` gate). -/
theorem spellDamageBonusDone_nonneg_of_ungated
    {s : CoeffSpell}
    (h1 : ¬ (bitTest s.custom customFixedDamage ||
      ignoresCasterModifiers s) = true)
    (h2 : ¬ (s.spellFamilyName == familyMage &&
      bitTest s.spellFamilyFlags igniteFlagBit) = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : DamageDoneInputs) :
    0 ≤ spellDamageBonusDone s row dc eff inp := by
  unfold spellDamageBonusDone
  rw [ite_eq_right h1, ite_eq_right h2]
  simp only []
  exact nonneg_ite_pos _

/-- Damage Done pins: the neutral combine (stack 2 over
flat 10), a school percent, the negative gate, stack 0
erasing the flat, and DoT mod selection (the DAMAGE mods
bundle is ignored on a DoT). -/
theorem spellDamageBonusDone_pins :
    spellDamageBonusDone spellPlain (some ⟨3000, 0, 0⟩)
        (some 0) 0 ddBase = 120 ∧
      spellDamageBonusDone spellPlain (some ⟨3000, 0, 0⟩)
          (some 0) 0 { ddBase with schoolPctDone := 3 / 2 } = 180 ∧
        spellDamageBonusDone spellPlain (some ⟨3000, 0, 0⟩)
            (some 0) 0 { ddBase with
              damage := 10
              doneCreatureFlat := -100
              stack := 1 } = 0 ∧
          spellDamageBonusDone spellPlain (some ⟨3000, 0, 0⟩)
              (some 0) 0 { ddBase with stack := 0 } = 100 ∧
            spellDamageBonusDone spellPlain (some ⟨3000, 0, 0⟩)
                (some 0) 0 { ddBase with
                  dot := true
                  damageMods := ⟨999, 0⟩ } = 120 := by
  coe_eval

/-- P-COE-22: the ex4 gate returns damage at damage
Taken (EXC-COE-9 in the input mask; named at
`CoeffCore.schoolMask`, not closed). -/
theorem spellDamageBonusTaken_of_ex4 {s : CoeffSpell}
    (h : bitTest s.attributesEx4 attrEx4IgnoreTaken = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : DamageTakenInputs) :
    spellDamageBonusTaken s row dc eff inp = inp.damage := by
  simp [spellDamageBonusTaken, h]

/-- P-COE-23: off the ex4 gate, damage Taken never
returns a negative value. -/
theorem spellDamageBonusTaken_nonneg_of_ungated
    {s : CoeffSpell}
    (h : ¬ (bitTest s.attributesEx4
      attrEx4IgnoreTaken) = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : DamageTakenInputs) :
    0 ≤ spellDamageBonusTaken s row dc eff inp := by
  unfold spellDamageBonusTaken
  rw [ite_eq_right h]
  simp only []
  exact nonneg_ite_pos _

/-- P-COE-23 dampen clamp bound: off the gate, with a
neutral percent product the Taken result keeps at least
half the damage — the flat arm can never subtract more
than `damage / 2`. -/
theorem spellDamageBonusTaken_ge_half {s : CoeffSpell}
    {inp : DamageTakenInputs}
    (h : ¬ (bitTest s.attributesEx4
      attrEx4IgnoreTaken) = true)
    (hm : inp.takenTotalMod = 1) (hd : 0 ≤ inp.damage)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) :
    inp.damage / 2 ≤
      spellDamageBonusTaken s row dc eff inp := by
  unfold spellDamageBonusTaken
  rw [ite_eq_right h, hm]
  simp only []
  set F := spellBonusWithCoeffs s row dc eff 0
    (↑inp.takenFlatSum) inp.dot false inp.victimIsPlayer
    inp.bonusDamageMods * ↑inp.stack with hFdef
  have hflat : -(inp.damage / 2) ≤
      (if F < 0 && -F > inp.damage / 2
        then -(inp.damage / 2) else F) := by
    by_cases hc : (F < 0 && -F > inp.damage / 2) = true
    · rw [ite_eq_left hc]
    · rw [ite_eq_right hc]
      by_contra hlt
      apply hc
      simp only [Bool.and_eq_true, decide_eq_true_eq]
      constructor <;> linarith
  by_cases ho : (inp.damage +
      (if F < 0 && -F > inp.damage / 2
        then -(inp.damage / 2) else F)) * 1 > 0
  · rw [ite_eq_left ho]; linarith
  · rw [ite_eq_right ho]; linarith

/-- Damage Taken pins: the dampen clamp at exactly half
(flat -300 against damage 100 keeps 50) and the unclamped
stack scaling. -/
theorem spellDamageBonusTaken_pins :
    spellDamageBonusTaken (withTemplate spellPlain 1)
        (some ⟨3000, 0, 0⟩) (some 0) 0
        { dtBase with takenFlatSum := -300 } = 50 ∧
      spellDamageBonusTaken (withTemplate spellPlain 1)
          (some ⟨3000, 0, 0⟩) (some 0) 0
          { dtBase with takenFlatSum := -15, stack := 2 } = 70 ∧
        spellDamageBonusTaken (withTemplate spellPlain 1)
            (some ⟨3000, 0, 0⟩) (some 0) 0
            { dtBase with takenFlatSum := -50 } = 50 := by
  coe_eval

/-- P-COE-25: the ex4 gate and both seal exceptions
return damage at melee Taken. -/
theorem meleeDamageBonusTaken_gates {s : CoeffSpell}
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : MeleeTakenInputs) :
    (bitTest s.attributesEx4 attrEx4IgnoreTaken = true →
      meleeDamageBonusTaken s row dc eff inp = inp.damage) ∧
    (s.id = sealOfCommandId →
      meleeDamageBonusTaken s row dc eff inp = inp.damage) ∧
    ((s.spellFamilyName = familyPaladin ∧
        s.dmgClass = dmgClassMelee) →
      meleeDamageBonusTaken s row dc eff inp = inp.damage) := by
  refine ⟨fun h => ?_, fun h => ?_, fun h => ?_⟩
  · simp [meleeDamageBonusTaken, h]
  · unfold meleeDamageBonusTaken
    by_cases hg : (bitTest s.attributesEx4
        attrEx4IgnoreTaken) = true
    · rw [ite_eq_left hg]
    · rw [ite_eq_right hg, ite_eq_left]
      simp [h]
  · unfold meleeDamageBonusTaken
    by_cases hg : (bitTest s.attributesEx4
        attrEx4IgnoreTaken) = true
    · rw [ite_eq_left hg]
    · rw [ite_eq_right hg, ite_eq_left]
      simp [h]

/-- P-COE-25: melee Taken has NO dampen clamp — the same
flat -300 that keeps 50 on the magic arm zeroes out here
through the bare `> 0` gate (weapon-based unscaled flat
on the heal-effect spell). -/
theorem meleeDamageBonusTaken_no_clamp_contrast :
    meleeDamageBonusTaken
        { spellPlain with
          effects := [eff effectHeal 0]
          dmgClass := dmgClassMelee }
        (some ⟨3000, 0, 0⟩) (some 0) 0
        { mtBase with schoolFlat := -300, meleeFlat := 0 } = 0 ∧
      spellDamageBonusTaken (withTemplate spellPlain 1)
          (some ⟨3000, 0, 0⟩) (some 0) 0
          { dtBase with takenFlatSum := -300 } = 50 := by
  coe_eval

/-- Melee Taken pins: weapon-based spells keep the flat
unscaled (100 + 10 + 5), a school-damage spell scales it,
and the ranged class selects the ranged sums. -/
theorem meleeDamageBonusTaken_pins :
    meleeDamageBonusTaken
        { spellPlain with
          effects := [eff effectHeal 0]
          dmgClass := dmgClassMelee }
        (some ⟨3000, 0, 0⟩) (some 0) 0 mtBase = 115 ∧
      meleeDamageBonusTaken
          (withTemplate { spellPlain with
            dmgClass := dmgClassMelee } (1 / 2))
          (some ⟨3000, 0, 0⟩) (some 0) 0 mtBase = 215 / 2 ∧
        meleeDamageBonusTaken
            { spellPlain with
              effects := [eff effectHeal 0]
              dmgClass := dmgClassRanged }
            (some ⟨3000, 0, 0⟩) (some 0) 0
            { mtBase with rangedFlat := 20 } = 125 := by
  coe_eval

/-- P-COE-25: off its gates, melee Taken never returns a
negative value. -/
theorem meleeDamageBonusTaken_nonneg_of_ungated
    {s : CoeffSpell}
    (h1 : ¬ (bitTest s.attributesEx4
      attrEx4IgnoreTaken) = true)
    (h2 : ¬ (s.id == sealOfCommandId ||
      (s.spellFamilyName == familyPaladin &&
        s.dmgClass == dmgClassMelee)) = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : MeleeTakenInputs) :
    0 ≤ meleeDamageBonusTaken s row dc eff inp := by
  unfold meleeDamageBonusTaken
  rw [ite_eq_right h1, ite_eq_right h2]
  simp only []
  exact nonneg_ite_pos _

/-- P-COE-22: the healing Done gate shape — a gated
spell returns the heal floored at 0, unlike the damage
gates (a negative heal stays negative on a damage gate,
zero here). -/
theorem spellHealingBonusDone_gate_shape {s : CoeffSpell}
    (hg : ((s.dmgClass == dmgClassNone &&
        bitTest s.attributes attrPassive) ||
      bitTest s.custom customFixedDamage ||
        ignoresCasterModifiers s) = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : HealDoneInputs) :
    spellHealingBonusDone s row dc eff inp =
      if inp.heal < 0 then 0 else inp.heal := by
  unfold spellHealingBonusDone
  simp only []
  rw [ite_eq_left hg]

/-- Healing Done is non-negative on every path (the gate
floors and the combine gates agree). -/
theorem spellHealingBonusDone_nonneg (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : HealDoneInputs) :
    0 ≤ spellHealingBonusDone s row dc eff inp := by
  unfold spellHealingBonusDone
  simp only []
  split_ifs <;> linarith

/-- Healing Done pins: the quartered override add, the
gate flooring a negative heal, and both spell-mod
selections paying flat +10. -/
theorem spellHealingBonusDone_pins :
    spellHealingBonusDone spellPlain (some ⟨3000, 0, 0⟩)
        (some 0) 0 { hdBase with overrideMods := [(4415, 8)] } = 102 ∧
      spellHealingBonusDone
          { spellPlain with
            dmgClass := dmgClassNone
            attributes := attrPassive }
          (some ⟨3000, 0, 0⟩) (some 0) 0
          { hdBase with heal := -5 } = 0 ∧
        spellHealingBonusDone spellPlain (some ⟨3000, 0, 0⟩)
            (some 0) 0 { hdBase with damageMods := ⟨10, 0⟩ } = 110 ∧
          spellHealingBonusDone spellPlain (some ⟨3000, 0, 0⟩)
              (some 0) 0 { hdBase with
                dot := true
                damageMods := ⟨999, 0⟩
                dotMods := ⟨10, 0⟩ } = 110 := by
  coe_eval

/-- The healing-percent extrema factor: neutral, min
only, max only, and both. -/
theorem healingPctFactor_pins :
    healingPctFactor 0 0 = 1 ∧
      healingPctFactor (-50) 0 = 1 / 2 ∧
        healingPctFactor 0 25 = 5 / 4 ∧
          healingPctFactor (-50) 25 = 5 / 8 := by
  coe_eval

/-- The healing-percent factor with a nonzero minimum
only. -/
theorem healingPctFactor_min_only {v : Int} (h : v ≠ 0) :
    healingPctFactor v 0 = (100 + (v : Rat)) / 100 := by
  unfold healingPctFactor
  simp [h]

/-- The Healing Way product: empty is 1, each amount
contributes its own percent factor. -/
theorem healingWayFactor_pins :
    healingWayFactor [] = 1 ∧ healingWayFactor [100] = 2 ∧
      healingWayFactor [100, 100] = 4 ∧
        healingWayFactor [-50] = 1 / 2 := by
  coe_eval

/-- Healing Way factors multiply over appends. -/
theorem healingWayFactor_append (l1 l2 : List Int) :
    healingWayFactor (l1 ++ l2) =
      healingWayFactor l1 * healingWayFactor l2 := by
  unfold healingWayFactor
  rw [List.foldl_append,
    foldlMul_eq (fun (a : Int) => ((a : Rat) + 100) / 100) l2
      (l1.foldl (fun acc (a : Int) =>
        acc * (((a : Rat) + 100) / 100)) 1)]

/-- Blessing of Light adds: the Holy Light bit pays
index 0, the Flash bit pays index 1, a non-paladin spell
pays nothing (U-COE-5 mask literals stand as modeled). -/
theorem blessingOfLightAdds_pins :
    blessingOfLightAdds
        { spellPlain with
          spellFamilyName := familyPaladin
          spellFamilyFlags := 0x80000000 }
        [(0, 40), (1, 50)] = 40 ∧
      blessingOfLightAdds
          { spellPlain with
            spellFamilyName := familyPaladin
            spellFamilyFlags := 0x2000 }
          [(0, 40), (1, 50)] = 50 ∧
        blessingOfLightAdds spellPlain [(0, 40)] = 0 := by
  coe_eval

/-- Blessing of Light adds vanish off the paladin gate. -/
theorem blessingOfLightAdds_of_not_paladin
    {s : CoeffSpell} (h : s.spellFamilyName ≠ familyPaladin)
    (dummies : List (Nat × Int)) :
    blessingOfLightAdds s dummies = 0 := by
  unfold blessingOfLightAdds
  rw [ite_eq_right]
  simp [h]

/-- P-COE-23: a NONE-class spell returns `heal * factor`
floored at 0 at healing Taken — before Healing Way and
Blessing of Light can add anything (both are set up in
the pin and ignored). -/
theorem spellHealingBonusTaken_none_pin :
    spellHealingBonusTaken
        { spellPlain with
          dmgClass := dmgClassNone
          spellFamilyName := familyPaladin
          spellFamilyFlags := 0x80000000 }
        (some ⟨3000, 0, 0⟩) (some 0) 0
        { htBase with
          healingPctMin := -50
          healingPctMax := 25
          blessingDummies := [(0, 40)] } = 125 / 2 := by
  coe_eval

/-- The NONE-class early return, in general. -/
theorem spellHealingBonusTaken_none_eq {s : CoeffSpell}
    (h : s.dmgClass = dmgClassNone)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : HealTakenInputs) :
    spellHealingBonusTaken s row dc eff inp =
      if inp.heal *
          healingPctFactor inp.healingPctMin
            inp.healingPctMax < 0 then 0
      else inp.heal *
        healingPctFactor inp.healingPctMin
          inp.healingPctMax := by
  unfold spellHealingBonusTaken
  simp only []
  rw [ite_eq_left]
  simp [h]

/-- Healing Taken is non-negative on every path. -/
theorem spellHealingBonusTaken_nonneg (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : HealTakenInputs) :
    0 ≤ spellHealingBonusTaken s row dc eff inp := by
  unfold spellHealingBonusTaken
  simp only []
  split_ifs <;> linarith

/-- Healing Taken pins: the plain combine, the Healing
Way doubling on a shaman bit spell, and the Blessing of
Light flat through the coefficient. -/
theorem spellHealingBonusTaken_pins :
    spellHealingBonusTaken (withTemplate spellPlain 1)
        (some ⟨3000, 0, 0⟩) (some 0) 0 htBase = 110 ∧
      spellHealingBonusTaken
          (withTemplate { spellPlain with
            spellFamilyName := familyShaman
            spellFamilyFlags := 0x40 } 1)
          (some ⟨3000, 0, 0⟩) (some 0) 0
          { htBase with healingWayAmounts := [100] } = 220 ∧
        spellHealingBonusTaken
            (withTemplate { spellPlain with
              spellFamilyName := familyPaladin
              spellFamilyFlags := 0x80000000 } 1)
            (some ⟨3000, 0, 0⟩) (some 0) 0
            { htBase with
              takenFlatSum := 0
              blessingDummies := [(0, 40), (1, 50)] } = 140 := by
  coe_eval

/-! ## Bonus routing (P-COE-35) -/

/-- P-COE-35: direct routing forces `dot = false` and
`stack = 1` on both arms and feeds Done into Taken. -/
theorem directDamageBonus_eq (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (d : DamageDoneInputs)
    (t : DamageTakenInputs) :
    directDamageBonus s row dc eff d t =
      spellDamageBonusTaken s row dc eff
        { t with
          damage := spellDamageBonusDone s row dc eff
            { d with dot := false, stack := 1 },
          dot := false, stack := 1 } := rfl

/-- Direct routing pin: the bundles' own `dot`/`stack`
(5 and true) are overridden — Done 110, doubled by the
Taken percent to 220. -/
theorem directDamageBonus_pin :
    directDamageBonus spellPlain (some ⟨3000, 0, 0⟩)
        (some 0) 0 { ddBase with dot := true, stack := 5 }
        { dtBase with takenTotalMod := 2 } = 220 := by
  coe_eval

/-- P-COE-35: the damage snapshot forces the periodic
shape on Done. -/
theorem applySnapshotDamageDone_eq (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : DamageDoneInputs) :
    applySnapshotDamageDone s row dc eff inp =
      spellDamageBonusDone s row dc eff
        { inp with dot := true, stack := 1 } := rfl

/-- P-COE-35: the heal snapshot forces the periodic
shape on healing Done. -/
theorem applySnapshotHealingDone_eq (s : CoeffSpell)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (inp : HealDoneInputs) :
    applySnapshotHealingDone s row dc eff inp =
      spellHealingBonusDone s row dc eff
        { inp with dot := true, stack := 1 } := rfl

/-- Snapshot pins: stack forced to 1 (110 and the
quartered override 102). -/
theorem applySnapshot_pins :
    applySnapshotDamageDone spellPlain (some ⟨3000, 0, 0⟩)
        (some 0) 0 ddBase = 110 ∧
      applySnapshotHealingDone spellPlain
          (some ⟨3000, 0, 0⟩) (some 0) 0
          { hdBase with overrideMods := [(4415, 8)] } = 102 := by
  coe_eval

/-- P-COE-35: melee-class spells snapshot nothing,
whatever the aura. -/
theorem snapshotRoute_melee {c a : Nat}
    (h : isMeleeDamageClass c = true) :
    snapshotRoute c a = SnapshotRoute.none := by
  simp [snapshotRoute, h]

/-- P-COE-35: the three damage snapshot auras. -/
theorem snapshotRoute_damage {c a : Nat}
    (hc : isMeleeDamageClass c = false)
    (ha : a = auraPeriodicDamage ∨ a = auraPeriodicLeech ∨
      a = auraPeriodicHealthFunnel) :
    snapshotRoute c a = SnapshotRoute.damage := by
  rcases ha with rfl | rfl | rfl <;>
    simp [snapshotRoute, hc]

/-- P-COE-35: periodic heal snapshots healing. -/
theorem snapshotRoute_heal {c : Nat}
    (hc : isMeleeDamageClass c = false) :
    snapshotRoute c auraPeriodicHeal = SnapshotRoute.heal := by
  simp [snapshotRoute, hc, auraPeriodicHeal,
    auraPeriodicDamage, auraPeriodicLeech,
    auraPeriodicHealthFunnel]

/-- P-COE-35: any other aura snapshots nothing. -/
theorem snapshotRoute_other {c a : Nat}
    (hc : isMeleeDamageClass c = false)
    (h1 : a ≠ auraPeriodicDamage) (h2 : a ≠ auraPeriodicLeech)
    (h3 : a ≠ auraPeriodicHealthFunnel)
    (h4 : a ≠ auraPeriodicHeal) :
    snapshotRoute c a = SnapshotRoute.none := by
  simp [snapshotRoute, hc, h1, h2, h3, h4]

/-- Snapshot route census pin. -/
theorem snapshotRoute_pins :
    snapshotRoute dmgClassMelee auraPeriodicDamage =
        SnapshotRoute.none ∧
      snapshotRoute dmgClassRanged auraPeriodicHeal =
          SnapshotRoute.none ∧
        snapshotRoute dmgClassMagic auraPeriodicHeal =
            SnapshotRoute.heal ∧
          snapshotRoute dmgClassMagic
              auraPeriodicHealthFunnel =
              SnapshotRoute.damage ∧
            snapshotRoute dmgClassNone auraDummy =
                SnapshotRoute.none := by
  coe_eval

/-- P-COE-35: a melee-class tick takes the melee Taken
arm at `dot = true`. -/
theorem periodicTickBonus_melee {s : CoeffSpell}
    (h : isMeleeDamageClass s.dmgClass = true)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (magic : DamageTakenInputs)
    (melee : MeleeTakenInputs) :
    periodicTickBonus s row dc eff magic melee =
      meleeDamageBonusTaken s row dc eff
        { melee with dot := true } := by
  simp [periodicTickBonus, h]

/-- P-COE-35: any other tick takes the magic Taken arm
at `dot = true`. -/
theorem periodicTickBonus_magic {s : CoeffSpell}
    (h : isMeleeDamageClass s.dmgClass = false)
    (row : Option CastTimeRow) (dc : Option Int)
    (eff : Nat) (magic : DamageTakenInputs)
    (melee : MeleeTakenInputs) :
    periodicTickBonus s row dc eff magic melee =
      spellDamageBonusTaken s row dc eff
        { magic with dot := true } := by
  simp [periodicTickBonus, h]

/-- Tick pins: the magic tick replays the Taken combine
(70), and forcing `dot = true` on the melee tick drops
the weapon-based test, so the zero template coefficient
leaves the tick at its base 100 (not the 115 direct
melee value). -/
theorem periodicTickBonus_pins :
    periodicTickBonus (withTemplate spellPlain 1)
        (some ⟨3000, 0, 0⟩) (some 0) 0
        { dtBase with takenFlatSum := -15, stack := 2 }
        mtBase = 70 ∧
      periodicTickBonus
          { spellPlain with
            dmgClass := dmgClassMelee
            effects := [eff effectHeal 0] }
          (some ⟨3000, 0, 0⟩) (some 0) 0 dtBase mtBase = 100 := by
  coe_eval

/-! ## Roll boundary and the PPM atom (P-COE-30/31) -/

/-- P-COE-31: the roll passes exactly below the chance. -/
theorem rollChanceF_iff {chance roll : Rat} :
    rollChanceF chance roll = true ↔ roll < chance := by
  simp [rollChanceF]

/-- P-COE-31: the boundary roll fails (roll equal to the
chance never procs, on both originals). -/
theorem rollChanceF_boundary (c : Rat) :
    rollChanceF c c = false := by
  simp [rollChanceF]

/-- P-COE-31: chance 0 never passes a legal roll. -/
theorem rollChanceF_zero {r : Rat} (h : 0 ≤ r) :
    rollChanceF 0 r = false := by
  by_contra hb
  have ht : rollChanceF 0 r = true := by
    cases h2 : rollChanceF 0 r with
    | false => exact absurd h2 hb
    | true => rfl
  rw [rollChanceF_iff] at ht
  linarith

/-- P-COE-31: any chance above 100 passes every legal
roll. -/
theorem rollChanceF_of_gt_100 {c r : Rat} (hc : 100 < c)
    (hr : r < 100) : rollChanceF c r = true := by
  rw [rollChanceF_iff]; linarith

/-- P-COE-31: passing rolls are monotone in the chance
and antitone in the roll. -/
theorem rollChanceF_mono {c1 c2 r : Rat} (h : c1 ≤ c2)
    (hp : rollChanceF c1 r = true) :
    rollChanceF c2 r = true := by
  rw [rollChanceF_iff] at hp ⊢; linarith

/-- Roll pins at and around the boundary. -/
theorem rollChanceF_pins :
    rollChanceF 10 10 = false ∧ rollChanceF 10 9 = true ∧
      rollChanceF 0 0 = false ∧ rollChanceF 101 99 = true := by
  coe_eval

/-- P-COE-30: a non-positive PPM rate never procs. -/
theorem ppmProcChance_of_nonpos (speed : Nat)
    {ppm : Rat} (h : ppm ≤ 0) :
    ppmProcChance speed ppm = 0 := by
  unfold ppmProcChance; rw [ite_eq_left h]

/-- P-COE-30: the positive formula, exact. -/
theorem ppmProcChance_formula (speed : Nat) {ppm : Rat}
    (h : 0 < ppm) :
    ppmProcChance speed ppm = (speed : Rat) * ppm / 600 := by
  unfold ppmProcChance
  rw [ite_eq_right (by linarith : ¬ ppm ≤ 0)]

/-- The PPM chance is never negative. -/
theorem ppmProcChance_nonneg (speed : Nat) (ppm : Rat) :
    0 ≤ ppmProcChance speed ppm := by
  unfold ppmProcChance
  split_ifs with h
  · norm_num
  · exact div_nonneg
      (mul_nonneg (by positivity) (by linarith)) (by norm_num)

/-- PPM monotonicity in weapon speed, centerpiece: at
every PPM rate (the dead arm included), a slower weapon
never procs less per swing. -/
theorem ppmProcChance_mono_speed (ppm : Rat)
    {a b : Nat} (h : a ≤ b) :
    ppmProcChance a ppm ≤ ppmProcChance b ppm := by
  unfold ppmProcChance
  by_cases hp : ppm ≤ 0
  · rw [ite_eq_left hp, ite_eq_left hp]
  · rw [ite_eq_right hp, ite_eq_right hp]
    apply div_le_div_of_nonneg_right _ (by norm_num)
    apply mul_le_mul_of_nonneg_right _ (by linarith)
    exact_mod_cast h

/-- At a positive rate the speed monotonicity is
strict. -/
theorem ppmProcChance_strictMono_speed {ppm : Rat}
    (hp : 0 < ppm) {a b : Nat} (h : a < b) :
    ppmProcChance a ppm < ppmProcChance b ppm := by
  rw [ppmProcChance_formula a hp, ppmProcChance_formula b hp]
  rw [div_lt_div_iff_of_pos_right (by norm_num)]
  apply mul_lt_mul_of_pos_right _ hp
  exact_mod_cast h

/-- The PPM chance is also monotone in the rate itself
(the non-positive arm flattens at 0). -/
theorem ppmProcChance_mono_ppm (speed : Nat)
    {p q : Rat} (h : p ≤ q) :
    ppmProcChance speed p ≤ ppmProcChance speed q := by
  unfold ppmProcChance
  split_ifs with h1 h2
  · norm_num
  · have : (0 : Rat) ≤ (speed : Rat) * q / 600 :=
      div_nonneg (mul_nonneg (by positivity) (by linarith))
        (by norm_num)
    linarith
  · linarith
  · apply div_le_div_of_nonneg_right _ (by norm_num)
    apply mul_le_mul_of_nonneg_left h
    positivity

/-- Doubling the weapon speed doubles the chance (the
normalization the whole PPM design exists for). -/
theorem ppmProcChance_double_speed (s : Nat)
    {ppm : Rat} (hp : 0 < ppm) :
    ppmProcChance (2 * s) ppm = 2 * ppmProcChance s ppm := by
  rw [ppmProcChance_formula _ hp, ppmProcChance_formula _ hp]
  push_cast
  ring

/-- PPM pins: the 2.0-speed 1-PPM mainline, the dead
arms, and zero speed. -/
theorem ppmProcChance_pins :
    ppmProcChance 2000 1 = 10 / 3 ∧
      ppmProcChance 2000 0 = 0 ∧
        ppmProcChance 2000 (-1) = 0 ∧
          ppmProcChance 0 5 = 0 ∧
            ppmProcChance 2400 2 = 8 := by
  coe_eval

/-! ## The decoded speed source (EXC-COE-4/5/6 fixed) -/

/-- A zero field reads as 0, both hands: the old 0-to-2000
default is dropped (no production writer emits exact
`0.0`), so a zero word yields chance 0 like C++. -/
theorem unitBaseAttackTimeMs_zero :
    unitBaseAttackTimeMs 0 500 0 attBase 1065353216 = 0 ∧
      unitBaseAttackTimeMs 500 0 0 attOff 1065353216 = 0 := by
  coe_eval

/-- Decode pins: a 2000 ms weapon's word reads as 2000
ms, the off-hand selects its own field, and a 1999.5 ms
field truncates toward zero to 1999 (the C++ `(uint32)`
cast). The pct is the 1.0 word throughout (unhasted
passthrough). -/
theorem unitBaseAttackTimeMs_decode_pins :
    unitBaseAttackTimeMs 1157234688 0 0 attBase 1065353216 = 2000 ∧
      unitBaseAttackTimeMs 0 1163575296 0 attOff 1065353216 = 3500 ∧
        unitBaseAttackTimeMs 1157230592 0 0 attBase 1065353216 = 1999 := by
  coe_eval

/-- Saturation pins (the Rust `as u32` policy off the
valid domain): a negative, `NaN`, `-inf`, and `-0.0`
word read 0; a huge word (1e10) and `+inf` saturate to
`u32::MAX`, pinned at both sides of the 2^32 boundary
(4294967040 exact, 2^32 saturated). -/
theorem unitBaseAttackTimeMs_saturation_pins :
    unitBaseAttackTimeMs 3212836864 0 0 attBase 1065353216 = 0 ∧
      unitBaseAttackTimeMs 2143289344 0 0 attBase 1065353216 = 0 ∧
        unitBaseAttackTimeMs 4286578688 0 0 attBase 1065353216 = 0 ∧
          unitBaseAttackTimeMs 2147483648 0 0 attBase 1065353216 = 0 ∧
            unitBaseAttackTimeMs 1343554297 0 0 attBase 1065353216 =
              4294967295 ∧
              unitBaseAttackTimeMs 2139095040 0 0 attBase 1065353216 =
                4294967295 ∧
                unitBaseAttackTimeMs 1333788671 0 0 attBase 1065353216 =
                  4294967040 ∧
                  unitBaseAttackTimeMs 1333788672 0 0 attBase 1065353216 =
                    4294967295 := by
  coe_eval

/-- EXC-COE-6 (CLOSED): the ranged attack type reads
its own field — pinned at 9999 over realistic `f32`
words — while off-hand keeps its own word and every
other attack type, junk included, keeps main-hand
(the junk-99 pin keeps its meaning). -/
theorem excCoe6_fixed_ranged_reads_ranged :
    unitBaseAttackTimeMs 1157234688 1163575296 1176255488 attRanged
        1065353216 = 9999 ∧
      unitBaseAttackTimeMs 1157234688 1163575296 1176255488 attOff
          1065353216 = 3500 ∧
        unitBaseAttackTimeMs 1157234688 1163575296 1176255488 99
            1065353216 = 2000 := by
  coe_eval

/-- EXC-COE-4 (CLOSED): a 2000 ms weapon's stored word
1157234688 decodes to 2000 ms and yields chance 10/3 at
1 PPM — a high roll (99) now fails instead of
auto-passing. -/
theorem excCoe4_fixed_no_auto_pass :
    unitBaseAttackTimeMs 1157234688 0 0 attBase 1065353216 = 2000 ∧
      ppmProcChance 2000 1 = 10 / 3 ∧
        rollChanceF (ppmProcChance 2000 1) 99 = false := by
  coe_eval

/-- EXC-COE-5 (CLOSED): the pct word divides the hasted
field back — pinned at hasted 3000.0 over 1.5x giving
2000, the 1.0 passthrough, the off-hand slot over its
own pct, and the zero-pct overflow to `u32::MAX`.
Quotients are exact (no `f32` rounding involved), so
these pins hold bit-for-bit on both sides; the
rounding knife-edge 2400.0/1.2 is a Rust-side pin
only. -/
theorem excCoe5_fixed_dehastes :
    unitBaseAttackTimeMs 1161527296 0 0 attBase 1069547520 = 2000 ∧
      unitBaseAttackTimeMs 1157234688 0 0 attBase 1065353216 = 2000 ∧
        unitBaseAttackTimeMs 1157234688 1153138688 0 attOff 1069547520 =
            1000 ∧
          unitBaseAttackTimeMs 1157234688 0 0 attBase 0 =
            4294967295 := by
  coe_eval

/-! ## The aura ladder and pre-sections (P-COE-29..34) -/

/-- P-COE-29: without a proc-event row the flat DBC
chance stands. -/
theorem auraProcChance_none (dbc : Nat) (victim : Bool)
    (speed : Nat) :
    auraProcChance none dbc victim speed = (dbc : Rat) := rfl

/-- P-COE-29: a dealer-side PPM rate overwrites any flat
or custom chance wholesale. -/
theorem auraProcChance_ppm_overwrites (e : ProcEventLite)
    (h : e.ppmRate ≠ 0) (dbc : Nat) (speed : Nat) :
    auraProcChance (some e) dbc false speed =
      ppmProcChance speed e.ppmRate := by
  unfold auraProcChance
  simp [h]

/-- P-COE-29: victim-side events never take the PPM arm
— the speed argument is irrelevant and the custom (or
DBC) chance stands at both speeds. -/
theorem auraProcChance_victim (e : ProcEventLite)
    (dbc : Nat) (a b : Nat) :
    auraProcChance (some e) dbc true a =
      auraProcChance (some e) dbc true b ∧
    auraProcChance (some e) dbc true a =
      if e.customChance != 0 then e.customChance
      else (dbc : Rat) := by
  constructor <;> rfl

/-- P-COE-29: a zero custom chance falls back to the DBC
chance (probed with a live PPM rate on the victim side,
where it cannot fire). -/
theorem auraProcChance_custom_zero_fallback :
    auraProcChance (some ⟨0, 0, (0, 0, 0), 0, 0, 2, 0, 0⟩)
      20 true 2400 = 20 := by
  coe_eval

/-- P-COE-29/30 ladder pins: DBC, custom, PPM, PPM over
custom, victim suppressing PPM. -/
theorem auraProcChance_ladder_pins :
    auraProcChance none 20 false 2000 = 20 ∧
      auraProcChance (some ⟨0, 0, (0, 0, 0), 0, 0, 0, 33, 0⟩)
          20 false 2000 = 33 ∧
        auraProcChance (some ⟨0, 0, (0, 0, 0), 0, 0, 2, 0, 0⟩)
            20 false 2400 = 8 ∧
          auraProcChance (some ⟨0, 0, (0, 0, 0), 0, 0, 2, 33, 0⟩)
              20 false 2400 = 8 ∧
            auraProcChance (some ⟨0, 0, (0, 0, 0), 0, 0, 2, 33, 0⟩)
                20 true 2400 = 33 := by
  coe_eval

/-- A negative custom chance is used as-is (and so can
never pass a legal roll); a negative PPM rate still
takes the PPM arm and overwrites the custom chance
with 0. -/
theorem auraProcChance_negative_pins :
    auraProcChance (some ⟨0, 0, (0, 0, 0), 0, 0, 0, -5, 0⟩)
        20 false 2000 = -5 ∧
      rollChanceF
          (auraProcChance (some ⟨0, 0, (0, 0, 0), 0, 0, 0,
            -5, 0⟩) 20 false 2000) 0 = false ∧
        auraProcChance (some ⟨0, 0, (0, 0, 0), 0, 0, -2, 33, 0⟩)
            20 false 2400 = 0 := by
  coe_eval

/-- PPM monotonicity in weapon speed on the ladder: the
dealer PPM arm inherits `ppmProcChance_mono_speed`. -/
theorem auraProcChance_mono_speed_dealer
    (e : ProcEventLite) (h : e.ppmRate ≠ 0) (dbc : Nat)
    {a b : Nat} (hle : a ≤ b) :
    auraProcChance (some e) dbc false a ≤
      auraProcChance (some e) dbc false b := by
  rw [auraProcChance_ppm_overwrites e h,
    auraProcChance_ppm_overwrites e h]
  exact ppmProcChance_mono_speed _ hle

/-- The aura ladder on a present row, match-free. -/
theorem auraProcChance_some_eq (e : ProcEventLite)
    (dbc : Nat) (victim : Bool) (speed : Nat) :
    auraProcChance (some e) dbc victim speed =
      if (!victim && e.ppmRate != 0) = true then
        ppmProcChance speed e.ppmRate
      else if e.customChance != 0 then e.customChance
        else (dbc : Rat) := rfl

/-- With a non-negative custom chance the ladder never
returns a negative chance. -/
theorem auraProcChance_nonneg {e : ProcEventLite}
    (h : 0 ≤ e.customChance) (dbc : Nat) (victim : Bool)
    (speed : Nat) :
    0 ≤ auraProcChance (some e) dbc victim speed := by
  rw [auraProcChance_some_eq]
  split_ifs
  · exact ppmProcChance_nonneg _ _
  · exact h
  · positivity

/-- P-COE-34: the aura roll is the modded chance against
the roll, definitionally. -/
theorem auraProcRolls_eq (chance : Rat) (owner : Bool)
    (ignores : Bool) (mods : ModSums) (roll : Rat) :
    auraProcRolls chance owner ignores mods roll =
      rollChanceF
        (moddedValue (modSubjectOfPlayer owner) ignores
          mods chance) roll := rfl

/-- Zero mods make the aura roll the bare ladder roll. -/
theorem auraProcRolls_zero_mods (chance roll : Rat)
    (owner ignores : Bool) :
    auraProcRolls chance owner ignores ⟨0, 0⟩ roll =
      rollChanceF chance roll := by
  rw [auraProcRolls_eq, moddedValue_zero_mods]

/-- EXC-COE-8 CLOSED at the aura roll: a
plain-creature owner drops CHANCE_OF_SUCCESS wholesale. -/
theorem excCoe8_fixed_auraProcRolls_creature
    (chance roll : Rat) (ignores : Bool)
    (m1 m2 : ModSums) :
    auraProcRolls chance false ignores m1 roll =
      auraProcRolls chance false ignores m2 roll := by
  simp only [auraProcRolls_eq, modSubjectOfPlayer,
    excCoe8_fixed_moddedValue_creature]

/-- The +5 flat sandwich moves the roll boundary from
10 to 15, inclusive-fail at the new edge. -/
theorem auraProcRolls_sandwich_pins :
    auraProcRolls 10 true false ⟨5, 0⟩ 14 = true ∧
      auraProcRolls 10 true false ⟨5, 0⟩ 15 = false ∧
        auraProcRolls 10 false false ⟨5, 0⟩ 10 = false := by
  coe_eval

/-- The Wrath gate is the five-way conjunction. -/
theorem wrathGateOk_iff {g : WrathGate} :
    wrathGateOk g = true ↔
      g.isVictim = false ∧ g.procSpellMagicClass = true ∧
        g.procSpellPositive = false ∧
          g.normalOrCrit = true ∧
            g.appliesAuraOnPeriodicSide = false := by
  unfold wrathGateOk
  cases g.isVictim <;> cases g.procSpellMagicClass <;>
    cases g.procSpellPositive <;> cases g.normalOrCrit <;>
      cases g.appliesAuraOnPeriodicSide <;> decide

/-- P-COE-32: a different aura never enters the Wrath
pre-section. -/
theorem wrath_of_wrong_id (g : WrathGate) (dbc : Nat)
    (roll : Rat) :
    wrathOfCenariusPreSection 25905 g dbc roll = none := by
  simp [wrathOfCenariusPreSection, wrathOfCenariusId]

/-- P-COE-32: a failed gate does not decide — the
general ladder still runs (`none`). -/
theorem wrath_gate_fail_fallthrough (dbc : Nat)
    (roll : Rat) :
    wrathOfCenariusPreSection wrathOfCenariusId
      ⟨true, true, false, true, false⟩ dbc roll = none := by
  coe_eval

/-- P-COE-32: on a passing gate the raw DBC chance
decides, with the boundary roll failing (evaluated at
chance 20). -/
theorem wrath_verdict_pins :
    wrathOfCenariusPreSection wrathOfCenariusId
        ⟨false, true, false, true, false⟩ 20 15 =
        some ProcVerdict.ok ∧
      wrathOfCenariusPreSection wrathOfCenariusId
          ⟨false, true, false, true, false⟩ 20 20 =
          some ProcVerdict.rollFailed ∧
        wrathOfCenariusPreSection wrathOfCenariusId
            ⟨false, true, false, true, false⟩ 20 25 =
            some ProcVerdict.rollFailed := by
  coe_eval

/-- P-COE-32: the Wrath pre-section never emits the
unrolled `failed` verdict. -/
theorem wrath_never_failed (id : Nat) (g : WrathGate)
    (dbc : Nat) (roll : Rat) :
    wrathOfCenariusPreSection id g dbc roll ≠
      some ProcVerdict.failed := by
  unfold wrathOfCenariusPreSection
  split_ifs <;> simp_all [rollChanceF_iff]

/-- P-COE-33: a different aura never enters the Omen
pre-section, and aura 16864 always decides. -/
theorem omen_coverage (ps dm : Bool) (roll : Rat) :
    omenOfClarityPreSection 16865 ps dm roll = none ∧
      (omenOfClarityPreSection omenOfClarityId ps dm
        roll).isSome := by
  constructor
  · simp [omenOfClarityPreSection, omenOfClarityId]
  · simp [omenOfClarityPreSection]

/-- P-COE-33: a spell event fails WITHOUT a roll — every
roll gives the same `failed` verdict (the roll input is
unused, the charge-relevant distinction). -/
theorem omen_spell_failed_unrolled (r1 r2 : Rat) :
    omenOfClarityPreSection omenOfClarityId true true r1 =
        some ProcVerdict.failed ∧
      omenOfClarityPreSection omenOfClarityId true true r1 =
        omenOfClarityPreSection omenOfClarityId true true r2 := by
  coe_eval

/-- P-COE-33: the flat-10 melee roll with its boundary. -/
theorem omen_melee_pins :
    omenOfClarityPreSection omenOfClarityId false true 5 =
        some ProcVerdict.ok ∧
      omenOfClarityPreSection omenOfClarityId false true 10 =
          some ProcVerdict.rollFailed ∧
        omenOfClarityPreSection omenOfClarityId false false 5 =
            some ProcVerdict.failed := by
  coe_eval

/-! ## Item and enchant ladders — EXC-COE-7
(theorems-only until JEF-436 lands; no Rust runtime
exists for these arms, so nothing here is a claim about
Rust behavior — these pin the modeled C++ math as the
fix spec) -/

/-- EXC-COE-7 (theorems-only): the item ladder's PPM
arm uses the item's delay. -/
theorem excCoe7_item_ppm_arm {rate : Rat} (h : rate ≠ 0)
    (dbc delay : Nat) :
    itemCombatSpellChance dbc rate delay =
      ppmProcChance delay rate := by
  unfold itemCombatSpellChance
  rw [ite_eq_left (by simp [h])]

/-- EXC-COE-7 (theorems-only): over-100 flat chances
fall back to a 1-PPM default at the item delay, and
chance exactly 100 does not (the strict boundary). -/
theorem excCoe7_item_over_100 (delay : Nat) :
    itemCombatSpellChance 150 0 delay =
        ppmProcChance delay 1 ∧
      itemCombatSpellChance 100 0 delay = 100 ∧
        itemCombatSpellChance 99 0 delay = 99 := by
  coe_eval

/-- EXC-COE-7 (theorems-only): a negative PPM rate
still takes the PPM arm, zeroing the chance. -/
theorem excCoe7_item_negative_ppm :
    itemCombatSpellChance 150 (-2) 2400 = 0 := by
  coe_eval

/-- EXC-COE-7 (theorems-only): on its PPM arms the item
ladder is monotone in the weapon delay — the same
normalization as the aura ladder. -/
theorem excCoe7_item_mono_delay {rate : Rat} (h : rate ≠ 0)
    (dbc : Nat) {a b : Nat} (hle : a ≤ b) :
    itemCombatSpellChance dbc rate a ≤
      itemCombatSpellChance dbc rate b := by
  rw [excCoe7_item_ppm_arm h, excCoe7_item_ppm_arm h]
  exact ppmProcChance_mono_speed _ hle

/-- EXC-COE-7 item pins. -/
theorem excCoe7_item_pins :
    itemCombatSpellChance 150 0 2400 = 4 ∧
      itemCombatSpellChance 15 0 2400 = 15 ∧
        itemCombatSpellChance 15 3 2000 = 10 := by
  coe_eval

/-- EXC-COE-7 (theorems-only): the enchant table PPM
wins over the amount, then the spell-mod applies. -/
theorem excCoe7_enchant_table_arm {rate : Rat}
    (h : rate ≠ 0) (amount delay : Nat) (ignores : Bool)
    (mods : ModSums) :
    enchantProcChance rate amount delay ignores mods =
      moddedValue .player ignores mods
        (ppmProcChance delay rate) := by
  unfold enchantProcChance
  rw [ite_eq_left (by simp [h])]

/-- EXC-COE-7 (theorems-only): with no table rate and
no amount, the enchant ladder defaults to 1 PPM. -/
theorem excCoe7_enchant_default (delay : Nat)
    (ignores : Bool) (mods : ModSums) :
    enchantProcChance 0 0 delay ignores mods =
      moddedValue .player ignores mods
        (ppmProcChance delay 1) := by
  unfold enchantProcChance
  simp

/-- EXC-COE-7 (theorems-only): the amount arm, the
spell-modded amount, and the ignore-bit dropping the
mod (the asymmetry against the item arm: mods exist
here at all). -/
theorem excCoe7_enchant_amount_pins :
    enchantProcChance 0 7 3000 false noMods = 7 ∧
      enchantProcChance 0 7 3000 false ⟨1, 0⟩ = 8 ∧
        enchantProcChance 0 7 3000 true ⟨1, 0⟩ = 7 ∧
          enchantProcChance 2 7 3000 false noMods = 10 ∧
            enchantProcChance 0 0 3000 false noMods = 5 := by
  coe_eval

/-- EXC-COE-7 (theorems-only): on the table arm with
zero mods, the enchant chance is monotone in the weapon
delay. -/
theorem excCoe7_enchant_mono_delay {rate : Rat}
    (h : rate ≠ 0) (amount : Nat) {a b : Nat}
    (hle : a ≤ b) :
    enchantProcChance rate amount a false ⟨0, 0⟩ ≤
      enchantProcChance rate amount b false ⟨0, 0⟩ := by
  rw [excCoe7_enchant_table_arm h,
    excCoe7_enchant_table_arm h,
    moddedValue_zero_mods, moddedValue_zero_mods]
  exact ppmProcChance_mono_speed _ hle

end AzerothSpec.Coeff
