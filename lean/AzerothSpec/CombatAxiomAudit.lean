import AzerothSpec.CombatTheorems

/-!
Axiom audit for the combat chance theorems (JEF-324, slice 3).

Every theorem in `AzerothSpec.CombatTheorems` is listed below with
`#print axioms`. A clean audit prints, per theorem, either "does not
depend on any axioms" or a dependency list drawn only from
`propext`, `Classical.choice`, and `Quot.sound`. Any other entry
(a stub-proof axiom, or the native-code axiom `Lean.ofReduceBool`)
fails the CI gate. This file is imported by the library root
so `lake build` prints the full audit on every build.
-/

/-! ## Rounding helpers (`ratFloor`, `ratTrunc`, `trunc100`) -/
#print axioms AzerothSpec.Combat.ratFloor_nonneg_of_nonneg
#print axioms AzerothSpec.Combat.ratTrunc_eq_ratFloor_of_nonneg
#print axioms AzerothSpec.Combat.ratTrunc_nonneg_of_nonneg
#print axioms AzerothSpec.Combat.ratTrunc_pins
#print axioms AzerothSpec.Combat.trunc100_pins

/-! ## Clamps (`clampRat`, `clampInt`) -/
#print axioms AzerothSpec.Combat.clampRat_bounds
#print axioms AzerothSpec.Combat.clampRat_eq_of_between
#print axioms AzerothSpec.Combat.clampRat_eq_lo_of_le
#print axioms AzerothSpec.Combat.clampRat_eq_hi_of_ge
#print axioms AzerothSpec.Combat.clampRat_idem
#print axioms AzerothSpec.Combat.clampInt_bounds
#print axioms AzerothSpec.Combat.clampInt_eq_of_between
#print axioms AzerothSpec.Combat.clampInt_eq_lo_of_le
#print axioms AzerothSpec.Combat.clampInt_eq_hi_of_ge

/-! ## Recorded constants -/
#print axioms AzerothSpec.Combat.school_and_spellmod_ids
#print axioms AzerothSpec.Combat.attribute_bits

/-! ## CBT-12 spell-mod composition -/
#print axioms AzerothSpec.Combat.spellModApply_zero
#print axioms AzerothSpec.Combat.spellModApply_flat_only
#print axioms AzerothSpec.Combat.spellModApply_pct_only
#print axioms AzerothSpec.Combat.spellModApply_zero_base
#print axioms AzerothSpec.Combat.spellModApply_pin
#print axioms AzerothSpec.Combat.moddedValue_not_player
#print axioms AzerothSpec.Combat.moddedValue_ignore_mods
#print axioms AzerothSpec.Combat.moddedValue_player
#print axioms AzerothSpec.Combat.moddedValue_zero_mods

/-! ## Levels and skills (extraction helpers for EXC-CBT-1 and -2) -/
#print axioms AzerothSpec.Combat.levelForTarget_boss_eq
#print axioms AzerothSpec.Combat.levelForTarget_not_boss
#print axioms AzerothSpec.Combat.levelForTarget_boss_not_unit
#print axioms AzerothSpec.Combat.levelForTarget_boss_bounds
#print axioms AzerothSpec.Combat.levelForTarget_boss_cap
#print axioms AzerothSpec.Combat.levelForTarget_boss_floor
#print axioms AzerothSpec.Combat.levelDif_self
#print axioms AzerothSpec.Combat.levelDif_add
#print axioms AzerothSpec.Combat.levelDif_pins
#print axioms AzerothSpec.Combat.skillMaxForLevel_eq
#print axioms AzerothSpec.Combat.skillMaxForLevel_pins
#print axioms AzerothSpec.Combat.skillMaxForLevel_mono
#print axioms AzerothSpec.Combat.skillDif_self
#print axioms AzerothSpec.Combat.cappedSkillDif_le_skillDif
#print axioms AzerothSpec.Combat.cappedSkillDif_of_le
#print axioms AzerothSpec.Combat.cappedSkillDif_of_ge

