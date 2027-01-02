import Mathlib.Tactic
import AzerothSpec.Combat

/-!
Combat chance theorems (JEF-324, slice 3) — proven properties of the
model in `AzerothSpec.Combat` (reqs CBT-1..CBT-19,
`agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. No result assumes
anything about Rust or C++ code: fidelity of the model to the Rust
combat formulas is established by the combat DRT (golden-vector /
trace diff, a later slice), not by extra assumptions in this file.
The audit for every theorem below lives in
`AzerothSpec.CombatAxiomAudit` (`#print axioms`).

Named exceptions stay named, never silently closed. Where Rust and
the C++ oracle diverge (EXC-CBT-1..EXC-CBT-20), the theorems pin the
modeled side only and say so in their doc comments: the resist-block
coin domain (EXC-CBT-16, `meleeSpellOutcome_block_coin_domain`), the
floor-before-mods order in the magic hit base
(`magicHitChance100_floor_before_mods`), the deep-red first-point
bonus reduction, positive melee/ranged spells auto-hitting in the dispatch
(EXC-CBT-14 NARROWED, `spellHitDispatch_melee_positive`), and the
partial-resist table's non-100 bucket sums, which are identical in
the Rust and C++ tables and are pinned as-is
(`partialResistRow_sum_eq_100_iff`).

The bounds theorems keep each chance in the unit its source keeps:
percents to `[0, 60]` or `[0, 100]` per formula, hundredths to
`[100, 9900]` (or `[100, 10000]` once ALWAYS_HIT's out-of-clamp
`10000` is allowed), and the resist factor to `[-3/4, 3/4]`. Curve
shapes beyond the branch boundaries named in the pins (for example
full monotonicity of `meleeMissChance` in the skill difference) are
not claimed here.

Proof methods follow the earlier seams: `unfold`/`simp` with
`omega` for `Nat`/`Int` ordering, `decide` only on
`Nat`/`Int`/`Bool` computations, and `norm_num` for the `Rat`
arithmetic that kernel reduction cannot evaluate. The model file
stays import-free; only this proofs file depends on Mathlib tactics.
-/
namespace AzerothSpec.Combat

/-! ## Fixtures -/

/-- Fixture: an even white swing — every chance 5%, no skill
difference, creature attacker and victim at level 60, so each band
is 500 hundredths wide and glancing/crushing are 0. -/
def whiteFixture : WhiteInputs where
  evading := false
  attackerIsPlayer := false
  attackerIsPet := false
  attackerAlwaysCrush := false
  attackerNoCrushing := false
  attackerSchoolIsNormal := true
  victimIsPlayer := false
  victimIsPet := false
  victimIsTotem := false
  victimSitting := false
  fromBehind := false
  victimLevel := 60
  skillDiff := 0
  cappedSkillDiff := 0
  fullSkillDiff := 0
  crushDiff := 0
  missChance := 5
  dodgeChance := 5
  parryChance := 5
  blockChance := 5
  critChance := 5
  noParry := false
  noBlock := false

/-- Fixture: `whiteFixture` with every chance zeroed. -/
def whiteZeroFixture : WhiteInputs where
  evading := false
  attackerIsPlayer := false
  attackerIsPet := false
  attackerAlwaysCrush := false
  attackerNoCrushing := false
  attackerSchoolIsNormal := true
  victimIsPlayer := false
  victimIsPet := false
  victimIsTotem := false
  victimSitting := false
  fromBehind := false
  victimLevel := 60
  skillDiff := 0
  cappedSkillDiff := 0
  fullSkillDiff := 0
  crushDiff := 0
  missChance := 0
  dodgeChance := 0
  parryChance := 0
  blockChance := 0
  critChance := 0
  noParry := false
  noBlock := false

/-- Fixture: a melee spell at 95% hit (miss width 500) with a
mechanic-resist width of 200, then 500-wide dodge, parry, and block
bands against a creature victim at level 60, no skill difference. -/
def meleeSpellFixture : MeleeSpellInputs where
  hitChance := 95
  mechanic := 1
  mechanicResist := 2
  noActiveDefense := false
  isRanged := false
  completelyBlocked := true
  fromBehind := false
  casterIsPlayer := false
  victimIsPlayer := false
  victimLevel := 60
  skillDiff := 0
  cappedSkillDiff := 0
  noParryFlag := false
  noBlockFlag := false
  playerCanParry := false
  playerCanBlock := false
  dodgeChance := 5
  parryChance := 5
  blockChance := 5

/-- Fixture: an unmodded equal-level magic cast — every aura sum
and spell-mod sum zero, target a creature. -/
def magicFixture : MagicHitInputs where
  alwaysHit := false
  victimIsPlayer := false
  levelDiff := 0
  casterIsPlayer := false
  ignoresCasterMods := false
  resistMissMods := ⟨0, 0⟩
  victimAttackerSpellHit := 0
  isAoE := false
  victimAoEAvoidance := 0
  mechanic := 0
  mechanicResist := 0
  debuffResist := 0
  attackerSpellHit := 0
  isBinary := false
  binaryResist := 0

/-- Fixture: the C++ spell-crit oracle on its magic arm — spell
crit percent 10, victim attacker-crit sum 3, Shatter total 5,
melee chance 7, school crit sum 2, no spell-mods. -/
def critOracleFixture : SpellCritOracleInputs where
  creatureWithoutPlayerOwner := false
  cantCrit := false
  potionOrHealthstone := false
  dmgClass := .magic
  wandRanged := false
  normalSchool := false
  spellCritPercent := 10
  victimAttackerSpellCrit := 3
  isPositive := false
  shatterTotal := 5
  victimPlayerSitting := false
  meleeChance := 7
  schoolCritSum := 2
  casterIsPlayer := false
  ignoresCasterMods := false
  critMods := ⟨0, 0⟩

/-! ## Rounding helpers (`ratFloor`, `ratTrunc`, `trunc100`) -/

/-- The floor of a non-negative rational is non-negative. -/
theorem ratFloor_nonneg_of_nonneg {q : Rat} (h : 0 ≤ q) :
    0 ≤ ratFloor q := by
  unfold ratFloor
  apply Int.ediv_nonneg _ (Int.natCast_nonneg q.den)
  exact Rat.num_nonneg.mpr h

/-- Truncation toward zero is the floor on non-negative values. -/
theorem ratTrunc_eq_ratFloor_of_nonneg {q : Rat} (h : 0 ≤ q) :
    ratTrunc q = ratFloor q := by
  unfold ratTrunc
  rw [ite_eq_left h]

/-- Truncating a non-negative rational never goes negative. -/
theorem ratTrunc_nonneg_of_nonneg {q : Rat} (h : 0 ≤ q) :
    0 ≤ ratTrunc q := by
  rw [ratTrunc_eq_ratFloor_of_nonneg h]
  exact ratFloor_nonneg_of_nonneg h

/-- Truncation pins on both signs: halves truncate toward zero, not
down (`-7/2` gives `-3`, and `-1/2` gives `0`, never `-1`). This is
the shared Rust `as i32` / C++ cast semantic every hundredths
conversion in the seam passes through. -/
theorem ratTrunc_pins :
    ratTrunc (7 / 2 : Rat) = 3 ∧ ratTrunc (-7 / 2 : Rat) = -3 ∧
      ratTrunc (-1 / 2 : Rat) = 0 ∧ ratTrunc (0 : Rat) = 0 ∧
        ratTrunc (-5 : Rat) = -5 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [ratTrunc, ratFloor]

/-- Percent-to-hundredths pins: whole percents scale by 100,
fractions truncate toward zero on both signs (`1/3` of a percent is
33 hundredths, `-1/3` is `-33`, not `-34`). -/
theorem trunc100_pins :
    trunc100 (5 : Rat) = 500 ∧ trunc100 (0 : Rat) = 0 ∧
      trunc100 (1 / 3 : Rat) = 33 ∧ trunc100 (-1 / 3 : Rat) = -33 ∧
        trunc100 (999 / 100 : Rat) = 999 ∧ trunc100 (100 : Rat) = 10000 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [trunc100, ratTrunc, ratFloor]

/-! ## Clamps (`clampRat`, `clampInt`) -/

/-- The `Rat` clamp always lands inside its bounds. Every
percent-range theorem in this file reduces to this (or its `Int`
twin) after one unfolding of the chance definition. -/
theorem clampRat_bounds {lo hi q : Rat} (h : lo ≤ hi) :
    lo ≤ clampRat lo hi q ∧ clampRat lo hi q ≤ hi := by
  unfold clampRat
  exact ⟨le_max_left _ _, max_le h (min_le_left _ _)⟩

/-- Inside the bounds, the `Rat` clamp is the identity. -/
theorem clampRat_eq_of_between {lo hi q : Rat} (hlo : lo ≤ q)
    (hhi : q ≤ hi) : clampRat lo hi q = q := by
  unfold clampRat
  rw [min_eq_right hhi, max_eq_right hlo]

/-- At or below the low bound, the `Rat` clamp returns the low
bound. -/
theorem clampRat_eq_lo_of_le {lo hi q : Rat} (hlo : lo ≤ hi)
    (h : q ≤ lo) : clampRat lo hi q = lo := by
  unfold clampRat
  rw [min_eq_right (le_trans h hlo), max_eq_left h]

/-- At or above the high bound, the `Rat` clamp returns the high
bound. -/
theorem clampRat_eq_hi_of_ge {lo hi q : Rat} (hlo : lo ≤ hi)
    (h : hi ≤ q) : clampRat lo hi q = hi := by
  unfold clampRat
  rw [min_eq_left h, max_eq_right hlo]

/-- The `Rat` clamp is idempotent. -/
theorem clampRat_idem {lo hi q : Rat} (h : lo ≤ hi) :
    clampRat lo hi (clampRat lo hi q) = clampRat lo hi q :=
  clampRat_eq_of_between (clampRat_bounds h).1 (clampRat_bounds h).2

/-- The `Int` clamp always lands inside its bounds. -/
theorem clampInt_bounds {lo hi n : Int} (h : lo ≤ hi) :
    lo ≤ clampInt lo hi n ∧ clampInt lo hi n ≤ hi := by
  unfold clampInt
  exact ⟨le_max_left _ _, max_le h (min_le_left _ _)⟩

/-- Inside the bounds, the `Int` clamp is the identity. -/
theorem clampInt_eq_of_between {lo hi n : Int} (hlo : lo ≤ n)
    (hhi : n ≤ hi) : clampInt lo hi n = n := by
  unfold clampInt
  rw [min_eq_right hhi, max_eq_right hlo]

/-- At or below the low bound, the `Int` clamp returns the low
bound. -/
theorem clampInt_eq_lo_of_le {lo hi n : Int} (hlo : lo ≤ hi)
    (h : n ≤ lo) : clampInt lo hi n = lo := by
  unfold clampInt
  rw [min_eq_right (le_trans h hlo), max_eq_left h]

/-- At or above the high bound, the `Int` clamp returns the high
bound. -/
theorem clampInt_eq_hi_of_ge {lo hi n : Int} (hlo : lo ≤ hi)
    (h : hi ≤ n) : clampInt lo hi n = hi := by
  unfold clampInt
  rw [min_eq_left h, max_eq_right hlo]

/-! ## Recorded constants -/

/-- The normal school id and the three spell-mod op ids the combat
seam consumes (CBT-12 callers): critical chance 7, not-lose-casting
9, resist-miss 16. -/
theorem school_and_spellmod_ids :
    schoolNormal = 0 ∧ spellmodCriticalChance = 7 ∧
      spellmodNotLoseCastingTime = 9 ∧ spellmodResistMissChance = 16 :=
  ⟨rfl, rfl, rfl, rfl⟩

/-- The attribute bits the chance formulas gate on (CBT-19 and the
melee-spell / crit definitions record them for extraction). -/
theorem attribute_bits :
    attrEx3AlwaysHit = 0x0004_0000 ∧
      attrNoActiveDefense = 0x0020_0000 ∧
        attrEx3CompletelyBlocked = 0x0000_0008 ∧
          attrEx2CantCrit = 0x2000_0000 ∧
            attrEx3IgnoreCasterModifiers = 0x2000_0000 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> rfl

/-! ## CBT-12 spell-mod composition -/

/-- Zero mods leave the base untouched. -/
theorem spellModApply_zero (b : Rat) : spellModApply b 0 0 = b := by
  norm_num [spellModApply]

/-- Flat-only mods add the flat sum exactly once: with no percent
sum the composition is `base + flat`, not `base + 2 * flat` — the
flat term inside the percent product vanishes with the factor. -/
theorem spellModApply_flat_only (b : Rat) (f : Int) :
    spellModApply b f 0 = b + (f : Rat) := by
  unfold spellModApply
  norm_num

/-- Percent-only mods scale the base and add it back (CBT-12
composition order). -/
theorem spellModApply_pct_only (b : Rat) (p : Int) :
    spellModApply b 0 p = b + b * (p : Rat) / 100 := by
  unfold spellModApply
  push_cast
  ring

/-- On a zero base the composition is flat plus its own percent
share. A flat sum of zero then makes the percent sum contribute
nothing — the fact `meleeSpellMiss` relies on for its zero-base
resist-miss mod. -/
theorem spellModApply_zero_base (f p : Int) :
    spellModApply 0 f p = (f : Rat) * (p : Rat) / 100 + (f : Rat) := by
  unfold spellModApply
  norm_num

/-- CBT-12 numeric pin: base 10, flat 5, percent 20 gives
`10 + (15 * 20 / 100 + 5) = 18`. -/
theorem spellModApply_pin : spellModApply 10 5 20 = 18 := by
  norm_num [spellModApply]

/-- The players-only gate, non-player side: the base returns
untouched whatever the sums and the ignore-mods bit. -/
theorem moddedValue_not_player (i : Bool) (mods : ModSums) (b : Rat) :
    moddedValue false i mods b = b := by
  simp [moddedValue]

/-- The players-only gate, ignore-mods side: with the
ignore-caster-modifiers bit set the base returns untouched even for
a player. -/
theorem moddedValue_ignore_mods (p : Bool) (mods : ModSums) (b : Rat) :
    moddedValue p true mods b = b := by
  simp [moddedValue]

/-- A player caster without the ignore bit gets the full CBT-12
composition. -/
theorem moddedValue_player (mods : ModSums) (b : Rat) :
    moddedValue true false mods b
      = spellModApply b mods.totalFlat mods.totalPct := by
  simp [moddedValue]

/-- Zero sums are the identity through the gate, on either side of
it. -/
theorem moddedValue_zero_mods (a b : Bool) (base : Rat) :
    moddedValue a b ⟨0, 0⟩ base = base := by
  unfold moddedValue
  split <;> norm_num [spellModApply]

/-! ## Levels and skills (extraction helpers for EXC-CBT-1 and -2) -/

/-- `GetLevelForTarget` boss arm: target level plus the configured
boss difference, kept in `[1, 255]` by the outer clamps. -/
theorem levelForTarget_boss_eq (s t d : Nat) :
    levelForTarget true true s t d = min 255 (max 1 (t + d)) := rfl

/-- Off the boss arm (every Rust extraction, EXC-CBT-2), the
effective level is the unit's own level. -/
theorem levelForTarget_not_boss (u : Bool) (s t d : Nat) :
    levelForTarget false u s t d = s := rfl

/-- A boss against a non-unit target also counts at its own level. -/
theorem levelForTarget_boss_not_unit (s t d : Nat) :
    levelForTarget true false s t d = s := rfl

/-- The boss arm never leaves `[1, 255]`. -/
theorem levelForTarget_boss_bounds (s t d : Nat) :
    1 ≤ levelForTarget true true s t d ∧
      levelForTarget true true s t d ≤ 255 := by
  rw [levelForTarget_boss_eq]
  omega

/-- Boss cap boundary: a target-plus-difference of 255 or more
pins the effective level to 255. -/
theorem levelForTarget_boss_cap {s t d : Nat} (h : 255 ≤ t + d) :
    levelForTarget true true s t d = 255 := by
  rw [levelForTarget_boss_eq]
  omega

/-- Boss floor boundary: a level-0 target with a zero boss
difference still counts as level 1. -/
theorem levelForTarget_boss_floor (s : Nat) :
    levelForTarget true true s 0 0 = 1 := rfl

/-- Equal effective levels differ by zero. -/
theorem levelDif_self (a : Nat) : levelDif a a = 0 := by
  simp [levelDif]

/-- Level differences are exact signed subtraction once the victim
side is written as a sum (no `Nat` truncation anywhere). -/
theorem levelDif_add (a k : Nat) : levelDif (a + k) a = (k : Int) := by
  unfold levelDif
  omega

/-- Level-difference boundary pins around the `magicHitChance100`
kink at difference 3: 62 vs 60 stays on the shallow slope (2), 63
vs 60 crosses it (3). -/
theorem levelDif_pins :
    levelDif 60 57 = 3 ∧ levelDif 57 60 = -3 ∧
      levelDif 62 60 = 2 ∧ levelDif 63 60 = 3 := by
  decide

/-- Max skill is exactly five per effective level. -/
theorem skillMaxForLevel_eq (l : Nat) :
    skillMaxForLevel l = (l : Int) * 5 := rfl

/-- Max-skill pins at the level range edges. -/
theorem skillMaxForLevel_pins :
    skillMaxForLevel 0 = 0 ∧ skillMaxForLevel 1 = 5 ∧
      skillMaxForLevel 60 = 300 := by
  decide

/-- Max skill is monotone in the level, so under EXC-CBT-1 (every
Rust skill at its level maximum) a higher-level unit never has the
smaller skill input. -/
theorem skillMaxForLevel_mono {a b : Nat} (h : a ≤ b) :
    skillMaxForLevel a ≤ skillMaxForLevel b := by
  unfold skillMaxForLevel
  have h' : (a : Int) ≤ (b : Int) := by exact_mod_cast h
  linarith

/-- Equal skills differ by zero. -/
theorem skillDif_self (a : Int) : skillDif a a = 0 := by
  simp [skillDif]

/-- Capping the attacker skill can only lower the skill
difference. -/
theorem cappedSkillDif_le_skillDif (m a v : Int) :
    cappedSkillDif m a v ≤ skillDif a v := by
  unfold cappedSkillDif skillDif
  omega

/-- Below the cap, the capped difference is the plain one. -/
theorem cappedSkillDif_of_le {m a v : Int} (h : a ≤ m) :
    cappedSkillDif m a v = a - v := by
  unfold cappedSkillDif
  rw [min_eq_right h]

/-- At or above the cap, the difference runs from the cap itself. -/
theorem cappedSkillDif_of_ge {m a v : Int} (h : m ≤ a) :
    cappedSkillDif m a v = m - v := by
  unfold cappedSkillDif
  rw [min_eq_left h]

/-! ## Low-level scaling -/

/-- Player victims are never low-level scaled (percent form). -/
theorem lowLevelScaleRat_player (l : Nat) (c : Rat) :
    lowLevelScaleRat true l c = c := by
  simp [lowLevelScaleRat]

/-- Victims at level 10 and up are never low-level scaled
(percent form), whatever their kind. -/
theorem lowLevelScaleRat_adult {p : Bool} {l : Nat} (h : 10 ≤ l)
    (c : Rat) : lowLevelScaleRat p l c = c := by
  have h10 : ¬ l < 10 := by omega
  simp [lowLevelScaleRat, h10]

/-- The scaling arm itself: creature victims below level 10 scale
by `level / 10` exactly. -/
theorem lowLevelScaleRat_low {l : Nat} (h : l < 10) (c : Rat) :
    lowLevelScaleRat false l c = c * (l : Rat) / 10 := by
  simp [lowLevelScaleRat, h]

/-- A level-0 creature victim scales every percent chance to 0. -/
theorem lowLevelScaleRat_zero_level (c : Rat) :
    lowLevelScaleRat false 0 c = 0 := by
  norm_num [lowLevelScaleRat]

/-- Low-level scaling preserves non-negativity of a percent. -/
theorem lowLevelScaleRat_nonneg (p : Bool) (l : Nat) {c : Rat}
    (h : 0 ≤ c) : 0 ≤ lowLevelScaleRat p l c := by
  unfold lowLevelScaleRat
  split
  · exact div_nonneg (mul_nonneg h (Nat.cast_nonneg l)) (by norm_num)
  · exact h

/-- Player victims are never low-level scaled (hundredths form). -/
theorem lowLevelScale100_player (l : Nat) (c : Int) :
    lowLevelScale100 true l c = c := by
  simp [lowLevelScale100]

/-- Victims at level 10 and up are never low-level scaled
(hundredths form). -/
theorem lowLevelScale100_adult {p : Bool} {l : Nat} (h : 10 ≤ l)
    (c : Int) : lowLevelScale100 p l c = c := by
  have h10 : ¬ l < 10 := by omega
  simp [lowLevelScale100, h10]

/-- Hundredths scaling pins: the product truncates toward zero
after scaling, on both signs — 999 at level 9 gives 899, and -999
at level 5 gives -499, not the floored -500. Level 0 zeroes the
width. -/
theorem lowLevelScale100_pins :
    lowLevelScale100 false 5 1000 = 500 ∧
      lowLevelScale100 false 9 999 = 899 ∧
        lowLevelScale100 false 5 (-999) = -499 ∧
          lowLevelScale100 false 0 1000 = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;>
    norm_num [lowLevelScale100, ratTrunc, ratFloor]

/-- Hundredths scaling preserves non-negativity. This is what
keeps floored band widths (`spellBlockChance100`) floored after
their low-level step. -/
theorem lowLevelScale100_nonneg {p : Bool} {l : Nat} {c : Int}
    (h : 0 ≤ c) : 0 ≤ lowLevelScale100 p l c := by
  unfold lowLevelScale100
  split
  · apply ratTrunc_nonneg_of_nonneg
    positivity
  · exact h

/-- Scaling a zero width stays zero, scaled or not. -/
theorem lowLevelScale100_zero (p : Bool) (l : Nat) :
    lowLevelScale100 p l 0 = 0 := by
  unfold lowLevelScale100
  split <;> norm_num [ratTrunc, ratFloor]

/-! ## CBT-17 standing -/

/-- CBT-17 characterization: exactly stand states 0 (stand) and 7
(dead) count as standing up. -/
theorem isStandingUp_iff (s : Nat) :
    isStandingUp s = true ↔ s = 0 ∨ s = 7 := by
  simp [isStandingUp]

/-- CBT-17 pins around the two standing states. -/
theorem isStandingUp_pins :
    isStandingUp 0 = true ∧ isStandingUp 7 = true ∧
      isStandingUp 1 = false ∧ isStandingUp 6 = false ∧
        isStandingUp 8 = false := by
  decide

/-! ## CBT-1 weapon fit and weapon hit chance -/

/-- Attack slots: main hand 15, off hand 16, ranged 17. -/
theorem attackSlot_pins :
    attackSlot .base = 15 ∧ attackSlot .off = 16 ∧
      attackSlot .ranged = 17 :=
  ⟨rfl, rfl, rfl⟩

/-- CBT-1 unrestricted sources (class `-1`, no subclass mask, no
inventory mask) fit any attack, weapon or none. -/
theorem equippedWeaponFits_unrestricted (targets : Nat) (has : Bool)
    (ic : Int) (is ii : Nat) :
    equippedWeaponFits (-1) 0 0 targets has ic is ii = true := by
  simp [equippedWeaponFits]

/-- The inventory mask restricts only item-target sources: with
no item-target bit (`targets = 0`), an inventory mask alone does
not stop an otherwise unrestricted source from fitting. -/
theorem equippedWeaponFits_inventory_needs_item_target (im : Nat)
    (has : Bool) (ic : Int) (is ii : Nat) :
    equippedWeaponFits (-1) 0 im 0 has ic is ii = true := by
  simp [equippedWeaponFits]

/-- A class-restricted source with no equipped item never fits. -/
theorem equippedWeaponFits_no_item {ec : Int} (h : ec ≠ -1)
    (sm im t : Nat) (ic : Int) (is ii : Nat) :
    equippedWeaponFits ec sm im t false ic is ii = false := by
  simp [equippedWeaponFits, h]

/-- An equipped item of the wrong class never fits a
class-restricted source. -/
theorem equippedWeaponFits_class_mismatch {ec ic : Int} (h1 : ec ≠ -1)
    (h2 : ec ≠ ic) (sm im t is ii : Nat) :
    equippedWeaponFits ec sm im t true ic is ii = false := by
  simp [equippedWeaponFits, h1, h2]

/-- Subclass-mask pins: mask bit 1 rejects a subclass-0 item and
takes a subclass-1 item, with the source otherwise unrestricted. -/
theorem equippedWeaponFits_subclass_pins :
    equippedWeaponFits (-1) 2 0 0 true 0 0 0 = false ∧
      equippedWeaponFits (-1) 2 0 0 true 0 1 0 = true := by
  decide

/-- Inventory-mask pins on an item-target source (`targets` with
the `0x10` bit): mask bit 1 rejects inventory type 0 and takes
type 1; dropping the item-target bit makes the source
unrestricted again. -/
theorem equippedWeaponFits_inventory_pins :
    equippedWeaponFits (-1) 0 2 16 true 0 0 0 = false ∧
      equippedWeaponFits (-1) 0 2 16 true 0 0 1 = true ∧
        equippedWeaponFits (-1) 0 2 0 true 0 0 0 = true := by
  decide

/-- No hit auras, no weapon hit bonus. -/
theorem weaponHitChance_nil : weaponHitChance [] = 0 := rfl

/-- CBT-1 sum pins: class `-1` sources count unchecked even with
a false fit verdict; class-restricted sources count exactly when
they fit; negative amounts count too when their source passes.
The mixed list totals `5 + 0 + 2 - 4 = 3`. -/
theorem weaponHitChance_pins :
    weaponHitChance [⟨5, -1, false⟩] = 5 ∧
      weaponHitChance [⟨5, 0, false⟩] = 0 ∧
        weaponHitChance [⟨5, 0, true⟩] = 5 ∧
          weaponHitChance
            [⟨5, -1, false⟩, ⟨3, 0, false⟩, ⟨2, 0, true⟩, ⟨-4, 7, true⟩]
            = 3 := by
  decide

/-! ## CBT-2 white-swing miss chance -/

/-- CBT-2 chance bounds: the white-swing miss chance always lies
in `[0, 60]` percent, for any skill difference, bonuses, or level.
This is the outer clamp in `meleeMissChance` and nothing else. -/
theorem meleeMissChance_bounds (p : Bool) (d : Int) (dw : Bool)
    (lvl : Nat) (b1 b2 : Int) :
    0 ≤ meleeMissChance p d dw lvl b1 b2 ∧
      meleeMissChance p d dw lvl b1 b2 ≤ 60 := by
  simp only [meleeMissChance]
  exact clampRat_bounds (by norm_num)

/-- CBT-2 branch and boundary pins. Reading order: even creature
(5); player victim slopes at difference 25 (4) and -25 (6); the
creature deep-red kink — difference -10 still on the shallow
`1/10` slope (6), -11 on the `1/5` slope (`36/5`); dual wield
adds 19 (24); a level-5 creature victim scales by `5/10` (`5/2`)
while a level-5 player victim does not scale (5); the first bonus
point is spent deep in the red (`36/5 - 2 = 26/5` with bonus 3)
but not at difference -10 (`6 - 3 = 3`); both bonus inputs count
(`5 - (3 + 2) = 0`); and the `[0, 60]` clamp holds at extreme
differences in both directions. -/
theorem meleeMissChance_pins :
    meleeMissChance false 0 false 60 0 0 = 5 ∧
      meleeMissChance true 25 false 60 0 0 = 4 ∧
        meleeMissChance true (-25) false 60 0 0 = 6 ∧
          meleeMissChance false (-10) false 60 0 0 = 6 ∧
            meleeMissChance false (-11) false 60 0 0 = 36 / 5 ∧
              meleeMissChance false 0 true 60 0 0 = 24 ∧
                meleeMissChance false 0 false 5 0 0 = 5 / 2 ∧
                  meleeMissChance true 0 false 5 0 0 = 5 ∧
                    meleeMissChance false (-11) false 60 3 0 = 26 / 5 ∧
                      meleeMissChance false (-10) false 60 3 0 = 3 ∧
                        meleeMissChance false 0 false 60 3 2 = 0 ∧
                          meleeMissChance false (-1000) false 60 0 0 = 60 ∧
                            meleeMissChance true 1000 false 60 0 0 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [meleeMissChance, lowLevelScaleRat, clampRat]

/-- JEF-503 victim-side boss pin: a level-60 attacker vs a world-boss
victim defends at 63 (`levelForTarget` +3, `World.cpp:725`) for
315 skill vs 300, diff -15, deep-red creature miss
`5 - (-15)/5 = 8`; the extraction composes `levelForTarget`,
`skillMaxForLevel`, and `skillDif` to that diff. -/
theorem meleeMissChance_boss_victim_pin :
    skillDif ((60 : Int) * 5)
        (skillMaxForLevel (levelForTarget true true 60 60 3)) = -15 ∧
      meleeMissChance false (-15) false 60 0 0 = 8 := by
  refine ⟨?_, ?_⟩ <;> norm_num [skillDif, skillMaxForLevel,
    levelForTarget, meleeMissChance, lowLevelScaleRat, clampRat]

/-! ## Unit dodge, parry, block, and crit chances -/

/-- Dodge branch equations: casting or stun zeroes every victim,
players read their field, totems are 0, other creatures add
their aura-49 bonus to 5 floored at 0 (JEF-510 closes
EXC-CBT-10 for this arm; pending-stun stays unmodeled). -/
theorem unitDodgeChance_branches (t : Bool) (f : Rat) :
    unitDodgeChance true false true t f 10 = 0 ∧
      unitDodgeChance false true false t f 10 = 0 ∧
        unitDodgeChance false false true t f 10 = f ∧
          unitDodgeChance false false false true f 10 = 0 ∧
            unitDodgeChance false false false false f 0 = 5 ∧
              unitDodgeChance false false false false f 10 = 15 ∧
                unitDodgeChance false false false false f (-80) = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [unitDodgeChance]

/-- Dodge is nonnegative whenever the player field is (the
creature arm floors at 0; no upper clamp exists on either
side, matching the oracle). -/
theorem unitDodgeChance_bounds (c s p t : Bool) {f : Rat} (h0 : 0 ≤ f)
    (b : Int) :
    0 ≤ unitDodgeChance c s p t f b := by
  unfold unitDodgeChance
  split_ifs with h1 h2 h3
  · norm_num
  · exact h0
  · norm_num
  · exact le_max_right _ _

/-- Parry branch equations, same shape as dodge with the aura-47
bonus (JEF-510 closes EXC-CBT-10 for this arm). -/
theorem unitParryChance_branches (t : Bool) (f : Rat) :
    unitParryChance true false true t f 8 = 0 ∧
      unitParryChance false true false t f 8 = 0 ∧
        unitParryChance false false true t f 8 = f ∧
          unitParryChance false false false true f 8 = 0 ∧
            unitParryChance false false false false f 0 = 5 ∧
              unitParryChance false false false false f 8 = 13 ∧
                unitParryChance false false false false f (-80) = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [unitParryChance]

/-- Parry is nonnegative whenever the player field is (same
floor, same missing upper clamp as dodge). -/
theorem unitParryChance_bounds (c s p t : Bool) {f : Rat} (h0 : 0 ≤ f)
    (b : Int) :
    0 ≤ unitParryChance c s p t f b := by
  unfold unitParryChance
  split_ifs with h1 h2 h3
  · norm_num
  · exact h0
  · norm_num
  · exact le_max_right _ _

/-- Block pins: casting or stun zeroes every victim, players
read 0 (the gated shield field has no model input), totems
are 0, other creatures add their aura-51 bonus to 5 floored
at 0 (JEF-510 closes EXC-CBT-10 for this arm). -/
theorem unitBlockChance_values (t : Bool) (b : Int) :
    unitBlockChance true false true t b = 0 ∧
      unitBlockChance false true false t b = 0 ∧
        unitBlockChance false false true t b = 0 ∧
          unitBlockChance false false false true b = 0 ∧
            unitBlockChance false false false false 0 = 5 ∧
              unitBlockChance false false false false 6 = 11 ∧
                unitBlockChance false false false false (-80) = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [unitBlockChance]

/-- Block is nonnegative on every arm (the creature arm floors
at 0; the player/totem/zeroed arms are exactly 0). -/
theorem unitBlockChance_bounds (c s p t : Bool) (b : Int) :
    0 ≤ unitBlockChance c s p t b := by
  unfold unitBlockChance
  split_ifs with h1 h2 h3
  · norm_num
  · norm_num
  · norm_num
  · exact le_max_right _ _

/-- Player block chance is always 0, casting or stunned or not. -/
theorem unitBlockChance_player (c s t : Bool) (b : Int) :
    unitBlockChance c s true t b = 0 := by
  cases c <;> cases s <;> simp [unitBlockChance]

/-- Melee crit is floored at 0 percent for every field value,
skill difference, attacker aura bonus, and victim aura bonus. -/
theorem unitCritChance_nonneg (a v : Bool) (f : Rat) (d b c : Int) :
    0 ≤ unitCritChance a v f d b c := by
  simp only [unitCritChance]
  exact le_max_right _ _

/-- Melee crit pins (EXC-CBT-11 CLOSED for the white arm by
JEF-511; JEF-342 closes the attacker aura arm): the creature 5
at even skill; uphill against a creature still on the `1/25`
slope (`27/5` at 10); downhill against a creature on the `1/5`
slope (3 at -10) and floored (0 at -100); against a player the
`1/25` slope runs downhill too (4 at -25); a player attacker
reads its field (10 at even, 5 at -25 into a creature, attacker
aura ignored on the player arm); a creature attacker adds its
aura 52 sum (15 at +10); and the victim 187 flat adds on both
arms (15 at +10 victim into a creature, 20 into a player field
arm, floored at -100 victim). -/
theorem unitCritChance_pins :
    unitCritChance false false 0 0 0 0 = 5 ∧
      unitCritChance false false 0 10 0 0 = 27 / 5 ∧
        unitCritChance false false 0 (-10) 0 0 = 3 ∧
          unitCritChance false false 0 (-100) 0 0 = 0 ∧
            unitCritChance false true 0 (-25) 0 0 = 4 ∧
              unitCritChance true true 10 0 0 0 = 10 ∧
                unitCritChance true false 10 (-25) 0 0 = 5 ∧
                  unitCritChance false false 0 0 10 0 = 15 ∧
                    unitCritChance true true 10 0 0 10 = 20 ∧
                      unitCritChance false false 0 0 0 10 = 15 ∧
                        unitCritChance false false 0 (-100) 0 (-100) = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [unitCritChance]

/-! ## Glancing and crushing band widths -/

/-- The glancing width always lies in `[0, 4000]` hundredths. -/
theorem glancingChance100_bounds (a p v q t : Bool) (d : Int) :
    0 ≤ glancingChance100 a p v q t d ∧ glancingChance100 a p v q t d ≤ 4000 := by
  unfold glancingChance100
  split
  · exact clampInt_bounds (by norm_num)
  · norm_num

/-- Glancing pins: 10 percent at even skill for a player into a
creature, gone by 5 points uphill, at the 40 percent cap exactly
15 points downhill and clamped beyond it (raw 42 percent at -16),
clamped at 0 far uphill (raw -10 percent at 10), and no band at
all for a plain creature attacker or a player victim. JEF-344
eligibility pins: a pet attacker glances like a player, while pet
and totem victims shut the band even for a player. -/
theorem glancingChance100_pins :
    glancingChance100 true false false false false 0 = 1000 ∧
      glancingChance100 true false false false false 5 = 0 ∧
        glancingChance100 true false false false false (-15) = 4000 ∧
          glancingChance100 true false false false false (-16) = 4000 ∧
            glancingChance100 true false false false false 10 = 0 ∧
              glancingChance100 false false false false false 0 = 0 ∧
                glancingChance100 true false true false false 0 = 0 ∧
                  glancingChance100 false true false false false 0 = 1000 ∧
                    glancingChance100 true false false true false 0 = 0 ∧
                      glancingChance100 true false false false true 0 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [glancingChance100, clampInt]

/-- The crushing width is never negative (JEF-513: the pet and
flag gates shut the band to `0`, the `ALWAYS_CRUSH` arm floors
at `10000`). -/
theorem crushingChance100_nonneg (a p c n : Bool) (d : Int) :
    0 ≤ crushingChance100 a p c n d := by
  unfold crushingChance100
  split_ifs <;> simp_all
  omega

/-- Crushing boundary pins: nothing one point below the `15`
threshold, the 15 percent floor exactly at it, 2 percent per
point past it, and never for a player attacker. No upper clamp
exists on either side, and none is claimed. -/
theorem crushingChance100_pins :
    crushingChance100 false false false false 14 = 0 ∧
      crushingChance100 false false false false 15 = 1500 ∧
        crushingChance100 false false false false 16 = 1700 ∧
          crushingChance100 true false false false 100 = 0 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [crushingChance100]

/-- JEF-513 crushing flag pins (`Objects/Unit.cpp:2383-2388`):
a pet attacker never crushes (even far uphill), a
`NO_CRUSHING_BLOWS` attacker never crushes, an `ALWAYS_CRUSH`
attacker crushes at full width even at even skill, and the
player gate dominates the always arm. -/
theorem crushingChance100_flag_pins :
    crushingChance100 false true false false 100 = 0 ∧
      crushingChance100 false false false true 100 = 0 ∧
        crushingChance100 false false true false 0 = 10000 ∧
          crushingChance100 false false true false 100 = 10000 ∧
            crushingChance100 true false true false 100 = 0 ∧
              crushingChance100 false true true false 100 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [crushingChance100]

/-- For a creature attacker the crushing width is monotone in the
skill difference, threshold step included. -/
theorem crushingChance100_mono_creature {d1 d2 : Int} (h : d1 ≤ d2) :
    crushingChance100 false false false false d1 ≤
      crushingChance100 false false false false d2 := by
  unfold crushingChance100
  split_ifs <;> simp_all <;> omega

/-! ## CBT-15 white-swing band widths and outcome -/

/-- White dodge width pins against `whiteFixture` (500): the
player adjustment at difference 10 (460), the creature adjustment
(400), the downhill boost at difference -10 (600), and the
level-5 creature low-level halving (250). -/
theorem whiteDodge100_pins :
    whiteDodge100 whiteFixture = 500 ∧
      whiteDodge100
          { whiteFixture with victimIsPlayer := true, skillDiff := 10 }
          = 460 ∧
        whiteDodge100 { whiteFixture with skillDiff := 10 } = 400 ∧
          whiteDodge100 { whiteFixture with skillDiff := -10 } = 600 ∧
            whiteDodge100 { whiteFixture with victimLevel := 5 } = 250 := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [whiteDodge100, whiteFixture,
    trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- White parry width pins: the capped difference drives the
creature adjustment, so -11 takes the `60` slope (1160) while the
-10 boundary still takes the `20` slope (700); the player arm
matches dodge (460 at difference 10). -/
theorem whiteParry100_pins :
    whiteParry100 whiteFixture = 500 ∧
      whiteParry100 { whiteFixture with cappedSkillDiff := -11 } = 1160 ∧
        whiteParry100 { whiteFixture with cappedSkillDiff := -10 } = 700 ∧
          whiteParry100
            { whiteFixture with victimIsPlayer := true, skillDiff := 10 }
            = 460 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [whiteParry100, whiteFixture,
    trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- White block width pins: the creature cap binds before scaling
(1000 raw and 1500 raw both give 500), and player victims have no
cap (1000). -/
theorem whiteBlock100_pins :
    whiteBlock100 whiteFixture = 500 ∧
      whiteBlock100 { whiteFixture with blockChance := 10 } = 500 ∧
        whiteBlock100
            { whiteFixture with victimIsPlayer := true, blockChance := 10 }
            = 1000 ∧
          whiteBlock100 { whiteFixture with skillDiff := -100 } = 500 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [whiteBlock100, whiteFixture,
    trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- JEF-343 positivity pins: a zero parry base stays shut even
downhill (creature deep-red would add 3000 pre-fix; player would
add 200 pre-fix). Nested single-field updates keep the negative
literals parser-clean. -/
theorem whiteParry100_zero_base_downhill :
    whiteParry100
        {{{ whiteFixture with parryChance := 0 } with skillDiff := -50 }
          with cappedSkillDiff := -50 } = 0 ∧
      whiteParry100
        {{{ whiteFixture with parryChance := 0 } with
          victimIsPlayer := true } with skillDiff := -50 } = 0 := by
  refine ⟨?_, ?_⟩ <;> norm_num [whiteParry100, whiteFixture,
    trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- JEF-343 positivity pins for block: zero bases stay shut
downhill on both victim arms (would add 500 creature / 200 player
pre-fix). -/
theorem whiteBlock100_zero_base_downhill :
    whiteBlock100
      {{ whiteFixture with blockChance := 0 } with skillDiff := -50 } = 0 ∧
      whiteBlock100
        {{{ whiteFixture with blockChance := 0 } with
          victimIsPlayer := true } with skillDiff := -50 } = 0 := by
  refine ⟨?_, ?_⟩ <;> norm_num [whiteBlock100, whiteFixture,
    trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- JEF-343 outcome pins: with zero parry/block bases downhill the
old parry/block bands fall through (creature roll 2000 normal,
roll 1000 dodge), while the positive-base fixture still parries
at 1000. -/
theorem whiteOutcome_positivity_pins :
    whiteOutcome
      {{{{ whiteFixture with parryChance := 0 } with blockChance := 0 }
        with skillDiff := -50 } with cappedSkillDiff := -50 } 2000
        = .normal ∧
      whiteOutcome
        {{{{ whiteFixture with parryChance := 0 } with blockChance := 0 }
          with skillDiff := -50 } with cappedSkillDiff := -50 } 1000
          = .dodge ∧
        whiteOutcome whiteFixture 1000 = .parry := by
  refine ⟨?_, ?_, ?_⟩ <;> norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100, whiteBlock100, glancingChance100,
    crushingChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100,
    clampInt]

/-- Evading victims short-circuit the white roll entirely, for
any roll and any other inputs. -/
theorem whiteOutcome_evading (inp : WhiteInputs) (roll : Nat) :
    whiteOutcome { inp with evading := true } roll = .evade := by
  simp [whiteOutcome]

/-- With every chance at zero every roll is a normal hit: all
bands are width 0, so the cumulative walk falls through. -/
theorem whiteOutcome_zero_chances (roll : Nat) :
    whiteOutcome whiteZeroFixture roll = .normal := by
  have hr : ¬ ((roll : Int) < 0) := by omega
  norm_num [whiteOutcome, whiteZeroFixture, whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100,
    whiteBlock100, glancingChance100, crushingChance100, trunc100,
    ratTrunc, ratFloor, lowLevelScale100, clampInt, hr]

/-- CBT-15 band thresholds on `whiteFixture`: five 500-wide bands
in source order (miss, dodge, parry, block, crit; glancing and
crushing are 0 here), pinned at both edges of every band. Roll
2500 is the first normal hit, and the top roll 9999 still lands
there. -/
theorem whiteOutcome_band_thresholds :
    whiteOutcome whiteFixture 0 = .miss ∧
      whiteOutcome whiteFixture 499 = .miss ∧
        whiteOutcome whiteFixture 500 = .dodge ∧
          whiteOutcome whiteFixture 999 = .dodge ∧
            whiteOutcome whiteFixture 1000 = .parry ∧
              whiteOutcome whiteFixture 1499 = .parry ∧
                whiteOutcome whiteFixture 1500 = .block ∧
                  whiteOutcome whiteFixture 1999 = .block ∧
                    whiteOutcome whiteFixture 2000 = .crit ∧
                      whiteOutcome whiteFixture 2499 = .crit ∧
                        whiteOutcome whiteFixture 2500 = .normal ∧
                          whiteOutcome whiteFixture 9999 = .normal := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit, excCbt12CppMeleeBlockable,
      whiteDodge100, whiteParry100,
      whiteBlock100, glancingChance100, crushingChance100, trunc100,
      ratTrunc, ratFloor, lowLevelScale100, clampInt]

/-- The creature no-parry and no-block flags remove their bands
and shift everything after them left: roll 1000 blocks (was
parry), roll 1500 crits (was block), and with both flags roll
1000 crits. -/
theorem whiteOutcome_flag_pins :
    whiteOutcome { whiteFixture with noParry := true } 1000 = .block ∧
      whiteOutcome { whiteFixture with noBlock := true } 1500 = .crit ∧
        whiteOutcome
          { whiteFixture with noParry := true, noBlock := true } 1000
          = .crit := by
  refine ⟨?_, ?_, ?_⟩ <;> norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100, whiteBlock100, glancingChance100,
    crushingChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100,
    clampInt]

/-- EXC-CBT-12 closure pins: a player attacker blocks at
2500 despite an elemental school (the `attackerIsPlayer` arm of
the contrast gate; the 1000-wide glancing band sits between
parry and block there), while an elemental-school creature
attacker skips the block band — roll 1499 stays parry, rolls
1500 and 1999 (the old block band) crit, and 2000 is normal. -/
theorem whiteOutcome_elemblock_pins :
    whiteOutcome { whiteFixture with attackerIsPlayer := true, attackerSchoolIsNormal := false }
      2500 = .block ∧
      whiteOutcome { whiteFixture with attackerSchoolIsNormal := false }
        1499 = .parry ∧
        whiteOutcome { whiteFixture with attackerSchoolIsNormal := false }
          1500 = .crit ∧
          whiteOutcome { whiteFixture with attackerSchoolIsNormal := false }
            1999 = .crit ∧
            whiteOutcome
              { whiteFixture with attackerSchoolIsNormal := false }
              2000 = .normal := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100, whiteBlock100, glancingChance100,
    crushingChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100,
    clampInt]

/-- Glancing sits between parry and block: for a player attacker
at even skill the 1000-wide glancing band owns rolls
`[1500, 2500)` on `whiteFixture`, and block starts at 2500. -/
theorem whiteOutcome_glancing_pins :
    whiteOutcome { whiteFixture with attackerIsPlayer := true } 1500
        = .glancing ∧
      whiteOutcome { whiteFixture with attackerIsPlayer := true } 2499
          = .glancing ∧
        whiteOutcome { whiteFixture with attackerIsPlayer := true } 2500
            = .block := by
  refine ⟨?_, ?_, ?_⟩ <;> norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100, whiteBlock100, glancingChance100,
    crushingChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100,
    clampInt]

/-- Crushing runs last: at skill difference 15 the adjusted
widths are miss 500, dodge 350, parry 200, block 350, crit 500,
crushing 1500, so crit owns roll 1899, crushing owns
`[1900, 3400)`, and 3400 is normal. -/
theorem whiteOutcome_crushing_pins :
    whiteOutcome
        { whiteFixture with skillDiff := 15, cappedSkillDiff := 15, crushDiff := 15 } 1899
        = .crit ∧
      whiteOutcome
          { whiteFixture with skillDiff := 15, cappedSkillDiff := 15, crushDiff := 15 } 1900
          = .crushing ∧
        whiteOutcome
            { whiteFixture with skillDiff := 15, cappedSkillDiff := 15, crushDiff := 15 }
            3399 = .crushing ∧
          whiteOutcome
              { whiteFixture with skillDiff := 15, cappedSkillDiff := 15, crushDiff := 15 }
              3400 = .normal := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100, whiteBlock100, glancingChance100,
    crushingChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100,
    clampInt]

