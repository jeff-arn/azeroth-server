import AzerothSpec.XpTheorems

/-!
Axiom audit for the slice-4 XP theorems (Phase 0, slice 4).

Every theorem in `AzerothSpec.XpTheorems` is listed below with
`#print axioms`. A clean audit prints, per theorem, either "does not
depend on any axioms" or a dependency list drawn only from
`propext`, `Classical.choice`, and `Quot.sound`. Any other entry
(a stub-proof axiom, or the native-code axiom `Lean.ofReduceBool`)
fails the slice-6 CI gate. This file is imported by the library root
so `lake build` prints the full audit on every build.
-/

/-! ## Shared helper -/
#print axioms AzerothSpec.Xp.monotone_of_le_succ

/-! ## XP-1 `grayLevel` -/
#print axioms AzerothSpec.Xp.grayLevel_of_le_five
#print axioms AzerothSpec.Xp.grayLevel_mid
#print axioms AzerothSpec.Xp.grayLevel_high
#print axioms AzerothSpec.Xp.grayLevel_le
#print axioms AzerothSpec.Xp.grayLevel_lt
#print axioms AzerothSpec.Xp.grayLevel_eq_zero_iff
#print axioms AzerothSpec.Xp.grayLevel_le_succ
#print axioms AzerothSpec.Xp.grayLevel_mono
#print axioms AzerothSpec.Xp.grayLevel_boundaries
#print axioms AzerothSpec.Xp.grayLevel_le_47_of_le_60

/-! ## XP-2 `zeroDifference` and the XP-1/XP-2 link -/
#print axioms AzerothSpec.Xp.zeroDifference_bounds
#print axioms AzerothSpec.Xp.zeroDifference_pos
#print axioms AzerothSpec.Xp.zeroDifference_cast_pos
#print axioms AzerothSpec.Xp.zeroDifference_of_ge_60
#print axioms AzerothSpec.Xp.zeroDifference_eq_17_iff
#print axioms AzerothSpec.Xp.zeroDifference_eq_5_iff
#print axioms AzerothSpec.Xp.zeroDifference_le_succ
#print axioms AzerothSpec.Xp.zeroDifference_mono
#print axioms AzerothSpec.Xp.sub_grayLevel_le_zeroDifference_of_lt_61
#print axioms AzerothSpec.Xp.sub_grayLevel_gt_zeroDifference_at_100

/-! ## XP-3 `baseGainLevelFactor` -/
#print axioms AzerothSpec.Xp.baseGainLevelFactor_above
#print axioms AzerothSpec.Xp.baseGainLevelFactor_mid
#print axioms AzerothSpec.Xp.baseGainLevelFactor_eq_zero_of_le_gray
#print axioms AzerothSpec.Xp.baseGainLevelFactor_self
#print axioms AzerothSpec.Xp.baseGainLevelFactor_cap
#print axioms AzerothSpec.Xp.baseGainLevelFactor_above_bounds
#print axioms AzerothSpec.Xp.baseGainLevelFactor_mid_pos
#print axioms AzerothSpec.Xp.baseGainLevelFactor_mid_lt_one
#print axioms AzerothSpec.Xp.baseGainLevelFactor_nonneg
#print axioms AzerothSpec.Xp.baseGainLevelFactor_eq_zero_iff_gray
#print axioms AzerothSpec.Xp.baseGainLevelFactor_mono_victim

/-! ## XP-4 `baseGain` -/
#print axioms AzerothSpec.Xp.baseGain_eq_zero_of_gray
#print axioms AzerothSpec.Xp.baseGain_self
#print axioms AzerothSpec.Xp.baseGain_prefactor_pos
#print axioms AzerothSpec.Xp.baseGain_nonneg
#print axioms AzerothSpec.Xp.baseGain_mono_mob
#print axioms AzerothSpec.Xp.baseGain_above_le

/-! ## XP-5 `xpInGroupRate` -/
#print axioms AzerothSpec.Xp.xpInGroupRate_small_values
#print axioms AzerothSpec.Xp.xpInGroupRate_tail
#print axioms AzerothSpec.Xp.xpInGroupRate_bounds
#print axioms AzerothSpec.Xp.xpInGroupRate_pos
#print axioms AzerothSpec.Xp.xpInGroupRate_of_ge_20
#print axioms AzerothSpec.Xp.xpInGroupRate_mono_small
#print axioms AzerothSpec.Xp.xpInGroupRate_antitone_tail

/-! ## Rounding helpers -/
#print axioms AzerothSpec.Xp.truncToNat_zero
#print axioms AzerothSpec.Xp.roundTiesEven_ties

/-! ## XP-6 `creatureXpGain` (EXC-1 closed by W2a) -/
#print axioms AzerothSpec.Xp.exc1PetVictimFactor_eq
#print axioms AzerothSpec.Xp.isElite_eq_false_of_rank_normal
#print axioms AzerothSpec.Xp.isElite_eq_false_of_rank_rare
#print axioms AzerothSpec.Xp.creatureXpGain_eq_zero_of_spell_condition
#print axioms AzerothSpec.Xp.creatureXpGain_eq_zero_of_spell_critter
#print axioms AzerothSpec.Xp.creatureXpGain_eq_zero_of_spell_low_health
#print axioms AzerothSpec.Xp.creatureXpGain_eq_zero_of_no_xp_flag
#print axioms AzerothSpec.Xp.creatureXpGain_eq_zero_of_gray
#print axioms AzerothSpec.Xp.creatureXpGain_baseline_equal_level
#print axioms AzerothSpec.Xp.creatureXpGain_elite_dungeon_rounding
#print axioms AzerothSpec.Xp.creatureXpGain_gray_pin
#print axioms AzerothSpec.Xp.creatureXpGain_pet_baseline
#print axioms AzerothSpec.Xp.creatureXpGain_pet_elite_tie
#print axioms AzerothSpec.Xp.creatureXpGain_pet_elite_dungeon
#print axioms AzerothSpec.Xp.creatureXpGain_pet_gray_pin

/-! ## XP-7 `explorationXp` -/
#print axioms AzerothSpec.Xp.explorationXp_far_below
#print axioms AzerothSpec.Xp.explorationXp_mid
#print axioms AzerothSpec.Xp.explorationXp_eq_zero_of_rate_zero
#print axioms AzerothSpec.Xp.explorationXp_eq_zero_of_far_above
#print axioms AzerothSpec.Xp.explorationXp_branch_pins