/-! ## Low-level scaling -/
#print axioms AzerothSpec.Combat.lowLevelScaleRat_player
#print axioms AzerothSpec.Combat.lowLevelScaleRat_adult
#print axioms AzerothSpec.Combat.lowLevelScaleRat_low
#print axioms AzerothSpec.Combat.lowLevelScaleRat_zero_level
#print axioms AzerothSpec.Combat.lowLevelScaleRat_nonneg
#print axioms AzerothSpec.Combat.lowLevelScale100_player
#print axioms AzerothSpec.Combat.lowLevelScale100_adult
#print axioms AzerothSpec.Combat.lowLevelScale100_pins
#print axioms AzerothSpec.Combat.lowLevelScale100_nonneg
#print axioms AzerothSpec.Combat.lowLevelScale100_zero

/-! ## CBT-17 standing -/
#print axioms AzerothSpec.Combat.isStandingUp_iff
#print axioms AzerothSpec.Combat.isStandingUp_pins

/-! ## CBT-1 weapon fit and weapon hit chance -/
#print axioms AzerothSpec.Combat.attackSlot_pins
#print axioms AzerothSpec.Combat.equippedWeaponFits_unrestricted
#print axioms AzerothSpec.Combat.equippedWeaponFits_inventory_needs_item_target
#print axioms AzerothSpec.Combat.equippedWeaponFits_no_item
#print axioms AzerothSpec.Combat.equippedWeaponFits_class_mismatch
#print axioms AzerothSpec.Combat.equippedWeaponFits_subclass_pins
#print axioms AzerothSpec.Combat.equippedWeaponFits_inventory_pins
#print axioms AzerothSpec.Combat.weaponHitChance_nil
#print axioms AzerothSpec.Combat.weaponHitChance_pins

/-! ## CBT-2 white-swing miss chance -/
#print axioms AzerothSpec.Combat.meleeMissChance_bounds
#print axioms AzerothSpec.Combat.meleeMissChance_pins
#print axioms AzerothSpec.Combat.meleeMissChance_boss_victim_pin

/-! ## Unit dodge, parry, block, and crit chances -/
#print axioms AzerothSpec.Combat.unitDodgeChance_branches
#print axioms AzerothSpec.Combat.unitDodgeChance_bounds
#print axioms AzerothSpec.Combat.unitParryChance_branches
#print axioms AzerothSpec.Combat.unitParryChance_bounds
#print axioms AzerothSpec.Combat.unitBlockChance_values
#print axioms AzerothSpec.Combat.unitBlockChance_bounds
#print axioms AzerothSpec.Combat.unitBlockChance_player
#print axioms AzerothSpec.Combat.unitCritChance_nonneg
#print axioms AzerothSpec.Combat.unitCritChance_pins

/-! ## Glancing and crushing band widths -/
#print axioms AzerothSpec.Combat.glancingChance100_bounds
#print axioms AzerothSpec.Combat.glancingChance100_pins
#print axioms AzerothSpec.Combat.crushingChance100_nonneg
#print axioms AzerothSpec.Combat.crushingChance100_pins
#print axioms AzerothSpec.Combat.crushingChance100_flag_pins
#print axioms AzerothSpec.Combat.crushingChance100_mono_creature

/-! ## CBT-15 white-swing band widths and outcome -/
#print axioms AzerothSpec.Combat.whiteDodge100_pins
#print axioms AzerothSpec.Combat.whiteParry100_pins
#print axioms AzerothSpec.Combat.whiteParry100_zero_base_downhill
#print axioms AzerothSpec.Combat.whiteBlock100_pins
#print axioms AzerothSpec.Combat.whiteBlock100_zero_base_downhill
#print axioms AzerothSpec.Combat.whiteOutcome_positivity_pins
#print axioms AzerothSpec.Combat.whiteOutcome_evading
#print axioms AzerothSpec.Combat.whiteOutcome_zero_chances
#print axioms AzerothSpec.Combat.whiteOutcome_band_thresholds
#print axioms AzerothSpec.Combat.whiteOutcome_flag_pins
#print axioms AzerothSpec.Combat.whiteOutcome_elemblock_pins
#print axioms AzerothSpec.Combat.whiteOutcome_glancing_pins
#print axioms AzerothSpec.Combat.whiteOutcome_crushing_pins
#print axioms AzerothSpec.Combat.whiteOutcome_crushing_flag_pins
#print axioms AzerothSpec.Combat.whiteSittingCrit_gates
#print axioms AzerothSpec.Combat.whiteOutcome_sitting_pins
#print axioms AzerothSpec.Combat.whiteOutcome_behind_pins