/-- JEF-513 crushing outcome pins on `whiteFixture`: an
`ALWAYS_CRUSH` attacker owns the top roll (and the first crush
roll), while a pet or `NO_CRUSHING_BLOWS` attacker at `+15`
falls through to normal on the old crush rolls. -/
theorem whiteOutcome_crushing_flag_pins :
    whiteOutcome { whiteFixture with attackerAlwaysCrush := true } 2499
        = .crit ∧
      whiteOutcome { whiteFixture with attackerAlwaysCrush := true } 2500
          = .crushing ∧
        whiteOutcome { whiteFixture with attackerAlwaysCrush := true } 9999
            = .crushing ∧
          whiteOutcome
              {{{{ whiteFixture with attackerIsPet := true } with
                skillDiff := 15 } with cappedSkillDiff := 15 } with fullSkillDiff := 15 } 1900
              = .normal ∧
            whiteOutcome
              {{{{ whiteFixture with attackerNoCrushing := true } with
                skillDiff := 15 } with cappedSkillDiff := 15 } with fullSkillDiff := 15 } 1900
                = .normal := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100, whiteBlock100, glancingChance100,
    crushingChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100,
    clampInt]

/-- JEF-504a gate pins: the sitting force needs a sitting player
victim plus (positive crit width or a non-player attacker). -/
theorem whiteSittingCrit_gates :
    whiteSittingCrit
        { whiteFixture with
          victimIsPlayer := true, victimSitting := true,
          attackerIsPlayer := true } = true ∧
      whiteSittingCrit
        { whiteFixture with
          victimIsPlayer := true, victimSitting := true } = true ∧
        whiteSittingCrit
          { whiteFixture with victimSitting := true } = false ∧
          whiteSittingCrit
            { whiteFixture with victimIsPlayer := true } = false ∧
            whiteSittingCrit
              { whiteFixture with
                victimIsPlayer := true, victimSitting := true,
                attackerIsPlayer := true,
                critChance := 0 } = false := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [whiteSittingCrit,
    whiteFixture, trunc100, ratTrunc, ratFloor]

