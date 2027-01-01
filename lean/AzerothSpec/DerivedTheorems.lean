import Mathlib.Tactic
import AzerothSpec.DerivedCore
import AzerothSpec.PlayerStats
import AzerothSpec.CreatureStats
import AzerothSpec.Mitigation
import AzerothSpec.CombatTheorems
import AzerothSpec.CoeffTheorems

/-!
Derived-stats theorems (derived-stats seam JEF-333, slice
JEF-445) — proven properties of the model in
`AzerothSpec.DerivedCore`, `AzerothSpec.PlayerStats`,
`AzerothSpec.CreatureStats`, and `AzerothSpec.Mitigation`
(reqs P-DRV-1..P-DRV-27, `agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result
assumes anything about Rust or C++ code: fidelity of the
model to the Rust stat paths is established by the
JEF-446 vector DRT, not by extra assumptions in this file.
CBT-8/9/10 results are reused BY REFERENCE from
`AzerothSpec.CombatTheorems` (imported above), never
re-proven or re-pinned. The audit for every theorem below
lives in `AzerothSpec.DerivedAxiomAudit` (`#print
axioms`); this file contains zero stub proofs.

Centerpieces, per the slice brief:

* Bounds and caps: every capped quantity is proven inside
  its cap — the armor fraction in `[0, 3/4]`, the armor
  damage floor at 1, the `i16` AP halves in
  `[-32768, 32767]`, player/creature maxima at their
  floors (health ≥ 1, mana ≥ 0), the percentage fields
  non-negative with parry/block gated reads.
* Modifier order: the 4-register composition is pinned
  register by register (base sum, then base percent, then
  total value, then total percent, zeroed when the total
  percent is non-positive); percent apply/remove are
  exact inverses (`applyPercentModFloatVar_undo`), value
  registers undo additively, and the display halves
  inherit both inverse laws.
* Rounding at the truncation points: each field write is
  characterized against its exact `Rat` value (the
  written integer is the truncation, within one of the
  exact value, on the correct side), so the armor field
  reads the POST-TRUNCATION agility and the maxima
  truncate only after the percent scaling.
* E-operator: `expectedResistFraction` lies in
  `[-3/4, 3/4]`, is sign-symmetric
  (`expectedResistFraction_neg`), vanishes at chance 0,
  and takes the exact cap values 11/16 (direct) and 3/40
  (DoT tenth) at chance 3/4 — strictly below the 3/4 cap,
  because the CBT-9 row-30 buckets leave roll 99
  unresisted. Monotonicity in the chance is FALSE in the
  model (the row-28 bucket sum dips), pinned as a
  counterexample, not smoothed.
* Cap inventory (P-DRV-27): `armorFraction_eq_cap_iff`
  proves the armor cap is reached exactly at
  `armorForCap L = 255*L + 1200` (16500 at level 60), and
  `rustResistChance_at_resistForCap` proves the resist
  cap is reached at `resistForCap L = 5*L` (300 at
  level 60, the last CBT-9 row).

Named exceptions stay named, except EXC-DRV-3, which
the JEF-448 patch-1.9 floor closes, EXC-DRV-4, which
the JEF-449 caster divisor closes, and EXC-DRV-25,
which the JEF-490 holy force closes. Where Rust
and the C++ oracle diverge (EXC-DRV-1, EXC-DRV-2,
EXC-DRV-5..EXC-DRV-24, EXC-DRV-26..EXC-DRV-32), the
theorems pin the modeled Rust side only and say so at
the theorem; the unapplied C++ contrast definitions
(`excDrv1*`, `excDrv2*`) get contrast pins showing
the two sides differ on reachable inputs, while the
kept contrasts (`excDrv3*`, `excDrv21*`, `excDrv25*`)
carry the 448/490/453 closure pins. Both
SEVERE divergences are
now closed fix pins: EXC-DRV-4 (the vulnerability
divisor is the caster's raw level, so the negative arm
is provably independent of the victim level; the
world-boss caster remainder stays a named gap adjacent
to EXC-CBT-2) and EXC-DRV-3 (a curse-driven negative
read amplified to -1/4 where the C++ field clamp gives
0); its pins are now fix pins of the closed floor.
EXC-DRV-25 closes the same way: the creature holy
field is forced 0 at spawn, so the model equals the
C++ contrast on every school.

Proof methods are decidable/Nat automation (`omega`,
`split_ifs`, `interval_cases`) plus
`norm_num`/`linarith`/`nlinarith` for the `Rat`
arithmetic that kernel reduction cannot evaluate
(precedent: `AzerothSpec.CoeffTheorems`). The model
files stay import-free; only this proofs file depends on
Mathlib tactics. Concrete pins are proven by `drv_eval`
below (`norm_num` over the model definitions), never by
kernel evaluation shortcuts. Plain `decide` appears only
for closed `Nat`/`Bool` table facts, as in
`AzerothSpec.CombatTheorems`.
-/
namespace AzerothSpec.Derived

open AzerothSpec.DerivedCore AzerothSpec.PlayerStats
  AzerothSpec.CreatureStats AzerothSpec.Mitigation

/-- Test modifier group: base 3, base-pct 3/2, total 4,
total-pct 2 — every register off identity. -/
def gTest : StatModGroup := ⟨3, 3 / 2, 4, 2⟩

/-- Test item row: a main-hand sword (+5 strength,
+3 stamina, 10 armor, 4 fire resist, one NORMAL damage
row 5..9, delay 2000). -/
def rowSword : ItemRow :=
  { inEquipRange := true, broken := false, setId := 0,
    inSetRange := true,
    stats := [⟨4, 5⟩, ⟨7, 3⟩], armor := 10, block := 0,
    holyRes := 0, fireRes := 4, natureRes := 0, frostRes := 0,
    shadowRes := 0, arcaneRes := 0, itemClass := 2,
    inventoryType := 13, slot := 15,
    damages := [⟨5, 9, 0⟩], delay := 2000, spells := [],
    enchants := [] }

/-- The same sword, broken. -/
def rowBroken : ItemRow := { rowSword with broken := true }

/-- Broken sword carrying a trigger-1 spell (gate pin). -/
def rowBrokenSpells : ItemRow :=
  { rowSword with broken := true, spells := [⟨7, 1⟩] }

/-- Out-of-range sword carrying a trigger-1 spell (gate pin). -/
def rowRangedSpells : ItemRow :=
  { rowSword with inEquipRange := false, spells := [⟨8, 1⟩] }

/-- Sword carrying a mixed trigger list (routing pin). -/
def rowMixedSpells : ItemRow :=
  { rowSword with spells := [⟨0, 1⟩, ⟨5, 0⟩, ⟨6, 1⟩, ⟨7, 2⟩, ⟨8, 1⟩] }

/-- Sword carrying one trigger-1 spell (dedup pin). -/
def rowSingleSpell : ItemRow :=
  { rowSword with spells := [⟨9, 1⟩] }

/-- Sword carrying a repeat plus a new spell (dedup pin). -/
def rowRepeatSpells : ItemRow :=
  { rowSword with spells := [⟨9, 1⟩, ⟨10, 1⟩] }

/-- Sword in set 99 (threshold pin piece). -/
def rowSetPiece : ItemRow :=
  { rowSword with setId := 99, inSetRange := true }

/-- Broken sword in set 99 (broken pieces count). -/
def rowSetBroken : ItemRow :=
  { rowSword with broken := true, setId := 99, inSetRange := true }

/-- Bagged sword in set 99 (out of equip range but
in set range: the bag-inclusive gate). -/
def rowSetBagged : ItemRow :=
  { rowSword with inEquipRange := false, setId := 99, inSetRange := true }

/-- Sword in the skill-gated set 77. -/
def rowSetSkilled : ItemRow :=
  { rowSword with setId := 77, inSetRange := true }

/-- Sword in set 100 (cross-set pin piece). -/
def rowSetPiece100 : ItemRow :=
  { rowSword with setId := 100, inSetRange := true }

/-- Sword carrying trigger-1 spell 21 (cross-arm
dedup pin; set-free). -/
def rowSharedSpell : ItemRow :=
  { rowSword with spells := [⟨21, 1⟩] }

/-- Two-piece set: spell 21 at 2pc, spell 22 at 4pc. -/
def setTwoPiece : ItemSetEntry :=
  { id := 99, spells := [21, 22], thresholds := [2, 4],
    requiredSkill := 0, requiredSkillRank := 0 }

/-- Skill-gated set: spell 23 at 1pc behind
skill 171 at 150. -/
def setSkilled : ItemSetEntry :=
  { id := 77, spells := [23], thresholds := [1],
    requiredSkill := 171, requiredSkillRank := 150 }

/-- Second set firing its unique spell 24 first,
then the shared spell 21 (order + cross-set
dedup pin). -/
def setShared : ItemSetEntry :=
  { id := 100, spells := [24, 21], thresholds := [1, 1],
    requiredSkill := 0, requiredSkillRank := 0 }

/-- No skills learned. -/
def skillsEmpty : List SkillValue := []

/-- Skill 171 at 300 (passes the 150 gate). -/
def skillsSmith : List SkillValue :=
  [{ skill := 171, value := 300 }]

/-- Sword carrying enchant id 1 (stat pin row). -/
def rowEnchanted : ItemRow :=
  { rowSword with enchants := [1] }

/-- Sword carrying enchant id 2 (mana/health pin row). -/
def rowEnchantMana : ItemRow :=
  { rowSword with enchants := [2] }

/-- Sword carrying enchant id 3 (resist pin row). -/
def rowEnchantRes : ItemRow :=
  { rowSword with enchants := [3] }

/-- Sword carrying enchant id 4 (seam pin row). -/
def rowEnchantSeam : ItemRow :=
  { rowSword with enchants := [4] }

/-- Sword carrying enchant id 5 (cross-arm dedup pin
row; trigger-1 free). -/
def rowEnchantShared : ItemRow :=
  { rowSword with enchants := [5] }

/-- Enchant 1: +7 strength plus equip spell 91210
(mirrors the adopted Rust pin). -/
def enchantStatStr : EnchantmentEntry :=
  { id := 1,
    effects := [⟨5, 7, 4⟩, ⟨3, 0, 91210⟩, ⟨0, 0, 0⟩] }

/-- Enchant 2: +30 mana, +100 health, and a
spell-id-2 STAT effect that must skip. -/
def enchantManaHealth : EnchantmentEntry :=
  { id := 2,
    effects := [⟨5, 30, 0⟩, ⟨5, 100, 1⟩, ⟨5, 9, 2⟩] }

/-- Enchant 3: +9 fire resist, +25 armor, and a
school-7 RESISTANCE effect that must skip. -/
def enchantResist : EnchantmentEntry :=
  { id := 3,
    effects := [⟨4, 9, 2⟩, ⟨4, 25, 0⟩, ⟨4, 5, 7⟩] }

/-- Enchant 4: DAMAGE, TOTEM, and COMBAT_SPELL
effects, all of which skip the bonus refresh. -/
def enchantSeam : EnchantmentEntry :=
  { id := 4,
    effects := [⟨2, 50, 0⟩, ⟨6, 3, 0⟩, ⟨1, 0, 99⟩] }

/-- Enchant 5: equip spell 21 (cross-arm dedup pin). -/
def enchantShared : EnchantmentEntry :=
  { id := 5, effects := [⟨3, 0, 21⟩, ⟨0, 0, 0⟩, ⟨0, 0, 0⟩] }

/-- Test health flat aura (+50, aura 34). -/
def auraHp : AuraAmount := ⟨34, 0, 50⟩

/-- Test health percent aura (+20, aura 133). -/
def auraHpPct : AuraAmount := ⟨133, 0, 20⟩

/-- Test mana flat aura (+30 on power 0, aura 35). -/
def auraPow : AuraAmount := ⟨35, 0, 30⟩

/-- Evaluation tactic for concrete pins: `norm_num` with
every model definition of the four derived-stats files
plus the fixtures below unfolded. -/
macro "drv_eval" : tactic =>
  `(tactic| norm_num [maxStats, statStrength, statAgility,
    statStamina, statIntellect, statSpirit, auraModStat,
    auraModPercentStat, auraModTotalStatPercentage,
    auraModIncreaseHealth, auraModIncreaseEnergy,
    auraModIncreaseEnergyPercent,
    auraModIncreaseHealthPercent, floorRatToInt,
    truncRatToInt, truncRatToNat, clampRat, roundRatToNat,
    applyPercentModFloatVar, statModGroupDefault,
    handleStatModifier, totalStatValue, statRead,
    statMatches, statAuraKind, statAuraApplies,
    applyStatAuraToGroup, statAuraDisplay, applyStatBuffMod,
    applyStatPercentBuffMod, applyResistBuffMod,
    resistBuffModsZero, healthModifierGroups,
    powerModifierGroups, preservePercentTrunc, powerMana,
    maxSpellSchool, schoolHoly, equipmentSlotEnd,
    dualWieldSpellId, parrySpellId, statVecZero, statVecAt,
    statVecAdd, resistVecZero, resistVecAt, resistVecAdd,
    equippedBonusesDefault, equippedAddStat, applyItemStat,
    equippedAddEnchantStat, weaponAttackSlot, setWeaponDamage,
    setWeaponSchool, setWeaponTail, setWeaponCount,
    liveDamageRows, setWeaponRows, attackerStateShape,
    ammoCompatible, ammoDpsOf,
    setAttackTime, applyItemRow, equippedBonusesOf,
    itemSpellTriggerOnEquip, addEquipSpell, equipSpellsDesired,
    formStanceBit, stanceVetoes, equipHolderKept, equipSpellHeld,
    reconcileEquipSpells, skillValueOf, rowCountsTowardSet,
    setPieceCount, insertSetById, sortSetsById,
    addSetSpell, addSetSpells, equipSpellsDesiredFull,
    enchantTypeNone, enchantTypeCombatSpell, enchantTypeDamage,
    enchantTypeEquipSpell, enchantTypeResistance, enchantTypeStat,
    enchantTypeTotem, enchantEntryOf, applyEnchantEffect,
    applyEnchantRow, enchantBonusesOf, totalStatValueExtra,
    addEnchantSpell, addRowEnchantSpells, equipSpellsDesiredAll,
    playerStatField,
    composedStatField, playerArmorField,
    playerResistanceField, healthBonusFromStamina,
    manaBonusFromIntellect, playerMaxHealth, createPower,
    playerMaxPower, attackPowerFromStats, toI16Saturating,
    apBucketsZero, applyAttackPowerMod, apStateZero,
    apMultField, AzerothSpec.CoeffCore.spellModApply,
    apModFields,
    attackPowerField, totalAttackPower, weaponRangeOf,
    attackTimeOf, calculateMinMaxDamage, ammoDamageTerm,
    calculateMinMaxDamageAmmo, playerOffhandGate,
    botOffhandGate, dualWieldSeed, dualWieldLatchNext,
    pctClassBase, dodgeRate, critRate,
    agiInterp, skillDelta, combatPercentages, playerBlockValue,
    levelUpHealthGain, levelUpManaGain, reportedManaGain,
    levelUpStatGain, levelUpHealthRefill, levelUpPowerRefill,
    levelUpPetSyncLevel, playerRefreshOrder, powerRage,
    powerEnergy, rankIndex, rateByRank, setPercent,
    spawnPowerType, spawnMaxHealth, createHealth,
    spawnMaxMana, spawnCurrent, damageAverage, weaponRange,
    offhandRange, createArmor, nakedField,
    creatureResistanceField, excDrv25CppResistanceField,
    petResistanceField,
    clsAttackPowerField, petAttackPowerField, creatureStatField,
    creatureMaxHealth, creatureMaxMana, creatureArmorField,
    creatureApAfterRefresh, creatureApStatDelta,
    creatureApDeltaHalves, creatureApNow, excDrv21CppApNow,
    creatureApFactor, scaledRange, petHappinessMult, disarmMult, fallbackRanges,
    creatureBlockValue, schoolNormal, executeSpellId,
    executeTriggeredId, armorFractionRaw, armorFraction,
    armorReducedDamage, excDrv1CppArmorReducedDamage,
    excDrv2CppArmorReducedU32, meleeArmorStep,
    excDrv23CppMeleeArmors, spellArmorApplies,
    spellArmorStep, armorReduced100, reconstitutedAmount,
    executeTakesTriggered, rustResistanceRead,
    excDrv3CppClampedResistance, rustCasterSkillMax,
    rustResistChance, partialResistApplies, resistedProduct,
    armorCapFraction, vulnerabilityFloor, skillFloor,
    armorForCap, resistForCap,
    AzerothSpec.Combat.unitResistance,
    AzerothSpec.Combat.spellResistChance,
    AzerothSpec.Combat.clampRat, AzerothSpec.Combat.ratTrunc,
    AzerothSpec.Combat.ratFloor, gTest, rowSword,
    rowBroken, rowBrokenSpells, rowRangedSpells, rowMixedSpells,
    rowSingleSpell, rowRepeatSpells, rowSetPiece,
    rowSetBroken, rowSetBagged, rowSetSkilled,
    rowSetPiece100, rowSharedSpell, setTwoPiece,
    setSkilled, setShared, skillsEmpty, skillsSmith,
    rowEnchanted, rowEnchantMana, rowEnchantRes,
    rowEnchantSeam, rowEnchantShared, enchantStatStr,
    enchantManaHealth, enchantResist, enchantSeam,
    enchantShared, auraHp, auraHpPct, auraPow])

/-! ## Substrate: floors, truncations, rounding, clamps -/

/-- The core floor is the rational floor. -/
theorem floorRatToInt_eq_floor (q : Rat) :
    floorRatToInt q = Rat.floor q := by
  unfold floorRatToInt Rat.floor
  split_ifs with h
  · rw [h]; simp
  · rfl

/-- Floor lower bound: the floor never exceeds its input. -/
theorem floorRatToInt_le (q : Rat) :
    (floorRatToInt q : Rat) ≤ q := by
  rw [floorRatToInt_eq_floor]; exact Rat.floor_le q

/-- Floor upper bound: the input is below floor plus one. -/
theorem lt_floorRatToInt_add_one (q : Rat) :
    q < (floorRatToInt q : Rat) + 1 := by
  rw [floorRatToInt_eq_floor]
  have h := Rat.lt_floor_add_one q
  push_cast at h
  exact h

/-- The floor of a non-negative input is non-negative. -/
theorem floorRatToInt_nonneg {q : Rat} (h : 0 ≤ q) :
    0 ≤ floorRatToInt q := by
  by_contra hc
  have h1 : floorRatToInt q ≤ -1 := by omega
  have h2 : (floorRatToInt q : Rat) ≤ -1 := by exact_mod_cast h1
  have h3 := lt_floorRatToInt_add_one q
  linarith

/-- The floor is monotone. -/
theorem floorRatToInt_mono {a b : Rat} (h : a ≤ b) :
    floorRatToInt a ≤ floorRatToInt b := by
  have h1 : (floorRatToInt a : Rat)
      < (floorRatToInt b : Rat) + 1 :=
    lt_of_le_of_lt (floorRatToInt_le a)
      (lt_of_le_of_lt h (lt_floorRatToInt_add_one b))
  by_contra hc
  have h2 : floorRatToInt b + 1 ≤ floorRatToInt a := by omega
  have h3 : (floorRatToInt b : Rat) + 1
      ≤ (floorRatToInt a : Rat) := by exact_mod_cast h2
  linarith

/-- The floor of an integer is that integer. -/
theorem floorRatToInt_intCast (n : Int) :
    floorRatToInt (n : Rat) = n := by
  have h1 : (floorRatToInt (n : Rat) : Rat) ≤ (n : Rat) :=
    floorRatToInt_le _
  have h2 : (n : Rat) < (floorRatToInt (n : Rat) : Rat) + 1 :=
    lt_floorRatToInt_add_one _
  have h3 : floorRatToInt (n : Rat) ≤ n := by exact_mod_cast h1
  have h4 : n < floorRatToInt (n : Rat) + 1 := by
    have h5 : (n : Rat)
        < ((floorRatToInt (n : Rat) + 1 : Int) : Rat) := by
      push_cast
      exact h2
    exact_mod_cast h5
  omega

/-- The floor of a natural is that natural as an integer. -/
theorem floorRatToInt_natCast (n : Nat) :
    floorRatToInt (n : Rat) = (n : Int) := by
  rw [← Int.cast_natCast]
  exact floorRatToInt_intCast (n : Int)

/-- Truncation of a non-negative input is its floor. -/
theorem truncRatToInt_of_nonneg {q : Rat} (h : 0 ≤ q) :
    truncRatToInt q = floorRatToInt q := by
  unfold truncRatToInt; rw [ite_eq_left h]

/-- Truncation of a negative input negates the mirrored
floor (toward zero, not down). -/
theorem truncRatToInt_of_neg {q : Rat} (h : q < 0) :
    truncRatToInt q = -floorRatToInt (-q) := by
  unfold truncRatToInt
  rw [ite_eq_right (by linarith : ¬ q ≥ 0)]

/-- Truncation is odd: negating the input negates the
truncation. This is the toward-zero symmetry the floor
lacks, and it is what the field writes rely on for
negative stats. -/
theorem truncRatToInt_neg (q : Rat) :
    truncRatToInt (-q) = -truncRatToInt q := by
  rcases (lt_or_ge q 0).symm with h | h
  · rcases eq_or_lt_of_le h with rfl | hlt
    · have hz : floorRatToInt (0 : Rat) = 0 := by
        simpa using floorRatToInt_intCast (0 : Int)
      simp [truncRatToInt_of_nonneg le_rfl, hz]
    · rw [truncRatToInt_of_neg (by linarith : -q < 0),
        truncRatToInt_of_nonneg h]
      simp
  · rw [truncRatToInt_of_nonneg (by linarith : 0 ≤ -q),
      truncRatToInt_of_neg h]
    simp

/-- Truncation error is below one in absolute value: the
written integer and the exact value differ by less than
one, on the toward-zero side. -/
theorem truncRatToInt_sub_lt_one (q : Rat) :
    |(truncRatToInt q : Rat) - q| < 1 := by
  rcases (lt_or_ge q 0).symm with h | h
  · rw [truncRatToInt_of_nonneg h]
    have h1 := floorRatToInt_le q
    have h2 := lt_floorRatToInt_add_one q
    rw [abs_sub_lt_iff]; constructor <;> linarith
  · have hneg := truncRatToInt_neg (-q)
    simp only [neg_neg] at hneg
    have h1 : (truncRatToInt (-q) : Rat) ≤ -q := by
      rw [truncRatToInt_of_nonneg (by linarith : 0 ≤ -q)]
      exact floorRatToInt_le _
    have h2 : -q < (truncRatToInt (-q) : Rat) + 1 := by
      rw [truncRatToInt_of_nonneg (by linarith : 0 ≤ -q)]
      exact lt_floorRatToInt_add_one _
    rw [hneg]
    push_cast
    rw [abs_sub_lt_iff]; constructor <;> linarith

/-- A non-negative input truncates to a non-negative
integer below or at the input. -/
theorem truncRatToInt_le_of_nonneg {q : Rat} (h : 0 ≤ q) :
    (truncRatToInt q : Rat) ≤ q := by
  rw [truncRatToInt_of_nonneg h]; exact floorRatToInt_le q

/-- A negative input truncates to a non-positive integer
above or at the input (toward zero from below). -/
theorem le_truncRatToInt_of_neg {q : Rat} (h : q < 0) :
    q ≤ (truncRatToInt q : Rat) := by
  rw [truncRatToInt_of_neg h]
  have h1 := floorRatToInt_le (-q)
  push_cast
  linarith

/-- Truncation is monotone. -/
theorem truncRatToInt_mono {a b : Rat} (h : a ≤ b) :
    truncRatToInt a ≤ truncRatToInt b := by
  rcases (lt_or_ge b 0).symm with hb | hb
  · rcases (lt_or_ge a 0).symm with ha | ha
    · rw [truncRatToInt_of_nonneg ha, truncRatToInt_of_nonneg hb]
      exact floorRatToInt_mono h
    · have h1 : truncRatToInt a ≤ 0 := by
        rw [truncRatToInt_of_neg ha]
        have := floorRatToInt_nonneg (by linarith : 0 ≤ -a)
        omega
      have h2 : 0 ≤ truncRatToInt b := by
        rw [truncRatToInt_of_nonneg hb]
        exact floorRatToInt_nonneg hb
      omega
  · have ha : a < 0 := lt_of_le_of_lt h hb
    rw [truncRatToInt_of_neg ha, truncRatToInt_of_neg hb]
    have := floorRatToInt_mono (by linarith : -b ≤ -a)
    omega

/-- Truncation of an integer is that integer. -/
theorem truncRatToInt_intCast (n : Int) :
    truncRatToInt (n : Rat) = n := by
  rcases (lt_or_ge n 0).symm with h | h
  · rw [truncRatToInt_of_nonneg (by exact_mod_cast h),
      floorRatToInt_intCast]
  · rw [truncRatToInt_of_neg (by exact_mod_cast h)]
    have : floorRatToInt ((-(n : Rat))) = -n := by
      rw [← Int.cast_neg]; exact floorRatToInt_intCast _
    rw [this]; simp

/-- Truncation pins on both sides of zero: 7/2 truncates
down to 3, -7/2 truncates up to -3 (never -4), and a
sub-one negative truncates to 0. -/
theorem truncRatToInt_pins :
    truncRatToInt (7 / 2 : Rat) = 3 ∧
      truncRatToInt (-7 / 2 : Rat) = -3 ∧
        truncRatToInt (-1 / 2 : Rat) = 0 ∧
          truncRatToInt (0 : Rat) = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- The Nat truncation of a non-positive input is 0
(the saturating `as u32` cast). -/
theorem truncRatToNat_of_nonpos {q : Rat} (h : q ≤ 0) :
    truncRatToNat q = 0 := by
  unfold truncRatToNat
  rcases eq_or_lt_of_le h with rfl | hlt
  · have hz : floorRatToInt (0 : Rat) = 0 :=
      floorRatToInt_intCast 0
    rw [hz]; rfl
  · have h1 : floorRatToInt q ≤ -1 := by
      by_contra hc
      have hnn : 0 ≤ floorRatToInt q := by omega
      have h2 : (0 : Rat) ≤ (floorRatToInt q : Rat) := by
        exact_mod_cast hnn
      have h3 := floorRatToInt_le q
      linarith
    simp [Int.toNat_of_nonpos (by omega : floorRatToInt q ≤ 0)]

/-- On non-negative inputs the Nat truncation is the
floor read back as a natural. -/
theorem truncRatToNat_of_nonneg {q : Rat} (h : 0 ≤ q) :
    (truncRatToNat q : Rat) = (floorRatToInt q : Rat) := by
  unfold truncRatToNat
  have hnn : 0 ≤ floorRatToInt q := floorRatToInt_nonneg h
  rw [← Int.cast_natCast, Int.toNat_of_nonneg hnn]

/-- The Nat truncation never exceeds a non-negative
input. -/
theorem truncRatToNat_cast_le {q : Rat} (h : 0 ≤ q) :
    (truncRatToNat q : Rat) ≤ q := by
  rw [truncRatToNat_of_nonneg h]; exact floorRatToInt_le q

/-- The input is below its Nat truncation plus one. -/
theorem lt_truncRatToNat_add_one {q : Rat} (h : 0 ≤ q) :
    q < (truncRatToNat q : Rat) + 1 := by
  rw [truncRatToNat_of_nonneg h]
  exact lt_floorRatToInt_add_one q

/-- Nat truncation is monotone on non-negative inputs. -/
theorem truncRatToNat_mono {a b : Rat}
    (h : a ≤ b) : truncRatToNat a ≤ truncRatToNat b := by
  unfold truncRatToNat
  have hm := floorRatToInt_mono h
  omega

/-- Nat truncation of a natural is that natural. -/
theorem truncRatToNat_natCast (n : Nat) :
    truncRatToNat (n : Rat) = n := by
  unfold truncRatToNat
  rw [floorRatToInt_natCast]
  simp

/-- Nat truncation pins: halves floor, negatives
saturate. -/
theorem truncRatToNat_pins :
    truncRatToNat (7 / 2 : Rat) = 3 ∧
      truncRatToNat (-7 / 2 : Rat) = 0 ∧
        truncRatToNat (5 : Rat) = 5 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- Rounding (half away from zero, Nat arm) of a
non-positive input is 0. -/
theorem roundRatToNat_of_nonpos {q : Rat} (h : q ≤ 0) :
    roundRatToNat q = 0 := by
  unfold roundRatToNat
  rcases eq_or_lt_of_le h with rfl | hlt
  · rw [ite_eq_left le_rfl]
    have : floorRatToInt ((0 : Rat) + 1 / 2) = 0 := by drv_eval
    rw [this]; rfl
  · rw [ite_eq_right (by linarith : ¬ (0 : Rat) ≤ q)]

/-- Rounding error is at most one half on non-negative
inputs: the rounded value lies in `[q - 1/2, q + 1/2]`. -/
theorem roundRatToNat_bounds {q : Rat} (h : 0 ≤ q) :
    q - 1 / 2 ≤ (roundRatToNat q : Rat) ∧
      (roundRatToNat q : Rat) ≤ q + 1 / 2 := by
  unfold roundRatToNat
  rw [ite_eq_left h]
  have hnn : 0 ≤ floorRatToInt (q + 1 / 2) :=
    floorRatToInt_nonneg (by linarith)
  rw [← Int.cast_natCast, Int.toNat_of_nonneg hnn]
  have h1 := floorRatToInt_le (q + 1 / 2)
  have h2 := lt_floorRatToInt_add_one (q + 1 / 2)
  constructor <;> linarith

/-- Rounding is monotone on non-negative inputs. -/
theorem roundRatToNat_mono {a b : Rat} (ha : 0 ≤ a)
    (h : a ≤ b) : roundRatToNat a ≤ roundRatToNat b := by
  unfold roundRatToNat
  rw [ite_eq_left ha, ite_eq_left (le_trans ha h)]
  have hm := floorRatToInt_mono
    (by linarith : a + 1 / 2 ≤ b + 1 / 2)
  omega

/-- Rounding pins: the half rounds up (away from zero),
below-half rounds down. -/
theorem roundRatToNat_pins :
    roundRatToNat (5 / 2 : Rat) = 3 ∧
      roundRatToNat (12 / 5 : Rat) = 2 ∧
        roundRatToNat (1 / 2 : Rat) = 1 ∧
          roundRatToNat (4 : Rat) = 4 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- The clamp lands inside its interval. -/
theorem clampRat_bounds {lo hi q : Rat} (h : lo ≤ hi) :
    lo ≤ clampRat lo hi q ∧ clampRat lo hi q ≤ hi := by
  unfold clampRat
  constructor
  · exact le_min (le_max_right q lo) h
  · exact min_le_right _ _

/-- An input already inside the interval is unchanged. -/
theorem clampRat_of_mem {lo hi q : Rat} (h1 : lo ≤ q)
    (h2 : q ≤ hi) : clampRat lo hi q = q := by
  unfold clampRat
  rw [max_eq_left h1, min_eq_left h2]

/-- An input below the interval clamps to the low end,
one above clamps to the high end. -/
theorem clampRat_of_outside {lo hi q : Rat} (h : lo ≤ hi) :
    (q ≤ lo → clampRat lo hi q = lo) ∧
      (hi ≤ q → clampRat lo hi q = hi) := by
  unfold clampRat
  constructor
  · intro hq; rw [max_eq_right hq, min_eq_left h]
  · intro hq
    rw [max_eq_left (le_trans h hq), min_eq_right hq]

/-- The clamp is monotone in its input. -/
theorem clampRat_mono {lo hi a b : Rat} (h : a ≤ b) :
    clampRat lo hi a ≤ clampRat lo hi b := by
  unfold clampRat
  exact min_le_min (max_le_max h le_rfl) le_rfl

/-! ## P-DRV-1/2/5: percent register, modifier order, stat read -/

/-- The percent factor denominator never vanishes: the
`-100 -> -99.99` rewrite is exactly what keeps the
remove division defined. -/
theorem percentDenominator_ne_zero (val : Rat) :
    (100 : Rat) + (if val = -100 then -9999 / 100 else val)
      ≠ 0 := by
  split_ifs with h
  · norm_num
  · intro hc; apply h; linarith

/-- P-DRV-1 apply equation, rewrite point included
(the amount that reaches the factor is -99.99 exactly
when the incoming amount is -100). -/
theorem applyPercentModFloatVar_apply_general
    (var val : Rat) :
    applyPercentModFloatVar var val true
      = var * (100 + (if val = -100 then -9999 / 100
          else val)) / 100 := rfl

/-- P-DRV-1 remove equation, rewrite point included. -/
theorem applyPercentModFloatVar_remove_general
    (var val : Rat) :
    applyPercentModFloatVar var val false
      = var * 100 / (100 + (if val = -100 then -9999 / 100
          else val)) := rfl

/-- P-DRV-1 apply equation away from the rewrite point. -/
theorem applyPercentModFloatVar_apply_eq {var val : Rat}
    (h : val ≠ -100) :
    applyPercentModFloatVar var val true
      = var * (100 + val) / 100 := by
  rw [applyPercentModFloatVar_apply_general, ite_eq_right h]

/-- P-DRV-1 remove equation away from the rewrite point. -/
theorem applyPercentModFloatVar_remove_eq {var val : Rat}
    (h : val ≠ -100) :
    applyPercentModFloatVar var val false
      = var * 100 / (100 + val) := by
  rw [applyPercentModFloatVar_remove_general, ite_eq_right h]

/-- P-DRV-1 at the rewrite point: applying -100 divides
by 10000 (the register keeps one hundredth of a percent),
it does not zero the register. -/
theorem applyPercentModFloatVar_neg100_apply (var : Rat) :
    applyPercentModFloatVar var (-100) true = var / 10000 := by
  rw [applyPercentModFloatVar_apply_general]
  norm_num
  ring

/-- P-DRV-1 at the rewrite point, remove side: removing
-100 multiplies by 10000, the exact inverse of the apply
above (a raw -100 remove would divide by zero). -/
theorem applyPercentModFloatVar_neg100_remove (var : Rat) :
    applyPercentModFloatVar var (-100) false = var * 10000 := by
  rw [applyPercentModFloatVar_remove_general]
  norm_num
  ring

/-- A zero percent amount leaves the register unchanged
on both arms. -/
theorem applyPercentModFloatVar_zero_amount (var : Rat)
    (ap : Bool) : applyPercentModFloatVar var 0 ap = var := by
  cases ap
  · rw [applyPercentModFloatVar_remove_general]; norm_num
  · rw [applyPercentModFloatVar_apply_general]; norm_num

/-- A zero register stays zero under any percent write. -/
theorem applyPercentModFloatVar_zero_var (val : Rat)
    (ap : Bool) : applyPercentModFloatVar 0 val ap = 0 := by
  cases ap <;> simp [applyPercentModFloatVar_apply_general,
    applyPercentModFloatVar_remove_general]

/-- P-DRV-1 centerpiece: remove exactly undoes apply,
for every amount including -100. Percent auras therefore
leave no residue when they fade. -/
theorem applyPercentModFloatVar_undo (var val : Rat) :
    applyPercentModFloatVar
        (applyPercentModFloatVar var val true) val false
      = var := by
  have key : ∀ (x w : Rat), w ≠ 0
      → x * w / 100 * 100 / w = x := by
    intro x w hw
    field_simp
  rw [applyPercentModFloatVar_apply_general,
    applyPercentModFloatVar_remove_general]
  exact key var _ (percentDenominator_ne_zero val)

/-- P-DRV-1 centerpiece, other order: apply exactly
undoes remove. -/
theorem applyPercentModFloatVar_undo' (var val : Rat) :
    applyPercentModFloatVar
        (applyPercentModFloatVar var val false) val true
      = var := by
  have key : ∀ (x w : Rat), w ≠ 0
      → x * 100 / w * w / 100 = x := by
    intro x w hw
    field_simp
  rw [applyPercentModFloatVar_remove_general,
    applyPercentModFloatVar_apply_general]
  exact key var _ (percentDenominator_ne_zero val)

/-- Percent writes preserve positivity of the register
when the amount stays above -100 (apply arm). -/
theorem applyPercentModFloatVar_apply_pos {var val : Rat}
    (hv : 0 < var) (ha : -100 < val) :
    0 < applyPercentModFloatVar var val true := by
  rw [applyPercentModFloatVar_apply_eq (by linarith : val ≠ -100)]
  apply div_pos _ (by norm_num : (0 : Rat) < 100)
  exact mul_pos hv (by linarith)

/-- Percent writes preserve positivity (remove arm). -/
theorem applyPercentModFloatVar_remove_pos {var val : Rat}
    (hv : 0 < var) (ha : -100 < val) :
    0 < applyPercentModFloatVar var val false := by
  rw [applyPercentModFloatVar_remove_eq (by linarith : val ≠ -100)]
  apply div_pos _ (by linarith : (0 : Rat) < 100 + val)
  exact mul_pos hv (by norm_num)

/-- Percent apply is monotone in the register when the
amount stays above -100. -/
theorem applyPercentModFloatVar_apply_mono {a b val : Rat}
    (ha : -100 < val) (h : a ≤ b) :
    applyPercentModFloatVar a val true
      ≤ applyPercentModFloatVar b val true := by
  rw [applyPercentModFloatVar_apply_eq (by linarith : val ≠ -100),
    applyPercentModFloatVar_apply_eq (by linarith : val ≠ -100)]
  apply div_le_div_of_nonneg_right _ (by norm_num : (0 : Rat) ≤ 100)
  exact mul_le_mul_of_nonneg_right h (by linarith)

/-- Percent pins: +100 doubles, -50 halves, and the
remove arms invert both on the nose. -/
theorem applyPercentModFloatVar_pins :
    applyPercentModFloatVar 50 100 true = 100 ∧
      applyPercentModFloatVar 50 (-50) true = 25 ∧
        applyPercentModFloatVar 100 100 false = 50 ∧
          applyPercentModFloatVar 25 (-50) false = 50 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Identity group fields (values 0, percents 1). -/
theorem statModGroupDefault_fields :
    statModGroupDefault.baseValue = 0 ∧
      statModGroupDefault.basePct = 1 ∧
        statModGroupDefault.totalValue = 0 ∧
          statModGroupDefault.totalPct = 1 :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- A base-value write touches only the base-value
register: apply adds, remove subtracts, the other three
registers are untouched. -/
theorem handleStatModifier_baseValue (g : StatModGroup)
    (a : Rat) :
    (handleStatModifier g .baseValue a true).baseValue
        = g.baseValue + a ∧
      (handleStatModifier g .baseValue a false).baseValue
        = g.baseValue - a ∧
      (handleStatModifier g .baseValue a true).basePct
        = g.basePct ∧
      (handleStatModifier g .baseValue a true).totalValue
        = g.totalValue ∧
      (handleStatModifier g .baseValue a true).totalPct
        = g.totalPct := by
  obtain ⟨bv, bp, tv, tp⟩ := g
  refine ⟨rfl, ?_, rfl, rfl, rfl⟩
  change bv + -a = bv - a
  ring

/-- A total-value write touches only the total-value
register. -/
theorem handleStatModifier_totalValue (g : StatModGroup)
    (a : Rat) :
    (handleStatModifier g .totalValue a true).totalValue
        = g.totalValue + a ∧
      (handleStatModifier g .totalValue a false).totalValue
        = g.totalValue - a ∧
      (handleStatModifier g .totalValue a true).baseValue
        = g.baseValue ∧
      (handleStatModifier g .totalValue a true).totalPct
        = g.totalPct := by
  obtain ⟨bv, bp, tv, tp⟩ := g
  refine ⟨rfl, ?_, rfl, rfl⟩
  change tv + -a = tv - a
  ring

/-- Percent writes route through the percent update on
their own register only. -/
theorem handleStatModifier_percent_fields (g : StatModGroup)
    (a : Rat) (ap : Bool) :
    (handleStatModifier g .basePct a ap).basePct
        = applyPercentModFloatVar g.basePct a ap ∧
      (handleStatModifier g .totalPct a ap).totalPct
        = applyPercentModFloatVar g.totalPct a ap ∧
      (handleStatModifier g .basePct a ap).totalValue
        = g.totalValue ∧
      (handleStatModifier g .totalPct a ap).baseValue
        = g.baseValue := by
  obtain ⟨bv, bp, tv, tp⟩ := g
  exact ⟨rfl, rfl, rfl, rfl⟩

/-- Value-register remove undoes apply on the whole
group (base value). -/
theorem handleStatModifier_baseValue_undo (g : StatModGroup)
    (a : Rat) :
    handleStatModifier
        (handleStatModifier g .baseValue a true)
        .baseValue a false = g := by
  obtain ⟨bv, bp, tv, tp⟩ := g
  change (⟨bv + a + -a, bp, tv, tp⟩ : StatModGroup)
    = ⟨bv, bp, tv, tp⟩
  congr 1
  ring

/-- Value-register remove undoes apply (total value). -/
theorem handleStatModifier_totalValue_undo
    (g : StatModGroup) (a : Rat) :
    handleStatModifier
        (handleStatModifier g .totalValue a true)
        .totalValue a false = g := by
  obtain ⟨bv, bp, tv, tp⟩ := g
  change (⟨bv, bp, tv + a + -a, tp⟩ : StatModGroup)
    = ⟨bv, bp, tv, tp⟩
  congr 1
  ring

/-- Percent-register remove undoes apply on the whole
group (base percent), via the P-DRV-1 inverse law. -/
theorem handleStatModifier_basePct_undo (g : StatModGroup)
    (a : Rat) :
    handleStatModifier
        (handleStatModifier g .basePct a true)
        .basePct a false = g := by
  obtain ⟨bv, bp, tv, tp⟩ := g
  change (⟨bv, applyPercentModFloatVar
      (applyPercentModFloatVar bp a true) a false, tv, tp⟩ :
      StatModGroup) = ⟨bv, bp, tv, tp⟩
  rw [applyPercentModFloatVar_undo]

/-- Percent-register remove undoes apply (total percent). -/
theorem handleStatModifier_totalPct_undo (g : StatModGroup)
    (a : Rat) :
    handleStatModifier
        (handleStatModifier g .totalPct a true)
        .totalPct a false = g := by
  obtain ⟨bv, bp, tv, tp⟩ := g
  change (⟨bv, bp, tv, applyPercentModFloatVar
      (applyPercentModFloatVar tp a true) a false⟩ :
      StatModGroup) = ⟨bv, bp, tv, tp⟩
  rw [applyPercentModFloatVar_undo]

/-- Modifier order, register independence: writes to
different registers commute on the group (base value vs
total percent shown; each write touches one field). -/
theorem handleStatModifier_commute (g : StatModGroup)
    (a b : Rat) (ap bp : Bool) :
    handleStatModifier
        (handleStatModifier g .baseValue a ap)
        .totalPct b bp
      = handleStatModifier
          (handleStatModifier g .totalPct b bp)
          .baseValue a ap := by
  obtain ⟨bv, bpc, tv, tp⟩ := g
  simp only [handleStatModifier]

/-- P-DRV-2 zero arm: a non-positive total percent
zeroes the whole composition, whatever the other
registers hold. -/
theorem totalStatValue_of_totalPct_nonpos
    {create itemBase : Rat} {g : StatModGroup}
    (h : g.totalPct ≤ 0) :
    totalStatValue create itemBase g = 0 := by
  unfold totalStatValue; rw [ite_eq_left h]

/-- P-DRV-2 composition equation on the live arm: base
sum first, then base percent, then total value added,
then total percent — in that order. -/
theorem totalStatValue_of_pos {create itemBase : Rat}
    {g : StatModGroup} (h : 0 < g.totalPct) :
    totalStatValue create itemBase g
      = ((create + itemBase + g.baseValue) * g.basePct
        + g.totalValue) * g.totalPct := by
  unfold totalStatValue
  rw [ite_eq_right (by linarith : ¬ g.totalPct ≤ 0)]

/-- At the identity group the total is create plus item
base, nothing else. -/
theorem totalStatValue_default (create itemBase : Rat) :
    totalStatValue create itemBase statModGroupDefault
      = create + itemBase := by
  rw [totalStatValue_of_pos (by drv_eval : (0 : Rat)
    < statModGroupDefault.totalPct)]
  simp [statModGroupDefault]

/-- Full-order pin on the test group: ((10+5+3)*3/2+4)*2
= 62 — the Rust unit-test composition value. -/
theorem totalStatValue_test_pin :
    totalStatValue 10 5 gTest = 62 := by drv_eval

/-- Modifier order matters: swapping the base percent
and the total percent changes the result (62 vs 60 on
the same register multiset), so the order in
`totalStatValue_of_pos` is load-bearing. -/
theorem totalStatValue_order_matters :
    totalStatValue 10 5 ⟨3, 3 / 2, 4, 2⟩ = 62 ∧
      totalStatValue 10 5 ⟨3, 2, 4, 3 / 2⟩ = 60 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Single-register arms: base percent scales the base
sum only, total value adds after it, total percent
scales everything. -/
theorem totalStatValue_single_regs (c i : Rat) :
    totalStatValue c i ⟨0, 2, 0, 1⟩ = (c + i) * 2 ∧
      totalStatValue c i ⟨0, 1, 7, 1⟩ = c + i + 7 ∧
        totalStatValue c i ⟨0, 1, 0, 3⟩ = (c + i) * 3 ∧
          totalStatValue c i ⟨5, 1, 0, 1⟩ = c + i + 5 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;>
    (rw [totalStatValue_of_pos (by norm_num)]; ring)

/-- EXC-DRV-31 (modeled Rust side pinned, not closed):
the base-value register and the item-base parameter
enter the formula through the same sum — folding the
register into the item channel changes nothing. In Rust
the register has zero writers and `itemBase` is the live
channel; the formula keeps both, as modeled. -/
theorem totalStatValue_baseValue_channel
    (create itemBase : Rat) (g : StatModGroup) :
    totalStatValue create itemBase g
      = totalStatValue create (itemBase + g.baseValue)
          { g with baseValue := 0 } := by
  by_cases h : g.totalPct ≤ 0
  · rw [totalStatValue_of_totalPct_nonpos h,
      totalStatValue_of_totalPct_nonpos
        (g := { g with baseValue := (0 : Rat) }) h]
  · have hpos : 0 < g.totalPct := by linarith
    rw [totalStatValue_of_pos hpos,
      totalStatValue_of_pos
        (g := { g with baseValue := (0 : Rat) }) hpos]
    change ((create + itemBase + g.baseValue) * g.basePct
        + g.totalValue) * g.totalPct
      = ((create + (itemBase + g.baseValue) + 0) * g.basePct
        + g.totalValue) * g.totalPct
    ring

/-- The composition is monotone in the create value
when both percent registers are non-negative (the
reachable shape: percents start at 1 and stay positive
above -100 amounts). -/
theorem totalStatValue_mono_create {c1 c2 itemBase : Rat}
    {g : StatModGroup} (hbp : 0 ≤ g.basePct) (h : c1 ≤ c2) :
    totalStatValue c1 itemBase g
      ≤ totalStatValue c2 itemBase g := by
  by_cases htp : g.totalPct ≤ 0
  · rw [totalStatValue_of_totalPct_nonpos htp,
      totalStatValue_of_totalPct_nonpos htp]
  · rw [totalStatValue_of_pos (by linarith),
      totalStatValue_of_pos (by linarith)]
    have h1 : (c1 + itemBase + g.baseValue) * g.basePct
        ≤ (c2 + itemBase + g.baseValue) * g.basePct :=
      mul_le_mul_of_nonneg_right (by linarith) hbp
    have h2 : (c1 + itemBase + g.baseValue) * g.basePct
          + g.totalValue
        ≤ (c2 + itemBase + g.baseValue) * g.basePct
          + g.totalValue := by linarith
    exact mul_le_mul_of_nonneg_right h2 (by linarith)

/-- The composition is monotone in the total-value
register on the live arm. -/
theorem totalStatValue_mono_totalValue
    {create itemBase : Rat} {g : StatModGroup} {t : Rat}
    (ht : g.totalValue ≤ t) :
    totalStatValue create itemBase g
      ≤ totalStatValue create itemBase
          { g with totalValue := t } := by
  by_cases htp : g.totalPct ≤ 0
  · rw [totalStatValue_of_totalPct_nonpos htp,
      totalStatValue_of_totalPct_nonpos
        (g := { g with totalValue := t }) htp]
  · have hpos : 0 < g.totalPct := by linarith
    rw [totalStatValue_of_pos hpos,
      totalStatValue_of_pos
        (g := { g with totalValue := t }) hpos]
    change ((create + itemBase + g.baseValue) * g.basePct
        + g.totalValue) * g.totalPct
      ≤ ((create + itemBase + g.baseValue) * g.basePct
        + t) * g.totalPct
    apply mul_le_mul_of_nonneg_right _ (le_of_lt hpos)
    linarith

/-- Non-negative inputs compose to a non-negative
total. -/
theorem totalStatValue_nonneg {create itemBase : Rat}
    {g : StatModGroup} (hc : 0 ≤ create)
    (hi : 0 ≤ itemBase) (hbv : 0 ≤ g.baseValue)
    (hbp : 0 ≤ g.basePct) (htv : 0 ≤ g.totalValue) :
    0 ≤ totalStatValue create itemBase g := by
  by_cases htp : g.totalPct ≤ 0
  · rw [totalStatValue_of_totalPct_nonpos htp]
  · rw [totalStatValue_of_pos (by linarith)]
    exact mul_nonneg
      (add_nonneg
        (mul_nonneg (add_nonneg (add_nonneg hc hi) hbv) hbp)
        htv)
      (by linarith)

/-- P-DRV-5: the stat read is the stored word as a
rational, verbatim. -/
theorem statRead_eq (w : Nat) : statRead w = (w : Rat) := rfl

/-- P-DRV-5: reads are non-negative and monotone in the
word — including the huge read-back of a word written
from a negative stat. -/
theorem statRead_nonneg_mono {a b : Nat} (h : a ≤ b) :
    0 ≤ statRead a ∧ statRead a ≤ statRead b := by
  rw [statRead_eq, statRead_eq]
  exact ⟨by positivity, by exact_mod_cast h⟩

/-- P-DRV-5 huge-read-back pin: the word `2^32 - 5` (a
-5 stat through a raw setter) reads back as itself,
not as -5. -/
theorem statRead_huge_pin :
    statRead 4294967291 = 4294967291 := by drv_eval

/-! ## P-DRV-3/4: stat-aura routing and display halves -/

/-- Misc matching: a negative misc matches every stat,
otherwise the misc must equal the stat. -/
theorem statMatches_iff (m : Int) (s : Nat) :
    statMatches m s = true ↔ m < 0 ∨ m = (s : Int) := by
  simp [statMatches]

/-- Misc -1 (all stats) matches every stat index, and a
stat misc matches only its own stat. -/
theorem statMatches_pins :
    statMatches (-1) 0 = true ∧ statMatches (-1) 4 = true ∧
      statMatches 2 2 = true ∧ statMatches 2 3 = false ∧
        statMatches (-7) 3 = true := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Register routing by aura id: 29 to total value,
80 to base percent, 137 to total percent, anything else
nowhere. -/
theorem statAuraKind_table :
    statAuraKind 29 = some .totalValue ∧
      statAuraKind 80 = some .basePct ∧
        statAuraKind 137 = some .totalPct ∧
          statAuraKind 0 = none ∧
            statAuraKind 30 = none := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- No aura outside the three routed ids has a register. -/
theorem statAuraKind_eq_none {a : Nat} (h1 : a ≠ 29)
    (h2 : a ≠ 80) (h3 : a ≠ 137) : statAuraKind a = none := by
  unfold statAuraKind
  simp [auraModStat, auraModPercentStat,
    auraModTotalStatPercentage, h1, h2, h3]

/-- Display routing by aura id: 29 writes the flat
halves, 137 percent-scales them, 80 (and everything
else) writes neither. -/
theorem statAuraDisplay_table :
    statAuraDisplay 29 = .buff ∧
      statAuraDisplay 137 = .percentBuff ∧
        statAuraDisplay 80 = .none ∧
          statAuraDisplay 0 = .none := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-3 aura-29 gate: misc in [-2, 4] and matching
the stat. EXC-DRV-27 CLOSED by the DRV-27 fix: the
C++ Scorpid Sting override branch now lives at the
Rust call sites and is modeled at
`scorpidStingTriggers` below — this gate, with no
spell-id input, is unchanged. -/
theorem statAuraApplies_29 (m : Int) (p : Bool) (s : Nat) :
    statAuraApplies 29 m p s
      = ((-2 ≤ m && m ≤ 4) && statMatches m s) := by
  simp [statAuraApplies, auraModStat]

/-- P-DRV-3 aura-80 gate: players only, misc in
[-1, 4], matching the stat. -/
theorem statAuraApplies_80 (m : Int) (p : Bool) (s : Nat) :
    statAuraApplies 80 m p s
      = ((p && -1 ≤ m && m ≤ 4) && statMatches m s) := by
  simp [statAuraApplies, auraModStat, auraModPercentStat,
    Bool.and_assoc]

/-- P-DRV-3 aura-137 gate: misc in [-1, 4], matching
the stat, any unit kind. -/
theorem statAuraApplies_137 (m : Int) (p : Bool) (s : Nat) :
    statAuraApplies 137 m p s
      = ((-1 ≤ m && m ≤ 4) && statMatches m s) := by
  simp [statAuraApplies, auraModStat, auraModPercentStat,
    auraModTotalStatPercentage]

/-- Aura 80 never applies to a non-player, whatever the
misc and stat. -/
theorem statAuraApplies_80_creature (m : Int) (s : Nat) :
    statAuraApplies 80 m false s = false := by
  rw [statAuraApplies_80]; simp

/-- No unrouted aura id ever applies. -/
theorem statAuraApplies_other {a : Nat} (h1 : a ≠ 29)
    (h2 : a ≠ 80) (h3 : a ≠ 137) (m : Int) (p : Bool)
    (s : Nat) : statAuraApplies a m p s = false := by
  unfold statAuraApplies
  simp [auraModStat, auraModPercentStat,
    auraModTotalStatPercentage, h1, h2, h3]

/-- Gate range edges: aura 29 accepts misc -2 (all
stats) where 80/137 reject it, and every aura rejects
misc 5 and misc -3. -/
theorem statAuraApplies_range_pins :
    statAuraApplies 29 (-2) false 3 = true ∧
      statAuraApplies 80 (-2) true 3 = false ∧
        statAuraApplies 137 (-2) false 3 = false ∧
          statAuraApplies 29 5 true 4 = false ∧
            statAuraApplies 137 (-3) true 0 = false ∧
              statAuraApplies 137 4 false 4 = true ∧
                statAuraApplies 137 4 false 3 = false := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- A failed gate leaves the group untouched. -/
theorem applyStatAuraToGroup_of_not_applies
    (g : StatModGroup) {a : Nat} {m : Int} {p : Bool}
    {s : Nat} (h : statAuraApplies a m p s = false)
    (amt : Rat) (ap : Bool) :
    applyStatAuraToGroup g a m p s amt ap = g := by
  unfold applyStatAuraToGroup
  simp [h]

/-- A passing aura-29 gate writes the total-value
register. -/
theorem applyStatAuraToGroup_29 (g : StatModGroup)
    {m : Int} {p : Bool} {s : Nat}
    (h : statAuraApplies 29 m p s = true) (amt : Rat)
    (ap : Bool) :
    applyStatAuraToGroup g 29 m p s amt ap
      = handleStatModifier g .totalValue amt ap := by
  unfold applyStatAuraToGroup
  rw [ite_eq_left h]
  have hk : statAuraKind 29 = some .totalValue :=
    statAuraKind_table.1
  rw [hk]

/-- A passing aura-80 gate writes the base-percent
register. -/
theorem applyStatAuraToGroup_80 (g : StatModGroup)
    {m : Int} {s : Nat}
    (h : statAuraApplies 80 m true s = true) (amt : Rat)
    (ap : Bool) :
    applyStatAuraToGroup g 80 m true s amt ap
      = handleStatModifier g .basePct amt ap := by
  unfold applyStatAuraToGroup
  rw [ite_eq_left h]
  have hk : statAuraKind 80 = some .basePct :=
    statAuraKind_table.2.1
  rw [hk]

/-- A passing aura-137 gate writes the total-percent
register. -/
theorem applyStatAuraToGroup_137 (g : StatModGroup)
    {m : Int} {p : Bool} {s : Nat}
    (h : statAuraApplies 137 m p s = true) (amt : Rat)
    (ap : Bool) :
    applyStatAuraToGroup g 137 m p s amt ap
      = handleStatModifier g .totalPct amt ap := by
  unfold applyStatAuraToGroup
  rw [ite_eq_left h]
  have hk : statAuraKind 137 = some .totalPct :=
    statAuraKind_table.2.2.1
  rw [hk]

/-- Routed-write pin: a +10 aura-29 on strength lands
entirely in the total value of the strength group. -/
theorem applyStatAuraToGroup_pin :
    (applyStatAuraToGroup statModGroupDefault 29 0 true 0
      10 true).totalValue = 10 ∧
      (applyStatAuraToGroup statModGroupDefault 29 0 true 0
        10 true).basePct = 1 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Scorpid talent-rank table: 2388/2389/2390 map to
10/20/30, anything else to 0 (EXC-DRV-27 closure). -/
theorem scorpidTalentPct_table :
    scorpidTalentPct 2388 = 10 ∧ scorpidTalentPct 2389 = 20 ∧
      scorpidTalentPct 2390 = 30 ∧ scorpidTalentPct 0 = 0 := by
  decide

/-- Rank-2 pin: 20% of 100 cuts 20 (the adopted Rust
probe's numbers). -/
theorem scorpidStaminaCut_rank2_pin :
    scorpidStaminaCut 100 20 = 20 := by
  decide

/-- Truncation pin: 20% of -99 cuts -19
(truncate-toward-zero, not floor). -/
theorem scorpidStaminaCut_trunc_pin :
    scorpidStaminaCut (-99) 20 = -19 := by
  decide

/-- Zero arms: a zero amount or a zero pct cuts 0. -/
theorem scorpidStaminaCut_zero :
    scorpidStaminaCut 0 20 = 0 ∧ scorpidStaminaCut 100 0 = 0 := by
  decide

/-- Trigger gate equation: sting-family bit, strength
misc, nonzero ranked cut. -/
theorem scorpidStingTriggers_eq (flags : Nat) (m : Int)
    (pct : Nat) (amt : Int) :
    scorpidStingTriggers flags m pct amt
      = (flags &&& 32768 != 0 && m = 0
        && scorpidStaminaCut amt pct != 0) := by
  simp [scorpidStingTriggers]

/-- Trigger pins: the full sting plus rank-2 talent
fires; wrong family, wrong misc, missing talent, and
zero-cut arms do not. -/
theorem scorpidStingTriggers_pins :
    scorpidStingTriggers 32768 0 20 100 = true ∧
      scorpidStingTriggers 0 0 20 100 = false ∧
        scorpidStingTriggers 32768 2 20 100 = false ∧
          scorpidStingTriggers 32768 0 0 100 = false ∧
            scorpidStingTriggers 32768 0 20 1 = false := by
  decide

/-- Unsting strip equation: sting-family strength legs
strip 19486 spell-wide. -/
theorem scorpidUnstingStrips_eq (flags : Nat) (m : Int) :
    scorpidUnstingStrips flags m
      = (flags &&& 32768 != 0 && m = 0) := by
  simp [scorpidUnstingStrips]

/-- Unsting strip pins. -/
theorem scorpidUnstingStrips_pins :
    scorpidUnstingStrips 32768 0 = true ∧
      scorpidUnstingStrips 0 0 = false ∧
        scorpidUnstingStrips 32768 2 = false := by
  decide

/-- P-DRV-4 flat display, positive amount on apply:
the positive half grows, the negative half is kept. -/
theorem applyStatBuffMod_of_pos_apply {p n a : Rat}
    (h : 0 < a) :
    applyStatBuffMod p n a true = (p + a, n) := by
  simp [applyStatBuffMod, h]

/-- P-DRV-4 flat display, positive amount on remove:
the positive half shrinks by the amount. -/
theorem applyStatBuffMod_of_pos_remove {p n a : Rat}
    (h : 0 < a) :
    applyStatBuffMod p n a false = (p + -a, n) := by
  simp [applyStatBuffMod, h]

/-- P-DRV-4 flat display, non-positive amount on apply:
the NEGATIVE half moves (zero included — the sign test
is strict). -/
theorem applyStatBuffMod_of_nonpos_apply {p n a : Rat}
    (h : a ≤ 0) :
    applyStatBuffMod p n a true = (p, n + a) := by
  simp [applyStatBuffMod,
    show ¬ (0 : Rat) < a by linarith]

/-- P-DRV-4 flat display, non-positive amount on
remove: the negative half moves back. -/
theorem applyStatBuffMod_of_nonpos_remove {p n a : Rat}
    (h : a ≤ 0) :
    applyStatBuffMod p n a false = (p, n + -a) := by
  simp [applyStatBuffMod,
    show ¬ (0 : Rat) < a by linarith]

/-- Flat display pins across the sign test: +3 grows
the positive half, -3 shrinks the negative half, and a
zero amount writes the negative half (invisibly). -/
theorem applyStatBuffMod_pins :
    applyStatBuffMod 5 (-2) 3 true = (8, -2) ∧
      applyStatBuffMod 5 (-2) (-3) true = (5, -5) ∧
        applyStatBuffMod 5 (-2) 0 true = (5, -2) ∧
          applyStatBuffMod 8 (-2) 3 false = (5, -2) := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Flat display remove undoes apply on both halves,
on either side of the sign test. -/
theorem applyStatBuffMod_undo (p n a : Rat) :
    applyStatBuffMod (applyStatBuffMod p n a true).1
        (applyStatBuffMod p n a true).2 a false
      = (p, n) := by
  by_cases h : 0 < a
  · rw [applyStatBuffMod_of_pos_apply h,
      applyStatBuffMod_of_pos_remove h]
    congr 1
    ring
  · have h' : a ≤ 0 := by linarith
    rw [applyStatBuffMod_of_nonpos_apply h',
      applyStatBuffMod_of_nonpos_remove h']
    congr 1
    ring

/-- P-DRV-4 percent display: both halves go through
the percent update with the same amount. -/
theorem applyStatPercentBuffMod_eq (p n a : Rat)
    (ap : Bool) :
    applyStatPercentBuffMod p n a ap
      = (applyPercentModFloatVar p a ap,
        applyPercentModFloatVar n a ap) := rfl

/-- Percent display remove undoes apply on both
halves, by the P-DRV-1 inverse law componentwise. -/
theorem applyStatPercentBuffMod_undo (p n a : Rat) :
    applyStatPercentBuffMod
        (applyStatPercentBuffMod p n a true).1
        (applyStatPercentBuffMod p n a true).2 a false
      = (p, n) := by
  change (applyPercentModFloatVar
      (applyPercentModFloatVar p a true) a false,
      applyPercentModFloatVar
        (applyPercentModFloatVar n a true) a false)
    = (p, n)
  rw [applyPercentModFloatVar_undo,
    applyPercentModFloatVar_undo]

/-! ## Modifier sums and the percent preserve (feeds P-DRV-10/20) -/

/-- No health auras: flat 0, percent 1. -/
theorem healthModifierGroups_nil :
    healthModifierGroups [] = (0, 1) := rfl

/-- Health sum pins: aura 34 adds flat, aura 133
multiplies the percent, other auras are ignored, and
percents compose multiplicatively (two +20s give 36/25,
not 7/5). -/
theorem healthModifierGroups_pins :
    healthModifierGroups [auraHp] = (50, 1) ∧
      healthModifierGroups [auraHpPct] = (0, 6 / 5) ∧
        healthModifierGroups [auraHp, auraHpPct]
          = (50, 6 / 5) ∧
          healthModifierGroups [auraHpPct, auraHpPct]
            = (0, 36 / 25) ∧
            healthModifierGroups [⟨99, 0, 7⟩] = (0, 1) := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- The health percent product stays positive while
every percent amount stays above -100 (each factor
`(100 + a)/100` is positive), at any starting
accumulator. -/
theorem healthFold_snd_pos :
    ∀ (l : List AuraAmount) (acc : Rat × Rat),
      0 < acc.2 →
      (∀ e ∈ l, e.auraType = auraModIncreaseHealthPercent
        → (-100 : Rat) < (e.amount : Rat)) →
      0 < (l.foldl
        (fun acc e =>
          if e.auraType = auraModIncreaseHealth then
            (acc.1 + (e.amount : Rat), acc.2)
          else if e.auraType
              = auraModIncreaseHealthPercent then
            (acc.1, acc.2 * (100 + (e.amount : Rat)) / 100)
          else acc) acc).2 := by
  intro l
  induction l with
  | nil =>
      intro acc hacc _
      simpa using hacc
  | cons e l ih =>
      intro acc hacc hall
      rw [List.foldl_cons]
      apply ih
      · show 0 < ((if e.auraType = auraModIncreaseHealth
            then (acc.1 + (e.amount : Rat), acc.2)
          else if e.auraType
              = auraModIncreaseHealthPercent then
            (acc.1, acc.2 * (100 + (e.amount : Rat)) / 100)
          else acc) : Rat × Rat).2
        split_ifs with h1 h2
        · exact hacc
        · have hamt := hall e (by simp) h2
          exact div_pos (mul_pos hacc (by linarith))
            (by norm_num)
        · exact hacc
      · intro x hx hxt
        exact hall x (List.mem_cons_of_mem e hx) hxt

/-- The health-modifier percent is positive whenever
every 133 amount exceeds -100 — so the max-health
scaling in P-DRV-10 never flips sign on reachable aura
sets. -/
theorem healthModifierGroups_snd_pos (l : List AuraAmount)
    (h : ∀ e ∈ l,
      e.auraType = auraModIncreaseHealthPercent
        → (-100 : Rat) < (e.amount : Rat)) :
    0 < (healthModifierGroups l).2 := by
  unfold healthModifierGroups
  exact healthFold_snd_pos l (0, 1) (by norm_num) h

/-- No power auras: flat 0, percent 1, for every power. -/
theorem powerModifierGroups_nil (power : Nat) :
    powerModifierGroups [] power = (0, 1) := rfl

/-- Power sum pins: the misc must equal the power —
aura 35 on misc 0 feeds power 0 only, aura 132 scales
its own power, and a wrong-misc aura is ignored even
with the right id. -/
theorem powerModifierGroups_pins :
    powerModifierGroups [auraPow] 0 = (30, 1) ∧
      powerModifierGroups [auraPow] 1 = (0, 1) ∧
        powerModifierGroups [⟨132, 3, 50⟩] 3 = (0, 3 / 2) ∧
          powerModifierGroups [⟨35, 1, 30⟩] 0 = (0, 1) ∧
            powerModifierGroups [auraPow, ⟨132, 0, 50⟩] 0
              = (30, 3 / 2) := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- If no effect targets the power, its groups stay at
the identity, at any starting accumulator shape the
fold preserves. -/
theorem powerFold_misc_ne :
    ∀ (l : List AuraAmount) (power : Nat)
      (acc : Rat × Rat),
      (∀ e ∈ l, e.miscValue ≠ (power : Int)) →
      l.foldl
        (fun acc e =>
          if e.miscValue ≠ (power : Int) then acc
          else if e.auraType = auraModIncreaseEnergy then
            (acc.1 + (e.amount : Rat), acc.2)
          else if e.auraType
              = auraModIncreaseEnergyPercent then
            (acc.1, acc.2 * (100 + (e.amount : Rat)) / 100)
          else acc) acc = acc := by
  intro l
  induction l with
  | nil => intro power acc _; rfl
  | cons e l ih =>
      intro power acc hall
      rw [List.foldl_cons]
      have he : e.miscValue ≠ (power : Int) :=
        hall e (by simp)
      have hstep : (if e.miscValue ≠ (power : Int)
            then acc
          else if e.auraType = auraModIncreaseEnergy then
            (acc.1 + (e.amount : Rat), acc.2)
          else if e.auraType
              = auraModIncreaseEnergyPercent then
            (acc.1, acc.2 * (100 + (e.amount : Rat)) / 100)
          else acc) = acc := by
        rw [ite_eq_left he]
      simp only [hstep]
      exact ih power acc
        (fun x hx => hall x (List.mem_cons_of_mem e hx))

/-- A power with no targeted effects keeps identity
modifier groups. -/
theorem powerModifierGroups_misc_ne (l : List AuraAmount)
    (power : Nat)
    (h : ∀ e ∈ l, e.miscValue ≠ (power : Int)) :
    powerModifierGroups l power = (0, 1) := by
  unfold powerModifierGroups
  exact powerFold_misc_ne l power (0, 1) h

/-- The preserve rescale is the floored truncating
product, by definition. -/
theorem preservePercentTrunc_eq (newMax oldHp oldMax : Rat) :
    preservePercentTrunc newMax oldHp oldMax
      = (if oldHp > 0 ∧ truncRatToNat (newMax * (oldHp / oldMax)) = 0 then 1
        else truncRatToNat (newMax * (oldHp / oldMax))) := rfl

/-- EXC-DRV-26 CLOSED: the preserved current floors at
1 — 1 HP of 1000 at a new max of 10 preserves to 1,
the C++ `SetHealthPercent` floor. -/
theorem preservePercentTrunc_floor_pin :
    preservePercentTrunc 10 1 1000 = 1 := by drv_eval

/-- At full health over a live (nonzero) Nat max the
preserve is the max exactly: the trunc is the max, so
the floor never bites. -/
theorem preservePercentTrunc_full {n : Nat} {x : Rat}
    (hx : x ≠ 0) (hn : n ≠ 0) :
    preservePercentTrunc n x x = n := by
  unfold preservePercentTrunc
  rw [div_self hx, mul_one, truncRatToNat_natCast,
    ite_eq_right (fun h => hn h.2)]

/-- The preserved current never exceeds the new max
when the old fraction is a genuine fraction and the
max admits the floor. -/
theorem preservePercentTrunc_le {newMax oldHp oldMax : Rat}
    (hnew : 0 ≤ newMax) (hhp : 0 ≤ oldHp)
    (hle : oldHp ≤ oldMax) (hmax : 0 < oldMax)
    (h1 : 1 ≤ newMax) :
    (preservePercentTrunc newMax oldHp oldMax : Rat)
      ≤ newMax := by
  unfold preservePercentTrunc
  by_cases hc : oldHp > 0 ∧ truncRatToNat (newMax * (oldHp / oldMax)) = 0
  · rw [ite_eq_left hc, Nat.cast_one]
    exact h1
  · rw [ite_eq_right hc]
    have hfrac : oldHp / oldMax ≤ 1 := by
      rw [div_le_one hmax]; exact hle
    have hnn : 0 ≤ newMax * (oldHp / oldMax) :=
      mul_nonneg hnew (div_nonneg hhp (le_of_lt hmax))
    refine le_trans (truncRatToNat_cast_le hnn) ?_
    have := mul_le_mul_of_nonneg_left hfrac hnew
    rwa [mul_one] at this

/-- A zero new max floors positive old HP to the
pre-clamp 1 (the `set_health` clamp takes it back to
0). -/
theorem preservePercentTrunc_zero_max_pos {oldHp oldMax : Rat}
    (h : 0 < oldHp) :
    preservePercentTrunc 0 oldHp oldMax = 1 := by
  have h0 : truncRatToNat (0 : Rat) = 0 :=
    truncRatToNat_of_nonpos le_rfl
  unfold preservePercentTrunc
  rw [zero_mul, h0, ite_eq_left ⟨h, rfl⟩]

/-- A zero new max preserves nonpositive old HP to
zero (the floor needs positive HP). -/
theorem preservePercentTrunc_zero_max_nonpos {oldHp oldMax : Rat}
    (h : oldHp ≤ 0) :
    preservePercentTrunc 0 oldHp oldMax = 0 := by
  have h0 : truncRatToNat (0 : Rat) = 0 :=
    truncRatToNat_of_nonpos le_rfl
  unfold preservePercentTrunc
  rw [zero_mul, h0, ite_eq_right (fun hc => not_lt_of_ge h hc.1)]

/-- The Lifegiving heal is the truncated 15%, by
definition. -/
theorem lifegivingHeal_eq (m : Nat) :
    lifegivingHeal m = (m * 15) / 100 := rfl

/-- EXC-DRV-26 CLOSED: the 26a probe shape — a fresh
540 max heals 81. -/
theorem lifegivingHeal_pin : lifegivingHeal 540 = 81 := by decide

/-- The 15% heal never exceeds the max it is taken
from. -/
theorem lifegivingHeal_le (m : Nat) : lifegivingHeal m ≤ m := by
  unfold lifegivingHeal
  omega

/-- The kill condition is the max-1 test, by
definition. -/
theorem healthPctKills_eq (n : Nat) :
    healthPctKills n = (n == 1) := rfl

/-- EXC-DRV-26 CLOSED: max 1 kills. -/
theorem healthPctKills_one : healthPctKills 1 = true := by decide

/-- Max 0 does not kill (no max to shrink onto). -/
theorem healthPctKills_zero : healthPctKills 0 = false := by decide

/-- Max 2 does not kill. -/
theorem healthPctKills_two : healthPctKills 2 = false := by decide

/-- The flat-power adjust is the two-sided clamp, by
definition. -/
theorem flatPowerAdjust_eq (cur : Nat) (delta : Int) (max : Nat) :
    flatPowerAdjust cur delta max
      = (if (cur : Int) + delta ≤ 0 then 0
        else if (max : Int) ≤ (cur : Int) + delta then max
        else ((cur : Int) + delta).toNat) := rfl

/-- EXC-DRV-26 CLOSED: the 26d probe shape — a parked
35 dropping 30 lands 5. -/
theorem flatPowerAdjust_remove_pin :
    flatPowerAdjust 35 (-30) 500 = 5 := by decide

/-- The apply mirror: 35 rising 30 lands 65. -/
theorem flatPowerAdjust_apply_pin :
    flatPowerAdjust 35 30 500 = 65 := by decide

/-- Over-drop saturates at 0 (the `ModifyPower`
`val ≤ 0` arm). -/
theorem flatPowerAdjust_clamp_lo :
    flatPowerAdjust 10 (-30) 500 = 0 := by decide

/-- Over-fill saturates at max (the `ModifyPower`
`maxPower` arm). -/
theorem flatPowerAdjust_clamp_hi :
    flatPowerAdjust 490 30 500 = 500 := by decide

/-! ## P-DRV-6: item accumulation -/

/-- Stat-vector reads by index, with out-of-range
indexes reading the spirit slot. -/
theorem statVecAt_pins :
    statVecAt ⟨1, 2, 3, 4, 5⟩ 0 = 1 ∧
      statVecAt ⟨1, 2, 3, 4, 5⟩ 1 = 2 ∧
        statVecAt ⟨1, 2, 3, 4, 5⟩ 2 = 3 ∧
          statVecAt ⟨1, 2, 3, 4, 5⟩ 3 = 4 ∧
            statVecAt ⟨1, 2, 3, 4, 5⟩ 4 = 5 ∧
              statVecAt ⟨1, 2, 3, 4, 5⟩ 9 = 5 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Adding to a stat component and reading it back:
same-index reads see the sum, other indexes are
untouched. -/
theorem statVecAdd_at (v : StatVec) (x : Rat) :
    statVecAt (statVecAdd v 0 x) 0 = v.strength + x ∧
      statVecAt (statVecAdd v 1 x) 1 = v.agility + x ∧
        statVecAt (statVecAdd v 2 x) 2 = v.stamina + x ∧
          statVecAt (statVecAdd v 3 x) 3 = v.intellect + x ∧
            statVecAt (statVecAdd v 4 x) 4 = v.spirit + x ∧
              statVecAt (statVecAdd v 0 x) 1 = v.agility ∧
                statVecAt (statVecAdd v 2 x) 0 = v.strength :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- Stat-vector adds on different indexes commute. -/
theorem statVecAdd_commute (v : StatVec) (x y : Rat) :
    statVecAdd (statVecAdd v 0 x) 2 y
      = statVecAdd (statVecAdd v 2 y) 0 x := by
  obtain ⟨a, b, c, d, e⟩ := v
  rfl

/-- Resistance-vector reads by school, with
out-of-range schools reading arcane. -/
theorem resistVecAt_pins :
    resistVecAt ⟨0, 1, 2, 3, 4, 5, 6⟩ 0 = 0 ∧
      resistVecAt ⟨0, 1, 2, 3, 4, 5, 6⟩ 1 = 1 ∧
        resistVecAt ⟨0, 1, 2, 3, 4, 5, 6⟩ 5 = 5 ∧
          resistVecAt ⟨0, 1, 2, 3, 4, 5, 6⟩ 6 = 6 ∧
            resistVecAt ⟨0, 1, 2, 3, 4, 5, 6⟩ 42 = 6 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Resistance adds land on their own school only. -/
theorem resistVecAdd_at (v : ResistVec) (x : Rat) :
    resistVecAt (resistVecAdd v 2 x) 2 = v.fire + x ∧
      resistVecAt (resistVecAdd v 2 x) 1 = v.holy ∧
        resistVecAt (resistVecAdd v 0 x) 0 = v.normal + x :=
  ⟨rfl, rfl, rfl⟩

/-- Default aggregates: fists (1, 2), 2000 attack times,
no offhand weapon, zero bases, NORMAL schools, empty
tails, counts 1. -/
theorem equippedBonusesDefault_fields :
    equippedBonusesDefault.weaponMain = (1, 2) ∧
      equippedBonusesDefault.weaponOff = (1, 2) ∧
        equippedBonusesDefault.attackTimeMain = 2000 ∧
          equippedBonusesDefault.attackTimeRanged = 2000 ∧
            equippedBonusesDefault.hasOffhandWeapon
              = false ∧
              equippedBonusesDefault.healthBase = 0 ∧
                equippedBonusesDefault.armorBase = 0 ∧
                  equippedBonusesDefault.weaponMainSchool
                      = 0 ∧
                    equippedBonusesDefault.weaponMainTail
                        = [] ∧
                      equippedBonusesDefault.weaponMainCount
                          = 1 :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- With no prototype table the accumulation is the
default, whatever rows claim. -/
theorem equippedBonusesOf_no_table (rows : List ItemRow) :
    equippedBonusesOf rows false
      = equippedBonusesDefault := rfl

/-- No rows accumulate to the default. -/
theorem equippedBonusesOf_nil :
    equippedBonusesOf [] true
      = equippedBonusesDefault := rfl

/-- A broken row contributes nothing. -/
theorem equippedBonusesOf_broken_skip :
    equippedBonusesOf [rowBroken] true
      = equippedBonusesDefault := by drv_eval

/-- An out-of-equip-range row contributes nothing. -/
theorem equippedBonusesOf_range_skip :
    equippedBonusesOf
        [{ rowSword with inEquipRange := false }] true
      = equippedBonusesDefault := by drv_eval

/-- A zero-valued prototype stat entry is skipped
entirely, at any stat type. -/
theorem applyItemStat_zero_skip (b : EquippedBonuses)
    (ty : Nat) : applyItemStat b ⟨ty, 0⟩ = b := by
  unfold applyItemStat
  simp

/-- Prototype stat routing on the default aggregates:
types 0/1 feed mana/health, 4 feeds strength (base and
sign half together), unlisted types drop. -/
theorem applyItemStat_routing_pins :
    (applyItemStat equippedBonusesDefault ⟨0, 7⟩).manaBase
        = 7 ∧
      (applyItemStat equippedBonusesDefault
          ⟨1, 7⟩).healthBase = 7 ∧
        (applyItemStat equippedBonusesDefault
            ⟨4, 5⟩).statBase.strength = 5 ∧
          (applyItemStat equippedBonusesDefault
              ⟨4, 5⟩).posStat.strength = 5 ∧
            (applyItemStat equippedBonusesDefault
                ⟨4, -5⟩).negStat.strength = -5 ∧
              applyItemStat equippedBonusesDefault ⟨2, 9⟩
                = equippedBonusesDefault ∧
                applyItemStat equippedBonusesDefault ⟨99, 9⟩
                  = equippedBonusesDefault := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Item stat adds split into the sign-picked display
half immediately (the item half of P-DRV-4): a negative
stat never touches the positive half. -/
theorem equippedAddStat_sign_pins :
    (equippedAddStat equippedBonusesDefault 0 6).posStat
        = ⟨6, 0, 0, 0, 0⟩ ∧
      (equippedAddStat equippedBonusesDefault 0 (-6)).posStat
          = statVecZero ∧
        (equippedAddStat equippedBonusesDefault 0 (-6)).negStat
            = ⟨-6, 0, 0, 0, 0⟩ ∧
          (equippedAddStat equippedBonusesDefault 0 (-6)).statBase
              = ⟨-6, 0, 0, 0, 0⟩ := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Weapon attack-slot routing: slot 17 is ranged only
for bow/gun/wand inventory types, slot 16 is offhand,
everything else is main. -/
theorem weaponAttackSlot_table :
    weaponAttackSlot 17 15 = 2 ∧
      weaponAttackSlot 17 25 = 2 ∧
        weaponAttackSlot 17 26 = 2 ∧
          weaponAttackSlot 17 13 = 0 ∧
            weaponAttackSlot 16 15 = 1 ∧
              weaponAttackSlot 15 15 = 0 ∧
                weaponAttackSlot 0 0 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Weapon damage stores by ATTACK slot, attack time
by EQUIPMENT slot — a slot-17 melee weapon writes its
range to main but its delay to ranged. -/
theorem setWeaponDamage_attackTime_pins :
    (setWeaponDamage equippedBonusesDefault 1
        (3, 7)).weaponOff = (3, 7) ∧
      (setWeaponDamage equippedBonusesDefault 2
          (3, 7)).weaponRanged = (3, 7) ∧
        (setWeaponDamage equippedBonusesDefault 5
            (3, 7)).weaponMain = (3, 7) ∧
          (setAttackTime equippedBonusesDefault 16
              1500).attackTimeOff = 1500 ∧
            (setAttackTime equippedBonusesDefault 17
                1500).attackTimeRanged = 1500 ∧
              setAttackTime equippedBonusesDefault 3 1500
                = equippedBonusesDefault := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- One full sword row: stats, armor, fire resist,
main-hand range, and delay all land; no offhand flag. -/
theorem applyItemRow_sword_pins :
    (applyItemRow equippedBonusesDefault
        rowSword).statBase = ⟨5, 0, 3, 0, 0⟩ ∧
      (applyItemRow equippedBonusesDefault
          rowSword).armorBase = 10 ∧
        (applyItemRow equippedBonusesDefault
            rowSword).resistBase.fire = 4 ∧
          (applyItemRow equippedBonusesDefault
              rowSword).weaponMain = (5, 9) ∧
            (applyItemRow equippedBonusesDefault
                rowSword).hasOffhandWeapon = false := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- No live rows leaves the weapon range at fists
but still writes the delay and the count floor; and
on slot 16 the offhand flag sets even with no live
rows. EXC-DRV-17 (closed): the loop reads every row
until the first zero-max row. -/
theorem applyItemRow_zero_max_pins :
    (applyItemRow equippedBonusesDefault
        { rowSword with damages := [], delay := 1500 }).weaponMain
        = (1, 2) ∧
      (applyItemRow equippedBonusesDefault
          { rowSword with damages := [], delay := 1500 }).attackTimeMain
          = 1500 ∧
        (applyItemRow equippedBonusesDefault
            { rowSword with damages := [] }).weaponMainCount
            = 1 ∧
          (applyItemRow equippedBonusesDefault
              { rowSword with slot := 16, damages := [] }).hasOffhandWeapon
              = true ∧
            (applyItemRow equippedBonusesDefault
                { rowSword with slot := 16, damages := [] }).weaponOff
                = (1, 2) := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Non-weapon rows (item class other than 2) never
touch the weapon fields, even with damage numbers
present. -/
theorem applyItemRow_nonweapon_pins :
    (applyItemRow equippedBonusesDefault
        { rowSword with itemClass := 4 }).weaponMain
        = (1, 2) ∧
      (applyItemRow equippedBonusesDefault
          { rowSword with itemClass := 4 }).hasOffhandWeapon
          = false ∧
        (applyItemRow equippedBonusesDefault
            { rowSword with itemClass := 4 }).armorBase
            = 10 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- The loop break: live rows are the prefix before
the first zero-max row; later live rows never leak
past the break. -/
theorem liveDamageRows_break_pins :
    liveDamageRows ([] : List ItemDamage) = [] ∧
      liveDamageRows [⟨5, 9, 0⟩, ⟨5, 15, 2⟩]
          = [⟨5, 9, 0⟩, ⟨5, 15, 2⟩] ∧
        liveDamageRows [⟨5, 9, 0⟩, ⟨1, 0, 2⟩, ⟨3, 4, 1⟩]
            = [⟨5, 9, 0⟩] := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- Row stores by ATTACK slot: the count is the live
length floored at 1, and row 0 lands as range +
school with the rest as tail. -/
theorem setWeaponRows_count_pins :
    (setWeaponRows equippedBonusesDefault 0
        []).weaponMainCount = 1 ∧
      (setWeaponRows equippedBonusesDefault 0
          [⟨10, 20, 0⟩, ⟨5, 15, 2⟩]).weaponMainCount
          = 2 ∧
        (setWeaponRows equippedBonusesDefault 1
            [⟨10, 20, 3⟩]).weaponOff
            = (10, 20) ∧
          (setWeaponRows equippedBonusesDefault 1
              [⟨10, 20, 3⟩]).weaponOffSchool
              = 3 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Two-row sword end to end (the adopted probe's
shape): row 0 lands as range + school, row 1 as the
tail, count 2. -/
theorem applyItemRow_tworow_pins :
    (applyItemRow equippedBonusesDefault
        { rowSword with damages := [⟨10, 20, 0⟩, ⟨5, 15, 2⟩] }).weaponMain
        = (10, 20) ∧
      (applyItemRow equippedBonusesDefault
          { rowSword with damages := [⟨10, 20, 0⟩, ⟨5, 15, 2⟩] }).weaponMainSchool
          = 0 ∧
        (applyItemRow equippedBonusesDefault
            { rowSword with damages := [⟨10, 20, 0⟩, ⟨5, 15, 2⟩] }).weaponMainTail
            = [⟨5, 15, 2⟩] ∧
          (applyItemRow equippedBonusesDefault
              { rowSword with damages := [⟨10, 20, 0⟩, ⟨5, 15, 2⟩] }).weaponMainCount
              = 2 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- A zero-max first row breaks before any copy: later
live rows do not land, ranges stay at fists, count
floors at 1. -/
theorem applyItemRow_zero_first_pins :
    (applyItemRow equippedBonusesDefault
        { rowSword with damages := [⟨5, 0, 0⟩, ⟨5, 15, 2⟩] }).weaponMain
        = (1, 2) ∧
      (applyItemRow equippedBonusesDefault
          { rowSword with damages := [⟨5, 0, 0⟩, ⟨5, 15, 2⟩] }).weaponMainTail
          = [] ∧
        (applyItemRow equippedBonusesDefault
            { rowSword with damages := [⟨5, 0, 0⟩, ⟨5, 15, 2⟩] }).weaponMainCount
            = 1 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- Send shape: fists send one NORMAL block; the
two-row sword sends count 2 with schools [0, 2]
(the adopted probe's expectation, modeled). -/
theorem attackerStateShape_pins :
    attackerStateShape equippedBonusesDefault 0
        = (1, [0]) ∧
      attackerStateShape
          (applyItemRow equippedBonusesDefault
            { rowSword with damages := [⟨10, 20, 0⟩, ⟨5, 15, 2⟩] }) 0
        = (2, [0, 2]) := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Compat map: bows and crossbows take arrows, guns take
bullets; gun+arrow, bow+bullet, and wand+arrow all miss
(the default arm). -/
theorem ammoCompatible_pins :
    ammoCompatible 2 2 = true ∧
      ammoCompatible 18 2 = true ∧
        ammoCompatible 3 3 = true ∧
          ammoCompatible 3 2 = false ∧
            ammoCompatible 2 3 = false ∧
              ammoCompatible 19 2 = false := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Ammo DPS gates: bow+arrow averages the row, gun+bullet
too; a non-projectile class, no usable weapon, a wand, or
a gun+arrow mismatch all read 0. -/
theorem ammoDpsOf_gates_pins :
    ammoDpsOf 6 2 2 2 true 4 6 = 5 ∧
      ammoDpsOf 6 3 2 3 true 1 3 = 2 ∧
        ammoDpsOf 0 2 2 2 true 4 6 = 0 ∧
          ammoDpsOf 6 2 2 2 false 4 6 = 0 ∧
            ammoDpsOf 6 2 2 19 true 4 6 = 0 ∧
              ammoDpsOf 6 2 2 3 true 4 6 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Ammo DPS edges: a zero row averages to 0 with no
zero-gate (C++ has none), a non-weapon ranged item reads
0, and crossbow+bullet misses. -/
theorem ammoDpsOf_edge_pins :
    ammoDpsOf 6 2 2 2 true 0 0 = 0 ∧
      ammoDpsOf 6 2 4 2 true 4 6 = 0 ∧
        ammoDpsOf 6 3 2 18 true 4 6 = 0 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-6 end to end on one row: the fold over the
sword reproduces the row pins through the public
entry. EXC-DRV-16a/c/d (modeled Rust side pinned,
not closed): enchantment, ammo, and set channels
have no `ItemRow` field — this fold over the row
fields is the entire modeled stat accumulation;
the equip-spell channel (EXC-DRV-16b, closed)
reads `ItemRow.spells` below. -/
theorem equippedBonusesOf_sword_pins :
    (equippedBonusesOf [rowSword] true).armorBase = 10 ∧
      (equippedBonusesOf [rowSword] true).statBase
          = ⟨5, 0, 3, 0, 0⟩ ∧
        (equippedBonusesOf [rowSword, rowSword]
            true).armorBase = 20 ∧
          (equippedBonusesOf [rowBroken, rowSword]
              true).armorBase = 10 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-! ## P-DRV-6: equip-spell dispatch (EXC-DRV-16b) -/

/-- No rows want no equip spells. -/
theorem equipSpellsDesired_nil :
    equipSpellsDesired [] true = [] := rfl

/-- With no prototype table nothing is wanted,
whatever rows claim. -/
theorem equipSpellsDesired_no_table (rows : List ItemRow) :
    equipSpellsDesired rows false = [] := rfl

/-- The spell-less sword wants nothing: the new
`spells` field defaults out of every prior pin. -/
theorem equipSpellsDesired_sword_empty :
    equipSpellsDesired [rowSword] true = [] := by drv_eval

/-- Broken and out-of-range rows contribute no
spells, however trigger-1 their lists. -/
theorem equipSpellsDesired_gate_skips :
    equipSpellsDesired [rowBrokenSpells, rowRangedSpells] true
      = [] := by drv_eval

/-- Trigger routing: zero ids skip, trigger 0 and 2
skip, trigger 1 lands, in spell order. -/
theorem equipSpellsDesired_trigger_pins :
    equipSpellsDesired [rowMixedSpells] true = [6, 8] := by drv_eval

/-- First-occurrence dedup across rows: the repeated
9 keeps its first slot, the new 10 appends. -/
theorem equipSpellsDesired_dedup_pins :
    equipSpellsDesired [rowSingleSpell, rowRepeatSpells] true
      = [9, 10] := by drv_eval

/-- Reconcile end to end: the allowed real holder
stays, the departed equip holder drops, the
on-use self holder and the foreign holder stay
(the C++ on-use keep), the allowed minimal is
rebuilt real, and the allowed-but-unheld spell
is added real. -/
theorem reconcileEquipSpells_end_to_end_pins :
    reconcileEquipSpells
        [{ spellId := 11, mine := true, fromEquip := true,
            minimal := false },
          { spellId := 12, mine := true, fromEquip := true,
            minimal := false },
          { spellId := 13, mine := true, fromEquip := false,
            minimal := false },
          { spellId := 14, mine := false, fromEquip := false,
            minimal := false },
          { spellId := 15, mine := true, fromEquip := true,
            minimal := true }]
        [11, 13, 15, 16]
      = [{ spellId := 11, mine := true, fromEquip := true,
            minimal := false },
          { spellId := 13, mine := true, fromEquip := false,
            minimal := false },
          { spellId := 14, mine := false, fromEquip := false,
            minimal := false },
          { spellId := 15, mine := true, fromEquip := true,
            minimal := false },
          { spellId := 16, mine := true, fromEquip := true,
            minimal := false }] := by drv_eval

/-- Stance veto arm: bear form 5 hits mask 16, form 0
hits nothing, and a disjoint mask passes. -/
theorem stanceVetoes_pins :
    stanceVetoes 16 5 = true ∧
      stanceVetoes 16 0 = false ∧
        stanceVetoes 8 5 = false := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-! ## P-DRV-6: item-set thresholds (EXC-DRV-16d) -/

/-- No rows count toward any set. -/
theorem setPieceCount_nil (skills : List SkillValue)
    (set : ItemSetEntry) :
    setPieceCount [] skills set = 0 := rfl

/-- Two worn pieces count 2. -/
theorem setPieceCount_two_piece :
    setPieceCount [rowSetPiece, rowSetPiece] skillsEmpty
      setTwoPiece = 2 := by drv_eval

/-- Gate pins: broken counts, bagged (out of equip
range but in set range) counts, wrong-set and
out-of-set-range rows skip, and the skill gate
skips the unskilled but admits the skilled. -/
theorem setPieceCount_gate_pins :
    setPieceCount [rowSetBroken] skillsEmpty setTwoPiece
        = 1 ∧
      setPieceCount [rowSetBagged] skillsEmpty setTwoPiece
        = 1 ∧
        setPieceCount [rowSetPiece] skillsEmpty setSkilled
          = 0 ∧
          setPieceCount
              [{ rowSetPiece with inSetRange := false }]
              skillsEmpty setTwoPiece = 0 ∧
            setPieceCount [rowSetSkilled] skillsEmpty
              setSkilled = 0 ∧
              setPieceCount [rowSetSkilled] skillsSmith
                setSkilled = 1 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- With no prototype table nothing is wanted,
whatever rows and sets claim. -/
theorem equipSpellsDesiredFull_no_table
    (rows : List ItemRow) (sets : List ItemSetEntry)
    (skills : List SkillValue) :
    equipSpellsDesiredFull rows sets skills false
      = [] := rfl

/-- The set-less sword wants nothing new: the new
fields default out of every prior pin. -/
theorem equipSpellsDesiredFull_sword_empty :
    equipSpellsDesiredFull [rowSword] [setTwoPiece]
      skillsEmpty true = [] := by drv_eval

/-- Threshold pins: 2pc fires the 2-threshold spell
only, 1pc fires nothing, and rows naming an
absent set fire nothing. -/
theorem equipSpellsDesiredFull_threshold_pins :
    equipSpellsDesiredFull [rowSetPiece, rowSetPiece]
          [setTwoPiece] skillsEmpty true = [21] ∧
      equipSpellsDesiredFull [rowSetPiece] [setTwoPiece]
        skillsEmpty true = [] ∧
        equipSpellsDesiredFull [rowSetPiece, rowSetPiece]
          [setSkilled] skillsEmpty true = [] := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- Skill pins: the gated set fires only for the
skilled. -/
theorem equipSpellsDesiredFull_skill_pins :
    equipSpellsDesiredFull [rowSetSkilled] [setSkilled]
          skillsEmpty true = [] ∧
      equipSpellsDesiredFull [rowSetSkilled] [setSkilled]
        skillsSmith true = [23] := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Dedup pins: a trigger-1 spell shared with a set
threshold lands once, and two firing sets dispatch
in ascending set-id order (24 after 21) however
the table lists them — with the shared 21 landing
once across both sets. -/
theorem equipSpellsDesiredFull_dedup_pins :
    equipSpellsDesiredFull
          [rowSharedSpell, rowSetPiece, rowSetPiece]
          [setTwoPiece] skillsEmpty true = [21] ∧
      equipSpellsDesiredFull
        [rowSetPiece, rowSetPiece, rowSetPiece100]
        [setShared, setTwoPiece] skillsEmpty true
        = [21, 24] := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-! ## P-DRV-6: enchantment effects (EXC-DRV-16a) -/

/-- With no prototype table nothing accumulates,
whatever rows and enchants claim. -/
theorem enchantBonusesOf_no_table
    (rows : List ItemRow) (store : List EnchantmentEntry) :
    enchantBonusesOf rows store false
      = equippedBonusesDefault := rfl

/-- No rows accumulate to the default. -/
theorem enchantBonusesOf_nil (store : List EnchantmentEntry) :
    enchantBonusesOf [] store true
      = equippedBonusesDefault := rfl

/-- STAT pins: +7 strength lands in the enchant total
and the pos half while the proto base stays empty
(the DRV-31 keep); mana and health feed their own
sums; the spell-id-2 effect skips every stat. -/
theorem enchantStatTotal_pins :
    (enchantBonusesOf [rowEnchanted] [enchantStatStr]
          true).statEnchantTotal.strength = 7 ∧
      (enchantBonusesOf [rowEnchanted] [enchantStatStr]
          true).posEnchant.strength = 7 ∧
        (enchantBonusesOf [rowEnchanted] [enchantStatStr]
            true).statBase = statVecZero ∧
          (enchantBonusesOf [rowEnchantMana]
                [enchantManaHealth] true).manaEnchant = 30 ∧
            (enchantBonusesOf [rowEnchantMana]
                  [enchantManaHealth] true).healthEnchant
                = 100 ∧
              (enchantBonusesOf [rowEnchantMana]
                    [enchantManaHealth]
                    true).statEnchantTotal
                  = statVecZero := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- RESISTANCE pins: +9 fire lands in the enchant
resist sum while the proto base stays empty, spell
id 0 feeds the armor sum (never the dead normal
slot), and the school-7 effect skips. -/
theorem enchantResist_pins :
    (enchantBonusesOf [rowEnchantRes] [enchantResist]
          true).resistEnchant.fire = 9 ∧
      (enchantBonusesOf [rowEnchantRes] [enchantResist]
          true).resistBase = resistVecZero ∧
        (enchantBonusesOf [rowEnchantRes] [enchantResist]
            true).armorEnchant = 25 ∧
          (enchantBonusesOf [rowEnchantRes]
                [enchantResist] true).resistEnchant.normal
              = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Gate pins: broken, out-of-range, zero-id, and
unknown-id rows contribute nothing. -/
theorem enchantGate_pins :
    enchantBonusesOf [{ rowEnchanted with broken := true }]
          [enchantStatStr] true
        = equippedBonusesDefault ∧
      enchantBonusesOf
            [{ rowEnchanted with inEquipRange := false }]
            [enchantStatStr] true
          = equippedBonusesDefault ∧
        enchantBonusesOf [{ rowSword with enchants := [0] }]
              [enchantStatStr] true
            = equippedBonusesDefault ∧
          enchantBonusesOf [rowEnchanted] [enchantResist]
              true = equippedBonusesDefault := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Seam pins: DAMAGE, TOTEM, COMBAT_SPELL, NONE, and
EQUIP_SPELL effects contribute nothing to the bonus
refresh (the equip spell joins the desired set; the
damage arms stay unimplemented for DRV-18). -/
theorem enchantSeam_pins :
    enchantBonusesOf [rowEnchantSeam] [enchantSeam] true
        = equippedBonusesDefault ∧
      (enchantBonusesOf [rowEnchanted] [enchantStatStr]
          true).statEnchantTotal
        = ⟨7, 0, 0, 0, 0⟩ := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- The enchant term composes additively after base
pct: with a live total-pct register the extra term
adds `extra * totalPct` past the unaugmented total
(the DRV-31 keep: Kings-style base pct never scales
it). -/
theorem totalStatValueExtra_additive (create itemBase : Rat)
    (g : StatModGroup) (extra : Rat)
    (h : 0 < g.totalPct) :
    totalStatValueExtra create itemBase g extra
      = totalStatValue create itemBase g
        + extra * g.totalPct := by
  have h' : ¬ g.totalPct ≤ 0 := not_le.mpr h
  unfold totalStatValueExtra totalStatValue
  split
  next h1 => exact (h' h1).elim
  next h1 => ring

/-- Concrete Kings-shaped pin: create 20, base 10,
+7 enchant under the off-identity test group
(base-pct 3/2, total-pct 2) composes to 121. -/
theorem totalStatValueExtra_kings_pin :
    totalStatValueExtra 20 10 gTest 7 = 121 := by
  drv_eval

/-- Desired-set pins: the enchant EQUIP_SPELL joins,
a spell shared with trigger-1 lands once, and the
broken row contributes nothing. -/
theorem equipSpellsDesiredAll_pins :
    equipSpellsDesiredAll [rowEnchanted] [] skillsEmpty
          [enchantStatStr] true = [91210] ∧
      equipSpellsDesiredAll [rowSharedSpell, rowEnchantShared]
            [] skillsEmpty [enchantShared] true = [21] ∧
        equipSpellsDesiredAll
              [{ rowEnchanted with broken := true }] []
              skillsEmpty [enchantStatStr] true = [] := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- With no prototype table nothing is wanted,
whatever rows, sets, and enchants claim. -/
theorem equipSpellsDesiredAll_no_table
    (rows : List ItemRow) (sets : List ItemSetEntry)
    (skills : List SkillValue)
    (store : List EnchantmentEntry) :
    equipSpellsDesiredAll rows sets skills store false
      = [] := rfl

/-! ## P-DRV-7/8/9: field writes and truncation points -/

/-- P-DRV-7: the stat field is the truncating cast of
the exact total, nothing more. -/
theorem playerStatField_eq (total : Rat) :
    playerStatField total = truncRatToInt total := rfl

/-- Rounding at the P-DRV-7 truncation point: the
written field is within one of the exact total, on the
toward-zero side. -/
theorem playerStatField_error_lt_one (total : Rat) :
    |(playerStatField total : Rat) - total| < 1 := by
  rw [playerStatField_eq]
  exact truncRatToInt_sub_lt_one total

/-- The composed field truncates the P-DRV-2 total:
composition first, truncation last. -/
theorem composedStatField_eq (create itemBase : Rat)
    (g : StatModGroup) :
    composedStatField create itemBase g
      = truncRatToInt (totalStatValue create itemBase g) :=
  rfl

/-- Composed field pins: integer totals write whole, a
half total truncates toward zero before anything reads
it back. -/
theorem composedStatField_pins :
    composedStatField 20 5 statModGroupDefault = 25 ∧
      composedStatField (21 / 2) 5 statModGroupDefault
        = 15 ∧
        composedStatField 10 5 gTest = 62 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-8: the armor field truncates
`armorBase + agility * 2 +` the 182 intellect term
(EXC-DRV-12 CLOSED by the DRV-12 fix). -/
theorem playerArmorField_eq (armorBase agility intellect : Rat)
    (amounts : List Int) :
    playerArmorField armorBase agility intellect amounts
      = truncRatToInt (armorBase + agility * 2
        + resistOfStatArmor intellect amounts) := rfl

/-- Rounding at the P-DRV-8 truncation point, and the
write order it implies: armor reads the POST-WRITE
(truncated) agility field — agility total 21/2 truncates
to field 10 first, so armor is 120, where reading the
untruncated agility would give 121. -/
theorem playerArmorField_after_stat_write_pin :
    playerArmorField 100
        ((playerStatField (21 / 2) : Int) : Rat) 0 [] = 120 ∧
      playerArmorField 100 (21 / 2) 0 [] = 121 := by
  refine ⟨?_, ?_⟩ <;> unfold playerArmorField resistOfStatArmor
    <;> drv_eval

/-- The armor field is monotone in both inputs
(truncation preserves the underlying order). -/
theorem playerArmorField_mono {a1 a2 g1 g2 : Rat}
    (intellect : Rat) (amounts : List Int)
    (ha : a1 ≤ a2) (hg : g1 ≤ g2) :
    playerArmorField a1 g1 intellect amounts
      ≤ playerArmorField a2 g2 intellect amounts := by
  rw [playerArmorField_eq, playerArmorField_eq]
  exact truncRatToInt_mono (by linarith)

/-- DRV-12 probe pin (EXC-DRV-12 CLOSED): intellect 20
with one +50% NORMAL 182 effect adds exactly 10 armor
(the adopted Rust probe's numbers). -/
theorem resistOfStatArmor_probe_pin :
    resistOfStatArmor 20 [50] = 10 := by
  unfold resistOfStatArmor
  drv_eval

/-- No 182 effects, no term. -/
theorem resistOfStatArmor_nil (intellect : Rat) :
    resistOfStatArmor intellect [] = 0 := by
  unfold resistOfStatArmor
  drv_eval

/-- DRV-12 armor pin: the 182 term lands in the field
write (naked level-1 shape: no item armor, no agility
term, intellect 20, one +50% effect). -/
theorem playerArmorField_182_pin :
    playerArmorField 0 0 20 [50] = 10 := by
  unfold playerArmorField resistOfStatArmor
  drv_eval

/-- With no 182 effects the armor write reduces to the
old truncating base-plus-agility shape. -/
theorem playerArmorField_identity_amounts (a g i : Rat) :
    playerArmorField a g i []
      = truncRatToInt (a + g * 2) := by
  rw [playerArmorField_eq, resistOfStatArmor_nil]
  simp

/-- P-DRV-9: holy always writes 0, whatever the item
base says. -/
theorem playerResistanceField_holy (base : Rat) :
    playerResistanceField 1 base = 0 := by drv_eval

/-- P-DRV-9: every other school writes the truncating
item base. EXC-DRV-28 CLOSED by the DRV-28 fix (was: the
C++ resist display stores were never written in Rust;
now the 22/101/143 dispatch arms write the pos/neg halves
per the oracle sign rule and materialize zeroes them —
`applyResistBuffMod` + `resistBuffModsZero` below).
EXC-DRV-12 CLOSED by the DRV-12 fix: the aura slots
still never reach the base — they compose at the
`composedResistRead` read instead. -/
theorem playerResistanceField_other {school : Nat}
    (h : school ≠ 1) (base : Rat) :
    playerResistanceField school base
      = truncRatToInt base := by
  unfold playerResistanceField
  have h' : school ≠ schoolHoly := h
  rw [ite_eq_right h']

/-- Resistance field pins: a fractional base truncates
toward zero, and a NEGATIVE base writes a negative
field (innate vulnerability, which still amplifies
through the vuln arm — the EXC-DRV-3 fix zeroes only
curse-driven negatives at the read). -/
theorem playerResistanceField_pins :
    playerResistanceField 2 (25 / 2) = 12 ∧
      playerResistanceField 2 (-25 / 2) = -12 ∧
        playerResistanceField 0 30 = 30 ∧
          playerResistanceField 6 (-7) = -7 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-9 resist display, positive amount on apply: the
positive half grows, the negative half is kept. -/
theorem applyResistBuffMod_of_pos_apply {p n a : Rat}
    (h : 0 < a) :
    applyResistBuffMod p n a true = (p + a, n) := by
  simp [applyResistBuffMod, h]

/-- P-DRV-9 resist display, positive amount on remove:
the positive half shrinks by the amount. -/
theorem applyResistBuffMod_of_pos_remove {p n a : Rat}
    (h : 0 < a) :
    applyResistBuffMod p n a false = (p + -a, n) := by
  simp [applyResistBuffMod, h]

/-- P-DRV-9 resist display, non-positive amount on apply:
the NEGATIVE half moves (zero included — the sign test
is strict). -/
theorem applyResistBuffMod_of_nonpos_apply {p n a : Rat}
    (h : a ≤ 0) :
    applyResistBuffMod p n a true = (p, n + a) := by
  simp [applyResistBuffMod,
    show ¬ (0 : Rat) < a by linarith]

/-- P-DRV-9 resist display, non-positive amount on
remove: the negative half moves back. -/
theorem applyResistBuffMod_of_nonpos_remove {p n a : Rat}
    (h : a ≤ 0) :
    applyResistBuffMod p n a false = (p, n + -a) := by
  simp [applyResistBuffMod,
    show ¬ (0 : Rat) < a by linarith]

/-- Resist display pins across the sign test: +100 (fire
buff) grows the positive half, -40 (curse) shrinks the
negative half, a zero amount writes the negative half
(invisibly), and remove restores. -/
theorem applyResistBuffMod_pins :
    applyResistBuffMod 0 0 100 true = (100, 0) ∧
      applyResistBuffMod 0 0 (-40) true = (0, -40) ∧
        applyResistBuffMod 5 (-2) 0 true = (5, -2) ∧
          applyResistBuffMod 100 0 100 false = (0, 0) := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Resist display remove undoes apply on both halves, on
either side of the sign test (no drift). -/
theorem applyResistBuffMod_undo (p n a : Rat) :
    applyResistBuffMod (applyResistBuffMod p n a true).1
        (applyResistBuffMod p n a true).2 a false
      = (p, n) := by
  by_cases h : 0 < a
  · rw [applyResistBuffMod_of_pos_apply h,
      applyResistBuffMod_of_pos_remove h]
    congr 1
    ring
  · have h' : a ≤ 0 := by linarith
    rw [applyResistBuffMod_of_nonpos_apply h',
      applyResistBuffMod_of_nonpos_remove h']
    congr 1
    ring

/-- The materialize zero state reads (0, 0). -/
theorem resistBuffModsZero_eq :
    resistBuffModsZero = (0, 0) := rfl

/-- A fire buff on zeroed halves lands exactly (zeroing +
write-rule composition). -/
theorem resistBuffModsZero_then_buff :
    applyResistBuffMod resistBuffModsZero.1
        resistBuffModsZero.2 100 true = (100, 0) := by
  rw [resistBuffModsZero_eq]
  drv_eval

/-! ## P-DRV-10: stamina/intellect bonuses and maxima -/

/-- Below 20 stamina the health bonus is the stamina
itself (first-20-count-once arm). -/
theorem healthBonusFromStamina_of_lt {s : Rat}
    (h : s < 20) : healthBonusFromStamina s = s := by
  unfold healthBonusFromStamina
  rw [ite_eq_left h]
  change s + (s - s) * 10 = s
  ring

/-- At or above 20 the bonus is 20 plus ten per point
past 20. -/
theorem healthBonusFromStamina_of_ge {s : Rat}
    (h : 20 ≤ s) :
    healthBonusFromStamina s = 20 + (s - 20) * 10 := by
  unfold healthBonusFromStamina
  rw [ite_eq_right (by linarith : ¬ s < 20)]

/-- The two arms agree at 20: the bonus is continuous
there, value 20. -/
theorem healthBonusFromStamina_at_20 :
    healthBonusFromStamina 20 = 20 := by drv_eval

/-- The health bonus is monotone in stamina across the
20 kink. -/
theorem healthBonusFromStamina_mono {a b : Rat}
    (h : a ≤ b) :
    healthBonusFromStamina a ≤ healthBonusFromStamina b := by
  by_cases hb : b < 20
  · rw [healthBonusFromStamina_of_lt (lt_of_le_of_lt h hb),
      healthBonusFromStamina_of_lt hb]
    exact h
  · by_cases ha : a < 20
    · rw [healthBonusFromStamina_of_lt ha,
        healthBonusFromStamina_of_ge (by linarith)]
      linarith
    · rw [healthBonusFromStamina_of_ge (by linarith),
        healthBonusFromStamina_of_ge (by linarith)]
      linarith

/-- The health bonus is at least the stamina (equal
below 20, strictly above beyond it), and non-negative
on non-negative stamina. -/
theorem healthBonusFromStamina_ge_self (s : Rat) :
    s ≤ healthBonusFromStamina s := by
  by_cases h : s < 20
  · rw [healthBonusFromStamina_of_lt h]
  · rw [healthBonusFromStamina_of_ge (by linarith)]
    linarith

/-- Health bonus pin: 100 stamina gives 820 health. -/
theorem healthBonusFromStamina_pin :
    healthBonusFromStamina 100 = 820 ∧
      healthBonusFromStamina 10 = 10 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Below 20 intellect the mana bonus is the intellect
itself. -/
theorem manaBonusFromIntellect_of_lt {s : Rat}
    (h : s < 20) : manaBonusFromIntellect s = s := by
  unfold manaBonusFromIntellect
  rw [ite_eq_left h]
  change s + (s - s) * 15 = s
  ring

/-- At or above 20: 20 plus fifteen per point past 20. -/
theorem manaBonusFromIntellect_of_ge {s : Rat}
    (h : 20 ≤ s) :
    manaBonusFromIntellect s = 20 + (s - 20) * 15 := by
  unfold manaBonusFromIntellect
  rw [ite_eq_right (by linarith : ¬ s < 20)]

/-- The mana bonus is monotone in intellect across the
20 kink. -/
theorem manaBonusFromIntellect_mono {a b : Rat}
    (h : a ≤ b) :
    manaBonusFromIntellect a ≤ manaBonusFromIntellect b := by
  by_cases hb : b < 20
  · rw [manaBonusFromIntellect_of_lt (lt_of_le_of_lt h hb),
      manaBonusFromIntellect_of_lt hb]
    exact h
  · by_cases ha : a < 20
    · rw [manaBonusFromIntellect_of_lt ha,
        manaBonusFromIntellect_of_ge (by linarith)]
      linarith
    · rw [manaBonusFromIntellect_of_ge (by linarith),
        manaBonusFromIntellect_of_ge (by linarith)]
      linarith

/-- Mana bonus pin: 100 intellect gives 1220 mana. -/
theorem manaBonusFromIntellect_pin :
    manaBonusFromIntellect 100 = 1220 ∧
      manaBonusFromIntellect 20 = 20 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- P-DRV-10 floor: player max health is at least 1 on
every input, including negative bases and percents. -/
theorem playerMaxHealth_ge_one (hb c tv tp s : Rat) :
    1 ≤ playerMaxHealth hb c tv tp s := by
  change 1 ≤ (if (hb + c + tv + healthBonusFromStamina s)
        * tp < 1 then 1
      else truncRatToNat
        ((hb + c + tv + healthBonusFromStamina s) * tp))
  split_ifs with h
  · exact le_rfl
  · have h1 : (0 : Rat)
        ≤ (hb + c + tv + healthBonusFromStamina s) * tp := by
      linarith
    have h2 := lt_truncRatToNat_add_one h1
    by_contra hc
    have hz : truncRatToNat
        ((hb + c + tv + healthBonusFromStamina s) * tp)
        = 0 := by omega
    rw [hz] at h2
    norm_num at h2
    linarith

/-- On the live arm max health is the truncation of
the scaled sum — percent scaling happens BEFORE the
truncation, not after. -/
theorem playerMaxHealth_eq_of_ge {hb c tv tp s : Rat}
    (h : 1 ≤ (hb + c + tv + healthBonusFromStamina s)
      * tp) :
    playerMaxHealth hb c tv tp s
      = truncRatToNat
          ((hb + c + tv + healthBonusFromStamina s) * tp) := by
  change (if (hb + c + tv + healthBonusFromStamina s) * tp < 1
        then 1
      else truncRatToNat
        ((hb + c + tv + healthBonusFromStamina s) * tp))
    = truncRatToNat
        ((hb + c + tv + healthBonusFromStamina s) * tp)
  rw [ite_eq_right (by linarith : ¬ (hb + c + tv
    + healthBonusFromStamina s) * tp < 1)]

/-- Below the floor the write is exactly 1. -/
theorem playerMaxHealth_eq_one_of_lt {hb c tv tp s : Rat}
    (h : (hb + c + tv + healthBonusFromStamina s) * tp < 1) :
    playerMaxHealth hb c tv tp s = 1 := by
  change (if (hb + c + tv + healthBonusFromStamina s) * tp < 1
        then 1
      else truncRatToNat
        ((hb + c + tv + healthBonusFromStamina s) * tp)) = 1
  rw [ite_eq_left h]

/-- Max-health pins: the plain sum at percent 1, the
scaled sum at 6/5 (truncated after scaling), and the
floor under a negative percent. -/
theorem playerMaxHealth_pins :
    playerMaxHealth 0 100 0 1 30 = 220 ∧
      playerMaxHealth 0 100 0 (6 / 5) 30 = 264 ∧
        playerMaxHealth 0 100 0 (-1) 30 = 1 ∧
          playerMaxHealth 0 0 0 1 0 = 1 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Max health is monotone in stamina when the total
percent is non-negative (bonus monotonicity through
the scaling and the floor). -/
theorem playerMaxHealth_mono_stamina {hb c tv tp : Rat}
    (htp : 0 ≤ tp) {s1 s2 : Rat} (h : s1 ≤ s2) :
    playerMaxHealth hb c tv tp s1
      ≤ playerMaxHealth hb c tv tp s2 := by
  have hv : (hb + c + tv + healthBonusFromStamina s1) * tp
      ≤ (hb + c + tv + healthBonusFromStamina s2) * tp :=
    mul_le_mul_of_nonneg_right
      (by linarith [healthBonusFromStamina_mono h]) htp
  by_cases h2 : (hb + c + tv + healthBonusFromStamina s2)
      * tp < 1
  · rw [playerMaxHealth_eq_one_of_lt (lt_of_le_of_lt hv h2),
      playerMaxHealth_eq_one_of_lt h2]
  · by_cases h1 : (hb + c + tv + healthBonusFromStamina s1)
        * tp < 1
    · rw [playerMaxHealth_eq_one_of_lt h1]
      exact playerMaxHealth_ge_one hb c tv tp s2
    · rw [playerMaxHealth_eq_of_ge (by linarith),
        playerMaxHealth_eq_of_ge (by linarith)]
      exact truncRatToNat_mono hv

/-- Create-power table: mana takes the create mana,
rage is 1000, energy is 100, everything else 0. -/
theorem createPower_table (cm : Nat) :
    createPower 0 cm = cm ∧ createPower 1 cm = 1000 ∧
      createPower 3 cm = 100 ∧ createPower 2 cm = 0 ∧
        createPower 9 cm = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-10 non-mana arm: no intellect bonus reaches
a non-mana power, whatever the intellect. -/
theorem playerMaxPower_of_nonmana {p : Nat}
    (hp : p ≠ powerMana) (b : Rat) (c : Nat)
    (tv tp i : Rat) :
    playerMaxPower p b c tv tp i
      = truncRatToNat ((b + (c : Rat) + tv) * tp) := by
  change truncRatToNat ((b + (c : Rat) + tv
      + (if p = powerMana && c > 0
        then manaBonusFromIntellect i else 0)) * tp)
    = truncRatToNat ((b + (c : Rat) + tv) * tp)
  rw [ite_eq_right (by simp [hp])]
  congr 1
  ring

/-- P-DRV-10 mana arm: with positive create mana the
intellect bonus joins the sum before scaling. -/
theorem playerMaxPower_mana (b : Rat) {c : Nat}
    (hc : 0 < c) (tv tp i : Rat) :
    playerMaxPower 0 b c tv tp i
      = truncRatToNat
          ((b + (c : Rat) + tv + manaBonusFromIntellect i)
            * tp) := by
  change truncRatToNat ((b + (c : Rat) + tv
      + (if (0 : Nat) = powerMana && c > 0
        then manaBonusFromIntellect i else 0)) * tp)
    = truncRatToNat
        ((b + (c : Rat) + tv + manaBonusFromIntellect i)
          * tp)
  rw [ite_eq_left (by simp [powerMana, hc])]

/-- Zero create mana kills the intellect bonus even on
the mana power. -/
theorem playerMaxPower_mana_zero_create (b tv tp i : Rat) :
    playerMaxPower 0 b 0 tv tp i
      = truncRatToNat ((b + tv) * tp) := by
  change truncRatToNat ((b + ((0 : Nat) : Rat) + tv
      + (if (0 : Nat) = powerMana && (0 : Nat) > 0
        then manaBonusFromIntellect i else 0)) * tp)
    = truncRatToNat ((b + tv) * tp)
  rw [ite_eq_right (by simp)]
  congr 1
  norm_num

/-- EXC-DRV-24 (modeled Rust side pinned, not closed):
a negative max-power product saturates to 0 under the
Rust `as u32` cast, where C++ wraps huge — the modeled
value here is 0, and in general any non-positive
non-mana product saturates. -/
theorem playerMaxPower_saturates_pin :
    playerMaxPower 1 0 0 (-50) 1 0 = 0 ∧
      playerMaxPower 0 0 100 0 1 30 = 270 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Saturation in general on the non-mana arm. -/
theorem playerMaxPower_of_nonpos {p : Nat}
    (hp : p ≠ powerMana) (b : Rat) (c : Nat)
    (tv tp i : Rat)
    (h : (b + (c : Rat) + tv) * tp ≤ 0) :
    playerMaxPower p b c tv tp i = 0 := by
  rw [playerMaxPower_of_nonmana hp]
  exact truncRatToNat_of_nonpos h

/-! ## P-DRV-11/12: attack power from stats, fields, total -/

/-- Melee warrior/paladin arm: level*3 + strength*2 - 20. -/
theorem attackPowerFromStats_warrior (L S A : Rat) :
    attackPowerFromStats 1 L S A false 0 0
        = L * 3 + S * 2 - 20
      ∧ attackPowerFromStats 2 L S A false 0 0
        = L * 3 + S * 2 - 20 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Melee rogue/hunter arm: level*2 + strength +
agility - 20. -/
theorem attackPowerFromStats_rogue_hunter (L S A : Rat) :
    attackPowerFromStats 4 L S A false 0 0
        = L * 2 + S + A - 20 ∧
      attackPowerFromStats 3 L S A false 0 0
        = L * 2 + S + A - 20 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Melee shaman arm. -/
theorem attackPowerFromStats_shaman (L S A : Rat) :
    attackPowerFromStats 7 L S A false 0 0
      = L * 2 + S * 2 - 20 := by drv_eval

/-- Melee druid CAT arm (EXC-DRV-19 CLOSED):
`level * mult + strength * 2 + agility - 20`
(`StatSystem.cpp:281`, the 1.7+ arm). -/
theorem attackPowerFromStats_druid_cat (L S A M : Rat) :
    attackPowerFromStats 11 L S A false 1 M
      = L * M + S * 2 + A - 20 := by
  drv_eval

/-- Melee druid BEAR/DIREBEAR arms (EXC-DRV-19
CLOSED): the CAT arm without the agility term
(`StatSystem.cpp:286`). -/
theorem attackPowerFromStats_druid_bear (L S A M : Rat) :
    attackPowerFromStats 11 L S A false 5 M
        = L * M + S * 2 - 20 ∧
      attackPowerFromStats 11 L S A false 8 M
        = L * M + S * 2 - 20 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Melee druid caster arm (EXC-DRV-19 CLOSED):
`strength * 2 - 20` (`StatSystem.cpp:289`) at form 0
and at a non-feral form (3 travel — the oracle
default arm takes any non-feral form); the mult is
ignored off-form. -/
theorem attackPowerFromStats_druid_caster
    (L S A M : Rat) :
    attackPowerFromStats 11 L S A false 0 M
        = S * 2 - 20 ∧
      attackPowerFromStats 11 L S A false 3 M
        = S * 2 - 20 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Druid form pins (model probe values, EXC-DRV-19
closure pins): CAT + mult 2/5 at 60/100/80 reads
284; CAT without the talent reads 260; ranged in
form reads 0; caster form reads 180/70. -/
theorem attackPowerFromStats_druid_form_pins :
    attackPowerFromStats 11 60 100 80 false 1
          (2 / 5 : Rat) = 284 ∧
      attackPowerFromStats 11 60 100 80 false 1 0
        = 260 ∧
        attackPowerFromStats 11 60 100 80 true 1 0
          = 0 ∧
          attackPowerFromStats 11 60 100 80 false 0 0
            = 180 ∧
            attackPowerFromStats 11 60 100 80 true 0 0
              = 70 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Melee caster arms (priest/mage/warlock):
strength - 10. -/
theorem attackPowerFromStats_casters (L S A : Rat) :
    attackPowerFromStats 5 L S A false 0 0 = S - 10 ∧
      attackPowerFromStats 8 L S A false 0 0 = S - 10 ∧
        attackPowerFromStats 9 L S A false 0 0
          = S - 10 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- An unlisted melee class gets 0 attack power from
stats. -/
theorem attackPowerFromStats_unknown (L S A : Rat) :
    attackPowerFromStats 0 L S A false 0 0 = 0 ∧
      attackPowerFromStats 6 L S A false 0 0 = 0 ∧
        attackPowerFromStats 10 L S A false 0 0 = 0 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- Ranged arms: hunter double-counts level and
agility, rogue/warrior single-count, caster-form
druid and everyone else take agility - 10, and
feral-form druid reads 0 (EXC-DRV-19 CLOSED,
`StatSystem.cpp:210-222`). -/
theorem attackPowerFromStats_ranged_arms (L S A : Rat) :
    attackPowerFromStats 3 L S A true 0 0
        = L * 2 + A * 2 - 10 ∧
      attackPowerFromStats 4 L S A true 0 0
        = L + A - 10 ∧
        attackPowerFromStats 1 L S A true 0 0
          = L + A - 10 ∧
          attackPowerFromStats 11 L S A true 0 0
            = A - 10 ∧
            attackPowerFromStats 11 L S A true 1 0
              = 0 ∧
              attackPowerFromStats 11 L S A true 5 0
                = 0 ∧
                attackPowerFromStats 11 L S A true 8 0
                  = 0 ∧
                  attackPowerFromStats 8 L S A true 0 0
                    = A - 10 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Warrior pin (model probe value): level 60, 100
strength gives 360 melee AP. -/
theorem attackPowerFromStats_warrior_pin :
    attackPowerFromStats 1 60 100 50 false 0 0
      = 360 := by
  drv_eval

/-- Melee AP is monotone in strength on the warrior
arm (coefficient 2, through the arm equation). -/
theorem attackPowerFromStats_warrior_mono_str
    {L S1 S2 A : Rat} (h : S1 ≤ S2) :
    attackPowerFromStats 1 L S1 A false 0 0
      ≤ attackPowerFromStats 1 L S2 A false 0 0 := by
  have e1 := (attackPowerFromStats_warrior L S1 A).1
  have e2 := (attackPowerFromStats_warrior L S2 A).1
  rw [e1, e2]
  linarith

/-- The `i16` field cast, unfolded: truncate, then
saturate to [-32768, 32767]. -/
theorem toI16Saturating_eq (q : Rat) :
    toI16Saturating q
      = (if truncRatToInt q < -32768 then -32768
        else if truncRatToInt q > 32767 then 32767
        else truncRatToInt q) := rfl

/-- The saturated cast always lands in the `i16`
range. -/
theorem toI16Saturating_bounds (q : Rat) :
    -32768 ≤ toI16Saturating q ∧ toI16Saturating q ≤ 32767 := by
  rw [toI16Saturating_eq]
  split_ifs <;> omega

/-- Inside the range the cast is the plain truncation:
saturation bites only outside it (the rounding-at-
truncation characterization for the AP halves). -/
theorem toI16Saturating_of_mem {q : Rat}
    (h1 : -32768 ≤ truncRatToInt q)
    (h2 : truncRatToInt q ≤ 32767) :
    toI16Saturating q = truncRatToInt q := by
  rw [toI16Saturating_eq,
    ite_eq_right (by omega : ¬ truncRatToInt q < -32768),
    ite_eq_right (by omega : ¬ truncRatToInt q > 32767)]

/-- Saturation pins at and past both rails. -/
theorem toI16Saturating_pins :
    toI16Saturating 40000 = 32767 ∧
      toI16Saturating (-40000) = -32768 ∧
        toI16Saturating 100 = 100 ∧
          toI16Saturating (201 / 2) = 100 ∧
            toI16Saturating 32767 = 32767 ∧
              toI16Saturating (-32768) = -32768 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- The saturated cast is monotone (truncation, then a
clamp — both monotone). -/
theorem toI16Saturating_mono {a b : Rat} (h : a ≤ b) :
    toI16Saturating a ≤ toI16Saturating b := by
  have hm := truncRatToInt_mono h
  rw [toI16Saturating_eq, toI16Saturating_eq]
  split_ifs <;> omega

/-- P-DRV-12 melee-flat write, unmodded: the
holder-sign bucket moves by exactly the amount
(apply adds, remove subtracts); the other melee
bucket, the ranged buckets, and both multipliers are
untouched. EXC-DRV-10 and EXC-DRV-11 CLOSED (the
ranged/pct arms and the spellmod input are modeled;
see `applyAttackPowerMod_ranged_flat`,
`applyAttackPowerMod_pct_melee`, and
`applyAttackPowerMod_spellmod_scales`). -/
theorem applyAttackPowerMod_fields (s : ApState)
    (amt : Int) (wand : Bool) :
    (applyAttackPowerMod s false false true amt 0 0 wand true).melee.positive
        = s.melee.positive + (amt : Rat) ∧
      (applyAttackPowerMod s false false true amt 0 0 wand false).melee.positive
        = s.melee.positive + -(amt : Rat) ∧
      (applyAttackPowerMod s false false false amt 0 0 wand true).melee.negative
        = s.melee.negative + (amt : Rat) ∧
      (applyAttackPowerMod s false false true amt 0 0 wand true).melee.negative
        = s.melee.negative ∧
      (applyAttackPowerMod s false false false amt 0 0 wand true).melee.positive
        = s.melee.positive ∧
      (applyAttackPowerMod s false false true amt 0 0 wand true).ranged
        = s.ranged ∧
      (applyAttackPowerMod s false false true amt 0 0 wand true).multMelee
        = s.multMelee ∧
      (applyAttackPowerMod s false false true amt 0 0 wand true).multRanged
        = s.multRanged := by
  obtain ⟨⟨mp, mn⟩, ⟨rp, rn⟩, mm, mr⟩ := s
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    simp [applyAttackPowerMod,
      AzerothSpec.Coeff.spellModApply_zero,
      truncRatToInt_intCast]

/-- Flat remove undoes flat apply exactly, either
index (the wand gate makes the gated cases
identity-on-identity). -/
theorem applyAttackPowerMod_undo (s : ApState)
    (ranged : Bool) (sign : Bool) (amt : Int)
    (wand : Bool) :
    applyAttackPowerMod
        (applyAttackPowerMod s ranged false sign amt 0 0 wand true)
        ranged false sign amt 0 0 wand false
      = s := by
  obtain ⟨⟨mp, mn⟩, ⟨rp, rn⟩, mm, mr⟩ := s
  cases ranged <;> cases sign <;> cases wand <;>
    simp [applyAttackPowerMod,
      AzerothSpec.Coeff.spellModApply_zero,
      truncRatToInt_intCast]

/-- P-DRV-12 ranged-flat write, unmodded and ungated:
the ranged holder-sign bucket moves; melee buckets
and both multipliers are untouched. -/
theorem applyAttackPowerMod_ranged_flat (s : ApState)
    (amt : Int) :
    (applyAttackPowerMod s true false true amt 0 0 false true).ranged.positive
        = s.ranged.positive + (amt : Rat) ∧
      (applyAttackPowerMod s true false false amt 0 0 false true).ranged.negative
        = s.ranged.negative + (amt : Rat) ∧
      (applyAttackPowerMod s true false true amt 0 0 false true).melee
        = s.melee ∧
      (applyAttackPowerMod s true false true amt 0 0 false true).multMelee
        = s.multMelee ∧
      (applyAttackPowerMod s true false true amt 0 0 false true).multRanged
        = s.multRanged := by
  obtain ⟨⟨mp, mn⟩, ⟨rp, rn⟩, mm, mr⟩ := s
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;>
    simp [applyAttackPowerMod,
      AzerothSpec.Coeff.spellModApply_zero,
      truncRatToInt_intCast]

/-- P-DRV-12 wand gate: a ranged arm (flat or pct)
with the wand bit set is the identity — the holder
lands but no register moves. -/
theorem applyAttackPowerMod_wand_gate (s : ApState)
    (pct positive : Bool) (amt flat pctMod : Int)
    (apply : Bool) :
    applyAttackPowerMod s true pct positive amt flat pctMod true apply
      = s :=
  rfl

/-- P-DRV-12 melee-pct write, unmodded: the melee
multiplier scales through `applyPercentModFloatVar`;
buckets and the ranged multiplier are untouched.
Holder sign is irrelevant to the pct arm. -/
theorem applyAttackPowerMod_pct_melee (s : ApState)
    (positive : Bool) (amt : Int) (wand : Bool) :
    (applyAttackPowerMod s false true positive amt 0 0 wand true).multMelee
        = applyPercentModFloatVar s.multMelee (amt : Rat) true ∧
      (applyAttackPowerMod s false true positive amt 0 0 wand true).melee
        = s.melee ∧
      (applyAttackPowerMod s false true positive amt 0 0 wand true).ranged
        = s.ranged ∧
      (applyAttackPowerMod s false true positive amt 0 0 wand true).multRanged
        = s.multRanged := by
  obtain ⟨⟨mp, mn⟩, ⟨rp, rn⟩, mm, mr⟩ := s
  refine ⟨?_, ?_, ?_, ?_⟩ <;>
    simp [applyAttackPowerMod,
      AzerothSpec.Coeff.spellModApply_zero,
      truncRatToInt_intCast]

/-- P-DRV-12 ranged-pct write, unmodded and ungated:
the ranged multiplier scales; everything else is
untouched. -/
theorem applyAttackPowerMod_pct_ranged (s : ApState)
    (positive : Bool) (amt : Int) :
    (applyAttackPowerMod s true true positive amt 0 0 false true).multRanged
        = applyPercentModFloatVar s.multRanged (amt : Rat) true ∧
      (applyAttackPowerMod s true true positive amt 0 0 false true).melee
        = s.melee ∧
      (applyAttackPowerMod s true true positive amt 0 0 false true).ranged
        = s.ranged ∧
      (applyAttackPowerMod s true true positive amt 0 0 false true).multMelee
        = s.multMelee := by
  obtain ⟨⟨mp, mn⟩, ⟨rp, rn⟩, mm, mr⟩ := s
  refine ⟨?_, ?_, ?_, ?_⟩ <;>
    simp [applyAttackPowerMod,
      AzerothSpec.Coeff.spellModApply_zero,
      truncRatToInt_intCast]

/-- P-DRV-12 pct field pin: +20 on the identity
multiplier writes mult 6/5, field 1/5 — the Lean end
of the Rust AP-PCT leg. -/
theorem applyAttackPowerMod_pct_field_pin :
    (applyAttackPowerMod apStateZero false true true 20 0 0 false true).multMelee
        = 6 / 5 ∧
      apMultField
          (applyAttackPowerMod apStateZero false true true 20 0 0 false true).multMelee
        = 1 / 5 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- P-DRV-12 pct clamp pin: −100 rewrites to −99.99,
so the identity multiplier lands on 1/10000. -/
theorem applyAttackPowerMod_pct_clamp_pin :
    (applyAttackPowerMod apStateZero false true true (-100) 0 0 false true).multMelee
        = 1 / 10000 := by
  drv_eval

/-- Pct remove undoes pct apply exactly, either
index (ungated), through the percent-mod undo. -/
theorem applyAttackPowerMod_pct_undo (s : ApState)
    (ranged : Bool) (positive : Bool) (amt : Int) :
    applyAttackPowerMod
        (applyAttackPowerMod s ranged true positive amt 0 0 false true)
        ranged true positive amt 0 0 false false
      = s := by
  obtain ⟨⟨mp, mn⟩, ⟨rp, rn⟩, mm, mr⟩ := s
  cases ranged <;>
    simp [applyAttackPowerMod,
      AzerothSpec.Coeff.spellModApply_zero,
      truncRatToInt_intCast,
      applyPercentModFloatVar_undo]

/-- P-DRV-12 spellmod composition (DRV-11(ii)): raw
100 + flat 50 lands 150 in the melee positive
bucket — the Lean end of the Rust 100→150 pin. -/
theorem applyAttackPowerMod_spellmod_scales :
    (applyAttackPowerMod apStateZero false false true 100 50 0 false true).melee.positive
        = 150 := by
  drv_eval

/-- Mult-field pins: 6/5 shows 1/5, identity shows 0. -/
theorem apMultField_pins :
    apMultField (6 / 5) = 1 / 5 ∧ apMultField 1 = 0 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- The field halves are the saturated buckets. -/
theorem apModFields_eq (b : ApBuckets) :
    apModFields b
      = (toI16Saturating b.positive,
        toI16Saturating b.negative) := rfl

/-- Both field halves stay in `i16` range, with
saturation visible on overflow buckets. -/
theorem apModFields_bounds_pins (b : ApBuckets) :
    (-32768 ≤ (apModFields b).1 ∧ (apModFields b).1 ≤ 32767
      ∧ -32768 ≤ (apModFields b).2
        ∧ (apModFields b).2 ≤ 32767) ∧
      apModFields ⟨40000, -40000⟩ = (32767, -32768) := by
  refine ⟨⟨(toI16Saturating_bounds _).1,
    (toI16Saturating_bounds _).2,
    (toI16Saturating_bounds _).1,
    (toI16Saturating_bounds _).2⟩, ?_⟩
  drv_eval

/-- The base AP field truncates. -/
theorem attackPowerField_eq (ap : Rat) :
    attackPowerField ap = truncRatToInt ap := rfl

/-- P-DRV-12 total, unfolded: floor the field sum at
0, then scale by `1 + mult`. -/
theorem totalAttackPower_unfold (B P N : Int) (m : Rat) :
    totalAttackPower B P N m
      = (if B + P + N < 0 then 0
        else ((B + P + N : Int) : Rat) * (1 + m)) := rfl

/-- A negative field sum totals to 0 — the multiplier
never sees it. -/
theorem totalAttackPower_of_neg {B P N : Int} (m : Rat)
    (h : B + P + N < 0) : totalAttackPower B P N m = 0 := by
  rw [totalAttackPower_unfold, ite_eq_left h]

/-- A non-negative sum scales by `1 + mult` as one
product (floor first, then multiply — the order is
visible at negative mults below -1 in the pin set). -/
theorem totalAttackPower_of_nonneg {B P N : Int} (m : Rat)
    (h : 0 ≤ B + P + N) :
    totalAttackPower B P N m
      = ((B + P + N : Int) : Rat) * (1 + m) := by
  rw [totalAttackPower_unfold, ite_eq_right (by omega)]

/-- The total is non-negative whenever `1 + mult` is. -/
theorem totalAttackPower_nonneg (B P N : Int) {m : Rat}
    (hm : -1 ≤ m) : 0 ≤ totalAttackPower B P N m := by
  rw [totalAttackPower_unfold]
  split_ifs with h
  · exact le_rfl
  · exact mul_nonneg (by exact_mod_cast (by omega :
        0 ≤ B + P + N)) (by linarith)

/-- Total pins: plain sum, scaled sum, floored sum. -/
theorem totalAttackPower_pins :
    totalAttackPower 360 10 (-5) 0 = 365 ∧
      totalAttackPower 360 10 (-5) (1 / 10) = 803 / 2 ∧
        totalAttackPower 10 0 (-20) 0 = 0 ∧
          totalAttackPower 0 0 0 5 = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- The total is monotone in the multiplier on a
non-negative sum. -/
theorem totalAttackPower_mono_mult {B P N : Int}
    (h : 0 ≤ B + P + N) {m1 m2 : Rat} (hm : m1 ≤ m2) :
    totalAttackPower B P N m1 ≤ totalAttackPower B P N m2 := by
  rw [totalAttackPower_of_nonneg _ h,
    totalAttackPower_of_nonneg _ h]
  exact mul_le_mul_of_nonneg_left (by linarith)
    (by exact_mod_cast h)

/-- Weapon range and attack-time selection: slot 1 is
offhand, 2 is ranged, and every other index (including
out-of-range ones) reads the MAIN slot. -/
theorem weaponRangeOf_attackTimeOf_pins :
    weaponRangeOf (applyItemRow equippedBonusesDefault
        rowSword) 0 = (5, 9) ∧
      weaponRangeOf (applyItemRow equippedBonusesDefault
          rowSword) 1 = (1, 2) ∧
        weaponRangeOf (applyItemRow equippedBonusesDefault
            rowSword) 7 = (5, 9) ∧
          attackTimeOf (applyItemRow equippedBonusesDefault
              rowSword) 0 = 2000 ∧
            attackTimeOf equippedBonusesDefault 2
              = 2000 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-! ## P-DRV-13/14: weapon damage and offhand gating -/

/-- P-DRV-13 identity-group components (DRV-18 keeps
the old shape at identity inputs: no form, no disarm,
usable offhand, mainhand row 0, zero totals, unit pct;
EXC-DRV-18 CLOSED — group arms below). -/
theorem calculateMinMaxDamage_components
    (ap t wmin wmax : Rat) :
    (calculateMinMaxDamage ap t wmin wmax 0 1 0 60 0
        false true 0 0).1
        = ap / 14 * (t / 1000) + wmin ∧
      (calculateMinMaxDamage ap t wmin wmax 0 1 0 60 0
        false true 0 0).2
        = ap / 14 * (t / 1000) + wmax := by
  refine ⟨?_, ?_⟩ <;> unfold calculateMinMaxDamage <;> norm_num

/-- The AP term shifts both ends together: the weapon
gap is preserved exactly (at identity groups). -/
theorem calculateMinMaxDamage_gap (ap t wmin wmax : Rat) :
    (calculateMinMaxDamage ap t wmin wmax 0 1 0 60 0
        false true 0 0).2
        - (calculateMinMaxDamage ap t wmin wmax 0 1 0 60 0
          false true 0 0).1
      = wmax - wmin := by
  have c := calculateMinMaxDamage_components ap t wmin wmax
  rw [c.1, c.2]
  ring

/-- Ordered weapon ends stay ordered after the AP
shift (at identity groups). -/
theorem calculateMinMaxDamage_ordered {ap t wmin wmax : Rat}
    (h : wmin ≤ wmax) :
    (calculateMinMaxDamage ap t wmin wmax 0 1 0 60 0
        false true 0 0).1
      ≤ (calculateMinMaxDamage ap t wmin wmax 0 1 0 60 0
        false true 0 0).2 := by
  have hg := calculateMinMaxDamage_gap ap t wmin wmax
  linarith

/-- Both ends are monotone in attack power at
non-negative attack time (at identity groups). -/
theorem calculateMinMaxDamage_mono_ap {t wmin wmax : Rat}
    (ht : 0 ≤ t) {ap1 ap2 : Rat} (h : ap1 ≤ ap2) :
    (calculateMinMaxDamage ap1 t wmin wmax 0 1 0 60 0
        false true 0 0).1
        ≤ (calculateMinMaxDamage ap2 t wmin wmax 0 1 0 60 0
          false true 0 0).1 ∧
      (calculateMinMaxDamage ap1 t wmin wmax 0 1 0 60 0
        false true 0 0).2
        ≤ (calculateMinMaxDamage ap2 t wmin wmax 0 1 0 60 0
          false true 0 0).2 := by
  have c1 := calculateMinMaxDamage_components ap1 t wmin wmax
  have c2 := calculateMinMaxDamage_components ap2 t wmin wmax
  rw [c1.1, c1.2, c2.1, c2.2]
  have hm : ap1 / 14 * (t / 1000) ≤ ap2 / 14 * (t / 1000) := by
    apply mul_le_mul_of_nonneg_right _ (by positivity)
    exact div_le_div_of_nonneg_right h (by norm_num)
  exact ⟨by linarith, by linarith⟩

/-- Damage pin: AP 140 at 2000 ms adds exactly 20 to
each end (at identity groups). -/
theorem calculateMinMaxDamage_pin :
    calculateMinMaxDamage 140 2000 5 9 0 1 0 60 0
      false true 0 0 = (25, 29) := by
  drv_eval

/-- Zero AP leaves the weapon range untouched (at
identity groups). -/
theorem calculateMinMaxDamage_zero_ap (t wmin wmax : Rat) :
    calculateMinMaxDamage 0 t wmin wmax 0 1 0 60 0
      false true 0 0 = (wmin, wmax) := by
  unfold calculateMinMaxDamage
  norm_num

/-- Physical-group additivity: the composed physical
total shifts both ends together (at unit pct). -/
theorem calculateMinMaxDamage_phys_add (ap t wmin wmax p : Rat) :
    calculateMinMaxDamage ap t wmin wmax 0 1 p 60 0
      false true 0 0
      = (ap / 14 * (t / 1000) + wmin + p,
        ap / 14 * (t / 1000) + wmax + p) := by
  unfold calculateMinMaxDamage
  norm_num

/-- Group compose pin: total 10, phys 5, pct 3/2 over
base 20 + weapon 5/9 lands (60, 66). -/
theorem calculateMinMaxDamage_groups_pin :
    calculateMinMaxDamage 140 2000 5 9 10 (3 / 2) 5 60 0
      false true 0 0 = (60, 66) := by
  drv_eval

/-- Feral pin: CAT 60 at 2000 ms overrides the weapon to
102/150 while the AP base 20 survives — (122, 170). -/
theorem calculateMinMaxDamage_form_pin :
    calculateMinMaxDamage 140 2000 5 9 0 1 0 60 1
      false true 0 0 = (122, 170) := by
  drv_eval

/-- Disarm pin: disarmed mainhand reads fists 1/2 over
the surviving base 20 — (21, 22). -/
theorem calculateMinMaxDamage_disarm_pin :
    calculateMinMaxDamage 140 2000 5 9 0 1 0 60 0
      true true 0 0 = (21, 22) := by
  drv_eval

/-- Offhand pins: no usable offhand gates the weapon to
0/0 so base 20 reads (10, 10) at the 0.5 pct; a usable
offhand over 5/9 reads (25/2, 29/2). -/
theorem calculateMinMaxDamage_offhand_pins :
    calculateMinMaxDamage 140 2000 5 9 0 (1 / 2) 0 60 0
        false false 1 0
        = (10, 10) ∧
      calculateMinMaxDamage 140 2000 5 9 0 (1 / 2) 0 60 0
          false true 1 0
        = (25 / 2, 29 / 2) := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- Past-row-0 pins: the total + physical zero with the
base (total 10 + phys 5 over row 10/20 at pct 3/2 reads
(15, 30)), and feral past-row-0 reads (0, 0). -/
theorem calculateMinMaxDamage_index1_pins :
    calculateMinMaxDamage 140 2000 10 20 10 (3 / 2) 5 60 0
        false true 0 1
        = (15, 30) ∧
      calculateMinMaxDamage 140 2000 10 20 0 1 0 60 1
          false true 0 1
        = (0, 0) := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- A non-positive total-pct reads 0: both ends collapse
regardless of the other inputs. -/
theorem calculateMinMaxDamage_pct_nonpos (ap t wmin wmax
    tv tp phys lvl : Rat) (form : Nat) (dis off : Bool)
    (att idx : Nat) (h : tp ≤ 0) :
    calculateMinMaxDamage ap t wmin wmax tv tp phys lvl
      form dis off att idx = (0, 0) := by
  simp [calculateMinMaxDamage, h]

/-- Ammo term gating: ranged row 0 adds DPS × seconds,
melee and past-row-0 arms read 0. -/
theorem ammoDamageTerm_pins :
    ammoDamageTerm 5 2000 2 0 = 10 ∧
      ammoDamageTerm 5 2000 0 0 = 0 ∧
        ammoDamageTerm 5 2000 2 1 = 0 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- The adopted probe's shape end to end (bow 10..20 at
2000 ms, ammo DPS 5, identity groups): ranged row 0
lands (20, 30), melee and ranged row 1 keep the bare
range. AP is 0 so the AP term stays invisible — this
pins ammo-term gating only. -/
theorem calculateMinMaxDamageAmmo_probe_pins :
    calculateMinMaxDamageAmmo 0 2000 10 20 5 0 1 0 60 0
        false true 2 0
        = (20, 30) ∧
      calculateMinMaxDamageAmmo 0 2000 10 20 5 0 1 0 60 0
          false true 0 0
        = (10, 20) ∧
        calculateMinMaxDamageAmmo 0 2000 10 20 5 0 1 0 60 0
            false true 2 1
          = (10, 20) := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-14: the player offhand gate is exactly
latch AND an offhand weapon. -/
theorem playerOffhandGate_iff (k w : Bool) :
    playerOffhandGate k w = true ↔ k = true ∧ w = true := by
  simp [playerOffhandGate]

/-- P-DRV-14: the bot offhand gate is exactly
offhand-weapon AND latch. -/
theorem botOffhandGate_iff (k w : Bool) :
    botOffhandGate k w = true ↔ w = true ∧ k = true := by
  simp [botOffhandGate]

/-- EXC-DRV-32 CLOSED by the DRV-32 fix: both damage gates
read the same sticky latch, so on the same unit they
always agree (the equip gate reads the same latch too,
`inventory.rs:833-834`). -/
theorem offhandGates_agree (latch w : Bool) :
    playerOffhandGate latch w = botOffhandGate latch w := by
  cases latch <;> cases w <;> rfl

/-- The materialize seed grants the latch from either a
stored row or the race/class defaults. -/
theorem dualWieldSeed_pins :
    dualWieldSeed true true = true ∧
      dualWieldSeed true false = true ∧
        dualWieldSeed false true = true ∧
          dualWieldSeed false false = false := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> rfl

/-- The latch sets on learn and never clears: unlearn keeps
a set latch, and a clear latch stays clear without a learn. -/
theorem dualWieldLatchNext_sticky_pins :
    dualWieldLatchNext true false = true ∧
      dualWieldLatchNext false true = true ∧
        dualWieldLatchNext false false = false ∧
          dualWieldLatchNext true true = true := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> rfl

/-- Without an offhand weapon both gates fail,
whatever the latch says. -/
theorem offhandGates_no_weapon (k : Bool) :
    playerOffhandGate k false = false ∧
      botOffhandGate k false = false := by
  cases k <;> exact ⟨rfl, rfl⟩

/-! ## P-DRV-15/16/17/18: percentages, block, level-up, refresh -/

/-- Class base additions, row for row. -/
theorem pctClassBase_table :
    pctClassBase 11 = 9 / 10 ∧ pctClassBase 8 = 16 / 5 ∧
      pctClassBase 2 = 7 / 10 ∧ pctClassBase 5 = 3 ∧
        pctClassBase 7 = 17 / 10 ∧ pctClassBase 9 = 2 ∧
          pctClassBase 1 = 0 ∧ pctClassBase 3 = 0 ∧
            pctClassBase 4 = 0 ∧ pctClassBase 0 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    drv_eval

/-- Dodge divisors at levels 1 and 60, row for row
(the (0, 0) row is the unlisted-class default). -/
theorem dodgeRate_table :
    dodgeRate 2 = (23 / 5, 20) ∧ dodgeRate 4 = (11 / 10, 29 / 2) ∧
      dodgeRate 3 = (9 / 5, 53 / 2) ∧ dodgeRate 8 = (129 / 10, 20) ∧
        dodgeRate 1 = (39 / 10, 20) ∧ dodgeRate 0 = (0, 0) ∧
          dodgeRate 6 = (0, 0) := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Crit divisors split from dodge exactly at rogue
(4) and hunter (3). -/
theorem critRate_split_pins :
    critRate 4 = (11 / 5, 29) ∧ critRate 3 = (7 / 2, 53) ∧
      critRate 4 ≠ dodgeRate 4 ∧ critRate 3 ≠ dodgeRate 3 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Every class besides rogue and hunter reuses its
dodge row for melee crit. -/
theorem critRate_eq_dodgeRate {c : Nat} (h3 : c ≠ 3)
    (h4 : c ≠ 4) : critRate c = dodgeRate c := by
  unfold critRate
  split <;> simp_all

/-- The interpolation is 0 on the zero rate row (the
unlisted classes), whatever the agility and level. -/
theorem agiInterp_zero_row (agi lvl : Rat) :
    agiInterp agi lvl (0, 0) = 0 := by
  simp [agiInterp]

/-- At level 1 the lerp is exactly the level-1 rate:
the quotient is agility over r1. -/
theorem agiInterp_level_one {rates : Rat × Rat}
    (hr : rates.1 ≠ 0) (agi : Rat) :
    agiInterp agi 1 rates = agi / rates.1 := by
  unfold agiInterp
  rw [ite_eq_right (by simp [hr])]
  have e : rates.1 * (60 - (1 : Rat)) / 59
      + rates.2 * (1 - 1) / 59 = rates.1 := by ring
  rw [e]

/-- At level 60 the lerp is exactly the level-60
rate. -/
theorem agiInterp_level_sixty {rates : Rat × Rat}
    (hr : rates.2 ≠ 0) (agi : Rat) :
    agiInterp agi 60 rates = agi / rates.2 := by
  unfold agiInterp
  rw [ite_eq_right (by simp [hr])]
  have e : rates.1 * (60 - (60 : Rat)) / 59
      + rates.2 * (60 - 1) / 59 = rates.2 := by ring
  rw [e]

/-- Zero agility interpolates to zero on either row
kind. -/
theorem agiInterp_zero_agi (lvl : Rat) (rates : Rat × Rat) :
    agiInterp 0 lvl rates = 0 := by
  unfold agiInterp
  split_ifs <;> simp

/-- One skill point moves the delta by exactly
`4/100`. -/
theorem skillDelta_step (v mx : Int) :
    skillDelta (v + 1) mx = skillDelta v mx + 4 / 100 := by
  unfold skillDelta
  push_cast
  ring

/-- A maxed skill reads a zero delta. -/
theorem skillDelta_maxed (mx : Int) :
    skillDelta mx mx = 0 := by
  unfold skillDelta
  simp

/-- P-DRV-15 dodge/crit equations: class base plus the
lerped agility quotient plus the skill delta plus the
aura total, floored at 0. -/
theorem combatPercentages_dodge_crit_eq (c : Nat)
    (lvl agi : Rat) (k b : Bool)
    (df mx mw rw : Int) (a : CombatPctAuras) :
    (combatPercentages c lvl agi k b df mx mw rw a).dodge
        = max (pctClassBase c
          + agiInterp agi lvl (dodgeRate c)
          + skillDelta df mx + a.dodge) 0 ∧
      (combatPercentages c lvl agi k b df mx mw rw a).crit
        = max (pctClassBase c
          + agiInterp agi lvl (critRate c)
          + skillDelta mw mx + a.critMelee) 0 :=
  ⟨rfl, rfl⟩

/-- All five fields are floored at 0 — negative
quotients, deltas, or aura totals can never make them
negative. -/
theorem combatPercentages_nonneg (c : Nat) (lvl agi : Rat)
    (k b : Bool) (df mx mw rw : Int)
    (a : CombatPctAuras) :
    0 ≤ (combatPercentages c lvl agi k b df mx mw rw a).dodge ∧
      0 ≤ (combatPercentages c lvl agi k b df mx mw rw a).parry ∧
      0 ≤ (combatPercentages c lvl agi k b df mx mw rw a).block ∧
      0 ≤ (combatPercentages c lvl agi k b df mx mw rw a).crit ∧
        0 ≤ (combatPercentages c lvl agi k b df mx mw rw a).rangedCrit := by
  refine ⟨le_max_right _ _, ?_, ?_, le_max_right _ _,
    le_max_right _ _⟩
  · change 0 ≤ (if k then max (5 + skillDelta df mx + a.parry) 0
      else (0 : Rat))
    split_ifs with h
    · exact le_max_right _ _
    · exact le_refl 0
  · change 0 ≤ (if b then max (5 + skillDelta df mx + a.block) 0
      else (0 : Rat))
    split_ifs with h
    · exact le_max_right _ _
    · exact le_refl 0

/-- EXC-DRV-6 writer half (block production, still
gated): block is `5` plus the defense delta plus the
aura total, floored at 0, exactly when the block gate
is set; `0` otherwise. The reader side keeps the
exception open. -/
theorem combatPercentages_block_gate (c : Nat)
    (lvl agi : Rat) (k : Bool)
    (df mx mw rw : Int) (a : CombatPctAuras) :
    (combatPercentages c lvl agi k true df mx mw rw a).block
        = max (5 + skillDelta df mx + a.block) 0 ∧
      (combatPercentages c lvl agi k false df mx mw rw a).block
        = 0 := ⟨rfl, rfl⟩

/-- EXC-DRV-6 reader close (gated read vs hard-0):
casting reads `0` under any gates; the latched
shielded arm reads the produced field. -/
theorem blockChanceRead_gated (c s : Bool) (f : Rat) :
    blockChanceRead true c s f = 0 ∧
      blockChanceRead false true true f = f := ⟨rfl, rfl⟩

/-- EXC-DRV-6 reader close (ungated arms): every
gate-off combination reads `0` whatever the field
holds. -/
theorem blockChanceRead_ungated_zero (f : Rat) :
    blockChanceRead false false false f = 0 ∧
      blockChanceRead false false true f = 0 ∧
        blockChanceRead false true false f = 0 :=
  ⟨rfl, rfl, rfl⟩

/-- Parry is `5` plus the defense delta plus the aura
total, floored at 0, exactly when the passive is
known; `0` otherwise (U-DRV-1: the spell id behind
this flag is unverified; the flag is the input). -/
theorem combatPercentages_parry (c : Nat) (lvl agi : Rat)
    (b : Bool) (df mx mw rw : Int) (a : CombatPctAuras) :
    (combatPercentages c lvl agi true b df mx mw rw a).parry
        = max (5 + skillDelta df mx + a.parry) 0 ∧
      (combatPercentages c lvl agi false b df mx mw rw a).parry
        = 0 := ⟨rfl, rfl⟩

/-- Ranged crit runs the same equation as melee crit
off the ranged weapon delta and the ranged aura
total. -/
theorem combatPercentages_ranged_eq (c : Nat)
    (lvl agi : Rat) (k b : Bool)
    (df mx mw rw : Int) (a : CombatPctAuras) :
    (combatPercentages c lvl agi k b df mx mw rw a).rangedCrit
      = max (pctClassBase c
        + agiInterp agi lvl (critRate c)
        + skillDelta rw mx + a.critRanged) 0 := rfl

/-- When the weapon skills and the crit aura totals
agree, ranged crit still copies melee crit. -/
theorem combatPercentages_crit_arms_agree (c : Nat)
    (lvl agi : Rat) (k b : Bool)
    (df mx w : Int) (a : CombatPctAuras)
    (h : a.critMelee = a.critRanged) :
    (combatPercentages c lvl agi k b df mx w w a).rangedCrit
      = (combatPercentages c lvl agi k b df mx w w a).crit := by
  change max (pctClassBase c + agiInterp agi lvl (critRate c)
      + skillDelta w mx + a.critRanged) 0
    = max (pctClassBase c + agiInterp agi lvl (critRate c)
      + skillDelta w mx + a.critMelee) 0
  rw [h]

/-- Production pin: a level-60 warrior (class 1, base
0, rate 20 at 60) with 200 agility, maxed skills, and
zero aura totals fields 10 dodge and 10 crit, no parry
without the passive, 0 block without the gate; the
gates land `5` each. -/
theorem combatPercentages_warrior_pin :
    combatPercentages 1 60 200 false false 300 300 300 300
          ⟨0, 0, 0, 0, 0⟩ = ⟨10, 0, 0, 10, 10⟩ ∧
      (combatPercentages 1 60 200 true false 300 300 300 300
          ⟨0, 0, 0, 0, 0⟩).parry = 5 ∧
      (combatPercentages 1 60 200 false true 300 300 300 300
          ⟨0, 0, 0, 0, 0⟩).block = 5 ∧
        combatPercentages 0 60 200 false false 300 300 300 300
            ⟨0, 0, 0, 0, 0⟩ = ⟨0, 0, 0, 0, 0⟩ := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Rogue crit splits from dodge: level 60, 290
agility, maxed skills gives dodge 20 (rate 29/2) but
crit 10 (rate 29). -/
theorem combatPercentages_rogue_pin :
    (combatPercentages 4 60 290 false false 300 300 300 300
        ⟨0, 0, 0, 0, 0⟩).dodge = 20 ∧
      (combatPercentages 4 60 290 false false 300 300 300 300
        ⟨0, 0, 0, 0, 0⟩).crit = 10 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- A 10-pt defense shortfall cuts dodge and gated
block by exactly `0.4` each. -/
theorem combatPercentages_defense_delta_pin :
    (combatPercentages 1 60 200 false true 290 300 300 300
        ⟨0, 0, 0, 0, 0⟩).block = 23 / 5 ∧
      (combatPercentages 1 60 200 false false 290 300 300 300
        ⟨0, 0, 0, 0, 0⟩).dodge = 48 / 5 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- A +2 dodge aura total lands verbatim on the dodge
field. -/
theorem combatPercentages_aura_pin :
    (combatPercentages 1 60 200 false false 300 300 300 300
        ⟨2, 0, 0, 0, 0⟩).dodge = 12 := by
  drv_eval

/-- P-DRV-15 production routing: dodge lands on dodge
only, block on block only, and non-pct types (stat 29,
none 0, block-value-pct 150) contribute nothing. -/
theorem pctAuraDelta_routing (amt : Rat) (p m r : Bool) :
    pctAuraDelta auraModDodgePercent amt true p m r true
        = ⟨amt, 0, 0, 0, 0⟩ ∧
      pctAuraDelta auraModBlockPercent amt true p m r true
        = ⟨0, 0, amt, 0, 0⟩ ∧
      pctAuraDelta 29 amt true p m r true
        = ⟨0, 0, 0, 0, 0⟩ ∧
      pctAuraDelta 0 amt true p m r true
        = ⟨0, 0, 0, 0, 0⟩ ∧
      pctAuraDelta 150 amt true p m r true
        = ⟨0, 0, 0, 0, 0⟩ := by
  simp [pctAuraDelta, auraModParryPercent,
    auraModDodgePercent, auraModBlockPercent,
    auraModCritPercent]

/-- P-DRV-15 production gate: every type contributes
nothing for non-players. -/
theorem pctAuraDelta_nonplayer_zero (ty : Nat)
    (amt : Rat) (p m r a : Bool) :
    pctAuraDelta ty amt false p m r a
      = ⟨0, 0, 0, 0, 0⟩ := by
  simp [pctAuraDelta]

/-- P-DRV-15 parry fit: a fitted parry effect lands on
parry only; an unfitted one contributes nothing. -/
theorem pctAuraDelta_parry_fit (amt : Rat)
    (m r : Bool) :
    pctAuraDelta auraModParryPercent amt true true m r true
        = ⟨0, amt, 0, 0, 0⟩ ∧
      pctAuraDelta auraModParryPercent amt true false m r true
        = ⟨0, 0, 0, 0, 0⟩ := by
  simp [pctAuraDelta, auraModParryPercent]

/-- P-DRV-15 crit split: a both-fit crit effect lands on
both arms; single-fit lands on that arm only; neither
fit contributes nothing. -/
theorem pctAuraDelta_crit_split (amt : Rat) (p : Bool) :
    pctAuraDelta auraModCritPercent amt true p true true true
        = ⟨0, 0, 0, amt, amt⟩ ∧
      pctAuraDelta auraModCritPercent amt true p true false true
        = ⟨0, 0, 0, amt, 0⟩ ∧
      pctAuraDelta auraModCritPercent amt true p false true true
        = ⟨0, 0, 0, 0, amt⟩ ∧
      pctAuraDelta auraModCritPercent amt true p false false true
        = ⟨0, 0, 0, 0, 0⟩ := by
  simp [pctAuraDelta, auraModParryPercent,
    auraModDodgePercent, auraModBlockPercent,
    auraModCritPercent]

/-- P-DRV-15 remove sign: removal negates the apply
delta on every arm (dodge, block, fitted parry,
both-fit crit). -/
theorem pctAuraDelta_remove_sign (amt : Rat)
    (p m r : Bool) :
    pctAuraDelta auraModDodgePercent amt true p m r false
        = ⟨-amt, 0, 0, 0, 0⟩ ∧
      pctAuraDelta auraModBlockPercent amt true p m r false
        = ⟨0, 0, -amt, 0, 0⟩ ∧
      pctAuraDelta auraModParryPercent amt true true m r false
        = ⟨0, -amt, 0, 0, 0⟩ ∧
      pctAuraDelta auraModCritPercent amt true p true true false
        = ⟨0, 0, 0, -amt, -amt⟩ := by
  simp [pctAuraDelta, auraModParryPercent,
    auraModDodgePercent, auraModBlockPercent,
    auraModCritPercent]

/-- P-DRV-15 accumulation identity: adding the zero
delta changes nothing, on either side. -/
theorem pctAuraAdd_zero (t : CombatPctAuras) :
    pctAuraAdd t ⟨0, 0, 0, 0, 0⟩ = t ∧
      pctAuraAdd ⟨0, 0, 0, 0, 0⟩ t = t := by
  refine ⟨?_, ?_⟩ <;> cases t <;> simp [pctAuraAdd]

/-- P-DRV-15 production pin: produced parry/block/crit
totals land verbatim through the cascade (warrior 60,
maxed skills, gates latched). -/
theorem combatPercentages_production_pin :
    (combatPercentages 1 60 200 true false 300 300 300 300
        ⟨0, 3, 0, 0, 0⟩).parry = 8 ∧
      (combatPercentages 1 60 200 false true 300 300 300 300
          ⟨0, 0, 4, 0, 0⟩).block = 9 ∧
      (combatPercentages 1 60 200 false false 300 300 300 300
          ⟨0, 0, 0, 2, 0⟩).crit = 12 ∧
      (combatPercentages 1 60 200 false false 300 300 300 300
          ⟨0, 0, 0, 0, 2⟩).rangedCrit = 12 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-16 player block value, live arm: the
truncation of `(flat + strength/20 - 1) * (100 +
pct)/100`. EXC-DRV-15 CLOSED (was: no PCT multiplier
input; now the type-150 register feeds `pct`). -/
theorem playerBlockValue_eq_of_nonneg {flat str pct : Rat}
    (h : 0 ≤ (flat + str / 20 - 1) * (100 + pct) / 100) :
    playerBlockValue flat str pct
      = truncRatToNat
        ((flat + str / 20 - 1) * (100 + pct) / 100) := by
  change (if (flat + str / 20 - 1) * (100 + pct) / 100 < 0
      then 0
      else truncRatToNat
        ((flat + str / 20 - 1) * (100 + pct) / 100))
    = truncRatToNat ((flat + str / 20 - 1) * (100 + pct) / 100)
  rw [ite_eq_right
    (by linarith : ¬ (flat + str / 20 - 1) * (100 + pct) / 100 < 0)]

/-- Below zero the block value writes 0 (the guard is
on the exact value, before truncation). -/
theorem playerBlockValue_of_neg {flat str pct : Rat}
    (h : (flat + str / 20 - 1) * (100 + pct) / 100 < 0) :
    playerBlockValue flat str pct = 0 := by
  change (if (flat + str / 20 - 1) * (100 + pct) / 100 < 0
      then 0
      else truncRatToNat
        ((flat + str / 20 - 1) * (100 + pct) / 100)) = 0
  rw [ite_eq_left h]

/-- Block pins across the guard edge: strength 19
with no flat is still 0 (19/20 - 1 < 0), strength 20
with flat 1 gives exactly 1; the pct arm multiplies
(29/20/+10 is 31.9 -> 31, the Rust pin; doubling the
factor doubles a whole value). -/
theorem playerBlockValue_pins :
    playerBlockValue 10 200 0 = 19 ∧
      playerBlockValue 0 0 0 = 0 ∧
        playerBlockValue 0 19 0 = 0 ∧
          playerBlockValue 1 20 0 = 1 ∧
            playerBlockValue 0 40 0 = 1 ∧
              playerBlockValue 29 20 10 = 31 ∧
                playerBlockValue 10 200 100 = 38 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Block value is monotone in strength through the
guard and the truncation, for pct factors at or above
`-100` (a negative factor would flip the order). -/
theorem playerBlockValue_mono_str {flat : Rat}
    {s1 s2 : Rat} (h : s1 ≤ s2) {pct : Rat}
    (hp : -100 ≤ pct) :
    playerBlockValue flat s1 pct
      ≤ playerBlockValue flat s2 pct := by
  have hb : flat + s1 / 20 - 1 ≤ flat + s2 / 20 - 1 := by
    linarith
  have hf : (0 : Rat) ≤ (100 + pct) / 100 := by
    linarith
  have hmul := mul_le_mul_of_nonneg_right hb hf
  have hv : (flat + s1 / 20 - 1) * (100 + pct) / 100
      ≤ (flat + s2 / 20 - 1) * (100 + pct) / 100 := by
    have e1 : (flat + s1 / 20 - 1) * (100 + pct) / 100
        = (flat + s1 / 20 - 1) * ((100 + pct) / 100) := by
      ring
    have e2 : (flat + s2 / 20 - 1) * (100 + pct) / 100
        = (flat + s2 / 20 - 1) * ((100 + pct) / 100) := by
      ring
    rw [e1, e2]
    exact hmul
  by_cases h2 : (flat + s2 / 20 - 1) * (100 + pct) / 100 < 0
  · rw [playerBlockValue_of_neg (lt_of_le_of_lt hv h2),
      playerBlockValue_of_neg h2]
  · by_cases h1 : (flat + s1 / 20 - 1) * (100 + pct) / 100 < 0
    · rw [playerBlockValue_of_neg h1]
      exact Nat.zero_le _
    · rw [playerBlockValue_eq_of_nonneg (by linarith),
        playerBlockValue_eq_of_nonneg (by linarith)]
      exact truncRatToNat_mono hv

/-- Pct identity reduces to the unmultiplied shape:
with no pct aura the value is the guarded truncation
of `flat + strength/20 - 1`. -/
theorem playerBlockValue_pct_identity {flat str : Rat} :
    playerBlockValue flat str 0
      = (if flat + str / 20 - 1 < 0 then 0
        else truncRatToNat (flat + str / 20 - 1)) := by
  have e : (flat + str / 20 - 1) * (100 + (0 : Rat)) / 100
      = flat + str / 20 - 1 := by
    ring
  change (if (flat + str / 20 - 1) * (100 + 0) / 100 < 0
      then 0
      else truncRatToNat
        ((flat + str / 20 - 1) * (100 + 0) / 100))
    = (if flat + str / 20 - 1 < 0 then 0
      else truncRatToNat (flat + str / 20 - 1))
  rw [e]

/-- Block value is monotone in the pct input over a
non-negative base: a bigger pct factor scales a
non-negative base up, and a negative scaled value
still guards to 0 below. -/
theorem playerBlockValue_pct_mono {flat str : Rat}
    (hb : 0 ≤ flat + str / 20 - 1) {p1 p2 : Rat}
    (h : p1 ≤ p2) :
    playerBlockValue flat str p1
      ≤ playerBlockValue flat str p2 := by
  have hf : (100 + p1) / 100 ≤ (100 + p2) / 100 := by
    linarith
  have hmul := mul_le_mul_of_nonneg_left hf hb
  have hv : (flat + str / 20 - 1) * (100 + p1) / 100
      ≤ (flat + str / 20 - 1) * (100 + p2) / 100 := by
    have e1 : (flat + str / 20 - 1) * (100 + p1) / 100
        = (flat + str / 20 - 1) * ((100 + p1) / 100) := by
      ring
    have e2 : (flat + str / 20 - 1) * (100 + p2) / 100
        = (flat + str / 20 - 1) * ((100 + p2) / 100) := by
      ring
    rw [e1, e2]
    exact hmul
  by_cases h2 : (flat + str / 20 - 1) * (100 + p2) / 100 < 0
  · rw [playerBlockValue_of_neg (lt_of_le_of_lt hv h2),
      playerBlockValue_of_neg h2]
  · by_cases h1 : (flat + str / 20 - 1) * (100 + p1) / 100 < 0
    · rw [playerBlockValue_of_neg h1]
      exact Nat.zero_le _
    · rw [playerBlockValue_eq_of_nonneg (by linarith),
        playerBlockValue_eq_of_nonneg (by linarith)]
      exact truncRatToNat_mono hv

/-- P-DRV-17: without info rows both gains are 0. -/
theorem levelUpGains_no_rows (a b : Int) (x y : Rat) :
    levelUpHealthGain false a b x y = 0 ∧
      levelUpManaGain false a b x y = 0 := ⟨rfl, rfl⟩

/-- P-DRV-17 health gain equation: create delta plus
the TRUNCATED stamina-bonus delta (rounding at this
truncation point: bonus difference first, cast last). -/
theorem levelUpHealthGain_eq (nb ch : Int) (ns cs : Rat) :
    levelUpHealthGain true nb ch ns cs
      = (nb - ch) + truncRatToInt
          (healthBonusFromStamina ns
            - healthBonusFromStamina cs) := by
  simp [levelUpHealthGain]

/-- P-DRV-17 mana gain equation (the intellect mirror). -/
theorem levelUpManaGain_eq (nb ch : Int) (ns cs : Rat) :
    levelUpManaGain true nb ch ns cs
      = (nb - ch) + truncRatToInt
          (manaBonusFromIntellect ns
            - manaBonusFromIntellect cs) := by
  simp [levelUpManaGain]

/-- The reported mana gain survives only on mana
power types. -/
theorem reportedManaGain_arms (g : Int) :
    reportedManaGain true g = g ∧
      reportedManaGain false g = 0 := ⟨rfl, rfl⟩

/-- P-DRV-17 stat gain: no row, no gain; with a row,
new create minus the truncated old create.
EXC-DRV-30 CLOSED by JEF-453: the refill and pet-sync
steps are modeled below. -/
theorem levelUpStatGain_arms (nc : Int) (c : Rat) :
    levelUpStatGain false nc c = 0 ∧
      levelUpStatGain true nc c
        = nc - truncRatToInt c := by
  refine ⟨rfl, ?_⟩
  simp [levelUpStatGain]

/-- Gain pins hand-computed from the bonus curves:
health 100 (create +50, stamina 25→30 bonus +50), mana
175 (create +100, intellect 25→30 bonus +75). -/
theorem levelUpGains_pins :
    levelUpHealthGain true 150 100 30 25 = 100 ∧
      levelUpManaGain true 200 100 30 25 = 175 ∧
        reportedManaGain false 175 = 0 ∧
          levelUpStatGain true 35 (65 / 2) = 3 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-17 refill gate: an alive level-up takes max
HP, a dead one keeps current HP. -/
theorem levelUpHealthRefill_arms (c m : Nat) :
    levelUpHealthRefill true c m = m ∧
      levelUpHealthRefill false c m = c := ⟨rfl, rfl⟩

/-- P-DRV-17 power refill: mana and energy take max
with no alive input to consult. -/
theorem levelUpPowerRefill_eq (m : Nat) :
    levelUpPowerRefill m = m := rfl

/-- P-DRV-17 pet sync: SUMMON always matches the owner
level, any other non-hunter pet type keeps its own. -/
theorem levelUpPetSync_summon_other (p o : Nat) :
    levelUpPetSyncLevel false true p o = o ∧
      levelUpPetSyncLevel false false p o = p :=
  ⟨rfl, rfl⟩

/-- P-DRV-17 pet sync: a HUNTER pet above the owner
caps down to the owner level. -/
theorem levelUpPetSync_hunter_cap {p o : Nat}
    (h : o ≤ p) :
    levelUpPetSyncLevel true false p o = o := by
  unfold levelUpPetSyncLevel
  simp [Nat.min_eq_right h]

/-- P-DRV-17 pet sync: a HUNTER pet at or below the
owner keeps its level (no always-level). -/
theorem levelUpPetSync_hunter_keep {p o : Nat}
    (h : p ≤ o) :
    levelUpPetSyncLevel true false p o = p := by
  unfold levelUpPetSyncLevel
  simp [Nat.min_eq_left h]

/-- EXC-DRV-30 fix pins (CLOSED by JEF-453): the dead
level-up keeps HP 0 (was: refilled to max -- the
probe RED was 132 vs 0); the alive one takes max;
powers refill either way. -/
theorem excDrv30_refill_pins :
    levelUpHealthRefill false 0 132 = 0 ∧
      levelUpHealthRefill true 0 132 = 132 ∧
        levelUpPowerRefill 90 = 90 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- EXC-DRV-30 fix pins (CLOSED by JEF-453): SUMMON 45
follows the owner to 51 (was: stuck -- the probe RED
was 45 vs 51); HUNTER 55 caps to 51 while HUNTER 45
stays 45. -/
theorem excDrv30_pet_sync_pins :
    levelUpPetSyncLevel false true 45 51 = 51 ∧
      levelUpPetSyncLevel true false 55 51 = 51 ∧
        levelUpPetSyncLevel true false 45 51 = 45 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-18 refresh order, as data: stat totals, the
percentage cascade, the spell-crit store recompute, max
health, max powers, weapon state, weapon damage fields —
in that order, seven phases, no repeats. EXC-DRV-5 and
EXC-DRV-14 CLOSED (cascade + store phases present);
regen stays out (map-tick seam, JEF-334). -/
theorem playerRefreshOrder_eq :
    playerRefreshOrder
      = [.statTotals, .combatPercentages, .spellCritStore,
        .maxHealth, .maxPowers, .weaponState,
        .weaponDamageFields] := rfl

/-- The refresh has seven phases, starts at stat
totals, runs the percentage cascade second and the
spell-crit recompute third, and repeats none. -/
theorem playerRefreshOrder_shape :
    playerRefreshOrder.length = 7 ∧
      playerRefreshOrder.head? = some .statTotals ∧
      playerRefreshOrder[1]? = some .combatPercentages ∧
      playerRefreshOrder[2]? = some .spellCritStore ∧
        playerRefreshOrder.Nodup := by
  refine ⟨rfl, rfl, rfl, rfl, ?_⟩
  decide

/-! ## P-DRV-19: creature spawn create values -/

/-- Rank-to-rate index: 0 normal, 2 rare-elite,
3 world boss, 4 rare, everything else the elite slot. -/
theorem rankIndex_table :
    rankIndex 0 = 0 ∧ rankIndex 1 = 1 ∧ rankIndex 2 = 2 ∧
      rankIndex 3 = 3 ∧ rankIndex 4 = 4 ∧ rankIndex 5 = 1 ∧
        rankIndex 99 = 1 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Rate selection reads the indexed explicit rate. -/
theorem rateByRank_selects (r0 r1 r2 r3 r4 : Rat) :
    rateByRank r0 r1 r2 r3 r4 0 = r0 ∧
      rateByRank r0 r1 r2 r3 r4 1 = r1 ∧
        rateByRank r0 r1 r2 r3 r4 2 = r2 ∧
          rateByRank r0 r1 r2 r3 r4 3 = r3 ∧
            rateByRank r0 r1 r2 r3 r4 4 = r4 ∧
              rateByRank r0 r1 r2 r3 r4 7 = r1 :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- The percent-of-max shape truncates
`max * percent / 100`. -/
theorem setPercent_eq (m : Nat) (p : Rat) :
    setPercent m p = truncRatToNat ((m : Rat) * p / 100) :=
  rfl

/-- At percent 100 the set-percent is the max itself. -/
theorem setPercent_100 (m : Nat) : setPercent m 100 = m := by
  unfold setPercent
  have e : (m : Rat) * 100 / 100 = (m : Rat) := by ring
  rw [e]
  exact truncRatToNat_natCast m

/-- At percents up to 100 the set-percent never
exceeds the max. -/
theorem setPercent_le (m : Nat) {p : Rat} (h : p ≤ 100) :
    setPercent m p ≤ m := by
  unfold setPercent
  by_cases hp : 0 ≤ (m : Rat) * p / 100
  · have hle : (truncRatToNat ((m : Rat) * p / 100) : Rat)
        ≤ (m : Rat) := by
      refine le_trans (truncRatToNat_cast_le hp) ?_
      have hm : (0 : Rat) ≤ (m : Rat) := by positivity
      have := mul_le_mul_of_nonneg_left h hm
      rw [div_le_iff₀ (by norm_num : (0 : Rat) < 100)]
      linarith
    exact_mod_cast hle
  · have hz : truncRatToNat ((m : Rat) * p / 100) = 0 :=
      truncRatToNat_of_nonpos (by linarith)
    rw [hz]
    exact Nat.zero_le m

/-- Spawn power type: any CLS mana keeps mana.
U-DRV-3: the C++ power-type oracle is unread; this
Rust rule is pinned alone. -/
theorem spawnPowerType_of_mana {cm : Nat} (h : 0 < cm)
    (c : Nat) : spawnPowerType cm c = 0 := by
  unfold spawnPowerType
  rw [ite_eq_left h]

/-- Power-type pins: mana row to 0, rogue (class 4)
to energy 3, everything else to rage 1. -/
theorem spawnPowerType_pins :
    spawnPowerType 10 1 = 0 ∧ spawnPowerType 0 4 = 3 ∧
      spawnPowerType 0 1 = 1 ∧ spawnPowerType 0 0 = 1 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Spawn and create health floor at 1. -/
theorem spawnCreateHealth_ge_one (a b c : Rat) :
    1 ≤ spawnMaxHealth a b c ∧ 1 ≤ createHealth a b :=
  ⟨le_max_right _ _, le_max_right _ _⟩

/-- Rounding at the spawn point: products round half
away from zero (101 * 1/2 = 50.5 spawns 51), and a zero
product still floors to 1. -/
theorem spawnMaxHealth_pins :
    spawnMaxHealth 1 100 1 = 100 ∧
      spawnMaxHealth (1 / 2) 101 1 = 51 ∧
        spawnMaxHealth 0 100 5 = 1 ∧
          createHealth 1 80 = 80 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Spawn mana has NO floor: zero CLS mana spawns
zero max mana at any multiplier. -/
theorem spawnMaxMana_zero (m : Rat) :
    spawnMaxMana 0 m = 0 := by
  unfold spawnMaxMana
  rw [zero_mul]
  exact roundRatToNat_of_nonpos le_rfl

/-- Rounding error at spawn mana is at most one half
(the round-at-create characterization). -/
theorem spawnMaxMana_error_le {cm m : Rat} (hcm : 0 ≤ cm)
    (hm : 0 ≤ m) :
    |(spawnMaxMana cm m : Rat) - cm * m| ≤ 1 / 2 := by
  change |(roundRatToNat (cm * m) : Rat) - cm * m| ≤ 1 / 2
  have h := roundRatToNat_bounds (mul_nonneg hcm hm)
  rw [abs_sub_le_iff]
  constructor <;> linarith [h.1, h.2]

/-- Spawn current at percent 100 is the full max. -/
theorem spawnCurrent_100 (m : Nat) :
    spawnCurrent m 100 = m := by
  unfold spawnCurrent
  rw [ite_eq_left rfl]

/-- Spawn current never exceeds the max at percents
up to 100. -/
theorem spawnCurrent_le (m : Nat) {p : Rat} (h : p ≤ 100) :
    spawnCurrent m p ≤ m := by
  unfold spawnCurrent
  split_ifs with hp
  · exact le_rfl
  · exact setPercent_le m h

/-- Spawn current pin at half health. -/
theorem spawnCurrent_pin : spawnCurrent 200 50 = 100 := by
  drv_eval

/-- Melee average damage is the triple product. -/
theorem damageAverage_eq (a b c : Rat) :
    damageAverage a b c = a * b * c := rfl

/-- Weapon range components around the average. -/
theorem weaponRange_components (avg var : Rat) :
    (weaponRange avg var).1 = avg - avg * var ∧
      (weaponRange avg var).2 = avg + avg * var :=
  ⟨rfl, rfl⟩

/-- The range is symmetric about the average: the
ends average back to it, and the width is twice the
variance term. -/
theorem weaponRange_symmetric (avg var : Rat) :
    (weaponRange avg var).1 + (weaponRange avg var).2
        = 2 * avg ∧
      (weaponRange avg var).2 - (weaponRange avg var).1
        = 2 * (avg * var) := by
  have c := weaponRange_components avg var
  rw [c.1, c.2]
  exact ⟨by ring, by ring⟩

/-- The offhand range is the main range halved at
both ends. -/
theorem offhandRange_eq_half (avg var : Rat) :
    offhandRange avg var
      = ((weaponRange avg var).1 / 2,
        (weaponRange avg var).2 / 2) := rfl

/-- Create armor is the exact product (truncation
waits for the naked projection). -/
theorem createArmor_eq (a m : Rat) :
    createArmor a m = a * m := rfl

/-- The naked spawn projection truncates. -/
theorem nakedField_eq (create : Rat) :
    nakedField create = truncRatToInt create := rfl

/-- Creature resistance at spawn: holy (school 1)
forced to `0`, every other school truncates the
template value. -/
theorem creatureResistanceField_eq (school : Nat)
    (t : Rat) :
    creatureResistanceField school t
      = if school = 1 then 0
        else truncRatToInt t := rfl

/-- EXC-DRV-25 closure (CLOSED by JEF-490): the Rust
field equals the C++ contrast on every school and
input — holy forced 0, off-holy truncated
passthrough. -/
theorem excDrv25_closure (school : Nat) (t : Rat) :
    creatureResistanceField school t
      = excDrv25CppResistanceField school t := rfl

/-- EXC-DRV-25 fix pin (CLOSED by JEF-490): the U-DRV-4
witness (template holy -100) forces field 0, as does
template holy 25.5; off holy the template still
truncates through. -/
theorem excDrv25_holy_pin :
    creatureResistanceField 1 (-100) = 0 ∧
      creatureResistanceField 1 (51 / 2) = 0 ∧
        creatureResistanceField 2 (51 / 2) = 25 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- Pet re-init resistance: holy (school 1) forced
to `0`, every other school truncates the template
value. -/
theorem petResistanceField_eq (school : Nat)
    (t : Rat) :
    petResistanceField school t
      = if school = 1 then 0
        else truncRatToInt t := rfl

/-- EXC-DRV-25 pet-path closure (CLOSED by JEF-453):
the pet re-init field equals the C++ contrast on
every school and input — holy forced 0, off-holy
truncated passthrough. -/
theorem excDrv25_pet_closure (school : Nat) (t : Rat) :
    petResistanceField school t
      = excDrv25CppResistanceField school t := rfl

/-- EXC-DRV-25 pet-path fix pin (CLOSED by JEF-453):
template holy -100 forces field 0, as does template
holy 25.5; fire and frost still truncate through. -/
theorem excDrv25_pet_holy_pin :
    petResistanceField 1 (-100) = 0 ∧
      petResistanceField 1 (51 / 2) = 0 ∧
        petResistanceField 2 (51 / 2) = 25 ∧
          petResistanceField 4 (101 / 2) = 50 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- EXC-DRV-8 CLOSED by JEF-453: the non-pet spawn
AP field stays the CLS value verbatim (C++ takes the
base from the CLS row too); pets moved to
`petAttackPowerField`. -/
theorem clsAttackPowerField_eq (v : Int) :
    clsAttackPowerField v = v := rfl

/-- P-DRV-20 pet AP, entry-416 arm: the imp takes
`str - 10`. -/
theorem petAttackPowerField_imp (s : Int) :
    petAttackPowerField 416 s = s - 10 := rfl

/-- P-DRV-20 pet AP, general arm: any other entry
takes `2 * str - 20`. -/
theorem petAttackPowerField_other {entry : Nat} (s : Int)
    (h : entry ≠ 416) :
    petAttackPowerField entry s = 2 * s - 20 := by
  unfold petAttackPowerField
  simp [h]

/-- EXC-DRV-8 fix pins (CLOSED by JEF-453): STR 100
takes 180, except entry 416 which takes 90; the
default-CLS STR 20 takes 20 off-416 (the vacuous leg)
and 10 on-416. -/
theorem excDrv8_pet_ap_pins :
    petAttackPowerField 15001 100 = 180 ∧
      petAttackPowerField 416 100 = 90 ∧
        petAttackPowerField 15001 20 = 20 ∧
          petAttackPowerField 416 20 = 10 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-! ## P-DRV-20/21: creature refresh and the 30% rule -/

/-- P-DRV-20 stat-delta equation: current-table minus
create-table at the same class and level. -/
theorem creatureApStatDelta_eq (c L s a s0 a0 : Rat) :
    creatureApStatDelta c L s a s0 a0
      = attackPowerFromStats c L s a false 0 0
        - attackPowerFromStats c L s0 a0 false 0 0 := rfl

/-- EXC-DRV-9 fix pins (CLOSED by JEF-453): warrior +40
STR takes +80 (the adopted probe); warrior -10 STR
from create 20 takes -20 (the negative leg); the
split sends +80 to `(80, 0)` and -20 to `(0, -20)`;
class 0 takes 0 (the table default, both stacks). -/
theorem excDrv9_fix_pins :
    creatureApStatDelta 1 60 140 50 100 50 = 80 ∧
      creatureApStatDelta 1 60 10 50 20 50 = -20 ∧
        creatureApDeltaHalves 80 = (80, 0) ∧
          creatureApDeltaHalves (-20) = (0, -20) ∧
            creatureApStatDelta 0 60 140 50 100 50
              = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- The split halves always sum back to the delta. -/
theorem excDrv9_halves_sum (d : Rat) :
    (creatureApDeltaHalves d).1
      + (creatureApDeltaHalves d).2 = d := by
  unfold creatureApDeltaHalves
  split_ifs with h <;> simp

/-- The split keeps the sign discipline: pos never
negative, neg never positive. -/
theorem excDrv9_halves_sign (d : Rat) :
    0 ≤ (creatureApDeltaHalves d).1
      ∧ (creatureApDeltaHalves d).2 ≤ 0 := by
  unfold creatureApDeltaHalves
  split_ifs with h <;> simp <;> linarith

/-- Refreshed creature stats compose with item base 0
and truncate (the creature half of P-DRV-2 at its
truncation point). -/
theorem creatureStatField_eq (create : Rat) (g : StatModGroup) :
    creatureStatField create g
      = truncRatToInt (totalStatValue create 0 g) := rfl

/-- At the identity group the refreshed field is the
truncated create value (refresh over spawn bases is a
no-op until auras move the registers). -/
theorem creatureStatField_default (create : Rat) :
    creatureStatField create statModGroupDefault
      = truncRatToInt create := by
  change truncRatToInt (totalStatValue create 0
      statModGroupDefault) = truncRatToInt create
  rw [totalStatValue_default, add_zero]

/-- P-DRV-20 floor: refreshed creature max health is
at least 1 on every input. -/
theorem creatureMaxHealth_ge_one (sm tv tp sf cs : Rat) :
    1 ≤ creatureMaxHealth sm tv tp sf cs := by
  change 1 ≤ (if (sm + tv + (sf - cs) * 10) * tp < 1 then 1
      else truncRatToNat ((sm + tv + (sf - cs) * 10) * tp))
  split_ifs with h
  · exact le_rfl
  · have h1 : (0 : Rat) ≤ (sm + tv + (sf - cs) * 10) * tp := by
      linarith
    have h2 := lt_truncRatToNat_add_one h1
    by_contra hc
    have hz : truncRatToNat ((sm + tv + (sf - cs) * 10) * tp)
        = 0 := by omega
    rw [hz] at h2
    norm_num at h2
    linarith

/-- On the live arm the refreshed max health is the
truncation of the scaled sum with the ten-per-point
stamina delta. -/
theorem creatureMaxHealth_eq_of_ge {sm tv tp sf cs : Rat}
    (h : 1 ≤ (sm + tv + (sf - cs) * 10) * tp) :
    creatureMaxHealth sm tv tp sf cs
      = truncRatToNat ((sm + tv + (sf - cs) * 10) * tp) := by
  change (if (sm + tv + (sf - cs) * 10) * tp < 1 then 1
      else truncRatToNat ((sm + tv + (sf - cs) * 10) * tp))
    = truncRatToNat ((sm + tv + (sf - cs) * 10) * tp)
  rw [ite_eq_right (by linarith : ¬ (sm + tv + (sf - cs)
    * 10) * tp < 1)]

/-- Refreshed-health pins: the stamina delta counts
ten per point (40→50 adds 100), and at the create
stamina the delta vanishes. -/
theorem creatureMaxHealth_pins :
    creatureMaxHealth 1000 0 1 50 40 = 1100 ∧
      creatureMaxHealth 1000 50 1 40 40 = 1050 ∧
        creatureMaxHealth 0 0 0 0 0 = 1 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-20 mana clamp: a negative refreshed value
writes 0 — clamped, not floored at 1 like health. -/
theorem creatureMaxMana_of_neg {sm tv tp sf cs : Rat}
    (h : (sm + tv + (sf - cs) * 15) * tp < 0) :
    creatureMaxMana sm tv tp sf cs = 0 := by
  change (if (sm + tv + (sf - cs) * 15) * tp < 0 then 0
      else truncRatToNat ((sm + tv + (sf - cs) * 15) * tp))
    = 0
  rw [ite_eq_left h]

/-- On the live arm refreshed max mana truncates the
scaled sum with the fifteen-per-point intellect delta. -/
theorem creatureMaxMana_eq_of_nonneg {sm tv tp sf cs : Rat}
    (h : 0 ≤ (sm + tv + (sf - cs) * 15) * tp) :
    creatureMaxMana sm tv tp sf cs
      = truncRatToNat ((sm + tv + (sf - cs) * 15) * tp) := by
  change (if (sm + tv + (sf - cs) * 15) * tp < 0 then 0
      else truncRatToNat ((sm + tv + (sf - cs) * 15) * tp))
    = truncRatToNat ((sm + tv + (sf - cs) * 15) * tp)
  rw [ite_eq_right (by linarith : ¬ (sm + tv + (sf - cs)
    * 15) * tp < 0)]

/-- Refreshed-mana pins: the fifteen-per-point delta,
and the zero clamp where health would floor at 1. -/
theorem creatureMaxMana_pins :
    creatureMaxMana 500 0 1 60 40 = 800 ∧
      creatureMaxMana 0 (-50) 1 0 0 = 0 ∧
        creatureMaxMana 500 0 1 40 40 = 500 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- EXC-DRV-7 CLOSED by JEF-453: the refreshed
creature/pet armor is create armor plus the full
agility field at the pet-gate multiplier — 1x, 2x
for hunter pets. -/
theorem creatureArmorField_eq (create agility : Rat)
    (isHunterPet : Bool) :
    creatureArmorField create agility isHunterPet
      = truncRatToInt
        (create + agility * if isHunterPet then 2 else 1) := rfl

/-- The spawn-to-refresh armor chain: CLS armor times
multiplier at spawn (150 from 100 * 3/2), plus the
create-agility term at the 1x arm — the spawn
projection and the refresh agree, so a refresh at
unchanged agility is a no-op on armor. -/
theorem creatureArmorField_spawn_pin :
    creatureArmorField (createArmor 100 (3 / 2)) 20 false = 170 := by
  drv_eval

/-- EXC-DRV-7 fix pin (CLOSED by JEF-453): +50 agility
on a creature moves armor +50 (the adopted-probe
values: 20 create + 70 field at the 1x arm). -/
theorem excDrv7_creature_follows_agility :
    creatureArmorField 20 70 false = 90 := by
  drv_eval

/-- EXC-DRV-7 hunter pin (CLOSED by JEF-453): +50
agility on a hunter pet moves armor +100 (20 create +
70 field at the 2x arm). -/
theorem excDrv7_hunter_pet_doubles :
    creatureArmorField 20 70 true = 160 := by
  drv_eval

/-- EXC-DRV-9 (modeled Rust side pinned, not closed):
AP after a stat refresh is the spawn CLS value
verbatim — no stat-delta input reaches it. -/
theorem creatureApAfterRefresh_eq (ap : Int) :
    creatureApAfterRefresh ap = ap := rfl

/-- Current AP for the 30% rule is the floored
multiplier-scaled total (EXC-DRV-21 CLOSED). -/
theorem creatureApNow_eq (b p n m : Rat) :
    creatureApNow b p n m
      = (if b + p + n < 0 then 0
        else (b + p + n) * (1 + m)) := rfl

/-- The C++ contrast, unfolded: floor the
sum at 0, then scale by `1 + mult`. -/
theorem excDrv21CppApNow_unfold (b p n m : Rat) :
    excDrv21CppApNow b p n m
      = (if b + p + n < 0 then 0
        else (b + p + n) * (1 + m)) := rfl

/-- EXC-DRV-21 closure (CLOSED by JEF-453): the applied
total IS the C++ contrast, argument for argument. -/
theorem creatureApNow_eq_contrast (b p n m : Rat) :
    creatureApNow b p n m = excDrv21CppApNow b p n m := rfl

/-- EXC-DRV-21 fix pins (CLOSED by JEF-453): multiplier
0 leaves 120 alone, multiplier 1/10 scales it to 132,
and a negative sum floors at 0 whatever the mult. -/
theorem excDrv21_fix_pins :
    creatureApNow 100 20 0 0 = 120 ∧
      creatureApNow 100 20 0 (1 / 10) = 132 ∧
        creatureApNow 100 (-150) 0 (1 / 10) = 0 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-21: a non-positive base takes factor 1 (no
scaling), whatever the current AP. -/
theorem creatureApFactor_of_nonpos {base now : Rat}
    (h : base ≤ 0) : creatureApFactor base now = 1 := by
  unfold creatureApFactor
  rw [ite_eq_right (by linarith : ¬ (0 : Rat) < base)]

/-- P-DRV-21 live arm: `7/10 + 3/10 * (now/base)`.
EXC-DRV-20 CLOSED by JEF-453: the BASE range takes this
factor times `disarmMult` below.
EXC-DRV-29 CLOSED by JEF-453: pet happiness multiplies
the written ranges after this factor
(`petHappinessMult`). -/
theorem creatureApFactor_of_pos {base now : Rat}
    (h : 0 < base) :
    creatureApFactor base now
      = 7 / 10 + 3 / 10 * (now / base) := by
  unfold creatureApFactor
  rw [ite_eq_left h]

/-- At current AP equal to the base, the factor is
exactly 1: the 30% rule is anchored at the spawn AP. -/
theorem creatureApFactor_at_base {base : Rat} (h : 0 < base) :
    creatureApFactor base base = 1 := by
  rw [creatureApFactor_of_pos h, div_self (ne_of_gt h)]
  norm_num

/-- At zero current AP 70% of the range remains; at
double AP the factor is 13/10. -/
theorem creatureApFactor_scale_pins {base : Rat}
    (h : 0 < base) :
    creatureApFactor base 0 = 7 / 10 ∧
      creatureApFactor base (2 * base) = 13 / 10 := by
  refine ⟨?_, ?_⟩
  · rw [creatureApFactor_of_pos h]
    norm_num
  · rw [creatureApFactor_of_pos h]
    have e : (2 * base) / base = 2 := by
      rw [mul_div_assoc, div_self (ne_of_gt h), mul_one]
    rw [e]
    norm_num

/-- The factor is monotone in current AP at a positive
base (the 3/10 slope). -/
theorem creatureApFactor_mono_now {base : Rat}
    (h : 0 < base) {n1 n2 : Rat} (hn : n1 ≤ n2) :
    creatureApFactor base n1 ≤ creatureApFactor base n2 := by
  rw [creatureApFactor_of_pos h, creatureApFactor_of_pos h]
  have hd : n1 / base ≤ n2 / base :=
    div_le_div_of_nonneg_right hn (le_of_lt h)
  linarith

/-- Range scaling moves both ends by the factor, and
factor 1 is the identity. -/
theorem scaledRange_components (r : Rat × Rat) (f : Rat) :
    (scaledRange r f).1 = r.1 * f ∧
      (scaledRange r f).2 = r.2 * f := ⟨rfl, rfl⟩

/-- Factor 1 leaves the range unchanged. -/
theorem scaledRange_one (r : Rat × Rat) :
    scaledRange r 1 = r := by
  obtain ⟨a, b⟩ := r
  change (a * 1, b * 1) = (a, b)
  simp

/-- The scaled gap is the gap times the factor. -/
theorem scaledRange_gap (r : Rat × Rat) (f : Rat) :
    (scaledRange r f).2 - (scaledRange r f).1
      = (r.2 - r.1) * f := by
  obtain ⟨a, b⟩ := r
  change b * f - a * f = (b - a) * f
  ring

/-- Fallback ranges without a creature record: main
and ranged (1, 2), offhand halved. -/
theorem fallbackRanges_pin :
    fallbackRanges = ((1, 2), (1 / 2, 1), (1, 2)) := rfl

/-- P-DRV-21 pet happiness: non-hunter pets always take
x1, whatever the happiness value. -/
theorem petHappinessMult_nonhunter (h : Nat) :
    petHappinessMult false h = 1 := rfl

/-- P-DRV-21 pet happiness HAPPY arm: at or above
666000 the hunter pet takes x5/4. -/
theorem petHappinessMult_happy {h : Nat} (hh : 666000 ≤ h) :
    petHappinessMult true h = 5 / 4 := by
  unfold petHappinessMult
  simp [hh]

/-- P-DRV-21 pet happiness UNHAPPY arm: below 333000
the hunter pet takes x3/4. -/
theorem petHappinessMult_unhappy {h : Nat} (hh : h < 333000) :
    petHappinessMult true h = 3 / 4 := by
  unfold petHappinessMult
  have hge : ¬ 666000 ≤ h := by omega
  simp [hge, hh]

/-- P-DRV-21 pet happiness CONTENT arm: between the
levels the hunter pet takes x1. -/
theorem petHappinessMult_content {h : Nat} (lo : 333000 ≤ h)
    (hi : h < 666000) :
    petHappinessMult true h = 1 := by
  unfold petHappinessMult
  have hge : ¬ 666000 ≤ h := by omega
  have hlo : ¬ h < 333000 := by omega
  simp [hge, hlo]

/-- EXC-DRV-29 fix pins (CLOSED by JEF-453): the
threshold edges — 666000 takes x5/4, 665999 x1,
333000 x1, 332999 x3/4 — and the non-hunter x1. -/
theorem excDrv29_threshold_pins :
    petHappinessMult true 666000 = 5 / 4 ∧
      petHappinessMult true 665999 = 1 ∧
        petHappinessMult true 333000 = 1 ∧
          petHappinessMult true 332999 = 3 / 4 ∧
            petHappinessMult false 700000 = 1 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-21 disarm cut: a weaponed disarmed creature
takes x2/5 on the BASE range. -/
theorem disarmMult_cut : disarmMult true true = 2 / 5 := rfl

/-- P-DRV-21 disarm clean arm: a weaponed creature that
is NOT disarmed takes x1. -/
theorem disarmMult_armed_clean : disarmMult true false = 1 := rfl

/-- P-DRV-21 disarm unarmed control: with no virtual
weapon the flag changes nothing — x1 either way. -/
theorem disarmMult_unarmed_control (d : Bool) :
    disarmMult false d = 1 := by
  cases d <;> rfl

/-- EXC-DRV-20 fix pins (CLOSED by JEF-453): the full
truth table — the cut lands only when weaponed AND
disarmed. -/
theorem excDrv20_disarm_pins :
    disarmMult true true = 2 / 5 ∧
      disarmMult true false = 1 ∧
        disarmMult false true = 1 ∧
          disarmMult false false = 1 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-16 creature block: integer-halved level
plus the truncated strength twentieth. -/
theorem creatureBlockValue_eq (lvl : Nat) (str : Rat) :
    creatureBlockValue lvl str
      = lvl / 2 + truncRatToNat (str / 20) := rfl

/-- Creature block pins: level 60/strength 200 gives
40, and an odd level halves by integer division
(61 gives 30, not 30.5 — the rounding point here is
Nat division). -/
theorem creatureBlockValue_pins :
    creatureBlockValue 60 200 = 40 ∧
      creatureBlockValue 61 0 = 30 ∧
        creatureBlockValue 0 0 = 0 ∧
          creatureBlockValue 1 19 = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Creature block is at least the halved level, and
monotone in both level and strength. -/
theorem creatureBlockValue_bounds_mono {l1 l2 : Nat}
    (hl : l1 ≤ l2) {s1 s2 : Rat} (hs : s1 ≤ s2) (str : Rat) :
    l1 / 2 ≤ creatureBlockValue l1 str ∧
      creatureBlockValue l1 str ≤ creatureBlockValue l2 str ∧
        creatureBlockValue l1 s1
          ≤ creatureBlockValue l1 s2 := by
  refine ⟨Nat.le_add_right _ _, ?_, ?_⟩
  · exact Nat.add_le_add_right (Nat.div_le_div_right hl) _
  · exact Nat.add_le_add_left
      (truncRatToNat_mono
        (div_le_div_of_nonneg_right hs (by norm_num))) _

/-- DRV-14-finding remainder, landed in the DRV-15 fix:
the creature arm reads a raw-int-planted strength word
true (level 60, strength 100 -> 30 + 5). The Lean arm
already took the extracted strength; the fix moved the
Rust `unit_stat_f32` read to it (`GetStat`, u32->float,
`ai.rs:2767-2773`). -/
theorem creatureBlockValue_read_fix_pin :
    creatureBlockValue 60 100 = 35 := by
  drv_eval

/-! ## P-DRV-22: the armor fraction and its cap -/

/-- The armor curve shape: `t/(1+t)` is non-negative
on non-negative `t`. -/
theorem tmpFraction_nonneg {t : Rat} (h : 0 ≤ t) :
    0 ≤ t / (1 + t) :=
  div_nonneg h (by linarith)

/-- The armor curve never reaches 1: `t/(1+t) < 1` for
every finite non-negative `t` (the 3/4 clamp is a cap
on a curve already below 1, not a rescue from above). -/
theorem tmpFraction_lt_one {t : Rat} (h : 0 ≤ t) :
    t / (1 + t) < 1 := by
  rw [div_lt_one (by linarith : (0 : Rat) < 1 + t)]
  linarith

/-- The armor curve is monotone in `t`. -/
theorem tmpFraction_mono {s t : Rat} (hs : 0 ≤ s)
    (h : s ≤ t) : s / (1 + s) ≤ t / (1 + t) := by
  have h1s : (0 : Rat) < 1 + s := by linarith
  have h1t : (0 : Rat) < 1 + t := by linarith
  have es : s / (1 + s) = 1 - 1 / (1 + s) := by
    rw [eq_sub_iff_add_eq, ← add_div,
      show s + 1 = 1 + s by ring, div_self (ne_of_gt h1s)]
  have et : t / (1 + t) = 1 - 1 / (1 + t) := by
    rw [eq_sub_iff_add_eq, ← add_div,
      show t + 1 = 1 + t by ring, div_self (ne_of_gt h1t)]
  rw [es, et]
  have hdiv := one_div_le_one_div_of_le h1s
    (by linarith : (1 : Rat) + s ≤ 1 + t)
  linarith

/-- The curve hits 3/4 exactly at `t = 3` — the
algebraic heart of `armorForCap`. -/
theorem tmpFraction_eq_cap_iff {t : Rat} (h : 0 ≤ t) :
    t / (1 + t) = 3 / 4 ↔ t = 3 := by
  rw [div_eq_iff (by linarith : (1 : Rat) + t ≠ 0)]
  constructor <;> intro he <;> linarith

/-- The curve is at or past 3/4 exactly from `t = 3`
on. -/
theorem tmpFraction_ge_cap_iff {t : Rat} (h : 0 ≤ t) :
    3 / 4 ≤ t / (1 + t) ↔ 3 ≤ t := by
  rw [le_div_iff₀ (by linarith : (0 : Rat) < 1 + t)]
  constructor <;> intro he <;> linarith

/-- The level denominator `8.5*L + 40` is at least 40,
hence positive at every attacker level. -/
theorem armorDenominator_pos (lvl : Nat) :
    (0 : Rat) < (17 / 2) * (lvl : Rat) + 40 := by
  have h : (0 : Rat) ≤ (lvl : Rat) := by positivity
  linarith

/-- The tmp value inside the armor fraction is
non-negative (armor is floored at 0 first). -/
theorem armorTmp_nonneg (armor : Int) (lvl : Nat) :
    0 ≤ (1 / 10 : Rat) * max (armor : Rat) 0
      / ((17 / 2) * (lvl : Rat) + 40) :=
  div_nonneg (mul_nonneg (by norm_num) (le_max_right _ _))
    (le_of_lt (armorDenominator_pos lvl))

/-- The raw fraction, unfolded to curve-of-tmp form. -/
theorem armorFractionRaw_eq (armor : Int) (lvl : Nat) :
    armorFractionRaw armor lvl
      = ((1 / 10 : Rat) * max (armor : Rat) 0
          / ((17 / 2) * (lvl : Rat) + 40))
        / (1 + (1 / 10 : Rat) * max (armor : Rat) 0
          / ((17 / 2) * (lvl : Rat) + 40)) := rfl

/-- The raw (pre-clamp) armor fraction lies in
[0, 1). -/
theorem armorFractionRaw_bounds (armor : Int) (lvl : Nat) :
    0 ≤ armorFractionRaw armor lvl ∧
      armorFractionRaw armor lvl < 1 := by
  rw [armorFractionRaw_eq]
  exact ⟨tmpFraction_nonneg (armorTmp_nonneg armor lvl),
    tmpFraction_lt_one (armorTmp_nonneg armor lvl)⟩

/-- More armor never lowers the raw fraction. -/
theorem armorFractionRaw_mono_armor {a1 a2 : Int}
    (h : a1 ≤ a2) (lvl : Nat) :
    armorFractionRaw a1 lvl ≤ armorFractionRaw a2 lvl := by
  rw [armorFractionRaw_eq, armorFractionRaw_eq]
  apply tmpFraction_mono (armorTmp_nonneg a1 lvl)
  apply div_le_div_of_nonneg_right _
    (le_of_lt (armorDenominator_pos lvl))
  apply mul_le_mul_of_nonneg_left _ (by norm_num : (0 : Rat)
    ≤ 1 / 10)
  exact max_le_max (by exact_mod_cast h) le_rfl

/-- A higher attacker level never raises the raw
fraction (the denominator grows with level). -/
theorem armorFractionRaw_antitone_level (armor : Int)
    {l1 l2 : Nat} (h : l1 ≤ l2) :
    armorFractionRaw armor l2
      ≤ armorFractionRaw armor l1 := by
  rw [armorFractionRaw_eq, armorFractionRaw_eq]
  apply tmpFraction_mono (armorTmp_nonneg armor l2)
  have hl : (l1 : Rat) ≤ (l2 : Rat) := by exact_mod_cast h
  apply div_le_div_of_nonneg_left
    (mul_nonneg (by norm_num) (le_max_right _ _))
    (armorDenominator_pos l1)
  linarith

/-- Non-positive armor gives the zero fraction (the
floor at 0 inside the formula). -/
theorem armorFractionRaw_of_nonpos {armor : Int}
    (h : armor ≤ 0) (lvl : Nat) :
    armorFractionRaw armor lvl = 0 := by
  rw [armorFractionRaw_eq]
  have h0 : max (armor : Rat) 0 = 0 :=
    max_eq_right (by exact_mod_cast h)
  rw [h0]
  norm_num

/-- Positive armor gives a positive fraction. -/
theorem armorFractionRaw_pos {armor : Int} (h : 0 < armor)
    (lvl : Nat) : 0 < armorFractionRaw armor lvl := by
  rw [armorFractionRaw_eq]
  apply div_pos _ (by linarith [armorTmp_nonneg armor lvl])
  apply div_pos _ (armorDenominator_pos lvl)
  apply mul_pos (by norm_num)
  rw [max_eq_left (by exact_mod_cast le_of_lt h :
    (0 : Rat) ≤ (armor : Rat))]
  exact_mod_cast h

/-- The raw fraction is zero exactly at non-positive
armor. -/
theorem armorFractionRaw_eq_zero_iff (armor : Int)
    (lvl : Nat) :
    armorFractionRaw armor lvl = 0 ↔ armor ≤ 0 := by
  constructor
  · intro hz
    by_contra hc
    have hpos : 0 < armor := by omega
    have := armorFractionRaw_pos hpos lvl
    linarith
  · exact armorFractionRaw_of_nonpos (lvl := lvl)

/-- P-DRV-22/27 cap: the clamped fraction always lies
in [0, 3/4]. -/
theorem armorFraction_bounds (armor : Int) (lvl : Nat) :
    0 ≤ armorFraction armor lvl ∧
      armorFraction armor lvl ≤ 3 / 4 := by
  unfold armorFraction
  exact clampRat_bounds (by norm_num)

/-- The clamped fraction inherits armor monotonicity
and level antitonicity through the clamp. -/
theorem armorFraction_mono (armor1 : Int)
    {a2 : Int} {l1 l2 : Nat} (ha : armor1 ≤ a2)
    (hl : l1 ≤ l2) :
    armorFraction armor1 l2 ≤ armorFraction a2 l1 := by
  unfold armorFraction
  apply clampRat_mono
  exact le_trans (armorFractionRaw_antitone_level armor1 hl)
    (armorFractionRaw_mono_armor ha l1)

/-- Fraction pins: no armor, the half point at
tmp = 1 (armor 5500 vs level 60), the cap point, and
constancy past the cap. -/
theorem armorFraction_pins :
    armorFraction 0 60 = 0 ∧
      armorFraction (-100) 60 = 0 ∧
        armorFraction 5500 60 = 1 / 2 ∧
          armorFraction 16500 60 = 3 / 4 ∧
            armorFraction 99999 60 = 3 / 4 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-27 cap inventory, centerpiece: at level 60
the cap needs exactly 16500 armor, and in general the
clamped fraction equals the cap 3/4 exactly when the
armor reaches `armorForCap L = 255*L + 1200`. -/
theorem armorFraction_eq_cap_iff (A L : Nat) :
    armorFraction (A : Int) L = 3 / 4
      ↔ armorForCap L ≤ A := by
  have hraw0 := (armorFractionRaw_bounds (A : Int) L).1
  have hmax : max ((A : Int) : Rat) 0 = (A : Rat) := by
    rw [Int.cast_natCast]
    exact max_eq_left (by positivity)
  have htmp : (0 : Rat) ≤ (1 / 10) * (A : Rat)
      / ((17 / 2) * (L : Rat) + 40) := by
    rw [← hmax]
    exact armorTmp_nonneg (A : Int) L
  have hcap : armorFraction (A : Int) L = 3 / 4
      ↔ 3 / 4 ≤ armorFractionRaw (A : Int) L := by
    unfold armorFraction clampRat
    rw [max_eq_left hraw0]
    constructor
    · intro he
      have := min_le_left (armorFractionRaw (A : Int) L)
        (3 / 4 : Rat)
      linarith
    · intro he
      exact min_eq_right he
  rw [hcap, armorFractionRaw_eq, hmax,
    tmpFraction_ge_cap_iff htmp,
    le_div_iff₀ (armorDenominator_pos L)]
  constructor
  · intro he
    have he2 : (255 : Rat) * (L : Rat) + 1200 ≤ (A : Rat) := by
      linarith
    have hcast : ((armorForCap L : Nat) : Rat)
        = 255 * (L : Rat) + 1200 := by
      unfold armorForCap
      push_cast
      ring
    rw [← hcast] at he2
    exact_mod_cast he2
  · intro he
    have hcast : ((armorForCap L : Nat) : Rat)
        = 255 * (L : Rat) + 1200 := by
      unfold armorForCap
      push_cast
      ring
    have he2 : (255 : Rat) * (L : Rat) + 1200 ≤ (A : Rat) := by
      rw [← hcast]
      exact_mod_cast he
    linarith

/-- At exactly `armorForCap` the RAW fraction is
already 3/4 (tmp = 3 there), so the cap point is where
the curve itself reaches the clamp. -/
theorem armorFractionRaw_at_cap (L : Nat) :
    armorFractionRaw (armorForCap L : Int) L = 3 / 4 := by
  have hD : ((17 / 2 : Rat) * (L : Rat) + 40) ≠ 0 :=
    ne_of_gt (armorDenominator_pos L)
  have hmax : max (((armorForCap L : Int)) : Rat) 0
      = ((armorForCap L : Nat) : Rat) := by
    rw [Int.cast_natCast]
    exact max_eq_left (by positivity)
  have ht : (1 / 10 : Rat) * ((armorForCap L : Nat) : Rat)
      / ((17 / 2) * (L : Rat) + 40) = 3 := by
    rw [div_eq_iff hD]
    unfold armorForCap
    push_cast
    ring
  rw [armorFractionRaw_eq, hmax, ht]
  norm_num

/-- The cap value and its level-60 instance. -/
theorem armorForCap_pins :
    armorForCap 60 = 16500 ∧ armorForCap 0 = 1200 ∧
      armorForCap 1 = 1455 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-22 damage as a max: the min-1 test is
exactly `max reduced 1`, at the effective armor
(`armor + pen`). -/
theorem armorReducedDamage_eq_max (d : Rat)
    (armor pen : Int) (lvl : Nat) :
    armorReducedDamage d armor pen lvl
      = max (d - d * armorFraction (armor + pen) lvl)
          1 := by
  change (if d - d * armorFraction (armor + pen) lvl > 1
      then d - d * armorFraction (armor + pen) lvl else 1)
    = max (d - d * armorFraction (armor + pen) lvl) 1
  split_ifs with h
  · exact (max_eq_left (le_of_lt h)).symm
  · exact (max_eq_right (by linarith)).symm

/-- Armor-reduced damage is at least 1, always (the
P-DRV-27 min-1 inventory entry). -/
theorem armorReducedDamage_ge_one (d : Rat)
    (armor pen : Int) (lvl : Nat) :
    1 ≤ armorReducedDamage d armor pen lvl := by
  rw [armorReducedDamage_eq_max]
  exact le_max_right _ _

/-- For non-negative damage the result lies between a
quarter of the damage (at the cap) and the damage
itself, lifted to at least the damage-or-1 envelope:
`d/4 ≤ result ≤ max d 1`. -/
theorem armorReducedDamage_bounds {d : Rat} (hd : 0 ≤ d)
    (armor pen : Int) (lvl : Nat) :
    d / 4 ≤ armorReducedDamage d armor pen lvl ∧
      armorReducedDamage d armor pen lvl ≤ max d 1 := by
  have hf := armorFraction_bounds (armor + pen) lvl
  have hred_lo :
      d / 4 ≤ d - d * armorFraction (armor + pen) lvl := by
    have hm : d * (1 / 4 : Rat)
        ≤ d * (1 - armorFraction (armor + pen) lvl) :=
      mul_le_mul_of_nonneg_left (by linarith [hf.2]) hd
    linarith
  have hred_hi :
      d - d * armorFraction (armor + pen) lvl ≤ d := by
    have hnn : 0 ≤ d * armorFraction (armor + pen) lvl :=
      mul_nonneg hd hf.1
    linarith
  rw [armorReducedDamage_eq_max]
  exact ⟨le_trans hred_lo (le_max_left _ _),
    max_le (le_trans hred_hi (le_max_left _ _))
      (le_max_right _ _)⟩

/-- Reduced damage is monotone in the incoming damage
and antitone in EFFECTIVE armor (for non-negative
damage). -/
theorem armorReducedDamage_mono_antitone {d1 d2 : Rat}
    (hd : d1 ≤ d2) (lvl : Nat) {a1 a2 p1 p2 : Int}
    (ha : a1 + p1 ≤ a2 + p2) (hd1 : 0 ≤ d1) :
    armorReducedDamage d1 a2 p2 lvl
      ≤ armorReducedDamage d2 a1 p1 lvl := by
  have hf1 := armorFraction_bounds (a1 + p1) lvl
  have hf2 := armorFraction_bounds (a2 + p2) lvl
  have hfm : armorFraction (a1 + p1) lvl
      ≤ armorFraction (a2 + p2) lvl :=
    armorFraction_mono _ ha le_rfl
  have hd2 : 0 ≤ d2 := le_trans hd1 hd
  have hred : d1 - d1 * armorFraction (a2 + p2) lvl
      ≤ d2 - d2 * armorFraction (a1 + p1) lvl := by
    have k1 : d1 * (1 - armorFraction (a2 + p2) lvl)
        ≤ d2 * (1 - armorFraction (a2 + p2) lvl) :=
      mul_le_mul_of_nonneg_right hd (by linarith [hf2.2])
    have k2 : d2 * (1 - armorFraction (a2 + p2) lvl)
        ≤ d2 * (1 - armorFraction (a1 + p1) lvl) :=
      mul_le_mul_of_nonneg_left (by linarith [hfm]) hd2
    linarith [k1, k2]
  rw [armorReducedDamage_eq_max, armorReducedDamage_eq_max]
  exact max_le_max hred le_rfl

/-- At non-positive EFFECTIVE armor the reduction is
the plain min-1 envelope of the damage. -/
theorem armorReducedDamage_of_nonpos_armor (d : Rat)
    {armor pen : Int} (h : armor + pen ≤ 0) (lvl : Nat) :
    armorReducedDamage d armor pen lvl = max d 1 := by
  have hf : armorFraction (armor + pen) lvl = 0 := by
    unfold armorFraction
    rw [armorFractionRaw_of_nonpos h]
    exact clampRat_of_mem le_rfl (by norm_num)
  rw [armorReducedDamage_eq_max, hf]
  simp

/-- At cap armor (pen `0`) the reduction is exactly
`max (d/4) 1` — the 75% cap as a damage statement. -/
theorem armorReducedDamage_at_cap (d : Rat) (L : Nat) :
    armorReducedDamage d (armorForCap L : Int) 0 L
      = max (d / 4) 1 := by
  have hcap : armorFraction
      ((armorForCap L : Int) + 0) L = 3 / 4 := by
    rw [add_zero]
    exact (armorFraction_eq_cap_iff (armorForCap L) L).mpr
      le_rfl
  rw [armorReducedDamage_eq_max, hcap]
  have e : d - d * (3 / 4 : Rat) = d / 4 := by ring
  rw [e]

/-- Reduced-damage pins at pen `0` (zero-pen identity:
the pre-fix values preserved): cap quarters 100 to
25, no armor passes damage through, sub-1 damage
floors to 1. -/
theorem armorReducedDamage_pins :
    armorReducedDamage 100 16500 0 60 = 25 ∧
      armorReducedDamage 50 0 0 60 = 50 ∧
        armorReducedDamage (1 / 2) 0 0 60 = 1 ∧
          armorReducedDamage 100 5500 0 60 = 50 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- EXC-DRV-1 (CLOSED): the kept contrast unfolds to
the sum-then-formula-at-`0` shape. -/
theorem excDrv1CppArmorReducedDamage_eq (d : Rat)
    (armor pen : Int) (lvl : Nat) :
    excDrv1CppArmorReducedDamage d armor pen lvl
      = armorReducedDamage d (armor + pen) 0 lvl := rfl

/-- EXC-DRV-1 closure: the penetration input equals
the kept C++ contrast — the fix implements the
sum-then-formula shape. -/
theorem excDrv1_closure (d : Rat) (armor pen : Int)
    (lvl : Nat) :
    armorReducedDamage d armor pen lvl
      = excDrv1CppArmorReducedDamage d armor pen lvl := by
  rw [excDrv1CppArmorReducedDamage_eq,
    armorReducedDamage_eq_max, armorReducedDamage_eq_max,
    add_zero]

/-- EXC-DRV-1 closure direction: a non-positive
penetration can only raise damage over the unpenetrated
value (less effective armor), never lower it. -/
theorem excDrv1_pen_ge_zero {d : Rat} (hd : 0 ≤ d)
    (armor pen : Int) (hpen : pen ≤ 0) (lvl : Nat) :
    armorReducedDamage d armor 0 lvl
      ≤ armorReducedDamage d armor pen lvl :=
  armorReducedDamage_mono_antitone le_rfl lvl
    (by omega) hd

/-- EXC-DRV-1 fix pin: penetrating away exactly cap
armor restores full damage (100) where the unpenetrated
value is 25 — both through the same definition. -/
theorem excDrv1_pin :
    armorReducedDamage 100 16500 (-16500) 60 = 100 ∧
      armorReducedDamage 100 16500 0 60 = 25 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- EXC-DRV-2 direction (contrast NOT applied, not
closed): the truncating C++ value never exceeds the
modeled Rust float value (compared at pen `0`). -/
theorem excDrv2_cpp_le_rust {d : Rat} (hd : 0 ≤ d)
    (armor : Int) (lvl : Nat) :
    (excDrv2CppArmorReducedU32 d armor lvl : Rat)
      ≤ armorReducedDamage d armor 0 lvl := by
  have hf := armorFraction_bounds armor lvl
  have hred : 0 ≤ d - d * armorFraction armor lvl := by
    have hm : d * (1 / 4 : Rat)
        ≤ d * (1 - armorFraction armor lvl) :=
      mul_le_mul_of_nonneg_left (by linarith [hf.2]) hd
    linarith [mul_nonneg hd (by norm_num : (0 : Rat) ≤ 1 / 4)]
  change ((if truncRatToNat (d - d * armorFraction armor lvl)
        > 1
      then truncRatToNat (d - d * armorFraction armor lvl)
      else 1 : Nat) : Rat)
    ≤ armorReducedDamage d armor 0 lvl
  split_ifs with h
  · rw [armorReducedDamage_eq_max, add_zero]
    exact le_trans (truncRatToNat_cast_le hred)
      (le_max_left _ _)
  · exact armorReducedDamage_ge_one d armor 0 lvl

/-- EXC-DRV-2 numeric divergence at the truncation
point: damage 3/2 with no armor stays 3/2 in the Rust
float pipeline, but the C++ u32 truncation makes it 1
(and 1 is not > 1, so the floor writes 1 again). -/
theorem excDrv2_pin :
    excDrv2CppArmorReducedU32 (3 / 2) 0 60 = 1 ∧
      armorReducedDamage (3 / 2) 0 0 60 = 3 / 2 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-! ## P-DRV-23/24/25: armor sites and reconstitution -/

/-- P-DRV-23: on a NORMAL row school the melee site
is the armor formula at the attacker level, verbatim.
EXC-DRV-23 CLOSED: the school input reaches this
gate. -/
theorem meleeArmorStep_of_applies (rolled : Rat)
    (armor pen : Int) (lvl : Nat) :
    meleeArmorStep rolled true armor pen lvl
      = armorReducedDamage rolled armor pen lvl := rfl

/-- On an elemental row school the melee site passes
the roll through untouched. -/
theorem meleeArmorStep_of_not (rolled : Rat)
    (armor pen : Int) (lvl : Nat) :
    meleeArmorStep rolled false armor pen lvl
      = rolled := rfl

/-- The C++ melee gate is the identity on its school
flag (kept contrast, closure pin). -/
theorem excDrv23CppMeleeArmors_eq (b : Bool) :
    excDrv23CppMeleeArmors b = b := rfl

/-- Melee site pin at cap armor, attacker level 60,
pen `0`. -/
theorem meleeArmorStep_pin :
    meleeArmorStep 100 true 16500 0 60 = 25 := by drv_eval

/-- Melee site bypass pin: elemental school passes the
roll through at cap armor even under full penetration
(EXC-DRV-23 closure pin; bypass ignores pen). -/
theorem meleeArmorStep_bypass_pin :
    meleeArmorStep 100 false 16500 (-16500) 60
      = 100 := by
  drv_eval

/-- P-DRV-24 gate, exactly: positive damage, NORMAL
school, direct only, no ignore-armor flag.
EXC-DRV-22 CLOSED: the flag reaches this gate. -/
theorem spellArmorApplies_iff (d : Rat)
    (n dot ign : Bool) :
    spellArmorApplies d n dot ign = true
      ↔ 0 < d ∧ n = true ∧ dot = false
        ∧ ign = false := by
  simp [spellArmorApplies, and_assoc]

/-- On a passing gate the spell site armors at the
CASTER level. -/
theorem spellArmorStep_of_applies (d : Rat)
    {n dot ign : Bool}
    (h : spellArmorApplies d n dot ign = true)
    (armor pen : Int) (lvl : Nat) :
    spellArmorStep d n dot ign armor pen lvl
      = armorReducedDamage d armor pen lvl := by
  unfold spellArmorStep
  rw [ite_eq_left h]

/-- On a failing gate the damage passes through
untouched (periodic damage stays armor-free). -/
theorem spellArmorStep_of_not (d : Rat)
    {n dot ign : Bool}
    (h : spellArmorApplies d n dot ign = false)
    (armor pen : Int) (lvl : Nat) :
    spellArmorStep d n dot ign armor pen lvl = d := by
  unfold spellArmorStep
  rw [ite_eq_right (by simp [h])]

/-- Spell site pins at pen `0`: direct NORMAL at cap
quarters, the DoT and off-school arms bypass, zero
damage bypasses (all unflagged). -/
theorem spellArmorStep_pins :
    spellArmorStep 100 true false false 16500 0 60
        = 25 ∧
      spellArmorStep 100 true true false 16500 0 60
        = 100 ∧
        spellArmorStep 100 false false false 16500 0 60
          = 100 ∧
          spellArmorStep 0 true false false 16500 0 60
            = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- Spell site ignore-armor pin: the 0x020-flagged
direct NORMAL bypasses armor at cap (EXC-DRV-22
closure pin). -/
theorem spellArmorStep_ignoreArmor_pin :
    spellArmorStep 100 true false true 16500 0 60
      = 100 := by
  drv_eval

/-- P-DRV-25 divisor bounds: the reduced-100 sits in
[1, 100] — positive (the reconstitution division
never divides by zero on reachable inputs) and at
most 100. -/
theorem armorReduced100_bounds (armor pen : Int)
    (lvl : Nat) :
    1 ≤ armorReduced100 armor pen lvl ∧
      armorReduced100 armor pen lvl ≤ 100 := by
  unfold armorReduced100
  refine ⟨armorReducedDamage_ge_one 100 armor pen lvl, ?_⟩
  have h := (armorReducedDamage_bounds (by norm_num :
    (0 : Rat) ≤ 100) armor pen lvl).2
  rwa [max_eq_left (by norm_num : (1 : Rat) ≤ 100)] at h

/-- At no armor the divisor is the full 100; at cap
armor it is 25 (both pen `0`). -/
theorem armorReduced100_pins (lvl : Nat) :
    armorReduced100 0 0 lvl = 100 ∧
      armorReduced100 16500 0 60 = 25 := by
  refine ⟨?_, ?_⟩
  · unfold armorReduced100
    rw [armorReducedDamage_of_nonpos_armor 100
      (by omega : (0 : Int) + 0 ≤ 0)]
    exact max_eq_left (by norm_num)
  · drv_eval

/-- The reconstituted amount, by definition. -/
theorem reconstitutedAmount_eq (amt red : Rat) :
    reconstitutedAmount amt red = amt * 100 / red := rfl

/-- Reconstitution never shrinks a non-negative
amount: dividing by at most 100 after scaling by 100
only undoes armor. -/
theorem reconstitutedAmount_ge {amt : Rat} (h : 0 ≤ amt)
    (armor pen : Int) (lvl : Nat) :
    amt ≤ reconstitutedAmount amt
      (armorReduced100 armor pen lvl) := by
  have hb := armorReduced100_bounds armor pen lvl
  unfold reconstitutedAmount
  rw [le_div_iff₀ (by linarith : (0 : Rat)
    < armorReduced100 armor pen lvl)]
  exact mul_le_mul_of_nonneg_left hb.2 h

/-- Against an unarmored original victim the
reconstitution is exact: amount back unchanged. -/
theorem reconstitutedAmount_no_armor (amt : Rat)
    (lvl : Nat) :
    reconstitutedAmount amt (armorReduced100 0 0 lvl)
      = amt := by
  rw [(armorReduced100_pins lvl).1]
  unfold reconstitutedAmount
  field_simp

/-- At cap armor the reconstitution exactly inverts
the quartering: 25 dealt recounts to 100. -/
theorem reconstitutedAmount_cap_pin :
    reconstitutedAmount 25 (armorReduced100 16500 0 60)
      = 100 := by drv_eval

/-- Execute ids: proc 20647, triggered 26654, NORMAL
school 0. -/
theorem mitigation_id_pins :
    executeSpellId = 20647 ∧ executeTriggeredId = 26654 ∧
      schoolNormal = 0 := ⟨rfl, rfl, rfl⟩

/-- P-DRV-25 Execute arm, exactly: the Execute proc,
victim at or below 20%, second target above 20%. -/
theorem executeTakesTriggered_iff (pid : Nat)
    (v s : Rat) :
    executeTakesTriggered pid v s = true
      ↔ pid = 20647 ∧ v ≤ 20 ∧ 20 < s := by
  by_cases hp : pid = 20647 <;>
    simp [executeTakesTriggered, executeSpellId, hp]

/-- Execute boundary pins: victim exactly 20 counts,
second target exactly 20 does not (strict above). -/
theorem executeTakesTriggered_pins :
    executeTakesTriggered 20647 20 21 = true ∧
      executeTakesTriggered 20647 21 100 = false ∧
        executeTakesTriggered 20647 10 20 = false ∧
          executeTakesTriggered 1234 10 100 = false := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-! ## P-DRV-26: the resist chain by reference -/

/-- The Rust read is the raw field-plus-aura-22
sum with the patch-1.9 floor (CBT-10 by reference):
a negative raw sum reads `0` unless the field
itself is negative — except at holy, which reads
`0` before the sum ever runs. -/
theorem rustResistanceRead_eq (s : Nat) (f a : Int) :
    rustResistanceRead s f a
      = if s = 1 then 0
        else if f + a < 0 && f ≥ 0 then 0 else f + a := by
  unfold rustResistanceRead
  exact AzerothSpec.Combat.unitResistance_eq _ _ _

/-- Empty slot, identity product. -/
theorem resistPctProduct_nil :
    resistPctProduct [] = 1 := rfl

/-- DRV-12 guard pin (EXC-DRV-12 CLOSED): a lone -100
yields the near-zero factor through the P-DRV-1 guard,
never exactly `0` (`Util.h:169-170`). -/
theorem resistPctProduct_guarded_pin :
    resistPctProduct [-100] = 1 / 10000 := by
  unfold resistPctProduct
  drv_eval

/-- Empty slot, zero exclusive contribution. -/
theorem exclusiveResistMax_nil :
    exclusiveResistMax [] = 0 := rfl

/-- DRV-12 exclusivity pins (EXC-DRV-12 CLOSED): the
largest bonus wins, the largest malus coexists with it,
and an all-negative slot takes the deepest malus. -/
theorem exclusiveResistMax_pins :
    exclusiveResistMax [30, 50] = 50 ∧
      exclusiveResistMax [30, 50, -20] = 30 ∧
        exclusiveResistMax [-20, -50] = -50 := by
  refine ⟨?_, ?_, ?_⟩ <;> unfold exclusiveResistMax <;> drv_eval

/-- DRV-12 probe pin (EXC-DRV-12 CLOSED):
`((100 + 30) * 1.1 + 20) * 1.5` truncates to 244 (the
adopted Rust probe's numbers, at fire). -/
theorem composedResistRead_probe_pin :
    composedResistRead 2 100 30 [10] [50] 20 [] = 244 := by
  unfold composedResistRead resistPctProduct exclusiveResistMax
  drv_eval

/-- DRV-12 floor pins (EXC-DRV-12 CLOSED): -100% zeroes
through the guarded near-zero factor, and -150% on a
vulnerable (negative-field) victim floors at 0 via
`Unit.cpp:8010-8011` — un-floored it would read +25,
and the 1.9 clamp passes negatives through on a
vulnerable field, so only the floor gives 0. -/
theorem composedResistRead_floor_pins :
    composedResistRead 2 100 0 [] [-100] 0 [] = 0 ∧
      composedResistRead 2 (-50) 0 [] [-150] 0 [] = 0 := by
  refine ⟨?_, ?_⟩ <;> unfold composedResistRead resistPctProduct
    exclusiveResistMax <;> drv_eval

/-- Holy force pin (JEF-517): at holy the composed read
is `0` whatever the field and slots hold — the gate
precedes composition (the Rust early return). -/
theorem composedResistRead_holy :
    composedResistRead 1 100 30 [10] [50] 20 [5] = 0 := by
  unfold composedResistRead
  drv_eval

/-- At identity slots the composed read agrees with the
legacy 22-only read at every school (holy: both sides
`0` through the gate) — so the golden vectors, which
plant identity slots, are unaffected. -/
theorem composedResistRead_identity (s : Nat) (f a : Int) :
    composedResistRead s f 0 [] [] a []
      = rustResistanceRead s f a := by
  by_cases hs : s = 1
  · simp [composedResistRead, rustResistanceRead,
      AzerothSpec.Combat.unitResistance, hs]
  · have h1 : ¬ ((1 : Rat) ≤ 0) := by norm_num
    simp only [rustResistanceRead_eq, composedResistRead,
      resistPctProduct_nil, exclusiveResistMax_nil, h1, hs,
      ite_false, Int.add_zero, mul_one, ← Int.cast_add,
      truncRatToInt_intCast]

/-- The Rust vulnerability divisor input is the
caster's raw level times 5 (EXC-DRV-4 closed by
JEF-449). -/
theorem rustCasterSkillMax_eq (lvl : Nat) :
    rustCasterSkillMax lvl = lvl * 5 := rfl

/-- P-DRV-27 skill floor: at least 100, and always one
of the two ends. -/
theorem skillFloor_bounds (s : Nat) :
    100 ≤ skillFloor s ∧ (skillFloor s = 100 ∨ skillFloor s = s) :=
  ⟨le_max_right _ _, (max_choice s 100).symm⟩

/-- Skill-floor pins. -/
theorem skillFloor_pins :
    skillFloor 50 = 100 ∧ skillFloor 300 = 300 ∧
      skillFloor 100 = 100 := by
  refine ⟨?_, ?_, ?_⟩ <;> drv_eval

/-- P-DRV-26/27 chance bounds, by reference to CBT-8:
the Rust-wired chance stays in [-3/4, 3/4] (the cap
and the vulnerability floor). -/
theorem rustResistChance_bounds (s : Nat) (f a : Int) (vl cl : Nat)
    (ir vp : Bool) (diff : Int) :
    -3 / 4 ≤ rustResistChance s f a vl cl ir vp diff ∧
      rustResistChance s f a vl cl ir vp diff ≤ 3 / 4 :=
  AzerothSpec.Combat.spellResistChance_bounds _ _ _ _ _ _ _

/-- EXC-DRV-3 fix pin (CLOSED by JEF-448): a -35
curse sum on a 10 field now reads 0 through the
patch-1.9 floor — it no longer reaches the read as
-25. -/
theorem excDrv3_read_pin :
    rustResistanceRead 2 10 (-35) = 0 := by drv_eval

/-- EXC-DRV-3 fix pin (CLOSED by JEF-448): the
zeroed read gives chance 0, not the old -1/4
amplification (which dealt 25% MORE damage on
average at the outcome stage). The C++ field clamp
below still zeroes the same numbers. -/
theorem excDrv3_amplify_pin :
    rustResistChance 2 10 (-35) 20 60 false false 0
      = 0 := by drv_eval

/-- The unapplied C++ field clamp at the same numbers:
composed -25 with a non-negative create floors to 0. -/
theorem excDrv3_cpp_clamp_pin :
    excDrv3CppClampedResistance 10 ⟨0, 1, -35, 1⟩ = 0 ∧
      excDrv3CppClampedResistance (-5) ⟨0, 1, 0, 1⟩
        = -5 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- The C++ clamp in general: from a non-negative
create resistance the composed field can never go
negative (the 1.9 floor Rust lacks). -/
theorem excDrv3CppClampedResistance_nonneg
    {create : Rat} (hc : 0 ≤ create) (g : StatModGroup) :
    0 ≤ excDrv3CppClampedResistance create g := by
  by_cases htp : g.totalPct ≤ 0
  · simp [excDrv3CppClampedResistance, htp]
  · by_cases hv : ((create + g.baseValue) * g.basePct
        + g.totalValue) * g.totalPct < 0
    · simp [excDrv3CppClampedResistance, htp, hv, hc]
    · simp only [excDrv3CppClampedResistance, htp, hv,
        decide_eq_true_eq, Bool.and_eq_true, ite_false,
        false_and]
      exact le_of_not_gt hv

/-- EXC-DRV-4 fix pin (CLOSED by JEF-449): on the
negative arm the Rust chance is provably INDEPENDENT
of the VICTIM level — the divisor is built from the
caster's raw level alone, matching C++ up to the named
world-boss caster remainder. -/
theorem excDrv4_victim_irrelevant {s : Nat} {f a : Int}
    {v1 v2 : Nat} (cl : Nat) (ir vp : Bool) (diff : Int)
    (h : rustResistanceRead s f a < 0) :
    rustResistChance s f a v1 cl ir vp diff
      = rustResistChance s f a v2 cl ir vp diff := by
  have hr : ((rustResistanceRead s f a : Int) : Rat) < 0 := by
    exact_mod_cast h
  unfold rustResistChance AzerothSpec.Combat.spellResistChance
  simp [hr, show ¬((rustResistanceRead s f a : Rat) ≥ 0) by
    linarith]

/-- EXC-DRV-4 divisor actually varies with the
CASTER: at fixed victim 60, a -50 read gives -1/2
against a level-10 caster (divisor floored to 100) but
-1/6 against a level-60 caster (divisor 300). -/
theorem excDrv4_caster_divisor_pins :
    rustResistChance 2 (-50) 0 60 10 false false 0
        = -1 / 2 ∧
      rustResistChance 2 (-50) 0 60 60 false false 0
        = -1 / 6 := by
  refine ⟨?_, ?_⟩ <;> drv_eval

/-- P-DRV-26 gate, exactly: positive damage,
non-NORMAL school, and (resistible or a negative
chance). -/
theorem partialResistApplies_iff (dp n b i : Bool)
    (c : Rat) :
    partialResistApplies dp n b i c = true
      ↔ dp = true ∧ n = false
        ∧ ((b = false ∧ i = false) ∨ c < 0) := by
  simp [partialResistApplies]
  tauto

/-- A negative chance reaches the gate even on the
unresistible arms (binary or ignore-resistances) —
this is the door innate-vulnerability negatives
amplify through (EXC-DRV-3 closed the curse-driven
half of it). -/
theorem partialResistApplies_negative_bypass_pins :
    partialResistApplies true false true true (-1 / 4)
        = true ∧
      partialResistApplies true false true true (1 / 4)
        = false ∧
        partialResistApplies true true false false (-1 / 4)
          = false ∧
          partialResistApplies false false false false
            (-1 / 4) = false := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-- NORMAL-school damage never partial-resists. -/
theorem partialResistApplies_normal (dp b i : Bool)
    (c : Rat) :
    partialResistApplies dp true b i c = false := by
  simp [partialResistApplies]

/-- The pre-dither resisted product is plain
multiplication of damage by the CBT-9 multiplier
(by reference). -/
theorem resistedProduct_eq (d m : Rat) :
    resistedProduct d m = d * m := rfl

/-! ## P-DRV-26/27: the expectation operator and cap inventory -/

/-- Fold bound: a fold of terms each in [-B, B] stays
within `length * B` of its seed. -/
theorem foldl_add_bounds (l : List Nat) (f : Nat → Rat)
    (B : Rat) (h : ∀ r ∈ l, -B ≤ f r ∧ f r ≤ B) :
    ∀ a : Rat,
      a - (l.length : Rat) * B
        ≤ l.foldl (fun acc r => acc + f r) a ∧
      l.foldl (fun acc r => acc + f r) a
        ≤ a + (l.length : Rat) * B := by
  induction l with
  | nil => intro a; simp
  | cons x l ih =>
      intro a
      rw [List.foldl_cons]
      have hx := h x (by simp)
      have hrec := ih (fun r hr =>
        h r (List.mem_cons_of_mem x hr)) (a + f x)
      simp only [List.length_cons]
      push_cast
      constructor <;> linarith [hrec.1, hrec.2, hx.1, hx.2]

/-- Fold of non-negative terms from a non-negative
seed stays non-negative. -/
theorem foldl_add_nonneg (l : List Nat) (f : Nat → Rat)
    (h : ∀ r ∈ l, 0 ≤ f r) :
    ∀ a : Rat, 0 ≤ a
      → 0 ≤ l.foldl (fun acc r => acc + f r) a := by
  induction l with
  | nil => intro a ha; simpa using ha
  | cons x l ih =>
      intro a ha
      rw [List.foldl_cons]
      apply ih (fun r hr => h r (List.mem_cons_of_mem x hr))
      have hx := h x (by simp)
      linarith

/-- Fold of a constant term: seed plus length times
the constant (the bucket-counting lemma). -/
theorem foldl_add_const (l : List Nat) (f : Nat → Rat)
    (v : Rat) (h : ∀ r ∈ l, f r = v) :
    ∀ a : Rat, l.foldl (fun acc r => acc + f r) a
      = a + (l.length : Rat) * v := by
  induction l with
  | nil => intro a; simp
  | cons x l ih =>
      intro a
      rw [List.foldl_cons,
        ih (fun r hr => h r (List.mem_cons_of_mem x hr))]
      rw [h x (by simp)]
      simp only [List.length_cons]
      push_cast
      ring

/-- Fold negation: folding the negated terms negates
the fold (mirrored seed). -/
theorem foldl_add_neg (l : List Nat) (f g : Nat → Rat)
    (h : ∀ r, g r = -f r) :
    ∀ a : Rat, l.foldl (fun acc r => acc + g r) a
      = -(l.foldl (fun acc r => acc + f r) (-a)) := by
  induction l with
  | nil => intro a; simp
  | cons x l ih =>
      intro a
      simp only [List.foldl_cons]
      rw [ih (a + g x)]
      have e : -(a + g x) = -a + f x := by
        rw [h x]; ring
      rw [e]

/-- At chance 0 every roll resists nothing (row 0 has
all-zero buckets; the roll never goes below 0). -/
theorem partialResistOutcome_zero (d : Bool) (s r : Nat) :
    AzerothSpec.Combat.partialResistOutcome 0 d s r = 0 := by
  have hidx : AzerothSpec.Combat.partialResistIndex 0 = 1 :=
    AzerothSpec.Combat.partialResistIndex_pins.1
  norm_num [AzerothSpec.Combat.partialResistOutcome, hidx,
    AzerothSpec.Combat.resistInterp,
    AzerothSpec.Combat.partialResistRow,
    AzerothSpec.Combat.isDotFullResistId]
  simp [show ¬((r : Rat) < 0)
    from not_lt.mpr (Nat.cast_nonneg r)]

/-- A non-negative chance never amplifies: every roll
outcome is non-negative. -/
theorem partialResistOutcome_nonneg {c : Rat} (hc : 0 ≤ c)
    (d : Bool) (s r : Nat) :
    0 ≤ AzerothSpec.Combat.partialResistOutcome c d s r := by
  simp only [AzerothSpec.Combat.partialResistOutcome]
  simp [show ¬(c < 0) by linarith]
  split_ifs <;> norm_num

/-- Sign symmetry of the outcome: negating the chance
negates every roll outcome (the magnitude depends only
on |chance|). -/
theorem partialResistOutcome_neg (c : Rat) (d : Bool)
    (s r : Nat) :
    AzerothSpec.Combat.partialResistOutcome (-c) d s r
      = -AzerothSpec.Combat.partialResistOutcome c d s r := by
  by_cases hc : c < 0
  · simp [AzerothSpec.Combat.partialResistOutcome, hc,
      show ¬(-c < 0) by linarith]
  · by_cases hz : c = 0
    · subst hz
      simp [partialResistOutcome_zero]
    · have hpos : 0 < c :=
        lt_of_le_of_ne (by linarith : (0 : Rat) ≤ c)
          (Ne.symm hz)
      simp [AzerothSpec.Combat.partialResistOutcome,
        show ¬(c < 0) by linarith, show (-c < 0) by linarith]

/-- A non-positive chance never mitigates: every roll
outcome is non-positive (zero or amplification). -/
theorem partialResistOutcome_nonpos {c : Rat} (hc : c ≤ 0)
    (d : Bool) (s r : Nat) :
    AzerothSpec.Combat.partialResistOutcome c d s r ≤ 0 := by
  have h := partialResistOutcome_neg (-c) d s r
  rw [neg_neg] at h
  have hnn := partialResistOutcome_nonneg (by linarith :
    (0 : Rat) ≤ -c) d s r
  linarith [h, hnn]

/-- At the cap chance 3/4 the outcome is the row-30
bucket split: rolls 0-79 take 3/4, 80-95 take 1/2,
96-98 take 1/4, roll 99 is unresisted. -/
theorem partialResistOutcome_at_75 (r : Nat) :
    AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
        false 0 r
      = if r < 80 then 3 / 4 else if r < 96 then 1 / 2
        else if r < 99 then 1 / 4 else 0 := by
  have hidx : AzerothSpec.Combat.partialResistIndex 75 = 30 :=
    AzerothSpec.Combat.partialResistIndex_pins.2.2.2.2.2.1
  norm_num [AzerothSpec.Combat.partialResistOutcome, hidx,
    AzerothSpec.Combat.resistInterp,
    AzerothSpec.Combat.partialResistRow,
    AzerothSpec.Combat.isDotFullResistId]

/-- Covering-row index at the DoT-tenthed cap percent
15/2 is row 3 (breakpoints 3 and 5 fall short, 8 covers;
`decide` cannot reduce the fractional search, so the
find is walked by hand). -/
theorem partialResistIndex_fifteen_halves :
    AzerothSpec.Combat.partialResistIndex (15 / 2 : Rat)
      = 3 := by
  have h1 : ¬ ((15 / 2 : Rat)
      ≤ ((AzerothSpec.Combat.partialResistRow 1).chance :
        Rat)) := by
    norm_num [AzerothSpec.Combat.partialResistRow]
  have h2 : ¬ ((15 / 2 : Rat)
      ≤ ((AzerothSpec.Combat.partialResistRow 2).chance :
        Rat)) := by
    norm_num [AzerothSpec.Combat.partialResistRow]
  have h3 : ((15 / 2 : Rat)
      ≤ ((AzerothSpec.Combat.partialResistRow 3).chance :
        Rat)) := by
    norm_num [AzerothSpec.Combat.partialResistRow]
  unfold AzerothSpec.Combat.partialResistIndex
  rw [show List.range' 1 30
    = 1 :: 2 :: 3 :: List.range' 4 27 from rfl]
  simp [h1, h2, h3]

/-- At the cap chance as a DoT, the percent tenths to
15/2 and interpolates rows 2-3 at coefficient 5/6:
roll 0 takes 3/4, rolls 1-5 take 1/2, rolls 6-22 take
1/4 (thresholds 1, 35/6, 137/6). -/
theorem partialResistOutcome_at_75_dot (r : Nat) :
    AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
        true 0 r
      = if r < 1 then 3 / 4 else if r < 6 then 1 / 2
        else if r < 23 then 1 / 4 else 0 := by
  have hidx := partialResistIndex_fifteen_halves
  norm_num [AzerothSpec.Combat.partialResistOutcome, hidx,
    AzerothSpec.Combat.resistInterp,
    AzerothSpec.Combat.partialResistRow,
    AzerothSpec.Combat.isDotFullResistId]
  simp only [show ((r : Rat) < 35 / 6) ↔ r < 6 from by
    constructor
    · intro h
      by_contra hc
      push Not at hc
      have h6 : (6 : Rat) ≤ (r : Rat) := by
        exact_mod_cast hc
      linarith
    · intro h
      have h5 : (r : Rat) ≤ 5 := by
        exact_mod_cast (by omega : r ≤ 5)
      linarith]
  simp only [show ((r : Rat) < 137 / 6) ↔ r < 23 from by
    constructor
    · intro h
      by_contra hc
      push Not at hc
      have h23 : (23 : Rat) ≤ (r : Rat) := by
        exact_mod_cast hc
      linarith
    · intro h
      have h22 : (r : Rat) ≤ 22 := by
        exact_mod_cast (by omega : r ≤ 22)
      linarith]

/-- The outcome is NOT monotone in the chance: at
roll 99 the row-28 bucket sum (100) still resists a
quarter at chance 7/10, while the row-30 sum (99)
leaves roll 99 unresisted at the higher chance 3/4.
Pinned as modeled, not smoothed — this is why no
E monotonicity is claimed below. -/
theorem partialResistOutcome_not_mono_pin :
    AzerothSpec.Combat.partialResistOutcome (7 / 10 : Rat)
        false 0 99 = 1 / 4 ∧
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          false 0 99 = 0 := by
  refine ⟨?_,
    AzerothSpec.Combat.partialResistOutcome_row30_thresholds.2.2.2.2.2.2⟩
  have hidx : AzerothSpec.Combat.partialResistIndex 70
      = 28 := by decide
  norm_num [AzerothSpec.Combat.partialResistOutcome, hidx,
    AzerothSpec.Combat.resistInterp,
    AzerothSpec.Combat.partialResistRow,
    AzerothSpec.Combat.isDotFullResistId]

/-- The roll sum stays within 75 of zero (100 rolls of
at most 3/4 each, CBT-9 bounds by reference). -/
theorem resistOutcomeRollSum_bounds (c : Rat) (d : Bool)
    (s : Nat) :
    -75 ≤ resistOutcomeRollSum c d s ∧
      resistOutcomeRollSum c d s ≤ 75 := by
  unfold resistOutcomeRollSum
  have h := foldl_add_bounds (List.range 100)
    (fun r => AzerothSpec.Combat.partialResistOutcome c d s r)
    (3 / 4) (fun r _ => by
      have hb :=
        AzerothSpec.Combat.partialResistOutcome_bounds c d s r
      constructor <;> linarith [hb.1, hb.2]) 0
  simp only [List.length_range] at h
  norm_num at h
  exact h

/-- The roll sum at chance 0 is 0. -/
theorem resistOutcomeRollSum_zero (d : Bool) (s : Nat) :
    resistOutcomeRollSum 0 d s = 0 := by
  unfold resistOutcomeRollSum
  have h := foldl_add_bounds (List.range 100)
    (fun r => AzerothSpec.Combat.partialResistOutcome 0 d s r)
    0 (fun r _ => by
      rw [partialResistOutcome_zero]
      exact ⟨le_rfl, le_rfl⟩) 0
  simp only [List.length_range] at h
  norm_num at h
  exact le_antisymm h.2 h.1

/-- The roll sum mirrors under chance negation. -/
theorem resistOutcomeRollSum_neg (c : Rat) (d : Bool)
    (s : Nat) :
    resistOutcomeRollSum (-c) d s
      = -resistOutcomeRollSum c d s := by
  unfold resistOutcomeRollSum
  have h := foldl_add_neg (List.range 100)
    (fun r => AzerothSpec.Combat.partialResistOutcome c d s r)
    (fun r =>
      AzerothSpec.Combat.partialResistOutcome (-c) d s r)
    (fun r => partialResistOutcome_neg c d s r) 0
  simpa using h

/-- Roll sum at the cap, by bucket counting:
80 rolls of 3/4, 16 of 1/2, 3 of 1/4, 1 of 0
(range segments have constant outcomes). -/
theorem resistOutcomeRollSum_at_75 :
    resistOutcomeRollSum (3 / 4 : Rat) false 0 = 275 / 4 := by
  have hsplit : List.range 100 = List.range 80
      ++ List.range' 80 16 ++ List.range' 96 3
      ++ List.range' 99 1 := by decide
  unfold resistOutcomeRollSum
  rw [hsplit]
  simp only [List.foldl_append]
  have seg1 : ∀ r ∈ List.range 80,
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          false 0 r = 3 / 4 := by
    intro r hr
    rw [List.mem_range] at hr
    rw [partialResistOutcome_at_75, ite_eq_left hr]
  have seg2 : ∀ r ∈ List.range' 80 16,
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          false 0 r = 1 / 2 := by
    intro r hr
    rw [List.mem_range'] at hr
    rw [partialResistOutcome_at_75, ite_eq_right (by omega),
      ite_eq_left (by omega)]
  have seg3 : ∀ r ∈ List.range' 96 3,
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          false 0 r = 1 / 4 := by
    intro r hr
    rw [List.mem_range'] at hr
    rw [partialResistOutcome_at_75, ite_eq_right (by omega),
      ite_eq_right (by omega), ite_eq_left (by omega)]
  have seg4 : ∀ r ∈ List.range' 99 1,
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          false 0 r = 0 := by
    intro r hr
    rw [List.mem_range'] at hr
    rw [partialResistOutcome_at_75, ite_eq_right (by omega),
      ite_eq_right (by omega), ite_eq_right (by omega)]
  rw [foldl_add_const _ _ _ seg1, foldl_add_const _ _ _ seg2,
    foldl_add_const _ _ _ seg3, foldl_add_const _ _ _ seg4]
  norm_num [List.length_range, List.length_range']

/-- Roll sum at the cap as a DoT, by bucket counting:
1 roll of 3/4, 5 of 1/2, 17 of 1/4, 77 of 0. -/
theorem resistOutcomeRollSum_dot_at_75 :
    resistOutcomeRollSum (3 / 4 : Rat) true 0 = 15 / 2 := by
  have hsplit : List.range 100 = List.range 1
      ++ List.range' 1 5 ++ List.range' 6 17
      ++ List.range' 23 77 := by decide
  unfold resistOutcomeRollSum
  rw [hsplit]
  simp only [List.foldl_append]
  have seg1 : ∀ r ∈ List.range 1,
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          true 0 r = 3 / 4 := by
    intro r hr
    rw [List.mem_range] at hr
    rw [partialResistOutcome_at_75_dot, ite_eq_left hr]
  have seg2 : ∀ r ∈ List.range' 1 5,
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          true 0 r = 1 / 2 := by
    intro r hr
    rw [List.mem_range'] at hr
    rw [partialResistOutcome_at_75_dot,
      ite_eq_right (by omega), ite_eq_left (by omega)]
  have seg3 : ∀ r ∈ List.range' 6 17,
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          true 0 r = 1 / 4 := by
    intro r hr
    rw [List.mem_range'] at hr
    rw [partialResistOutcome_at_75_dot,
      ite_eq_right (by omega), ite_eq_right (by omega),
      ite_eq_left (by omega)]
  have seg4 : ∀ r ∈ List.range' 23 77,
      AzerothSpec.Combat.partialResistOutcome (3 / 4 : Rat)
          true 0 r = 0 := by
    intro r hr
    rw [List.mem_range'] at hr
    rw [partialResistOutcome_at_75_dot,
      ite_eq_right (by omega), ite_eq_right (by omega),
      ite_eq_right (by omega)]
  rw [foldl_add_const _ _ _ seg1, foldl_add_const _ _ _ seg2,
    foldl_add_const _ _ _ seg3, foldl_add_const _ _ _ seg4]
  norm_num [List.length_range, List.length_range']

/-- The expectation is the roll sum over 100. -/
theorem expectedResistFraction_eq (c : Rat) (d : Bool)
    (s : Nat) :
    expectedResistFraction c d s
      = resistOutcomeRollSum c d s / 100 := rfl

/-- E-operator bounds: the expected resisted fraction
of ANY chance stays in [-3/4, 3/4] — the roll-average
never exceeds the chance cap's own magnitude. -/
theorem expectedResistFraction_bounds (c : Rat) (d : Bool)
    (s : Nat) :
    -3 / 4 ≤ expectedResistFraction c d s ∧
      expectedResistFraction c d s ≤ 3 / 4 := by
  have h := resistOutcomeRollSum_bounds c d s
  rw [expectedResistFraction_eq]
  constructor <;> linarith [h.1, h.2]

/-- E at chance 0 is 0. -/
theorem expectedResistFraction_zero (d : Bool) (s : Nat) :
    expectedResistFraction 0 d s = 0 := by
  rw [expectedResistFraction_eq, resistOutcomeRollSum_zero]
  norm_num

/-- E is odd: negating the chance negates the
expectation (vulnerability mirrors resistance exactly
through the same table). -/
theorem expectedResistFraction_neg (c : Rat) (d : Bool)
    (s : Nat) :
    expectedResistFraction (-c) d s
      = -expectedResistFraction c d s := by
  rw [expectedResistFraction_eq, expectedResistFraction_eq,
    resistOutcomeRollSum_neg]
  ring

/-- A non-negative chance has a non-negative
expectation; a non-positive chance a non-positive one
(sign preservation through the average). -/
theorem expectedResistFraction_sign {c : Rat} (hc : 0 ≤ c)
    (d : Bool) (s : Nat) :
    0 ≤ expectedResistFraction c d s ∧
      expectedResistFraction (-c) d s ≤ 0 := by
  have hnn : 0 ≤ resistOutcomeRollSum c d s := by
    unfold resistOutcomeRollSum
    exact foldl_add_nonneg (List.range 100) _
      (fun r _ => partialResistOutcome_nonneg hc d s r) 0
      le_rfl
  rw [expectedResistFraction_neg]
  rw [expectedResistFraction_eq] at *
  constructor <;> linarith [hnn]

/-- E at the cap: 11/16 direct, 3/40 as a DoT — exact
rational averages of the CBT-9 table at its last row. -/
theorem expectedResistFraction_at_cap :
    expectedResistFraction (3 / 4 : Rat) false 0 = 11 / 16 ∧
      expectedResistFraction (3 / 4 : Rat) true 0 = 3 / 40 := by
  refine ⟨?_, ?_⟩
  · rw [expectedResistFraction_eq,
      resistOutcomeRollSum_at_75]
    norm_num
  · rw [expectedResistFraction_eq,
      resistOutcomeRollSum_dot_at_75]
    norm_num

/-- The cap average is STRICTLY below the 3/4 cap:
even at maximum resistance the expected resisted
fraction is 11/16, not 3/4 (roll 99 alone keeps it off
the cap). -/
theorem expectedResistFraction_cap_gap :
    expectedResistFraction (3 / 4 : Rat) false 0 < 3 / 4 := by
  rw [expectedResistFraction_at_cap.1]
  norm_num

/-- At the vulnerability floor the expectation is
-11/16: a maximally vulnerable target takes 11/16 MORE
damage on average (the vuln-floor endpoint, reachable
only through innate vulnerability since EXC-DRV-3
closed). -/
theorem expectedResistFraction_at_floor :
    expectedResistFraction (-3 / 4 : Rat) false 0
      = -11 / 16 := by
  have h := expectedResistFraction_neg (3 / 4 : Rat) false 0
  rw [expectedResistFraction_at_cap.1] at h
  have e : (-(3 / 4 : Rat)) = -3 / 4 := by ring
  rw [e] at h
  rw [show (-11 / 16 : Rat) = -(11 / 16) by ring]
  exact h

/-- The four full-resist DoT spell ids take the direct
expectation, not the tenthed one (CBT-9 exemption,
lifted through the average). -/
theorem expectedResistFraction_dot_exempt (c : Rat)
    {sid : Nat}
    (h : sid = 23461 ∨ sid = 24818 ∨ sid = 25812
      ∨ sid = 28531) :
    expectedResistFraction c true sid
      = expectedResistFraction c false sid := by
  have hpt : ∀ r : Nat,
      AzerothSpec.Combat.partialResistOutcome c true sid r
        = AzerothSpec.Combat.partialResistOutcome c false
          sid r := by
    intro r
    have hex : AzerothSpec.Combat.isDotFullResistId sid
        = true := by
      rcases h with rfl | rfl | rfl | rfl <;> rfl
    unfold AzerothSpec.Combat.partialResistOutcome
    simp [hex]
  unfold expectedResistFraction resistOutcomeRollSum
  simp only [hpt]

/-- The damage factor is one minus the expectation. -/
theorem expectedDamageFactor_eq (c : Rat) (d : Bool)
    (s : Nat) :
    expectedDamageFactor c d s
      = 1 - expectedResistFraction c d s := rfl

/-- The damage factor stays in [1/4, 7/4]: at most
three quarters ever comes off on average, at most
three quarters is ever added. -/
theorem expectedDamageFactor_bounds (c : Rat) (d : Bool)
    (s : Nat) :
    1 / 4 ≤ expectedDamageFactor c d s ∧
      expectedDamageFactor c d s ≤ 7 / 4 := by
  have h := expectedResistFraction_bounds c d s
  rw [expectedDamageFactor_eq]
  constructor <;> linarith [h.1, h.2]

/-- Factor at the cap and at the floor: cap leaves
5/16 of damage; the vulnerability floor AMPLIFIES to
27/16 — the average-damage face of the vulnerability
floor (EXC-DRV-4's arm; EXC-DRV-3's curse-driven
route there is closed). -/
theorem expectedDamageFactor_cap_pins :
    expectedDamageFactor (3 / 4 : Rat) false 0 = 5 / 16 ∧
      expectedDamageFactor (-3 / 4 : Rat) false 0
        = 27 / 16 := by
  refine ⟨?_, ?_⟩
  · rw [expectedDamageFactor_eq,
      expectedResistFraction_at_cap.1]
    norm_num
  · rw [expectedDamageFactor_eq,
      expectedResistFraction_at_floor]
    norm_num

/-- Average mitigated damage is damage times the
factor (exact rational arithmetic — the pipeline's
float product deferred to the boundary). -/
theorem averageMitigatedDamage_eq (dmg c : Rat) (d : Bool)
    (s : Nat) :
    averageMitigatedDamage dmg c d s
      = dmg * expectedDamageFactor c d s := rfl

/-- At chance 0 the average is the damage itself. -/
theorem averageMitigatedDamage_zero_chance (dmg : Rat)
    (d : Bool) (s : Nat) :
    averageMitigatedDamage dmg 0 d s = dmg := by
  rw [averageMitigatedDamage_eq, expectedDamageFactor_eq,
    expectedResistFraction_zero]
  ring

/-- Average at the cap: 160 damage averages exactly
50 (160 * 5/16, no rounding anywhere in the model). -/
theorem averageMitigatedDamage_cap_pin :
    averageMitigatedDamage 160 (3 / 4 : Rat) false 0
      = 50 := by
  rw [averageMitigatedDamage_eq,
    expectedDamageFactor_cap_pins.1]
  norm_num

/-- For non-negative damage and chance the average
stays between a quarter of the damage and the damage:
the E-operator can only mitigate on that domain. -/
theorem averageMitigatedDamage_bounds {dmg c : Rat}
    (hd : 0 ≤ dmg) (hc : 0 ≤ c) (d : Bool) (s : Nat) :
    dmg / 4 ≤ averageMitigatedDamage dmg c d s ∧
      averageMitigatedDamage dmg c d s ≤ dmg := by
  have hE1 := (expectedResistFraction_sign hc d s).1
  have hE2 := (expectedResistFraction_bounds c d s).2
  rw [averageMitigatedDamage_eq, expectedDamageFactor_eq]
  constructor
  · have hm : dmg * (1 / 4 : Rat)
        ≤ dmg * (1 - expectedResistFraction c d s) :=
      mul_le_mul_of_nonneg_left (by linarith) hd
    linarith
  · have hm : dmg * (1 - expectedResistFraction c d s)
        ≤ dmg * 1 :=
      mul_le_mul_of_nonneg_left (by linarith) hd
    linarith

/-- P-DRV-27 inventory constants: armor cap fraction
3/4, vulnerability floor -3/4, the last CBT-9 row. -/
theorem capInventory_constants :
    armorCapFraction = 3 / 4 ∧ vulnerabilityFloor = -3 / 4 ∧
      resistForCap 60 = 300 ∧ resistForCap 1 = 5 := by
  refine ⟨rfl, rfl, ?_, ?_⟩ <;> drv_eval

/-- The resistance needed for the cap is 5 per caster
level. -/
theorem resistForCap_eq (L : Nat) :
    resistForCap L = 5 * L := rfl

/-- P-DRV-27 resist inventory, centerpiece: at
resistance exactly `resistForCap L` against a level-L
caster (300 vs 60), the wired Rust chance is the cap
3/4 — the last row of the CBT-9 table, reached through
CBT-8 by reference. -/
theorem rustResistChance_at_resistForCap {L vl : Nat}
    (hL : 1 ≤ L) (s : Nat) (hs : s ≠ 1)
    (vp : Bool) (diff : Int) :
    rustResistChance s ((resistForCap L : Nat) : Int) 0 vl L
      false vp diff = 3 / 4 := by
  have hLr : (1 : Rat) ≤ (L : Rat) := by
    exact_mod_cast hL
  have hLne : (L : Rat) ≠ 0 := by linarith
  -- With no aura sum the patch-1.9 floor never fires
  -- (CBT-10 by reference), so reduce the read before
  -- the formula unfolds. Universally quantified so the
  -- rule matches regardless of normal form.
  have hzero : ∀ f : Int, rustResistanceRead s f 0 = f := by
    intro f
    unfold rustResistanceRead
    exact AzerothSpec.Combat.unitResistance_zero_aura _ hs _
  norm_num [hzero, rustResistChance,
    rustCasterSkillMax, resistForCap,
    AzerothSpec.Combat.spellResistChance,
    AzerothSpec.Combat.clampRat, AzerothSpec.Combat.ratTrunc,
    AzerothSpec.Combat.ratFloor, hLne,
    show max L 1 = L by omega]
  have h5 : ¬ (5 : Rat) * (L : Rat) < 0 := by linarith
  rw [ite_eq_right h5, ite_eq_right h5, ite_eq_right h5]
  rw [show (5 : Rat) * (L : Rat) * (3 / 20) / (L : Rat)
      = 3 / 4 by
    field_simp
    ring]
  norm_num

/-- Past the resist cap the chance stays capped, and
below it the chance is the unclamped product (250
resistance vs level 60 gives 5/8, not the cap). -/
theorem rustResistChance_cap_pins :
    rustResistChance 2 600 0 60 60 false false 0 = 3 / 4 ∧
      rustResistChance 2 300 0 60 60 false false 0 = 3 / 4 ∧
        rustResistChance 2 250 0 60 60 false false 0
          = 5 / 8 ∧
          rustResistChance 2 0 0 60 60 false false 0
            = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> drv_eval

/-! ## P-DRV-15: spell-crit store (EXC-DRV-14 closed) -/

/-- Normal school reads 0 from the store. -/
theorem spellCritStoreEntry_normal_zero (f : Rat) (a57 a71 : Int) :
    spellCritStoreEntry f a57 a71 0 = 0 := by
  simp [spellCritStoreEntry]

/-- Every nonzero school reads intellect-plus-57-plus-71. -/
theorem spellCritStoreEntry_magic_eq (f : Rat) (a57 a71 : Int)
    (s : Nat) (h : s ≠ 0) :
    spellCritStoreEntry f a57 a71 s
      = f + (a57 : Rat) + (a71 : Rat) := by
  simp [spellCritStoreEntry, h]

/-- The save reads the Holy slot of the updated store. -/
theorem spellCritSaveRead_is_holy (p : Bool) (c : Nat)
    (w l : Nat) (a57 a71 : Int) :
    spellCritSaveRead p c w l a57 a71
      = spellCritStoreEntry
        (AzerothSpec.Combat.spellCritFromIntellect p c (w : Rat)
          l)
        a57 a71 1 := by
  simp [spellCritSaveRead, updateSpellCritStore]

/-- Maintained-vs-live equivalence: the updated store on a
magic school is the live intellect formula plus the aura
sums, for the same inputs. -/
theorem updateSpellCritStore_matches_live (p : Bool) (c : Nat)
    (w l : Nat) (a57 a71 : Int) (s : Nat) (h : s ≠ 0) :
    updateSpellCritStore p c w l a57 a71 s
      = AzerothSpec.Combat.spellCritFromIntellect p c (w : Rat)
          l
        + (a57 : Rat) + (a71 : Rat) := by
  unfold updateSpellCritStore
  exact spellCritStoreEntry_magic_eq _ _ _ _ h

/-- The roll over the store is `rustSpellCritPercent`: the
spell-mod scales the aura-inclusive value on both sides. -/
theorem spellCritRoll_matches_rustSpellCritPercent (p i : Bool)
    (mods : AzerothSpec.Combat.ModSums) (f : Rat)
    (a57 a71 : Int) (s : Nat) (h : s ≠ 0) :
    AzerothSpec.Combat.moddedValue p i mods
        (spellCritStoreEntry f a57 a71 s)
      = AzerothSpec.Combat.rustSpellCritPercent p i mods f a57
        a71 0 false 0 := by
  rw [spellCritStoreEntry_magic_eq _ _ _ _ h]
  simp [AzerothSpec.Combat.rustSpellCritPercent]

/-- Mage L1, INT-word 20, no auras, Holy slot: the exact
store value (save-bytes wiring pin). -/
theorem spellCritStore_mage_pin :
    updateSpellCritStore true 8 20 1 0 0 1
      = 37 / 10 + 20 / (1477 / 100 + 13 / 20) := by
  norm_num [updateSpellCritStore, spellCritStoreEntry,
    AzerothSpec.Combat.spellCritFromIntellect,
    AzerothSpec.Combat.critData]

end AzerothSpec.Derived