/-! ## CBT-3 melee-spell miss and hit chance -/
#print axioms AzerothSpec.Combat.meleeSpellMiss_sitting
#print axioms AzerothSpec.Combat.meleeSpellMiss_bounds
#print axioms AzerothSpec.Combat.meleeSpellMiss_pins
#print axioms AzerothSpec.Combat.meleeSpellHitChance_always
#print axioms AzerothSpec.Combat.meleeSpellHitChance_not_always
#print axioms AzerothSpec.Combat.meleeSpellHitChance_bounds
#print axioms AzerothSpec.Combat.meleeSpellHitChance_composed_bounds
#print axioms AzerothSpec.Combat.meleeSpellHitChance_sitting

/-! ## Spell block width (feeds CBT-4) -/
#print axioms AzerothSpec.Combat.spellBlockChance100_nonneg
#print axioms AzerothSpec.Combat.spellBlockChance100_pins

/-! ## CBT-4 melee-spell outcome -/
#print axioms AzerothSpec.Combat.meleeSpellOutcome_band_thresholds
#print axioms AzerothSpec.Combat.meleeSpellOutcome_block_coin_domain
#print axioms AzerothSpec.Combat.meleeSpellOutcome_mechanic_gate
#print axioms AzerothSpec.Combat.meleeSpellOutcome_no_active_defense
#print axioms AzerothSpec.Combat.meleeSpellOutcome_from_behind
#print axioms AzerothSpec.Combat.meleeSpellOutcome_player_defense_gates
#print axioms AzerothSpec.Combat.meleeSpellOutcome_flag_gates
#print axioms AzerothSpec.Combat.meleeSpellOutcome_full_hit_chance

/-! ## CBT-7 area targets and CBT-6 binary spells -/
#print axioms AzerothSpec.Combat.isAreaEffectTarget_exact_below_100
#print axioms AzerothSpec.Combat.isAreaEffectTarget_of_gt
#print axioms AzerothSpec.Combat.isAreaOfEffectSpell_nil
#print axioms AzerothSpec.Combat.isAreaOfEffectSpell_pins
#print axioms AzerothSpec.Combat.isBinaryAura_exact_below_100
#print axioms AzerothSpec.Combat.isBinaryEffect_pins
#print axioms AzerothSpec.Combat.spellIsBinary_of_not_magic
#print axioms AzerothSpec.Combat.spellIsBinary_of_normal_school
#print axioms AzerothSpec.Combat.spellIsBinary_pins

/-! ## CBT-10 resistance read -/
#print axioms AzerothSpec.Combat.unitResistance_eq
#print axioms AzerothSpec.Combat.unitResistance_holy
#print axioms AzerothSpec.Combat.unitResistance_zero_aura

/-! ## CBT-8 spell resist factor -/
#print axioms AzerothSpec.Combat.spellResistChance_bounds
#print axioms AzerothSpec.Combat.one_sub_spellResistChance_bounds
#print axioms AzerothSpec.Combat.spellResistChance_zero
#print axioms AzerothSpec.Combat.spellResistChance_penetration_zeroed
#print axioms AzerothSpec.Combat.spellResistChance_penetration_pin
#print axioms AzerothSpec.Combat.spellResistChance_negative_pin
#print axioms AzerothSpec.Combat.spellResistChance_negative_floor_pin
#print axioms AzerothSpec.Combat.spellResistChance_positive_pin
#print axioms AzerothSpec.Combat.spellResistChance_positive_clamp_pin
#print axioms AzerothSpec.Combat.spellResistChance_innate_pin
#print axioms AzerothSpec.Combat.spellResistChance_innate_trunc_pin
#print axioms AzerothSpec.Combat.spellResistChance_innate_player_ignored_pin
#print axioms AzerothSpec.Combat.spellResistChance_caster_zero_pin