/-- JEF-504a outcome pins: a sitting player victim crits past the
miss band (roll 500 would dodge pre-fix); the miss band itself
still misses; the zero-crit player attacker skips the force
(roll 500 still dodges); the creature attacker forces even with
the crit width floored to 0. -/
theorem whiteOutcome_sitting_pins :
    whiteOutcome
        { whiteFixture with
          victimIsPlayer := true, victimSitting := true,
          attackerIsPlayer := true } 500 = .crit ∧
      whiteOutcome
        { whiteFixture with
          victimIsPlayer := true, victimSitting := true,
          attackerIsPlayer := true } 499 = .miss ∧
        whiteOutcome
          { whiteFixture with
            victimIsPlayer := true, victimSitting := true,
            attackerIsPlayer := true, critChance := 0 } 500
          = .dodge ∧
          whiteOutcome
            { whiteFixture with
              victimIsPlayer := true, victimSitting := true,
              skillDiff := -125, cappedSkillDiff := -125 } 9999
          = .crit := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100, whiteBlock100, glancingChance100,
    crushingChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100,
    clampInt]

/-- JEF-504b outcome pins: a player victim attacked from behind
loses dodge and parry (roll 750 falls through to crit, roll 1250
to normal); a creature victim keeps dodging from behind (roll 500
still dodges) but loses block (with dodge/parry zeroed, roll 750
falls through to crit). -/
theorem whiteOutcome_behind_pins :
    whiteOutcome
        { whiteFixture with
          attackerIsPlayer := true, victimIsPlayer := true,
          fromBehind := true, blockChance := 0 } 750 = .crit ∧
      whiteOutcome
        { whiteFixture with
          attackerIsPlayer := true, victimIsPlayer := true,
          fromBehind := true, blockChance := 0 } 1250 = .normal ∧
        whiteOutcome
          { whiteFixture with fromBehind := true } 500
          = .dodge ∧
          whiteOutcome
            { whiteFixture with
              fromBehind := true, dodgeChance := 0,
              parryChance := 0 } 750 = .crit := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [whiteOutcome, whiteFixture,
    whiteSittingCrit,
    excCbt12CppMeleeBlockable,
    whiteDodge100, whiteParry100, whiteBlock100, glancingChance100,
    crushingChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100,
    clampInt]