/-! ## CBT-5 magic hit chance and outcome (CBT-16 input, CBT-19) -/
#print axioms AzerothSpec.Combat.magicHitChance100_alwaysHit
#print axioms AzerothSpec.Combat.magicHitChance100_bounds_of_not_always
#print axioms AzerothSpec.Combat.magicHitChance100_bounds
#print axioms AzerothSpec.Combat.magicHitChance100_level_pins
#print axioms AzerothSpec.Combat.magicHitChance100_floor_before_mods
#print axioms AzerothSpec.Combat.magicHitChance100_term_pins
#print axioms AzerothSpec.Combat.magicHitChance100_binary_pins
#print axioms AzerothSpec.Combat.magicHitChance100_trunc_pin
#print axioms AzerothSpec.Combat.magicHitChance100_clamp_low_pin
#print axioms AzerothSpec.Combat.magicOutcome_resist_iff
#print axioms AzerothSpec.Combat.magicOutcome_cases
#print axioms AzerothSpec.Combat.magicOutcome_none_iff
#print axioms AzerothSpec.Combat.magicOutcome_mono_roll
#print axioms AzerothSpec.Combat.magicOutcome_pins
#print axioms AzerothSpec.Combat.magicOutcome_alwaysHit_composed

/-! ## EXC-CBT-18 per-effect mechanic resist -/
#print axioms AzerothSpec.Combat.isEffectResist_same_mechanic
#print axioms AzerothSpec.Combat.isEffectResist_zero_mech
#print axioms AzerothSpec.Combat.isEffectResist_zero_resist
#print axioms AzerothSpec.Combat.isEffectResist_full_resist
#print axioms AzerothSpec.Combat.isEffectResist_pins
#print axioms AzerothSpec.Combat.effectResistMask_length
#print axioms AzerothSpec.Combat.effectResistMask_pins

/-! ## CBT-9 partial-resist table and roll -/
#print axioms AzerothSpec.Combat.partialResistRow_pins
#print axioms AzerothSpec.Combat.partialResistRow_default
#print axioms AzerothSpec.Combat.partialResistRow_sum_range
#print axioms AzerothSpec.Combat.partialResistRow_sum_eq_100_iff
#print axioms AzerothSpec.Combat.partialResistRow_chance_strictMono
#print axioms AzerothSpec.Combat.partialResistRow_chance_le_75
#print axioms AzerothSpec.Combat.partialResistIndex_bounds
#print axioms AzerothSpec.Combat.partialResistIndex_pins
#print axioms AzerothSpec.Combat.resistInterp_zero
#print axioms AzerothSpec.Combat.resistInterp_one
#print axioms AzerothSpec.Combat.resistInterp_mid_pin
#print axioms AzerothSpec.Combat.isDotFullResistId_iff
#print axioms AzerothSpec.Combat.partialResistOutcome_mem
#print axioms AzerothSpec.Combat.partialResistOutcome_bounds
#print axioms AzerothSpec.Combat.partialResistOutcome_row30_thresholds
#print axioms AzerothSpec.Combat.partialResistOutcome_negative_thresholds
#print axioms AzerothSpec.Combat.partialResistOutcome_half_thresholds
#print axioms AzerothSpec.Combat.partialResistOutcome_dot_exempt
#print axioms AzerothSpec.Combat.partialResistOutcome_interp_thresholds