/-! ## CBT-3 melee-spell miss and hit chance -/

/-- Sitting victims cannot be missed (CBT-17 feeds this arm). -/
theorem meleeSpellMiss_sitting (p : Bool) (d : Int) (lvl : Nat)
    (cp i : Bool) (mods : ModSums) (w v : Int) :
    meleeSpellMiss false p d lvl cp i mods w v = 0 := by
  simp [meleeSpellMiss]

/-- CBT-3 chance bounds: the melee-spell miss chance always lies
in `[0, 60]` percent — the sitting 0 included. -/
theorem meleeSpellMiss_bounds (st p : Bool) (d : Int) (lvl : Nat)
    (cp i : Bool) (mods : ModSums) (w v : Int) :
    0 ≤ meleeSpellMiss st p d lvl cp i mods w v ∧
      meleeSpellMiss st p d lvl cp i mods w v ≤ 60 := by
  simp only [meleeSpellMiss]
  split
  · norm_num
  · exact clampRat_bounds (by norm_num)

/-- CBT-3 branch and boundary pins (standing victims): even
creature (5); player slope (4 at 25); the deep-red kink, -10
shallow (6) and -11 steep (`36/5`); the resist-miss mod on its
zero base plus weapon bonus (bonus 3, `5 - 3 = 2`), with the
deep-red first point spent (`36/5 - 2 = 26/5`); a non-player
caster skips the mod (4); a pure percent mod on the zero base
contributes nothing (5); and the `[0, 60]` clamp at extremes. -/
theorem meleeSpellMiss_pins :
    meleeSpellMiss true false 0 60 false false ⟨0, 0⟩ 0 0 = 5 ∧
      meleeSpellMiss true true 25 60 false false ⟨0, 0⟩ 0 0 = 4 ∧
        meleeSpellMiss true false (-10) 60 false false ⟨0, 0⟩ 0 0 = 6 ∧
          meleeSpellMiss true false (-11) 60 false false ⟨0, 0⟩ 0 0
              = 36 / 5 ∧
            meleeSpellMiss true false 0 60 true false ⟨2, 0⟩ 1 0 = 2 ∧
              meleeSpellMiss true false (-11) 60 true false ⟨2, 0⟩ 1 0
                  = 26 / 5 ∧
                meleeSpellMiss true false 0 60 false false ⟨2, 0⟩ 1 0 = 4 ∧
                  meleeSpellMiss true false 0 60 true false ⟨0, 50⟩ 0 0
                      = 5 ∧
                    meleeSpellMiss true false (-1000) 60 false false ⟨0, 0⟩
                        0 0 = 60 ∧
                      meleeSpellMiss true true 1000 60 false false ⟨0, 0⟩
                          0 0 = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [meleeSpellMiss, lowLevelScaleRat, clampRat, moddedValue,
      spellModApply]

/-- CBT-19 on the melee-spell path: ALWAYS_HIT reads 100
percent, whatever the miss chance was. -/
theorem meleeSpellHitChance_always (m : Rat) :
    meleeSpellHitChance true m = 100 := rfl

/-- Off ALWAYS_HIT the hit chance is the miss complement. -/
theorem meleeSpellHitChance_not_always (m : Rat) :
    meleeSpellHitChance false m = 100 - m := rfl

/-- Any miss chance in `[0, 60]` gives a hit chance in
`[40, 100]`, ALWAYS_HIT included. -/
theorem meleeSpellHitChance_bounds {m : Rat} (h0 : 0 ≤ m)
    (h60 : m ≤ 60) (a : Bool) :
    40 ≤ meleeSpellHitChance a m ∧ meleeSpellHitChance a m ≤ 100 := by
  cases a
  · rw [meleeSpellHitChance_not_always]
    constructor <;> linarith
  · rw [meleeSpellHitChance_always]
    norm_num

/-- Composed CBT-3 bounds: the hit chance built from
`meleeSpellMiss` always lies in `[40, 100]`. -/
theorem meleeSpellHitChance_composed_bounds (a st p : Bool) (d : Int)
    (lvl : Nat) (cp i : Bool) (mods : ModSums) (w v : Int) :
    40 ≤ meleeSpellHitChance a
        (meleeSpellMiss st p d lvl cp i mods w v) ∧
      meleeSpellHitChance a (meleeSpellMiss st p d lvl cp i mods w v)
        ≤ 100 :=
  meleeSpellHitChance_bounds
    (meleeSpellMiss_bounds st p d lvl cp i mods w v).1
    (meleeSpellMiss_bounds st p d lvl cp i mods w v).2 a

/-- Sitting victims are always hit by melee spells, through the
zero miss — no ALWAYS_HIT bit needed. -/
theorem meleeSpellHitChance_sitting (p : Bool) (d : Int) (lvl : Nat)
    (cp i : Bool) (mods : ModSums) (w v : Int) :
    meleeSpellHitChance false
        (meleeSpellMiss false p d lvl cp i mods w v) = 100 := by
  rw [meleeSpellMiss_sitting, meleeSpellHitChance_not_always]
  norm_num

/-! ## Spell block width (feeds CBT-4) -/

/-- The full-block width is floored at 0 before its low-level
step, and the step keeps it there: `spellBlockChance100` is
non-negative for every input. -/
theorem spellBlockChance100_nonneg (p : Bool) (lvl : Nat) (d : Int)
    (c : Rat) : 0 ≤ spellBlockChance100 p lvl d c := by
  simp only [spellBlockChance100]
  apply lowLevelScale100_nonneg
  exact le_max_right _ _