/-! ## CBT-11 spell crit -/
#print axioms AzerothSpec.Combat.critData_table
#print axioms AzerothSpec.Combat.critData_of_ge_11
#print axioms AzerothSpec.Combat.spellCritFromIntellect_creature
#print axioms AzerothSpec.Combat.spellCritFromIntellect_nonneg
#print axioms AzerothSpec.Combat.spellCritFromIntellect_pins
#print axioms AzerothSpec.Combat.spellCritFromIntellect_floor_pin
#print axioms AzerothSpec.Combat.rustSpellCritPercent_not_player
#print axioms AzerothSpec.Combat.rustSpellCritPercent_zero_mods
#print axioms AzerothSpec.Combat.rustSpellCritPercent_no_floor_pin
#print axioms AzerothSpec.Combat.rustSpellCritPercent_aura57_71_add
#print axioms AzerothSpec.Combat.rustSpellCritPercent_victim179_hits
#print axioms AzerothSpec.Combat.rustSpellCritPercent_victim179_positive_drops
#print axioms AzerothSpec.Combat.rustSpellCritPercent_shatter_adds
#print axioms AzerothSpec.Combat.damageSpellCrit_gates
#print axioms AzerothSpec.Combat.damageSpellCrit_of_roll_ge
#print axioms AzerothSpec.Combat.damageSpellCrit_of_roll_lt
#print axioms AzerothSpec.Combat.rustMeleeSpellCritPercent_player_zero_mods
#print axioms AzerothSpec.Combat.rustMeleeSpellCritPercent_creature
#print axioms AzerothSpec.Combat.rustMeleeSpellCritPercent_downhill
#print axioms AzerothSpec.Combat.meleeSpellCrit_gates
#print axioms AzerothSpec.Combat.meleeSpellCrit_sitting
#print axioms AzerothSpec.Combat.meleeSpellCrit_of_roll_ge
#print axioms AzerothSpec.Combat.meleeSpellCrit_of_roll_lt
#print axioms AzerothSpec.Combat.healSpellCrit_gates
#print axioms AzerothSpec.Combat.healSpellCrit_of_roll_ge
#print axioms AzerothSpec.Combat.healSpellCrit_of_roll_lt
#print axioms AzerothSpec.Combat.shatterBonus_not_frozen
#print axioms AzerothSpec.Combat.shatterBonus_table
#print axioms AzerothSpec.Combat.cppSpellCritChance_creature_no_owner
#print axioms AzerothSpec.Combat.cppSpellCritChance_cant_crit
#print axioms AzerothSpec.Combat.cppSpellCritChance_potion
#print axioms AzerothSpec.Combat.cppSpellCritChance_none_class
#print axioms AzerothSpec.Combat.cppSpellCritChance_magic_pin
#print axioms AzerothSpec.Combat.cppSpellCritChance_magic_positive_pin
#print axioms AzerothSpec.Combat.cppSpellCritChance_magic_normal_pin
#print axioms AzerothSpec.Combat.cppSpellCritChance_melee_pins
#print axioms AzerothSpec.Combat.cppIsSpellCrit_none_pin
#print axioms AzerothSpec.Combat.cppIsSpellCrit_threshold_pins
#print axioms AzerothSpec.Combat.cppIsSpellCrit_sitting_pin
#print axioms AzerothSpec.Combat.cppIsSpellCrit_floor_pin

/-! ## CBT-13 reflect -/
#print axioms AzerothSpec.Combat.isReflectableSpell_iff
#print axioms AzerothSpec.Combat.reflectChance_eq
#print axioms AzerothSpec.Combat.reflectOutcome_same_unit
#print axioms AzerothSpec.Combat.reflectOutcome_of_nonpos_chance
#print axioms AzerothSpec.Combat.reflectOutcome_of_roll_ge
#print axioms AzerothSpec.Combat.reflectOutcome_of_roll_lt
#print axioms AzerothSpec.Combat.reflectOutcome_of_chance_ge_100

/-! ## CBT-14 pushback resist -/
#print axioms AzerothSpec.Combat.pushbackResistChance_not_player
#print axioms AzerothSpec.Combat.pushbackResistChance_pins
#print axioms AzerothSpec.Combat.pushbackResisted_iff
#print axioms AzerothSpec.Combat.pushbackResisted_of_nonpos
#print axioms AzerothSpec.Combat.pushbackResisted_chance_100
#print axioms AzerothSpec.Combat.pushbackResisted_boundary_pins

/-! ## Spell-hit dispatch order (Rust shape) -/
#print axioms AzerothSpec.Combat.spellHitDispatch_evading
#print axioms AzerothSpec.Combat.spellHitDispatch_evading_same_unit
#print axioms AzerothSpec.Combat.spellHitDispatch_immune
#print axioms AzerothSpec.Combat.spellHitDispatch_immune_beats_reflect
#print axioms AzerothSpec.Combat.spellHitDispatch_reflected
#print axioms AzerothSpec.Combat.spellHitDispatch_immune_same_unit
#print axioms AzerothSpec.Combat.spellHitDispatch_melee_positive
#print axioms AzerothSpec.Combat.spellHitDispatch_self
#print axioms AzerothSpec.Combat.spellHitDispatch_none_class
#print axioms AzerothSpec.Combat.spellHitDispatch_magic_gates
#print axioms AzerothSpec.Combat.spellHitDispatch_magic_positive_and_rolls