/-- Block width pins in source order (adjust, creature cap 500,
zero floor, scale): the fixture 500; 10 percent capped to 500
into a creature but a full 1000 into a player; a 100-point skill
deficit floored to 0; the player adjustment at difference 10
(460); and the level-5 halving (250). -/
theorem spellBlockChance100_pins :
    spellBlockChance100 false 60 0 5 = 500 ∧
      spellBlockChance100 false 60 0 10 = 500 ∧
        spellBlockChance100 true 60 0 10 = 1000 ∧
          spellBlockChance100 false 60 100 5 = 0 ∧
            spellBlockChance100 true 60 10 5 = 460 ∧
              spellBlockChance100 false 5 0 5 = 250 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [spellBlockChance100,
    trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-! ## CBT-4 melee-spell outcome -/

/-- CBT-4 band thresholds on `meleeSpellFixture` (block roll 0):
miss `[0, 500)`, mechanic resist `[500, 700)`, dodge
`[700, 1200)`, parry `[1200, 1700)`, then the separate block coin
— with roll 0 every later roll blocks, the top one included. -/
theorem meleeSpellOutcome_band_thresholds :
    meleeSpellOutcome meleeSpellFixture 0 0 = .miss ∧
      meleeSpellOutcome meleeSpellFixture 499 0 = .miss ∧
        meleeSpellOutcome meleeSpellFixture 500 0 = .resist ∧
          meleeSpellOutcome meleeSpellFixture 699 0 = .resist ∧
            meleeSpellOutcome meleeSpellFixture 700 0 = .dodge ∧
              meleeSpellOutcome meleeSpellFixture 1199 0 = .dodge ∧
                meleeSpellOutcome meleeSpellFixture 1200 0 = .parry ∧
                  meleeSpellOutcome meleeSpellFixture 1699 0 = .parry ∧
                    meleeSpellOutcome meleeSpellFixture 1700 0 = .block ∧
                      meleeSpellOutcome meleeSpellFixture 9999 0
                          = .block := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [meleeSpellOutcome, meleeSpellFixture, spellBlockChance100,
      trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- EXC-CBT-16 block-coin half, CLOSED by the JEF-516 fix and
pinned in the fixed shape: the percent coin is compared against
the hundredths width divided back to percent, matching the C++
`roll_chance_f` domain. On the fixture (width 500 = 5%) coin 4
blocks and coin 5 escapes; coins 99 and 500 both miss. With a
half-percent block chance (width 50) coin 0 blocks and coin 1
escapes — the oracle's half percent, not the old coin-50
threshold. -/
theorem meleeSpellOutcome_block_coin_domain :
    meleeSpellOutcome meleeSpellFixture 1700 4 = .block ∧
      meleeSpellOutcome meleeSpellFixture 1700 5 = .none ∧
        meleeSpellOutcome meleeSpellFixture 1700 99 = .none ∧
          meleeSpellOutcome meleeSpellFixture 1700 500 = .none ∧
            meleeSpellOutcome
                { meleeSpellFixture with blockChance := 1 / 2 } 1700 0
                = .block ∧
              meleeSpellOutcome
                { meleeSpellFixture with blockChance := 1 / 2 } 1700 1
                = .none := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> norm_num [meleeSpellOutcome,
    meleeSpellFixture, spellBlockChance100, trunc100, ratTrunc,
    ratFloor, lowLevelScale100]

/-- The mechanic-resist band exists only for a nonzero mechanic:
same resist sum, roll 500 dodges when the mechanic is 0. -/
theorem meleeSpellOutcome_mechanic_gate :
    meleeSpellOutcome { meleeSpellFixture with mechanic := 0 } 500 0
        = .dodge ∧
      meleeSpellOutcome
        { meleeSpellFixture with mechanic := 0, mechanicResist := 5 } 500 0
        = .dodge := by
  refine ⟨?_, ?_⟩ <;> norm_num [meleeSpellOutcome, meleeSpellFixture,
    spellBlockChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- No-active-defense and ranged spells stop after the resist
band: rolls past it hit, but the miss and resist bands in front
of the stop still apply. -/
theorem meleeSpellOutcome_no_active_defense :
    meleeSpellOutcome { meleeSpellFixture with noActiveDefense := true }
        700 0 = .none ∧
      meleeSpellOutcome { meleeSpellFixture with noActiveDefense := true }
          0 0 = .miss ∧
        meleeSpellOutcome { meleeSpellFixture with noActiveDefense := true }
            500 0 = .resist ∧
          meleeSpellOutcome { meleeSpellFixture with isRanged := true } 700 0
              = .none := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [meleeSpellOutcome,
    meleeSpellFixture, spellBlockChance100, trunc100, ratTrunc,
    ratFloor, lowLevelScale100]

/-- CBT-18 from behind: parry and block die (roll past dodge
hits), creature-victim dodge survives (700 still dodges), and in
PvP dodge dies too (700 hits even with both player defense
proxies true). -/
theorem meleeSpellOutcome_from_behind :
    meleeSpellOutcome { meleeSpellFixture with fromBehind := true } 1200 0
        = .none ∧
      meleeSpellOutcome { meleeSpellFixture with fromBehind := true } 700 0
          = .dodge ∧
        meleeSpellOutcome
          { meleeSpellFixture with
            fromBehind := true,
            casterIsPlayer := true,
            victimIsPlayer := true,
            playerCanParry := true,
            playerCanBlock := true } 700 0
          = .none := by
  refine ⟨?_, ?_, ?_⟩ <;> norm_num [meleeSpellOutcome, meleeSpellFixture,
    spellBlockChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- Player-victim defense proxies gate their bands: with
`playerCanParry` false, roll 1200 falls past parry to the block
coin, which `playerCanBlock` false also refuses, so it hits;
with the parry proxy true the same roll parries. -/
theorem meleeSpellOutcome_player_defense_gates :
    meleeSpellOutcome { meleeSpellFixture with victimIsPlayer := true }
        1200 0 = .none ∧
      meleeSpellOutcome
        { meleeSpellFixture with
          victimIsPlayer := true,
          playerCanParry := true } 1200 0 = .parry := by
  refine ⟨?_, ?_⟩ <;> norm_num [meleeSpellOutcome, meleeSpellFixture,
    spellBlockChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- Creature defense flags and the completely-blocked bit gate
their bands: no-parry sends roll 1200 to the block coin (roll 0
blocks), while no-block and not-completely-blocked both let roll
1700 hit. -/
theorem meleeSpellOutcome_flag_gates :
    meleeSpellOutcome { meleeSpellFixture with noParryFlag := true } 1200 0
        = .block ∧
      meleeSpellOutcome { meleeSpellFixture with noBlockFlag := true } 1700 0
          = .none ∧
        meleeSpellOutcome
          { meleeSpellFixture with completelyBlocked := false } 1700 0
          = .none := by
  refine ⟨?_, ?_, ?_⟩ <;> norm_num [meleeSpellOutcome, meleeSpellFixture,
    spellBlockChance100, trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-- A 100 percent hit chance still runs the mechanic-resist band
in this definition: the miss width is 0, and roll 0 lands in the
200-wide resist band behind it. -/
theorem meleeSpellOutcome_full_hit_chance :
    meleeSpellOutcome { meleeSpellFixture with hitChance := 100 } 0 0
      = .resist := by
  norm_num [meleeSpellOutcome, meleeSpellFixture, spellBlockChance100,
    trunc100, ratTrunc, ratFloor, lowLevelScale100]

/-! ## CBT-7 area targets and CBT-6 binary spells -/

/-- CBT-7 exactness below 100: the area-effect target ids are
exactly the listed fifteen. Beyond the list, see the next
theorem. -/
theorem isAreaEffectTarget_exact_below_100 :
    ∀ t, t < 100 → (isAreaEffectTarget t = true ↔
      t ∈ [7, 8, 15, 16, 20, 24, 28, 30, 31, 33, 34, 37, 52, 56, 61]) := by
  decide

/-- No target id above 61 (the largest listed id) is an
area-effect target. -/
theorem isAreaEffectTarget_of_gt {t : Nat} (h : 61 < t) :
    isAreaEffectTarget t = false := by
  unfold isAreaEffectTarget
  split <;> simp_all

/-- A spell with no effects is not an area-of-effect spell. -/
theorem isAreaOfEffectSpell_nil : isAreaOfEffectSpell [] = false := rfl

/-- Area spell pins: either implicit target slot can carry the
area id, and a list with no area id in either slot stays false. -/
theorem isAreaOfEffectSpell_pins :
    isAreaOfEffectSpell [⟨0, 0, 7, 0⟩] = true ∧
      isAreaOfEffectSpell [⟨0, 0, 0, 61⟩] = true ∧
        isAreaOfEffectSpell [⟨0, 0, 0, 0⟩, ⟨1, 2, 3, 4⟩] = false := by
  decide

/-- CBT-6 aura exactness below 100: the no-damage control auras
are exactly the listed nine. -/
theorem isBinaryAura_exact_below_100 :
    ∀ a, a < 100 → (isBinaryAura a = true ↔
      a ∈ [33, 12, 26, 7, 25, 27, 67, 22, 14]) := by
  decide

/-- Binary-effect pins: interrupt-cast and knock-back trigger on
the effect id alone, apply-aura needs a listed control aura, and
a listed aura on any other effect does nothing. -/
theorem isBinaryEffect_pins :
    isBinaryEffect ⟨68, 0, 0, 0⟩ = true ∧
      isBinaryEffect ⟨98, 0, 0, 0⟩ = true ∧
        isBinaryEffect ⟨6, 12, 0, 0⟩ = true ∧
          isBinaryEffect ⟨6, 0, 0, 0⟩ = false ∧
            isBinaryEffect ⟨0, 12, 0, 0⟩ = false := by
  decide

/-- A non-magic damage class is never binary, hardcoded ids and
control effects notwithstanding. -/
theorem spellIsBinary_of_not_magic {c : DmgClass} (h : c ≠ .magic)
    (s id : Nat) (es : List SpellEffectLite) :
    spellIsBinary c s id es = false := by
  simp [spellIsBinary, h]

/-- The normal school is never binary (U2 asks whether the DBC
has such a spell at all; the gate is pinned either way). -/
theorem spellIsBinary_of_normal_school (c : DmgClass) (id : Nat)
    (es : List SpellEffectLite) :
    spellIsBinary c schoolNormal id es = false := by
  simp [spellIsBinary, schoolNormal]

/-- CBT-6 pins: both hardcoded ids are binary for a magic,
non-normal spell with no effects, and the class and school gates
still apply to them; a control effect makes an ordinary id
binary, and an empty effect list with an ordinary id does not. -/
theorem spellIsBinary_pins :
    spellIsBinary .magic 1 26143 [] = true ∧
      spellIsBinary .magic 1 26478 [] = true ∧
        spellIsBinary .magic schoolNormal 26143 [] = false ∧
          spellIsBinary .melee 1 26143 [] = false ∧
            spellIsBinary .magic 1 0 [⟨68, 0, 0, 0⟩] = true ∧
              spellIsBinary .magic 1 0 [] = false := by
  decide

/-! ## CBT-10 resistance read -/

/-- CBT-10: the read is the raw field-plus-aura sum with the
patch-1.9 floor — a negative raw sum reads `0` unless the
field itself is negative — except at holy, which reads `0`
before the sum ever runs (EXC-CBT-17 records the oracle's
field-refresh rule; the holy force is modeled here). -/
theorem unitResistance_eq (s : Nat) (f a : Int) :
    unitResistance s f a
      = if s = 1 then 0
        else if f + a < 0 && f ≥ 0 then 0 else f + a := rfl

/-- Holy always reads `0`, whatever the field and aura sum
(the C++ `:120`/`:748` ternaries, ported as the Rust early
return). -/
theorem unitResistance_holy (f a : Int) :
    unitResistance 1 f a = 0 := rfl

/-- With no aura sum a non-holy read is the bare field (the
floor never fires: `f < 0` and `f ≥ 0` cannot both hold). -/
theorem unitResistance_zero_aura (s : Nat) (hs : s ≠ 1)
    (f : Int) : unitResistance s f 0 = f := by
  by_cases h1 : f + 0 < 0
  · by_cases h2 : f ≥ 0
    · omega
    · simp [unitResistance, hs, h2]
  · simp [unitResistance, hs]

/-! ## CBT-8 spell resist factor -/

/-- CBT-8 factor bounds: the resist factor always lies in
`[-3/4, 3/4]` — the negative arm by its `max` with `-3/4` (its
quotient is negative), the non-negative arm by its clamp to
`[0, 3/4]`, and the penetration-zeroed case through the same
clamp at 0. -/
theorem spellResistChance_bounds (base pen : Int) (skillMax caster : Nat)
    (innate vPlayer : Bool) (diff : Int) :
    -3 / 4 ≤ spellResistChance base pen skillMax caster innate vPlayer diff ∧
    spellResistChance base pen skillMax caster innate vPlayer diff
      ≤ 3 / 4 := by
  simp only [spellResistChance]
  split_ifs
  all_goals
    first
      | (exfalso
         have hz : (0 : Rat) < 0 := by assumption
         exact lt_irrefl 0 hz)
      | (have hneg2 : ((base + pen : Int) : Rat) < 0 := by assumption
         have hden : (0 : Rat) < ((max skillMax 100 : Nat) : Rat) := by
           have ha : 100 ≤ max skillMax 100 := le_max_right _ _
           have hb : (100 : Rat) ≤ ((max skillMax 100 : Nat) : Rat) := by
             exact_mod_cast ha
           linarith
         refine ⟨le_max_right _ _, max_le ?_ (by norm_num)⟩
         exact le_trans (le_of_lt (div_neg_of_neg_of_pos hneg2 hden))
           (by norm_num))
      | (refine ⟨le_trans ((by norm_num) : (-3 / 4 : Rat) ≤ 0)
            (clampRat_bounds ?_).1, (clampRat_bounds ?_).2⟩ <;>
          norm_num)

/-- The binary-spell multiplier `1 - factor` therefore always
lies in `[1/4, 7/4]`: binary scaling in `magicHitChance100` can
shrink a chance to a quarter or grow it by three quarters, never
flip its sign through the factor alone. -/
theorem one_sub_spellResistChance_bounds (base pen : Int)
    (skillMax caster : Nat) (innate vPlayer : Bool) (diff : Int) :
    1 / 4 ≤ 1 - spellResistChance base pen skillMax caster innate
        vPlayer diff ∧
      1 - spellResistChance base pen skillMax caster innate vPlayer diff
        ≤ 7 / 4 := by
  obtain ⟨h1, h2⟩ :=
    spellResistChance_bounds base pen skillMax caster innate vPlayer diff
  constructor <;> linarith

/-- No resistance and no penetration give factor 0 (innate term
off), for any skill maximum, caster level, victim kind, or level
difference. -/
theorem spellResistChance_zero (skillMax caster : Nat) (vPlayer : Bool)
    (diff : Int) :
    spellResistChance 0 0 skillMax caster false vPlayer diff = 0 := by
  norm_num [spellResistChance, clampRat]

/-- A penetration-driven negative is zeroed when the base itself
is non-negative: base 10 with penetration -20 reads factor 0,
not a vulnerability. (EXC-CBT-6 CLOSED: this arm is live in Rust
extraction via the `rd-pen-zero` vector.) -/
theorem spellResistChance_penetration_zeroed (skillMax caster : Nat)
    (vPlayer : Bool) (diff : Int) :
    spellResistChance 10 (-20) skillMax caster false vPlayer diff
      = 0 := by
  norm_num [spellResistChance, clampRat]

/-- EXC-CBT-6 fix pin (CLOSED): penetration -50 on base 100 reads
`(100 - 50) * (3/20) / 60 = 1/8` — the `probe_506` numbers at the
model. -/
theorem spellResistChance_penetration_pin :
    spellResistChance 100 (-50) 300 60 false false 0 = 1 / 8 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-- Negative-arm pin: base -50 over a 100 denominator is exactly
`-1/2`, above the `-3/4` floor. -/
theorem spellResistChance_negative_pin :
    spellResistChance (-50) 0 100 60 false false 0 = -1 / 2 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-- Negative floor pin: base -1000 would give -10, and the arm
returns the `-3/4` floor instead. -/
theorem spellResistChance_negative_floor_pin :
    spellResistChance (-1000) 0 100 60 false false 0 = -3 / 4 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-- Positive-arm scale pin: base 100 at caster level 60 gives
`100 * (3/20) / 60 = 1/4`. -/
theorem spellResistChance_positive_pin :
    spellResistChance 100 0 300 60 false false 0 = 1 / 4 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-- Positive clamp pin: base 10000 at caster level 1 is clamped
to `3/4`. -/
theorem spellResistChance_positive_clamp_pin :
    spellResistChance 10000 0 300 1 false false 0 = 3 / 4 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-- Innate-term pin: at caster level 63 the truncation is exact
(`8 * 21 * 63 / 63 = 168`), and `168 * (3/20) / 63 = 2/5`. -/
theorem spellResistChance_innate_pin :
    spellResistChance 0 0 300 63 true false 21 = 2 / 5 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-- The innate truncation runs toward zero, not down: at caster
level 8 and difference -1 the term is the truncation of `-64/63`,
namely -1 (a floor would give -2), so base 20 reads
`19 * (3/20) / 8 = 57/160`. -/
theorem spellResistChance_innate_trunc_pin :
    spellResistChance 20 0 300 8 true false (-1) = 57 / 160 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-- Player victims skip the innate term entirely: the previous
pin with a player victim reads the unadjusted
`20 * (3/20) / 8 = 3/8`. -/
theorem spellResistChance_innate_player_ignored_pin :
    spellResistChance 20 0 300 8 true true (-1) = 3 / 8 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-- A level-0 caster divides as level 1 (the `max casterLevel 1`
guard; U7 asks whether such a caster is reachable): base 4 reads
`4 * (3/20) / 1 = 3/5`. -/
theorem spellResistChance_caster_zero_pin :
    spellResistChance 4 0 300 0 false false 0 = 3 / 5 := by
  norm_num [spellResistChance, clampRat, ratTrunc, ratFloor]

/-! ## CBT-5 magic hit chance and outcome (CBT-16 input, CBT-19) -/

/-- CBT-19 on the magic path: ALWAYS_HIT returns 10000,
outside the `[100, 9900]` clamp. -/
theorem magicHitChance100_alwaysHit (inp : MagicHitInputs) :
    magicHitChance100 { inp with alwaysHit := true } = 10000 := by
  simp [magicHitChance100]

/-- Off ALWAYS_HIT, the magic hit chance is clamped to
`[100, 9900]` hundredths. -/
theorem magicHitChance100_bounds_of_not_always (inp : MagicHitInputs)
    (h : inp.alwaysHit = false) :
    100 ≤ magicHitChance100 inp ∧ magicHitChance100 inp ≤ 9900 := by
  simp only [magicHitChance100, h]
  exact clampInt_bounds (by norm_num)

/-- Combined hundredths bounds: `[100, 10000]` covers both the
clamp and the ALWAYS_HIT value. -/
theorem magicHitChance100_bounds (inp : MagicHitInputs) :
    100 ≤ magicHitChance100 inp ∧ magicHitChance100 inp ≤ 10000 := by
  cases h : inp.alwaysHit
  · have hb := magicHitChance100_bounds_of_not_always inp h
    omega
  · have hrw : magicHitChance100 inp = 10000 := by
      simp [magicHitChance100, h]
    rw [hrw]
    norm_num

/-- CBT-5 level-base pins on `magicFixture`: even level (9600);
difference 2 still shallow (9400); the kink at difference 3 —
creature victims drop by the 11 slope (8300), player victims by
the 7 slope (8700); the base floor at 22 (2200 at difference 10
into a creature, where the raw base is 6, and still 2200 at
difference 100); player difference 10 above the floor (3800);
and a negative difference over 100 percent hitting the top clamp
(9900 at difference -10). -/
theorem magicHitChance100_level_pins :
    magicHitChance100 magicFixture = 9600 ∧
      magicHitChance100 { magicFixture with levelDiff := 2 } = 9400 ∧
        magicHitChance100 { magicFixture with levelDiff := 3 } = 8300 ∧
          magicHitChance100
            { magicFixture with
              victimIsPlayer := true, levelDiff := 3 } = 8700 ∧
            magicHitChance100 { magicFixture with levelDiff := 10 }
                = 2200 ∧
              magicHitChance100 { magicFixture with levelDiff := 100 }
                  = 2200 ∧
                magicHitChance100
                  { magicFixture with
                    victimIsPlayer := true, levelDiff := 10 } = 3800 ∧
                  magicHitChance100 { magicFixture with levelDiff := -10 }
                      = 9900 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [magicHitChance100, magicFixture, moddedValue, spellModApply,
      trunc100, ratTrunc, ratFloor, clampInt]

/-- The base floor binds before spell-mods, not after them: at
level difference 10 into a creature the raw base 6 floors to 22
first, and a 100 percent mod then doubles it to 4400. (Flooring
after the mod would read 2200.) -/
theorem magicHitChance100_floor_before_mods :
    magicHitChance100
      { magicFixture with
        levelDiff := 10, casterIsPlayer := true,
        resistMissMods := ⟨0, 100⟩ } = 4400 := by
  norm_num [magicHitChance100, magicFixture, moddedValue, spellModApply,
    trunc100, ratTrunc, ratFloor, clampInt]

/-- Individual term pins, one point each against the 9600
fixture: the victim attacker-spell-hit aura adds; AoE avoidance
subtracts only on an area spell (CBT-7 gate, still 9600 without
it); the mechanic resist subtracts only for a nonzero mechanic;
the debuff resist subtracts; and the attacker spell-hit sum adds
(the CBT-16 live-sum input). -/
theorem magicHitChance100_term_pins :
    magicHitChance100
        { magicFixture with victimAttackerSpellHit := 1 } = 9700 ∧
      magicHitChance100
          { magicFixture with
            isAoE := true, victimAoEAvoidance := 1 } = 9500 ∧
        magicHitChance100 { magicFixture with victimAoEAvoidance := 1 }
            = 9600 ∧
          magicHitChance100
            { magicFixture with
              mechanic := 1, mechanicResist := 1 } = 9500 ∧
            magicHitChance100 { magicFixture with mechanicResist := 1 }
                = 9600 ∧
              magicHitChance100 { magicFixture with debuffResist := 1 }
                  = 9500 ∧
                magicHitChance100 { magicFixture with attackerSpellHit := 1 }
                    = 9700 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [magicHitChance100, magicFixture, moddedValue, spellModApply,
      trunc100, ratTrunc, ratFloor, clampInt]

/-- Binary scaling pins (CBT-6 factor applied): a resist factor
of `1/4` takes the 9600 fixture to 7200, and a vulnerability
factor of `-1/4` grows it past the top clamp (raw 12000, reads
9900). -/
theorem magicHitChance100_binary_pins :
    magicHitChance100
        { magicFixture with
          isBinary := true, binaryResist := 1 / 4 } = 7200 ∧
      magicHitChance100
        { magicFixture with
          isBinary := true, binaryResist := -1 / 4 } = 9900 := by
  refine ⟨?_, ?_⟩ <;> norm_num [magicHitChance100, magicFixture,
    moddedValue, spellModApply, trunc100, ratTrunc, ratFloor, clampInt]

/-- The final hundredths conversion truncates: a 1 percent mod
on the 96 base gives `96.96` percent, read as 9696, not 9697. -/
theorem magicHitChance100_trunc_pin :
    magicHitChance100
      { magicFixture with
        casterIsPlayer := true, resistMissMods := ⟨0, 1⟩ } = 9696 := by
  norm_num [magicHitChance100, magicFixture, moddedValue, spellModApply,
    trunc100, ratTrunc, ratFloor, clampInt]

/-- Bottom clamp pin: the floored base 22 with a -30 attacker
spell-hit sum gives raw -800 hundredths, read as the 100 floor. -/
theorem magicHitChance100_clamp_low_pin :
    magicHitChance100
      { magicFixture with
        levelDiff := 10, attackerSpellHit := -30 } = 100 := by
  norm_num [magicHitChance100, magicFixture, moddedValue, spellModApply,
    trunc100, ratTrunc, ratFloor, clampInt]

/-- Resist-roll threshold, resist side: the outcome is resist
exactly below the miss width `10000 - hit100`. -/
theorem magicOutcome_resist_iff (hit : Int) (roll : Nat) :
    magicOutcome hit roll = .resist ↔ (roll : Int) < 10000 - hit := by
  unfold magicOutcome
  split_ifs <;> simp_all

/-- The magic outcome is always one of its two values. -/
theorem magicOutcome_cases (hit : Int) (roll : Nat) :
    magicOutcome hit roll = .resist ∨ magicOutcome hit roll = .none := by
  unfold magicOutcome
  split <;> simp

/-- Resist-roll threshold, hit side: the outcome is a hit
exactly at or above the miss width. -/
theorem magicOutcome_none_iff (hit : Int) (roll : Nat) :
    magicOutcome hit roll = .none ↔ 10000 - hit ≤ (roll : Int) := by
  unfold magicOutcome
  split_ifs <;> simp_all
  omega

/-- Roll monotonicity at a fixed hit width: any roll at or below
a resisting roll also resists. -/
theorem magicOutcome_mono_roll {hit : Int} {r1 r2 : Nat} (h : r2 ≤ r1)
    (hr : magicOutcome hit r1 = .resist) :
    magicOutcome hit r2 = .resist := by
  rw [magicOutcome_resist_iff] at hr ⊢
  have hc : (r2 : Int) ≤ (r1 : Int) := by exact_mod_cast h
  omega

/-- Threshold pins: at hit 9600 the miss width is 400 (399
resists, 400 hits, and the inclusive top roll 10000 hits); at
the ALWAYS_HIT width roll 0 already hits; and at the clamp
floor 100 the width is 9900 with both edges as shown. -/
theorem magicOutcome_pins :
    magicOutcome 9600 399 = .resist ∧ magicOutcome 9600 400 = .none ∧
      magicOutcome 9600 10000 = .none ∧ magicOutcome 10000 0 = .none ∧
        magicOutcome 100 9899 = .resist ∧
          magicOutcome 100 9900 = .none := by
  decide

/-- Composed CBT-19: a spell whose hit chance came from the
ALWAYS_HIT arm never resists, at any roll. -/
theorem magicOutcome_alwaysHit_composed (inp : MagicHitInputs)
    (roll : Nat) :
    magicOutcome (magicHitChance100 { inp with alwaysHit := true }) roll
      = .none := by
  rw [magicHitChance100_alwaysHit]
  exact (magicOutcome_none_iff 10000 roll).mpr (by omega)

/-! ## EXC-CBT-18 per-effect mechanic resist -/

/-- Same-mechanic effects never roll: the oracle's
`effectMechanic != spell->Mechanic` conjunct (`Unit.cpp:2604`)
keeps whole-spell effects for the whole-spell band. -/
theorem isEffectResist_same_mechanic (m : Nat) (c : EffectResistCase)
    (h : c.mech = m) : isEffectResist m c = false := by
  unfold isEffectResist
  simp [h]

/-- Mechanic-0 effects never roll. -/
theorem isEffectResist_zero_mech (m : Nat) (c : EffectResistCase)
    (h : c.mech = 0) : isEffectResist m c = false := by
  unfold isEffectResist
  simp [h]

/-- Zero resistance never strips: `irand(0, 99) < 0` is empty
(`Unit.cpp:2606-2608`, strict). -/
theorem isEffectResist_zero_resist (m : Nat) (c : EffectResistCase)
    (h : c.resist = 0) : isEffectResist m c = false := by
  unfold isEffectResist
  simp [h]

/-- Full resistance always strips a foreign-mechanic effect:
every `0..99` roll falls under 100. -/
theorem isEffectResist_full_resist {m mech roll : Nat}
    (h1 : mech ≠ 0) (h2 : mech ≠ m) (h3 : roll < 100) :
    isEffectResist m ⟨mech, 100, roll⟩ = true := by
  have hlt : (roll : Int) < 100 := by exact_mod_cast h3
  unfold isEffectResist
  simp [h1, h2, hlt]

/-- Resist-roll threshold pins: roll 42 under 100 strips, roll
100 does not, and a same-mechanic effect at full resist still
lands. -/
theorem isEffectResist_pins :
    isEffectResist 0 ⟨7, 100, 42⟩ = true ∧
      isEffectResist 0 ⟨7, 100, 100⟩ = false ∧
        isEffectResist 7 ⟨7, 100, 42⟩ = false := by
  decide

/-- The mask preserves the case-list length. -/
theorem effectResistMask_length (m : Nat) (cs : List EffectResistCase) :
    (effectResistMask m cs).length = cs.length := by
  simp [effectResistMask]

/-- Mask membership pins: a fully resisted foreign effect marks
its slot while the mechanic-free slot stays clear. -/
theorem effectResistMask_pins :
    effectResistMask 0 [⟨7, 100, 42⟩, ⟨0, 100, 42⟩] = [true, false] := by
  decide

/-! ## CBT-9 partial-resist table and roll -/

/-- Table spot pins: the first row, the resistance-70 row, the
resistance-90 row, and the last row, bucket for bucket. -/
theorem partialResistRow_pins :
    partialResistRow 0 = ⟨0, 0, 0, 0, 100, 0⟩ ∧
      partialResistRow 7 = ⟨0, 2, 13, 37, 37, 18⟩ ∧
        partialResistRow 9 = ⟨1, 3, 17, 46, 36, 23⟩ ∧
          partialResistRow 30 = ⟨25, 55, 16, 3, 1, 75⟩ := by
  decide

/-- Every index from 30 on returns the last row (the wildcard
arm); `partialResistIndex` never produces them. -/
theorem partialResistRow_default (k : Nat) :
    partialResistRow (k + 30) = ⟨25, 55, 16, 3, 1, 75⟩ := rfl

/-- Bucket sums range over `[89, 103]`: the table's rows do not
all sum to 100, in the model exactly as in the Rust and C++
tables (which are row-identical). Nothing is normalized here. -/
theorem partialResistRow_sum_range :
    ∀ i, i < 31 → 89 ≤ (partialResistRow i).r100
        + (partialResistRow i).r75 + (partialResistRow i).r50
        + (partialResistRow i).r25 + (partialResistRow i).r0 ∧
      (partialResistRow i).r100 + (partialResistRow i).r75
        + (partialResistRow i).r50 + (partialResistRow i).r25
        + (partialResistRow i).r0 ≤ 103 := by
  decide

/-- Exactly which rows fail to sum to 100: rows 2, 7, 9, 11, 13,
21, 22, 23, and 28 (sums 101, 89, 103, 99, 101, 99, 99, 101, and
101). The resistance-70 row singled out in both sources is the
deepest dip, not the only irregular row; interpolation between
these rows inherits the irregularity, pinned as-is. -/
theorem partialResistRow_sum_eq_100_iff :
    ∀ i, i < 31 → ((partialResistRow i).r100 + (partialResistRow i).r75
        + (partialResistRow i).r50 + (partialResistRow i).r25
        + (partialResistRow i).r0 = 100 ↔
      i ∉ [2, 7, 9, 11, 13, 21, 22, 23, 28]) := by
  decide

/-- The chance breakpoints strictly increase row to row, so the
interpolation divisor in `partialResistOutcome` never vanishes
on a reachable index. -/
theorem partialResistRow_chance_strictMono :
    ∀ i, i < 30 → (partialResistRow i).chance
      < (partialResistRow (i + 1)).chance := by
  decide

/-- No breakpoint exceeds the last row's 75, matching the
`spellResistChance` cap of `3/4`. -/
theorem partialResistRow_chance_le_75 :
    ∀ i, i < 31 → (partialResistRow i).chance ≤ 75 := by
  decide

/-- The covering-row search always lands in `[1, 30]`: a found
row comes from the searched range, and the fallback is row 30. -/
theorem partialResistIndex_bounds (pct : Rat) :
    1 ≤ partialResistIndex pct ∧ partialResistIndex pct ≤ 30 := by
  unfold partialResistIndex
  cases h : (List.range' 1 30).find?
      (fun i => pct ≤ ((partialResistRow i).chance : Rat)) with
  | none => simp
  | some i =>
      have hmem : i ∈ List.range' 1 30 := List.mem_of_find?_eq_some h
      rw [List.mem_range'] at hmem
      simp
      omega

/-- Covering-row pins at the breakpoint edges: percents 0 and 3
take row 1 (the breakpoint 3 covers equality), 4 and 5 take
row 2, 50 takes row 20, 75 still finds row 30 by search, 76
falls back to row 30, and a negative percent takes row 1. -/
theorem partialResistIndex_pins :
    partialResistIndex 0 = 1 ∧ partialResistIndex 3 = 1 ∧
      partialResistIndex 4 = 2 ∧ partialResistIndex 5 = 2 ∧
        partialResistIndex 50 = 20 ∧ partialResistIndex 75 = 30 ∧
          partialResistIndex 76 = 30 ∧
            partialResistIndex (-5 : Rat) = 1 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> decide

/-- Interpolation at coefficient 0 is the previous row's bucket. -/
theorem resistInterp_zero (p n : Nat) : resistInterp p n 0 = (p : Rat) := by
  unfold resistInterp
  ring

/-- Interpolation at coefficient 1 is the next row's bucket. -/
theorem resistInterp_one (p n : Nat) : resistInterp p n 1 = (n : Rat) := by
  unfold resistInterp
  ring

/-- Interpolation midpoint pin. -/
theorem resistInterp_mid_pin : resistInterp 0 10 (1 / 2) = 5 := by
  norm_num [resistInterp]

/-- The four DoT spell ids exempt from the one-tenth rule are
exactly the named breath and aura spells. -/
theorem isDotFullResistId_iff (s : Nat) :
    isDotFullResistId s = true ↔
      s = 23461 ∨ s = 24818 ∨ s = 25812 ∨ s = 28531 := by
  simp only [isDotFullResistId]
  simp
  tauto

/-- The outcome is always one of the seven signed quarter
steps. -/
theorem partialResistOutcome_mem (c : Rat) (dot : Bool) (id roll : Nat) :
    partialResistOutcome c dot id roll ∈
      [(-3 / 4 : Rat), -1 / 2, -1 / 4, 0, 1 / 4, 1 / 2, 3 / 4] := by
  simp only [partialResistOutcome]
  split_ifs <;> simp
  all_goals norm_num

/-- The outcome factor therefore always lies in `[-3/4, 3/4]`,
matching the `spellResistChance` bounds on its input. -/
theorem partialResistOutcome_bounds (c : Rat) (dot : Bool)
    (id roll : Nat) :
    -3 / 4 ≤ partialResistOutcome c dot id roll ∧
      partialResistOutcome c dot id roll ≤ 3 / 4 := by
  have h := partialResistOutcome_mem c dot id roll
  simp only [List.mem_cons, List.mem_nil_iff, or_false] at h
  rcases h with h | h | h | h | h | h | h <;> rw [h] <;> norm_num

/-- Row-30 bucket thresholds at the maximal factor `3/4`: the
coefficient is 1, so the interpolated buckets are row 30 itself
(25, 55, 16, 3) and the cumulative edges are 80, 96, and 99.
Roll 99 is the first unresisted hit. -/
theorem partialResistOutcome_row30_thresholds :
    partialResistOutcome (3 / 4 : Rat) false 0 0 = 3 / 4 ∧
      partialResistOutcome (3 / 4 : Rat) false 0 79 = 3 / 4 ∧
        partialResistOutcome (3 / 4 : Rat) false 0 80 = 1 / 2 ∧
          partialResistOutcome (3 / 4 : Rat) false 0 95 = 1 / 2 ∧
            partialResistOutcome (3 / 4 : Rat) false 0 96 = 1 / 4 ∧
              partialResistOutcome (3 / 4 : Rat) false 0 98 = 1 / 4 ∧
                partialResistOutcome (3 / 4 : Rat) false 0 99 = 0 := by
  have hidx : partialResistIndex 75 = 30 := by decide
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [partialResistOutcome, hidx, resistInterp, partialResistRow,
      isDotFullResistId]

/-- Vulnerability mirrors the same thresholds through 0: factor
`-3/4` amplifies by the row-30 magnitudes with the sign flipped. -/
theorem partialResistOutcome_negative_thresholds :
    partialResistOutcome (-3 / 4 : Rat) false 0 0 = -3 / 4 ∧
      partialResistOutcome (-3 / 4 : Rat) false 0 80 = -1 / 2 ∧
        partialResistOutcome (-3 / 4 : Rat) false 0 99 = 0 := by
  have hidx : partialResistIndex 75 = 30 := by decide
  refine ⟨?_, ?_, ?_⟩ <;> norm_num [partialResistOutcome, hidx,
    resistInterp, partialResistRow, isDotFullResistId]

/-- Half-factor thresholds, direct and DoT: at factor `1/2` the
percent is 50, row 20 applies whole (edges 27, 75, 96); as a DoT
the percent tenths to 5, row 2 applies whole (edges 1, 5, 17). -/
theorem partialResistOutcome_half_thresholds :
    partialResistOutcome (1 / 2 : Rat) false 0 26 = 3 / 4 ∧
      partialResistOutcome (1 / 2 : Rat) false 0 27 = 1 / 2 ∧
        partialResistOutcome (1 / 2 : Rat) false 0 75 = 1 / 4 ∧
          partialResistOutcome (1 / 2 : Rat) false 0 96 = 0 ∧
            partialResistOutcome (1 / 2 : Rat) true 0 0 = 3 / 4 ∧
              partialResistOutcome (1 / 2 : Rat) true 0 1 = 1 / 2 ∧
                partialResistOutcome (1 / 2 : Rat) true 0 5 = 1 / 4 ∧
                  partialResistOutcome (1 / 2 : Rat) true 0 17 = 0 := by
  have h50 : partialResistIndex 50 = 20 := by decide
  have h5 : partialResistIndex 5 = 2 := by decide
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    norm_num [partialResistOutcome, h50, h5, resistInterp,
      partialResistRow, isDotFullResistId]

/-- An exempt DoT id uses the full percent: factor `1/2` as
spell 23461 lands on row 20 like a direct hit, where the
one-tenth version above read `1/2` at roll 1 and 0 at roll 27. -/
theorem partialResistOutcome_dot_exempt :
    partialResistOutcome (1 / 2 : Rat) true 23461 1 = 3 / 4 ∧
      partialResistOutcome (1 / 2 : Rat) true 23461 27 = 1 / 2 := by
  have h50 : partialResistIndex 50 = 20 := by decide
  refine ⟨?_, ?_⟩ <;> norm_num [partialResistOutcome, h50, resistInterp,
    partialResistRow, isDotFullResistId]

/-- True interpolation between rows: factor `1/25` is percent 4,
halfway (coefficient `1/2`) between breakpoint 3 and 5, so the
buckets interpolate to `0, 1/2, 3, 9` with cumulative edges at
`1/2`, `7/2`, and `25/2` — roll 0 still takes the top bucket
(the 100 bucket folds into the 75 outcome), roll 1 the half,
roll 4 the quarter, roll 13 nothing. -/
theorem partialResistOutcome_interp_thresholds :
    partialResistOutcome (1 / 25 : Rat) false 0 0 = 3 / 4 ∧
      partialResistOutcome (1 / 25 : Rat) false 0 1 = 1 / 2 ∧
        partialResistOutcome (1 / 25 : Rat) false 0 4 = 1 / 4 ∧
          partialResistOutcome (1 / 25 : Rat) false 0 13 = 0 := by
  have h4 : partialResistIndex 4 = 2 := by decide
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [partialResistOutcome, h4,
    resistInterp, partialResistRow, isDotFullResistId]

/-! ## CBT-11 spell crit -/

/-- The per-class intellect-crit table, row for row: paladin and
mage share a row; priest, shaman, warlock, and druid have their
own; classes 0, 1, 3, 4, 6, 10 take the default row. Decimals are
exact (`37/10` is 3.7, `1477/100` is 14.77, and so on). -/
theorem critData_table :
    critData 0 = ⟨0, 0, 10⟩ ∧ critData 1 = ⟨0, 0, 10⟩ ∧
      critData 2 = ⟨37 / 10, 1477 / 100, 13 / 20⟩ ∧
        critData 3 = ⟨0, 0, 10⟩ ∧ critData 4 = ⟨0, 0, 10⟩ ∧
          critData 5 = ⟨297 / 100, 1003 / 100, 41 / 50⟩ ∧
            critData 6 = ⟨0, 0, 10⟩ ∧
              critData 7 = ⟨177 / 50, 1151 / 100, 4 / 5⟩ ∧
                critData 8 = ⟨37 / 10, 1477 / 100, 13 / 20⟩ ∧
                  critData 9 = ⟨159 / 50, 113 / 10, 41 / 50⟩ ∧
                    critData 10 = ⟨0, 0, 10⟩ ∧
                      critData 11 = ⟨333 / 100, 1241 / 100, 79 / 100⟩ := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> rfl

/-- Class ids above 11 clamp to the druid row (the Rust index
clamp; the oracle indexes directly, so extraction supplies real
class ids). -/
theorem critData_of_ge_11 {c : Nat} (h : 11 ≤ c) :
    critData c = ⟨333 / 100, 1241 / 100, 79 / 100⟩ := by
  unfold critData
  rw [min_eq_right h]
  rfl

/-- Creature intellect crit is the flat 5, whatever the class,
intellect, or level inputs say. -/
theorem spellCritFromIntellect_creature (c : Nat) (i : Rat) (l : Nat) :
    spellCritFromIntellect false c i l = 5 := rfl

/-- Intellect crit is never negative: the player arm floors at
0 and the creature arm is 5. -/
theorem spellCritFromIntellect_nonneg (p : Bool) (c : Nat) (i : Rat)
    (l : Nat) : 0 ≤ spellCritFromIntellect p c i l := by
  unfold spellCritFromIntellect
  split
  · exact le_max_right _ _
  · norm_num

/-- Intellect pins: a zero-intellect mage and priest read their
row bases (`37/10`, `297/100`); a warrior on the default row with
intellect 100 at level 1 reads `100 / (0 + 10 * 1) = 10`; and a
level-0 warlock with intellect 113 reads
`159/50 + 113 / (113/10) = 659/50`. -/
theorem spellCritFromIntellect_pins :
    spellCritFromIntellect true 8 0 60 = 37 / 10 ∧
      spellCritFromIntellect true 5 0 60 = 297 / 100 ∧
        spellCritFromIntellect true 1 100 1 = 10 ∧
          spellCritFromIntellect true 9 113 0 = 659 / 50 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;>
    norm_num [spellCritFromIntellect, critData]

/-- The player floor binds: deeply negative intellect at level
60 still reads 0, not a negative crit chance. -/
theorem spellCritFromIntellect_floor_pin :
    spellCritFromIntellect true 8 (-1000) 60 = 0 := by
  norm_num [spellCritFromIntellect, critData]

/-- The Rust spell-crit percent for a non-player caster is the
intellect value plus the store and roll-time terms, mods skipped
(JEF-505: 57 plus school-masked 71, the victim 179 flat on
non-positive spells, and the Shatter total). -/
theorem rustSpellCritPercent_not_player (i : Bool) (mods : ModSums)
    (f : Rat) (a57 a71 v179 : Int) (s : Rat) :
    rustSpellCritPercent false i mods f a57 a71 v179 false s
      = f + (a57 : Rat) + (a71 : Rat) + (v179 : Rat) + s := by
  simp [rustSpellCritPercent, moddedValue]

/-- Zero mods make the Rust spell-crit percent the plain sum on
either side of the gate, the positive spell dropping the victim
term. -/
theorem rustSpellCritPercent_zero_mods (p i : Bool) (f : Rat)
    (a57 a71 v179 : Int) (s : Rat) :
    rustSpellCritPercent p i ⟨0, 0⟩ f a57 a71 v179 true s
      = f + (a57 : Rat) + (a71 : Rat) + s := by
  simp [rustSpellCritPercent, moddedValue_zero_mods]

/-- No final floor on the Rust percent, pinned as-is: a -10 aura
sum on a zero intellect value reads -10 (the roll against it
simply never crits). -/
theorem rustSpellCritPercent_no_floor_pin :
    rustSpellCritPercent false false ⟨0, 0⟩ 0 (-10) 0 0 false 0
      = -10 := by
  simp [rustSpellCritPercent, moddedValue]

/-- JEF-505 composition: the live store reads 57 plus the
school-masked 71 under zero mods. -/
theorem rustSpellCritPercent_aura57_71_add :
    rustSpellCritPercent true false ⟨0, 0⟩ 3 4 5 0 false 0 = 12 := by
  norm_num [rustSpellCritPercent, moddedValue_zero_mods, spellModApply]

/-- JEF-505 victim term: the 179 flat lands on a non-positive
spell. -/
theorem rustSpellCritPercent_victim179_hits {M : ModSums} :
    rustSpellCritPercent true true M 3 0 0 6 false 0 = 9 := by
  norm_num [rustSpellCritPercent, moddedValue]

/-- JEF-505 victim term: a positive spell drops the 179 flat. -/
theorem rustSpellCritPercent_victim179_positive_drops {M : ModSums} :
    rustSpellCritPercent true true M 3 0 0 6 true 0 = 3 := by
  norm_num [rustSpellCritPercent, moddedValue]

/-- JEF-505 Shatter term: the frozen-victim script total lands in
the percent. -/
theorem rustSpellCritPercent_shatter_adds {M : ModSums} :
    rustSpellCritPercent true true M 3 0 0 0 false 7 = 10 := by
  norm_num [rustSpellCritPercent, moddedValue]

/-- Damage crit gates, each one sufficient to refuse the roll: a
DoT, a non-magic class (melee shown — JEF-507 closed EXC-CBT-7
for the damage path via `meleeSpellCrit` below; this def stays
the magic-only roll), the CANT_CRIT bit, and non-positive
damage (JEF-341 adds the CANT_CRIT gate, IGNORE_MODS still
rolls). -/
theorem damageSpellCrit_gates (ch r : Rat) :
    damageSpellCrit true .magic false true ch r = false ∧
      damageSpellCrit false .melee false true ch r = false ∧
        damageSpellCrit false .magic true true ch r = false ∧
          damageSpellCrit false .magic false false ch r = false := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> simp [damageSpellCrit]

/-- A damage roll at or above the chance never crits (strict
threshold). -/
theorem damageSpellCrit_of_roll_ge {ch r : Rat} (h : ch ≤ r)
    (dot : Bool) (c : DmgClass) (cc dp : Bool) :
    damageSpellCrit dot c cc dp ch r = false := by
  have hn : ¬ r < ch := not_lt.mpr h
  simp [damageSpellCrit, hn]

/-- With every gate open, a roll strictly under the chance
crits. -/
theorem damageSpellCrit_of_roll_lt {ch r : Rat} (h : r < ch) :
    damageSpellCrit false .magic false true ch r = true := by
  simp [damageSpellCrit, h]

/-- JEF-507 melee percent: a player attacker reads its field
plus the skill adjustment, victim, and school terms under zero
mods (victim player shown, diff 0). -/
theorem rustMeleeSpellCritPercent_player_zero_mods :
    rustMeleeSpellCritPercent true true 20 0 0 7 3 true false ⟨0, 0⟩
      = 30 := by
  norm_num [rustMeleeSpellCritPercent, moddedValue_zero_mods, spellModApply]

/-- JEF-507 melee percent: a creature attacker reads flat 5
plus its 52 sum (JEF-342 arm), then adjustment, victim, and
school. -/
theorem rustMeleeSpellCritPercent_creature :
    rustMeleeSpellCritPercent false true 0 0 4 7 3 true false ⟨0, 0⟩
      = 19 := by
  norm_num [rustMeleeSpellCritPercent, moddedValue_zero_mods, spellModApply]

/-- JEF-507 melee percent: the downhill skill arm scales the
difference at a fifth against creature victims. -/
theorem rustMeleeSpellCritPercent_downhill :
    rustMeleeSpellCritPercent true false 10 (-15) 0 0 0 true false ⟨0, 0⟩
      = 7 := by
  norm_num [rustMeleeSpellCritPercent, moddedValue_zero_mods, spellModApply]

/-- Melee-spell crit gates: CANT_CRIT suppresses even a sitting
victim, and non-positive damage refuses (oracle order: the
CANT_CRIT gate precedes the class arms). -/
theorem meleeSpellCrit_gates (ch r : Rat) :
    meleeSpellCrit true true true ch r = false ∧
      meleeSpellCrit false false false ch r = false := by
  refine ⟨?_, ?_⟩ <;> simp [meleeSpellCrit]

/-- A sitting player victim always crits with every other gate
open, even with the roll above the chance. -/
theorem meleeSpellCrit_sitting {ch r : Rat} :
    meleeSpellCrit true false true ch r = true := by
  simp [meleeSpellCrit]

/-- A roll at or above the chance never crits without the
sitting verdict (strict threshold). -/
theorem meleeSpellCrit_of_roll_ge {ch r : Rat} (h : ch ≤ r)
    (cc dp : Bool) : meleeSpellCrit false cc dp ch r = false := by
  have hn : ¬ r < ch := not_lt.mpr h
  simp [meleeSpellCrit, hn]

/-- With every melee gate open and no sitting verdict, a roll
strictly under the chance crits. -/
theorem meleeSpellCrit_of_roll_lt {ch r : Rat} (h : r < ch) :
    meleeSpellCrit false false true ch r = true := by
  simp [meleeSpellCrit, h]

/-- Heal crit gates: CANT_CRIT and non-positive healing
(JEF-341: IGNORE_MODS still rolls, only the mod is skipped). -/
theorem healSpellCrit_gates (ch r : Rat) :
    healSpellCrit true true ch r = false ∧
      healSpellCrit false false ch r = false := by
  refine ⟨?_, ?_⟩ <;> simp [healSpellCrit]

/-- A heal roll at or above the chance never crits. -/
theorem healSpellCrit_of_roll_ge {ch r : Rat} (h : ch ≤ r)
    (cc hp : Bool) : healSpellCrit cc hp ch r = false := by
  have hn : ¬ r < ch := not_lt.mpr h
  simp [healSpellCrit, hn]

/-- With every heal gate open, a roll strictly under the chance
crits. -/
theorem healSpellCrit_of_roll_lt {ch r : Rat} (h : r < ch) :
    healSpellCrit false true ch r = true := by
  simp [healSpellCrit, h]

/-- Shatter pays nothing against an unfrozen victim, whatever
the script rank. -/
theorem shatterBonus_not_frozen (m : Nat) : shatterBonus m false = 0 := rfl

/-- Shatter rank table against a frozen victim: 10 through 50 by
rank, and 0 for a misc value that is no rank (850 shown). -/
theorem shatterBonus_table :
    shatterBonus 849 true = 10 ∧ shatterBonus 910 true = 20 ∧
      shatterBonus 911 true = 30 ∧ shatterBonus 912 true = 40 ∧
        shatterBonus 913 true = 50 ∧ shatterBonus 850 true = 0 := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> rfl

/-- Oracle crit: casters that are creatures without a player
owner never crit, whatever the other inputs. -/
theorem cppSpellCritChance_creature_no_owner (inp : SpellCritOracleInputs) :
    cppSpellCritChance { inp with creatureWithoutPlayerOwner := true }
      = none := by
  simp [cppSpellCritChance]

/-- Oracle crit: CANT_CRIT spells never crit. -/
theorem cppSpellCritChance_cant_crit :
    cppSpellCritChance { critOracleFixture with cantCrit := true }
      = none := by
  simp [cppSpellCritChance, critOracleFixture]

/-- Oracle crit: potions and healthstones crit at the flat 10. -/
theorem cppSpellCritChance_potion :
    cppSpellCritChance { critOracleFixture with potionOrHealthstone := true }
      = some 10 := by
  simp [cppSpellCritChance, critOracleFixture]

/-- Oracle crit: the none damage class never crits (and is not
sent down the magic arm the way the Rust dispatch sends it). -/
theorem cppSpellCritChance_none_class :
    cppSpellCritChance { critOracleFixture with dmgClass := .none }
      = none := by
  simp [cppSpellCritChance, critOracleFixture]

/-- Oracle magic arm on the fixture: per-school percent 10 plus
victim attacker-crit 3 (non-positive spell) plus Shatter 5 is
18. -/
theorem cppSpellCritChance_magic_pin :
    cppSpellCritChance critOracleFixture = some 18 := by
  norm_num [cppSpellCritChance, critOracleFixture]

/-- On a positive spell the victim attacker-crit term drops:
`10 + 0 + 5 = 15`. -/
theorem cppSpellCritChance_magic_positive_pin :
    cppSpellCritChance { critOracleFixture with isPositive := true }
      = some 15 := by
  norm_num [cppSpellCritChance, critOracleFixture]

/-- The normal school reads percent 0 on the magic arm (the
zero Rust never applies, EXC-CBT-5): `0 + 3 + 5 = 8`. -/
theorem cppSpellCritChance_magic_normal_pin :
    cppSpellCritChance { critOracleFixture with normalSchool := true }
      = some 8 := by
  norm_num [cppSpellCritChance, critOracleFixture]

/-- Oracle melee arm: melee chance plus school sum off a standing
victim (9 on the fixture), the sitting-player always-crit
(`some 100`), and a wand shoot rerouted to the ranged arm over a
none-class spell (also the sitting 100). -/
theorem cppSpellCritChance_melee_pins :
    cppSpellCritChance { critOracleFixture with dmgClass := .melee }
        = some 9 ∧
      cppSpellCritChance
        { critOracleFixture with
          dmgClass := .melee, victimPlayerSitting := true } = some 100 ∧
        cppSpellCritChance
          { critOracleFixture with
            dmgClass := .none, wandRanged := true,
            victimPlayerSitting := true } = some 100 := by
  refine ⟨?_, ?_, ?_⟩ <;> norm_num [cppSpellCritChance, critOracleFixture]

/-- The oracle roll never crits when the chance is none. -/
theorem cppIsSpellCrit_none_pin (r : Rat) :
    cppIsSpellCrit { critOracleFixture with cantCrit := true } r
      = false := by
  simp [cppIsSpellCrit, cppSpellCritChance, critOracleFixture]

/-- Oracle roll threshold on the fixture (chance 18 through zero
mods): roll 17 crits, roll 18 does not — the same strict
comparison as the Rust rolls. -/
theorem cppIsSpellCrit_threshold_pins :
    cppIsSpellCrit critOracleFixture 17 = true ∧
      cppIsSpellCrit critOracleFixture 18 = false := by
  refine ⟨?_, ?_⟩ <;> norm_num [cppIsSpellCrit, cppSpellCritChance,
    critOracleFixture, moddedValue]

/-- The sitting always-crit survives the spell-mod at zero mods:
roll 99 still crits under `some 100`. -/
theorem cppIsSpellCrit_sitting_pin :
    cppIsSpellCrit
      { critOracleFixture with
        dmgClass := .melee, victimPlayerSitting := true } 99 = true := by
  norm_num [cppIsSpellCrit, cppSpellCritChance, critOracleFixture,
    moddedValue]

/-- The oracle roll floors the modded chance at 0: a -50 percent
(no victim term, no Shatter) never crits, roll 0 included. -/
theorem cppIsSpellCrit_floor_pin :
    cppIsSpellCrit
      { critOracleFixture with
        spellCritPercent := -50, victimAttackerSpellCrit := 0,
        shatterTotal := 0 } 0 = false := by
  norm_num [cppIsSpellCrit, cppSpellCritChance, critOracleFixture,
    moddedValue]

/-! ## CBT-13 reflect -/

/-- CBT-13 characterization: a spell is reflectable exactly when
it is magic class with all five exclusion flags clear
(EXC-CBT-14 records that the positivity here is the
target-agnostic spell verdict on both sides). -/
theorem isReflectableSpell_iff (c : DmgClass)
    (a p ni nr pos : Bool) :
    isReflectableSpell c a p ni nr pos = true ↔
      c = .magic ∧ a = false ∧ p = false ∧ ni = false ∧ nr = false ∧
        pos = false := by
  simp [isReflectableSpell]
  tauto

/-- The reflect chance is the flat sum plus the school sum. -/
theorem reflectChance_eq (f s : Int) : reflectChance f s = f + s := rfl

/-- Self casts never reflect. -/
theorem reflectOutcome_same_unit (cr r : Bool) (ch : Int) (roll : Rat) :
    reflectOutcome true cr r ch roll = false := by
  simp [reflectOutcome]

/-- A non-positive reflect chance never reflects, at any roll
(the positivity test runs before the comparison). -/
theorem reflectOutcome_of_nonpos_chance {ch : Int} (h : ch ≤ 0)
    (s cr r : Bool) (roll : Rat) :
    reflectOutcome s cr r ch roll = false := by
  have hn : ¬ ch > 0 := by omega
  simp [reflectOutcome, hn]

/-- A roll at or above the chance never reflects (the chance
enters as percent points against a `[0, 100)` roll). -/
theorem reflectOutcome_of_roll_ge {ch : Int} {roll : Rat}
    (h : (ch : Rat) ≤ roll) (s cr r : Bool) :
    reflectOutcome s cr r ch roll = false := by
  have hn : ¬ roll < (ch : Rat) := not_lt.mpr h
  simp [reflectOutcome, hn]

/-- With every gate open and a roll strictly under a positive
chance, the spell reflects. -/
theorem reflectOutcome_of_roll_lt {ch : Int} {roll : Rat}
    (h : roll < (ch : Rat)) (hpos : 0 < ch) :
    reflectOutcome false true true ch roll = true := by
  simp [reflectOutcome, h, hpos]

/-- A chance of 100 or more reflects every roll in the Rust
range `[0, 100)` — no clamp on the aura sums intervenes. -/
theorem reflectOutcome_of_chance_ge_100 {ch : Int} {roll : Rat}
    (h100 : 100 ≤ ch) (hroll : roll < 100) :
    reflectOutcome false true true ch roll = true := by
  have hc : (100 : Rat) ≤ (ch : Rat) := by exact_mod_cast h100
  exact reflectOutcome_of_roll_lt (by linarith) (by omega)

/-! ## CBT-14 pushback resist -/

/-- For a non-player victim the not-lose-casting-time mod is
skipped, so the resist chance is exactly the `RESIST_PUSHBACK`
sum: the modded 100 cancels the trailing -100. -/
theorem pushbackResistChance_not_player (i : Bool) (mods : ModSums)
    (s : Int) : pushbackResistChance false i mods s = s := by
  unfold pushbackResistChance
  rw [moddedValue_not_player]
  have hr : ratTrunc (100 : Rat) = 100 := by
    norm_num [ratTrunc, ratFloor]
  rw [hr]
  omega

/-- Pushback chance pins: a flat 10 mod with aura sum 5 gives
15; a 1 percent mod on 100 gives 1; flat 1 with percent 1 gives
the truncated 102, hence 2 (the `.01` is cut by the `i32`
truncation, not rounded); and the ignore-mods bit leaves the
bare aura sum 5. -/
theorem pushbackResistChance_pins :
    pushbackResistChance true false ⟨10, 0⟩ 5 = 15 ∧
      pushbackResistChance true false ⟨0, 1⟩ 0 = 1 ∧
        pushbackResistChance true false ⟨1, 1⟩ 0 = 2 ∧
          pushbackResistChance true true ⟨10, 0⟩ 5 = 5 := by
  refine ⟨?_, ?_, ?_, ?_⟩ <;> norm_num [pushbackResistChance, moddedValue,
    spellModApply, ratTrunc, ratFloor]

/-- Pushback threshold: resisted exactly when the chance beats
the `0..99` roll (strict, both implementations). -/
theorem pushbackResisted_iff (c : Int) (r : Nat) :
    pushbackResisted c r = true ↔ c > (r : Int) := by
  simp [pushbackResisted]

/-- Non-positive chances never resist pushback. -/
theorem pushbackResisted_of_nonpos {c : Int} (h : c ≤ 0) (r : Nat) :
    pushbackResisted c r = false := by
  have hn : ¬ c > (r : Int) := by omega
  simp [pushbackResisted, hn]

/-- Chance 100 resists every roll in the `0..99` range — there
is no clamp, so chances past 99 are unconditional. -/
theorem pushbackResisted_chance_100 {r : Nat} (h : r < 100) :
    pushbackResisted 100 r = true := by
  have hc : (100 : Int) > (r : Int) := by exact_mod_cast h
  simp [pushbackResisted, hc]

/-- Boundary pins around the strict comparison and at chance 0. -/
theorem pushbackResisted_boundary_pins :
    pushbackResisted 99 99 = false ∧ pushbackResisted 99 98 = true ∧
      pushbackResisted 0 0 = false := by
  decide

/-! ## Spell-hit dispatch order (Rust shape) -/

/-- Evading victims miss every spell first, whatever else fires:
immunity, reflection, and the damage-class arms are unreachable
under the evade gate. -/
theorem spellHitDispatch_evading (i s p r : Bool) (a e d : Bool)
    (c : DmgClass) (m g : SpellMiss) :
    spellHitDispatch true i s p r a e d c m g = .evade := by
  simp [spellHitDispatch]

/-- No self exclusion on the evade gate: an evading self-cast
still misses, unlike the immunity arm. -/
theorem spellHitDispatch_evading_same_unit (i p r : Bool)
    (a e d : Bool) (c : DmgClass) (m g : SpellMiss) :
    spellHitDispatch true i true p r a e d c m g = .evade := by
  simp [spellHitDispatch]

/-- Immunity against another unit is decided second, after the
evade gate. -/
theorem spellHitDispatch_immune (p r : Bool) (a e d : Bool)
    (c : DmgClass) (m g : SpellMiss) :
    spellHitDispatch false true false p r a e d c m g = .immune := by
  simp [spellHitDispatch]

/-- Immunity beats reflection when both fire against another
unit. -/
theorem spellHitDispatch_immune_beats_reflect (p : Bool)
    (a e d : Bool) (c : DmgClass) (m g : SpellMiss) :
    spellHitDispatch false true false p true a e d c m g = .immune := by
  simp [spellHitDispatch]

/-- Reflection is decided third, before any damage-class roll.
The reflected arm carries no positivity input: the model's
`reflected` verdict already excludes positive spells (the
generator's `reflectable` conjunct), matching the port, where
the target-agnostic reflectability read keeps generally-positive
spells off the reflect roll. -/
theorem spellHitDispatch_reflected (s : Bool) (a e d : Bool)
    (c : DmgClass) (m g : SpellMiss) :
    spellHitDispatch false false s false true a e d c m g = .reflect := by
  simp [spellHitDispatch]

/-- Self-cast immunity does not short-circuit: the immunity
input is ignored for self casts, which auto-hit via the self
arm. -/
theorem spellHitDispatch_immune_same_unit (a e d : Bool)
    (m g : SpellMiss) :
    spellHitDispatch false true true false false a e d .magic m g
      = .none := by
  simp [spellHitDispatch]

/-- EXC-CBT-14 on the dispatch (NARROWED by the JEF-514 fix):
the positivity gate runs after the self arm for every damage
class, so positive melee/ranged spells take `none` without
consulting the melee result — matching the oracle's
pre-roll `none` (`SpellCaster.cpp:184`). (Self-cast melee
hits via the self arm.) -/
theorem spellHitDispatch_melee_positive (a e d : Bool)
    (m g : SpellMiss) :
    spellHitDispatch false false false true false a e d .melee m g = .none ∧
      spellHitDispatch false false false true false a e d .ranged m g = .none := by
  refine ⟨?_, ?_⟩ <;> simp [spellHitDispatch]

/-- Self casts always hit (C++ `:179-180`): once evade,
immunity, and reflection are quiet, `sameUnit` takes `none`
for every damage class without consulting any roll. -/
theorem spellHitDispatch_self (p : Bool) (a e d : Bool)
    (c : DmgClass) (m g : SpellMiss) :
    spellHitDispatch false false true p false a e d c m g = .none := by
  simp [spellHitDispatch]

/-- `none`-class spells always hit (C++ `:215-216`): the class
arm takes `none` for hostile and positive alike. -/
theorem spellHitDispatch_none_class (p : Bool) (a e d : Bool)
    (m g : SpellMiss) :
    spellHitDispatch false false false p false a e d .none m g = .none := by
  simp [spellHitDispatch]

/-- The EXC-CBT-8 magic gates (C++ `:496-504`, in oracle order):
a hostile magic spell takes `none` against a dead victim, with
`IGNORE_RESISTANCES` set, or against a `NO_SPELL_DEFENSE`
creature. -/
theorem spellHitDispatch_magic_gates (e d : Bool) (m g : SpellMiss) :
    spellHitDispatch false false false false false false e d .magic m g
        = .none ∧
      spellHitDispatch false false false false false true true d .magic m g
        = .none ∧
        spellHitDispatch false false false false false true e true .magic m g
          = .none := by
  refine ⟨?_, ?_, ?_⟩ <;> simp [spellHitDispatch]

/-- The remaining magic arms: positive magic takes a hit, and
hostile magic with every gate quiet takes the magic result. -/
theorem spellHitDispatch_magic_positive_and_rolls (m g : SpellMiss) :
    spellHitDispatch false false false true false true false false .magic m g
        = .none ∧
      spellHitDispatch false false false false false true false false .magic m g
        = g := by
  refine ⟨?_, ?_⟩ <;> simp [spellHitDispatch]

end AzerothSpec.Combat
