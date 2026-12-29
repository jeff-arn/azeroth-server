import AzerothSpec.GateTheorems

/-!
Axiom audit for the spell cast gating precedence theorems
(gating seam JEF-330, slice JEF-402).

Every theorem in `AzerothSpec.GateTheorems` is listed
below with `#print axioms`. A clean audit prints, per
theorem, either "does not depend on any axioms" or a
dependency list drawn only from `propext`,
`Classical.choice`, and `Quot.sound`. Any other entry (a
stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the CI gate. This file is
imported by the library root so `lake build` prints the
full audit on every build.
-/

/-! ## Failure-code values (GAT-29 census) -/
#print axioms AzerothSpec.Gate.failedAlreadyAtFullHealth_eq
#print axioms AzerothSpec.Gate.failedAlreadyAtFullPower_eq
#print axioms AzerothSpec.Gate.failedAuraBounced_eq
#print axioms AzerothSpec.Gate.failedBadImplicitTargets_eq
#print axioms AzerothSpec.Gate.failedBadTargets_eq
#print axioms AzerothSpec.Gate.failedCasterAurastate_eq
#print axioms AzerothSpec.Gate.failedCasterDead_eq
#print axioms AzerothSpec.Gate.failedConfused_eq
#print axioms AzerothSpec.Gate.failedFleeing_eq
#print axioms AzerothSpec.Gate.failedItemGone_eq
#print axioms AzerothSpec.Gate.failedItemNotReady_eq
#print axioms AzerothSpec.Gate.failedLineOfSight_eq
#print axioms AzerothSpec.Gate.failedLowlevel_eq
#print axioms AzerothSpec.Gate.failedLowCastlevel_eq
#print axioms AzerothSpec.Gate.failedNotBehind_eq
#print axioms AzerothSpec.Gate.failedNotInfront_eq
#print axioms AzerothSpec.Gate.failedNotKnown_eq
#print axioms AzerothSpec.Gate.failedNotReadyCode_eq
#print axioms AzerothSpec.Gate.failedNotShapeshift_eq
#print axioms AzerothSpec.Gate.failedNoComboPoints_eq
#print axioms AzerothSpec.Gate.failedNoPet_eq
#print axioms AzerothSpec.Gate.failedNoPower_eq
#print axioms AzerothSpec.Gate.failedOnlyShapeshift_eq
#print axioms AzerothSpec.Gate.failedOutOfRange_eq
#print axioms AzerothSpec.Gate.failedPacified_eq
#print axioms AzerothSpec.Gate.failedRequiresSpellFocus_eq
#print axioms AzerothSpec.Gate.failedSilenced_eq
#print axioms AzerothSpec.Gate.failedSpellInProgress_eq
#print axioms AzerothSpec.Gate.failedSpellUnavailable_eq
#print axioms AzerothSpec.Gate.failedStunned_eq
#print axioms AzerothSpec.Gate.failedTargetsDead_eq
#print axioms AzerothSpec.Gate.failedTargetNotDead_eq
#print axioms AzerothSpec.Gate.failedTargetAurastate_eq
#print axioms AzerothSpec.Gate.failedTargetIsPlayer_eq
#print axioms AzerothSpec.Gate.failedTargetNotLooted_eq
#print axioms AzerothSpec.Gate.failedTargetNoPockets_eq
#print axioms AzerothSpec.Gate.failedTargetUnskinnable_eq
#print axioms AzerothSpec.Gate.failedTooClose_eq
#print axioms AzerothSpec.Gate.failedTryAgain_eq
#print axioms AzerothSpec.Gate.failedUnitNotInfront_eq
#print axioms AzerothSpec.Gate.failedUnknown_eq
#print axioms AzerothSpec.Gate.failedLowCastlevel_ne_failedLowlevel
#print axioms AzerothSpec.Gate.failedNotInfront_ne_failedUnitNotInfront
#print axioms AzerothSpec.Gate.failedNotKnown_ne_failedUnknown

/-! ## Gate vocabulary and `hasBit` -/
#print axioms AzerothSpec.Gate.unit_flag_values
#print axioms AzerothSpec.Gate.unit_flags_pairwise_ne
#print axioms AzerothSpec.Gate.prevention_values
#print axioms AzerothSpec.Gate.attribute_bit_values
#print axioms AzerothSpec.Gate.effect_id_values
#print axioms AzerothSpec.Gate.misc_id_values
#print axioms AzerothSpec.Gate.shredder_id_values
#print axioms AzerothSpec.Gate.target_id_values
#print axioms AzerothSpec.Gate.hasBit_eq
#print axioms AzerothSpec.Gate.hasBit_zero_flags
#print axioms AzerothSpec.Gate.hasBit_zero_mask
#print axioms AzerothSpec.Gate.hasBit_self
#print axioms AzerothSpec.Gate.hasBit_eq_true_iff
#print axioms AzerothSpec.Gate.hasBit_control_pins
#print axioms AzerothSpec.Gate.hasBit_stance_pins

/-! ## Substrate records and lookups -/
#print axioms AzerothSpec.Gate.casterAlive_eq
#print axioms AzerothSpec.Gate.casterAlive_of_not_present
#print axioms AzerothSpec.Gate.casterAlive_fx
#print axioms AzerothSpec.Gate.cooldownInfo_fields
#print axioms AzerothSpec.Gate.unitTargetOf_unit
#print axioms AzerothSpec.Gate.unitTargetOf_non_unit
#print axioms AzerothSpec.Gate.effectAt_empty
#print axioms AzerothSpec.Gate.zeroEffect_fields
#print axioms AzerothSpec.Gate.hasEffect_fxSpell
#print axioms AzerothSpec.Gate.hasTargetA_fxSpell
#print axioms AzerothSpec.Gate.hasEffect_fxUnitSpell
#print axioms AzerothSpec.Gate.lookupSpell_nil
#print axioms AzerothSpec.Gate.lookupSpell_first
#print axioms AzerothSpec.Gate.chainNodeOf_nil
#print axioms AzerothSpec.Gate.spellRankOf_nil
#print axioms AzerothSpec.Gate.spellRankOf_first
#print axioms AzerothSpec.Gate.itemCount_nil
#print axioms AzerothSpec.Gate.itemCount_first
#print axioms AzerothSpec.Gate.listGetD_pins

/-! ## Spell-shape helpers -/
#print axioms AzerothSpec.Gate.needsComboPoints_eq
#print axioms AzerothSpec.Gate.needsComboPoints_fx
#print axioms AzerothSpec.Gate.needsComboPoints_bits
#print axioms AzerothSpec.Gate.isFromBehindOnly_eq
#print axioms AzerothSpec.Gate.isFromBehindOnly_attr_pin
#print axioms AzerothSpec.Gate.isFromBehindOnly_half_pins
#print axioms AzerothSpec.Gate.isFromBehindOnly_custom_pin
#print axioms AzerothSpec.Gate.ignoreLineOfSight_eq
#print axioms AzerothSpec.Gate.ignoreLineOfSight_pins
#print axioms AzerothSpec.Gate.isAreaEffectTarget_true_ids
#print axioms AzerothSpec.Gate.isAreaEffectTarget_false_pins
#print axioms AzerothSpec.Gate.isExplicitPositiveTarget_census
#print axioms AzerothSpec.Gate.isAreaPositiveTarget_census
#print axioms AzerothSpec.Gate.isExplicitComboTarget_census
#print axioms AzerothSpec.Gate.isHostilePair_table
#print axioms AzerothSpec.Gate.isHostilePair_comm
#print axioms AzerothSpec.Gate.creatureTypeMask_pins
#print axioms AzerothSpec.Gate.creatureTypeMask_zero
#print axioms AzerothSpec.Gate.checkTargetCreatureType_of_aura8179
#print axioms AzerothSpec.Gate.checkTargetCreatureType_603_owned_pin
#print axioms AzerothSpec.Gate.checkTargetCreatureType_zero_mask_pin
#print axioms AzerothSpec.Gate.checkTargetCreatureType_dismiss_pin
#print axioms AzerothSpec.Gate.checkTargetCreatureType_mask_pins

/-! ## Power cost (P-GAT-9 body) -/
#print axioms AzerothSpec.Gate.powerCost_flat_eq
#print axioms AzerothSpec.Gate.powerCost_use_all_health_pin
#print axioms AzerothSpec.Gate.powerCost_use_all_pool_pin
#print axioms AzerothSpec.Gate.powerCost_fx_zero
#print axioms AzerothSpec.Gate.powerCost_flat_pin
#print axioms AzerothSpec.Gate.powerCost_per_level_pin
#print axioms AzerothSpec.Gate.powerCost_floor_pin
#print axioms AzerothSpec.Gate.powerCost_pct_mana_pin
#print axioms AzerothSpec.Gate.powerCost_pct_health_pin
#print axioms AzerothSpec.Gate.powerCost_pct_other_pin
#print axioms AzerothSpec.Gate.powerCost_flat_plus_pct_pin
#print axioms AzerothSpec.Gate.spellRank_player_eq_zero
#print axioms AzerothSpec.Gate.spellRank_creature_level_pin
#print axioms AzerothSpec.Gate.spellRank_creature_cap_pin
#print axioms AzerothSpec.Gate.spellRank_creature_below_cap_pin
#print axioms AzerothSpec.Gate.powerCost_creature_rank_pin
#print axioms AzerothSpec.Gate.powerCost_player_rank_zero_pin
#print axioms AzerothSpec.Gate.powerCost_rank_cap_pin
#print axioms AzerothSpec.Gate.powerCost_flat_mod_pin
#print axioms AzerothSpec.Gate.powerCost_flat_mod_negative_pin
#print axioms AzerothSpec.Gate.powerCost_flat_mod_floor_pin
#print axioms AzerothSpec.Gate.powerCost_flat_mod_use_all_ignores_pin
#print axioms AzerothSpec.Gate.powerCost_creature_scale_pin
#print axioms AzerothSpec.Gate.powerCost_creature_scale_trunc_pin
#print axioms AzerothSpec.Gate.powerCost_creature_scale_level_zero_pin
#print axioms AzerothSpec.Gate.powerCost_creature_scale_unset_pin
#print axioms AzerothSpec.Gate.powerCost_pct_mult_pin
#print axioms AzerothSpec.Gate.powerCost_pct_mult_trunc_pin
#print axioms AzerothSpec.Gate.powerCost_pct_mult_floor_pin
#print axioms AzerothSpec.Gate.powerCost_pct_mult_discount_pin

/-! ## Shapeshift body (P-GAT-8) -/
#print axioms AzerothSpec.Gate.shapeshiftCastError_code_set
#print axioms AzerothSpec.Gate.shapeshiftCastError_talent_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_stancesNot_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_stances_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_form3_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_unknown_form_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_shifted_not_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_shifted_only_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_stance_only_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_stance_ex2_pin
#print axioms AzerothSpec.Gate.shapeshiftCastError_unshifted_pin

/-! ## Rank selection (P-GAT-5) -/
#print axioms AzerothSpec.Gate.rankShaped_fx
#print axioms AzerothSpec.Gate.rankShaped_of_not_positive
#print axioms AzerothSpec.Gate.rankShaped_area_pin
#print axioms AzerothSpec.Gate.rankShaped_enemy_pin
#print axioms AzerothSpec.Gate.selectRankWalk_zero
#print axioms AzerothSpec.Gate.selectRankWalk_missing_pin
#print axioms AzerothSpec.Gate.selectRankWalk_qualify_pin
#print axioms AzerothSpec.Gate.selectRankWalk_step_pin
#print axioms AzerothSpec.Gate.selectRankWalk_end_pin
#print axioms AzerothSpec.Gate.selectAuraRankForLevel_fast_pin
#print axioms AzerothSpec.Gate.selectAuraRankForLevel_down_pin
#print axioms AzerothSpec.Gate.selectAuraRankForLevel_none_pin
#print axioms AzerothSpec.Gate.selectAuraRankForLevel_missing_pin
#print axioms AzerothSpec.Gate.selectAuraRankForLevel_passive_pin
#print axioms AzerothSpec.Gate.selectAuraRankForLevel_unranked_pin
#print axioms AzerothSpec.Gate.selectAuraRankForLevel_unshaped_pin

/-! ## P-GAT-1 unknown spell and GAT-29 packet emission -/
#print axioms AzerothSpec.Gate.gateUnknownSpell_none
#print axioms AzerothSpec.Gate.gateUnknownSpell_some
#print axioms AzerothSpec.Gate.gateUnknownSpell_iff
#print axioms AzerothSpec.Gate.emitsFailurePacket_always
#print axioms AzerothSpec.Gate.emitsFailurePacket_triggered_pin

/-! ## P-GAT-2 dead caster -/
#print axioms AzerothSpec.Gate.gateDeadCaster_of_dead
#print axioms AzerothSpec.Gate.gateDeadCaster_of_triggered_byaura
#print axioms AzerothSpec.Gate.gateDeadCaster_of_alive
#print axioms AzerothSpec.Gate.gateDeadCaster_of_passive
#print axioms AzerothSpec.Gate.gateDeadCaster_of_allow_while_dead
#print axioms AzerothSpec.Gate.gateDeadCaster_of_triggered
#print axioms AzerothSpec.Gate.gateDeadCaster_eq_some_iff
#print axioms AzerothSpec.Gate.gateDeadCaster_eq_some_dontReport_iff
#print axioms AzerothSpec.Gate.gateDeadCaster_pins

/-! ## P-GAT-3 loss of control -/
#print axioms AzerothSpec.Gate.gateLossOfControl_of_stunned
#print axioms AzerothSpec.Gate.gateLossOfControl_of_triggered
#print axioms AzerothSpec.Gate.gateLossOfControl_stun_first_pin
#print axioms AzerothSpec.Gate.gateLossOfControl_confuse_pin
#print axioms AzerothSpec.Gate.gateLossOfControl_flee_pin
#print axioms AzerothSpec.Gate.gateLossOfControl_silence_pin
#print axioms AzerothSpec.Gate.gateLossOfControl_silence_type_pin
#print axioms AzerothSpec.Gate.gateLossOfControl_pacify_pin
#print axioms AzerothSpec.Gate.gateLossOfControl_clean_pin
#print axioms AzerothSpec.Gate.gateLossOfControl_code_set

/-! ## P-GAT-4 known spell -/
#print axioms AzerothSpec.Gate.gateKnownSpell_of_unknown
#print axioms AzerothSpec.Gate.gateKnownSpell_of_passive
#print axioms AzerothSpec.Gate.gateKnownSpell_of_triggered
#print axioms AzerothSpec.Gate.gateKnownSpell_of_skip
#print axioms AzerothSpec.Gate.gateKnownSpell_of_item
#print axioms AzerothSpec.Gate.gateKnownSpell_of_known
#print axioms AzerothSpec.Gate.gateKnownSpell_of_creature_passive
#print axioms AzerothSpec.Gate.gateKnownSpell_ne_notKnown
#print axioms AzerothSpec.Gate.gateSelfNegative_of_self_negative
#print axioms AzerothSpec.Gate.gateSelfNegative_of_triggered
#print axioms AzerothSpec.Gate.gateSelfNegative_of_skip
#print axioms AzerothSpec.Gate.gateSelfNegative_of_item
#print axioms AzerothSpec.Gate.gateSelfNegative_of_creature
#print axioms AzerothSpec.Gate.gateSelfNegative_of_positive
#print axioms AzerothSpec.Gate.gateSelfNegative_of_nonexplicit
#print axioms AzerothSpec.Gate.gateSelfNegative_of_other_unit
#print axioms AzerothSpec.Gate.gateSelfNegative_of_nonunit

/-! ## P-GAT-5 downrank resolution -/
#print axioms AzerothSpec.Gate.resolveDownrank_of_not_player
#print axioms AzerothSpec.Gate.resolveDownrank_of_triggered
#print axioms AzerothSpec.Gate.resolveDownrank_self_pin
#print axioms AzerothSpec.Gate.resolveDownrank_allow_low_pin
#print axioms AzerothSpec.Gate.resolveDownrank_swap_pin
#print axioms AzerothSpec.Gate.resolveDownrank_pending_pin
#print axioms AzerothSpec.Gate.resolveDownrank_self_unit_pin
#print axioms AzerothSpec.Gate.resolveDownrank_self_swap_pin

/-! ## P-GAT-6 cast slot -/
#print axioms AzerothSpec.Gate.gateCastSlot_of_occupied
#print axioms AzerothSpec.Gate.gateCastSlot_of_channeled
#print axioms AzerothSpec.Gate.gateCastSlot_of_goCaster
#print axioms AzerothSpec.Gate.gateCastSlot_of_triggered
#print axioms AzerothSpec.Gate.gateCastSlot_of_free

/-! ## P-GAT-7 GCD plus cooldown (composition) -/
#print axioms AzerothSpec.Gate.gateGcdCooldown_eq_castGate
#print axioms AzerothSpec.Gate.gateGcdCooldown_missing_unit
#print axioms AzerothSpec.Gate.gateGcdCooldown_some_code
#print axioms AzerothSpec.Gate.gateGcdCooldown_eq_some_dontReport_iff
#print axioms AzerothSpec.Gate.gateGcdCooldown_onEvent_pin
#print axioms AzerothSpec.Gate.gateGcdCooldown_byAura_gcd_only_pin
#print axioms AzerothSpec.Gate.gateGcdCooldown_of_triggered
#print axioms AzerothSpec.Gate.gateGcdCooldown_boundary_pin
#print axioms AzerothSpec.Gate.gateGcdCooldown_before_boundary_pin
#print axioms AzerothSpec.Gate.gateGcdCooldown_creature_pin
#print axioms AzerothSpec.Gate.gateGcdCooldown_creature_cd_pin
#print axioms AzerothSpec.Gate.gateGcdCooldown_autorepeat_cd_pin
#print axioms AzerothSpec.Gate.gateGcdCooldown_passive_pin
#print axioms AzerothSpec.Gate.gateSpellCooldown_some_code
#print axioms AzerothSpec.Gate.gateSpellCooldown_onEvent_pin
#print axioms AzerothSpec.Gate.gateSpellCooldown_byAura_pin
#print axioms AzerothSpec.Gate.gateSpellCooldown_of_triggered
#print axioms AzerothSpec.Gate.gateSpellCooldown_empty_store_pin
#print axioms AzerothSpec.Gate.gateSpellCooldown_of_passive
#print axioms AzerothSpec.Gate.gateSpellCooldown_of_creature
#print axioms AzerothSpec.Gate.gateSpellCooldown_of_autorepeat
#print axioms AzerothSpec.Gate.gateGcd_some_code
#print axioms AzerothSpec.Gate.gateGcd_onEvent_pin
#print axioms AzerothSpec.Gate.gateGcd_byAura_gcd_only_pin
#print axioms AzerothSpec.Gate.gateGcd_of_triggered
#print axioms AzerothSpec.Gate.gateGcd_boundary_pin
#print axioms AzerothSpec.Gate.gateGcd_before_boundary_pin

/-! ## P-GAT-8 shapeshift call-site gate -/
#print axioms AzerothSpec.Gate.gateShapeshift_of_triggered
#print axioms AzerothSpec.Gate.gateShapeshift_of_not_triggered

/-! ## P-GAT-9 power gate -/
#print axioms AzerothSpec.Gate.gatePower_of_triggered
#print axioms AzerothSpec.Gate.gatePower_of_item
#print axioms AzerothSpec.Gate.gatePower_some_code
#print axioms AzerothSpec.Gate.gatePower_enough_pin
#print axioms AzerothSpec.Gate.gatePower_short_pin
#print axioms AzerothSpec.Gate.gatePower_health_exact_pin
#print axioms AzerothSpec.Gate.gatePower_health_short_pin
#print axioms AzerothSpec.Gate.gatePower_health_above_pin
#print axioms AzerothSpec.Gate.gatePower_creature_mana_exempt_pin
#print axioms AzerothSpec.Gate.gatePower_creature_rage_exempt_pin
#print axioms AzerothSpec.Gate.gatePower_pet_short_pin
#print axioms AzerothSpec.Gate.gatePower_creature_manapool_short_pin
#print axioms AzerothSpec.Gate.gatePower_unknown_dont_report_pin
#print axioms AzerothSpec.Gate.gatePower_unknown_zero_cost_dont_report_pin
#print axioms AzerothSpec.Gate.gatePower_unknown_boundary_pin

/-! ## P-GAT-10 reagents and totems -/
#print axioms AzerothSpec.Gate.ignoreItemRequirements_of_not_triggered
#print axioms AzerothSpec.Gate.ignoreItemRequirements_no_master_pin
#print axioms AzerothSpec.Gate.ignoreItemRequirements_pays_own_pin
#print axioms AzerothSpec.Gate.ignoreItemRequirements_missing_master_pin
#print axioms AzerothSpec.Gate.gateReagents_of_passive
#print axioms AzerothSpec.Gate.gateReagents_of_no_record
#print axioms AzerothSpec.Gate.gateReagents_missing_pin
#print axioms AzerothSpec.Gate.gateReagents_stocked_pin
#print axioms AzerothSpec.Gate.gateReagents_nonpos_pin
#print axioms AzerothSpec.Gate.gateReagents_totem_pin
#print axioms AzerothSpec.Gate.gateReagents_empty_pin
#print axioms AzerothSpec.Gate.gateReagents_castItem_absent_pin
#print axioms AzerothSpec.Gate.gateReagents_castItem_trade_pin
#print axioms AzerothSpec.Gate.gateReagents_castItem_noProto_pin
#print axioms AzerothSpec.Gate.gateReagents_castItem_noCharges_pin
#print axioms AzerothSpec.Gate.gateReagents_castItem_charged_ok_pin
#print axioms AzerothSpec.Gate.gateReagents_castItem_reagentBump_pin
#print axioms AzerothSpec.Gate.gateReagents_castItem_reagentBump_stocked_pin
#print axioms AzerothSpec.Gate.consumableLastFull_cases
#print axioms AzerothSpec.Gate.consumableDeny_cases
#print axioms AzerothSpec.Gate.gateReagents_code_set
#print axioms AzerothSpec.Gate.gateReagents_consumable_heal_full_pin
#print axioms AzerothSpec.Gate.gateReagents_consumable_heal_open_pin
#print axioms AzerothSpec.Gate.gateReagents_consumable_energize_full_pin
#print axioms AzerothSpec.Gate.gateReagents_consumable_energize_open_pin
#print axioms AzerothSpec.Gate.gateReagents_consumable_energize_badMisc_pin
#print axioms AzerothSpec.Gate.gateReagents_consumable_pet_skip_pin
#print axioms AzerothSpec.Gate.gateReagents_consumable_one_not_full_pin
#print axioms AzerothSpec.Gate.gateReagents_consumable_last_full_pin
#print axioms AzerothSpec.Gate.gateReagents_consumable_nonConsumable_pin
#print axioms AzerothSpec.Gate.targetItemDeny_cases
#print axioms AzerothSpec.Gate.equippedItemDeny_cases
#print axioms AzerothSpec.Gate.gateItemArms_cases
#print axioms AzerothSpec.Gate.gateReagentTail_cases
#print axioms AzerothSpec.Gate.gateReagents_target_item_wrong_class_pin
#print axioms AzerothSpec.Gate.gateReagents_target_item_triggered_pin
#print axioms AzerothSpec.Gate.gateReagents_target_item_triggered_trade_pin
#print axioms AzerothSpec.Gate.gateReagents_target_item_missing_pin
#print axioms AzerothSpec.Gate.gateReagents_target_item_held_off_main_pin
#print axioms AzerothSpec.Gate.gateReagents_equipped_missing_pin
#print axioms AzerothSpec.Gate.gateReagents_equipped_ex3_mainhand_pin
#print axioms AzerothSpec.Gate.gateReagents_equipped_ex3_offhand_pin
#print axioms AzerothSpec.Gate.gateReagents_target_item_no_demand_pin
#print axioms AzerothSpec.Gate.gateReagents_target_item_fitted_mainhand_pin
#print axioms AzerothSpec.Gate.gateReagents_equipped_fitted_weapon_pin
#print axioms AzerothSpec.Gate.focusDeny_cases
#print axioms AzerothSpec.Gate.gateReagents_focus_zero_skip_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_absent_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_present_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_wrong_id_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_far_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_despawned_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_wrong_type_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_radii_allow_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_radii_boundary_allow_pin
#print axioms AzerothSpec.Gate.gateReagents_focus_radii_boundary_deny_pin
#print axioms AzerothSpec.Gate.createItemDeny_cases
#print axioms AzerothSpec.Gate.gateReagents_create_full_pin
#print axioms AzerothSpec.Gate.gateReagents_create_space_pin
#print axioms AzerothSpec.Gate.gateReagents_create_triggered_pin
#print axioms AzerothSpec.Gate.gateReagents_create_nonplayer_pin
#print axioms AzerothSpec.Gate.gateReagents_create_casteraimed_pin
#print axioms AzerothSpec.Gate.gateReagents_create_idx1_pin
#print axioms AzerothSpec.Gate.gateReagents_create_dest_skip_pin
#print axioms AzerothSpec.Gate.gateReagents_create_unit_player_full_pin
#print axioms AzerothSpec.Gate.enchantTradeDeny_cases
#print axioms AzerothSpec.Gate.enchantSlotDeny_cases
#print axioms AzerothSpec.Gate.enchantDeny_cases
#print axioms AzerothSpec.Gate.gateReagents_enchant_missing_pin
#print axioms AzerothSpec.Gate.gateReagents_enchant_underlevel_pin
#print axioms AzerothSpec.Gate.gateReagents_enchant_temp_open_pin
#print axioms AzerothSpec.Gate.gateReagents_enchant_owned_ex2_pin
#print axioms AzerothSpec.Gate.gateReagents_enchant_trade_ex2_pin
#print axioms AzerothSpec.Gate.gateReagents_enchant_trade_unknown_pin
#print axioms AzerothSpec.Gate.gateReagents_enchant_trade_soulbound_pin
#print axioms AzerothSpec.Gate.gateReagents_enchant_trade_open_pin
#print axioms AzerothSpec.Gate.gateReagents_enchant_held_off_pin
#print axioms AzerothSpec.Gate.disenchantDeny_cases
#print axioms AzerothSpec.Gate.gateReagents_disenchant_missing_pin
#print axioms AzerothSpec.Gate.gateReagents_disenchant_nonitem_pin
#print axioms AzerothSpec.Gate.gateReagents_disenchant_loot_pin
#print axioms AzerothSpec.Gate.gateReagents_disenchant_trade_pin
#print axioms AzerothSpec.Gate.gateReagents_disenchant_no_id_pin
#print axioms AzerothSpec.Gate.gateReagents_disenchant_no_flag_pin
#print axioms AzerothSpec.Gate.gateReagents_disenchant_open_pin
#print axioms AzerothSpec.Gate.ammoFireDeny_cases
#print axioms AzerothSpec.Gate.ammoRowDeny_cases
#print axioms AzerothSpec.Gate.ammoDeny_cases
#print axioms AzerothSpec.Gate.gateReagents_ammo_missing_pin
#print axioms AzerothSpec.Gate.gateReagents_ammo_wrong_class_pin
#print axioms AzerothSpec.Gate.gateReagents_ammo_wand_open_pin
#print axioms AzerothSpec.Gate.gateReagents_ammo_thrown_open_pin
#print axioms AzerothSpec.Gate.gateReagents_ammo_thrown_deny_pin
#print axioms AzerothSpec.Gate.gateReagents_ammo_exotic_pin
#print axioms AzerothSpec.Gate.gateReagents_ammo_compat_open_pin
#print axioms AzerothSpec.Gate.gateReagents_ammo_missing_weapon_pin
#print axioms AzerothSpec.Gate.creatureDisarmDeny_cases
#print axioms AzerothSpec.Gate.gateReagents_creature_disarm_deny_pin
#print axioms AzerothSpec.Gate.gateReagents_creature_disarm_nonweapon_open_pin
#print axioms AzerothSpec.Gate.gateReagents_creature_disarm_unarmed_open_pin
#print axioms AzerothSpec.Gate.gateReagents_creature_disarm_undisarmed_open_pin

/-! ## P-GAT-11 combo points -/
#print axioms AzerothSpec.Gate.gateCombo_of_not_player_pin
#print axioms AzerothSpec.Gate.gateCombo_of_no_need_pin
#print axioms AzerothSpec.Gate.gateCombo_of_nonexplicit_pin
#print axioms AzerothSpec.Gate.gateCombo_wrong_victim_pin
#print axioms AzerothSpec.Gate.gateCombo_of_triggered_pin
#print axioms AzerothSpec.Gate.gateCombo_byaura_still_denies_pin
#print axioms AzerothSpec.Gate.gateCombo_warrior_pin
#print axioms AzerothSpec.Gate.gateCombo_right_victim_pin
#print axioms AzerothSpec.Gate.gateCombo_warrior_raw_mark_pin
#print axioms AzerothSpec.Gate.gateCombo_warrior_mark_ignored_pin

/-! ## P-GAT-12 aura-state 20% -/
#print axioms AzerothSpec.Gate.below20Pct_iff
#print axioms AzerothSpec.Gate.below20Pct_pins
#print axioms AzerothSpec.Gate.gateAuraState20_of_other_state_pin
#print axioms AzerothSpec.Gate.gateAuraState20_below_pin
#print axioms AzerothSpec.Gate.gateAuraState20_at_pin
#print axioms AzerothSpec.Gate.gateAuraState20_nonunit_pin
#print axioms AzerothSpec.Gate.gateAuraState20_dead_pin
#print axioms AzerothSpec.Gate.gateAuraState20_dead_below_pin

/-! ## P-GAT-13 behind-only -/
#print axioms AzerothSpec.Gate.isBehind_facing_pin
#print axioms AzerothSpec.Gate.isBehind_casting_pin
#print axioms AzerothSpec.Gate.isBehind_arc_pin
#print axioms AzerothSpec.Gate.isBehind_incapacitated_pin
#print axioms AzerothSpec.Gate.gateBehind_of_not_behind
#print axioms AzerothSpec.Gate.gateBehind_behind_pin
#print axioms AzerothSpec.Gate.gateBehind_front_pin
#print axioms AzerothSpec.Gate.gateBehind_nonunit_pin

/-! ## P-GAT-15 spell-loot arms -/
#print axioms AzerothSpec.Gate.skinningRequired_pins
#print axioms AzerothSpec.Gate.skinningTryAgainFails_pins
#print axioms AzerothSpec.Gate.skinningCastError_not_player_pin
#print axioms AzerothSpec.Gate.skinningCastError_unskinnable_pin
#print axioms AzerothSpec.Gate.skinningCastError_not_by_pin
#print axioms AzerothSpec.Gate.skinningCastError_low_skill_pin
#print axioms AzerothSpec.Gate.skinningCastError_unlooted_pin
#print axioms AzerothSpec.Gate.skinningCastError_critter_pin
#print axioms AzerothSpec.Gate.skinningCastError_try_again_pin
#print axioms AzerothSpec.Gate.skinningCastError_pass_pin
#print axioms AzerothSpec.Gate.pickpocketCastError_pass_pin
#print axioms AzerothSpec.Gate.pickpocketCastError_no_creature_pin
#print axioms AzerothSpec.Gate.pickpocketCastError_owned_pin
#print axioms AzerothSpec.Gate.pickpocketCastError_no_pockets_pin
#print axioms AzerothSpec.Gate.pickpocketCastError_types_pin
#print axioms AzerothSpec.Gate.checkInsigniaTarget_fallthrough_pin
#print axioms AzerothSpec.Gate.checkInsigniaTarget_started_pin
#print axioms AzerothSpec.Gate.checkInsigniaTarget_nonunit_pin
#print axioms AzerothSpec.Gate.checkPickpocketTarget_fallthrough_pin
#print axioms AzerothSpec.Gate.checkPickpocketTarget_failed_pin
#print axioms AzerothSpec.Gate.checkPickpocketTarget_nonunit_pin
#print axioms AzerothSpec.Gate.checkSkinningTarget_na_pin
#print axioms AzerothSpec.Gate.checkSkinningTarget_unpositioned_pin
#print axioms AzerothSpec.Gate.checkSkinningTarget_range_pin
#print axioms AzerothSpec.Gate.checkSkinningTarget_started_pin
#print axioms AzerothSpec.Gate.checkSkinningTarget_nonunit_pin
#print axioms AzerothSpec.Gate.checkSkinningTarget_deathOnly_live_pin
#print axioms AzerothSpec.Gate.checkSkinningTarget_deathOnly_triggered_live_pin
#print axioms AzerothSpec.Gate.checkSpellLootTarget_insignia_first_pin
#print axioms AzerothSpec.Gate.checkSpellLootTarget_fallthrough_pin

/-! ## P-GAT-16 resurrect corpse arm -/
#print axioms AzerothSpec.Gate.gateResurrectCorpse_na_pin
#print axioms AzerothSpec.Gate.gateResurrectCorpse_missing_pin
#print axioms AzerothSpec.Gate.gateResurrectCorpse_range_ignored_pin
#print axioms AzerothSpec.Gate.gateResurrectCorpse_los_pin
#print axioms AzerothSpec.Gate.gateResurrectCorpse_pass_pin
#print axioms AzerothSpec.Gate.gateResurrectCorpse_unit_pin

/-! ## P-GAT-17 pet presence -/
#print axioms AzerothSpec.Gate.gatePetTarget_skip_pin
#print axioms AzerothSpec.Gate.gatePetTarget_no_pet_pin
#print axioms AzerothSpec.Gate.gatePetTarget_no_pet_aura_pin
#print axioms AzerothSpec.Gate.gatePetTarget_dead_pin
#print axioms AzerothSpec.Gate.gatePetTarget_los_pin
#print axioms AzerothSpec.Gate.gatePetTarget_pass_pin

/-! ## P-GAT-14 mode dispatch census -/
#print axioms AzerothSpec.Gate.spellMode_empty_pin
#print axioms AzerothSpec.Gate.spellMode_first_live_pin
#print axioms AzerothSpec.Gate.spellMode_all_none_pin
#print axioms AzerothSpec.Gate.spellMode_collapse_pin
#print axioms AzerothSpec.Gate.firstExplicitMode_collapse_pin
#print axioms AzerothSpec.Gate.firstExplicitMode_none_pin
#print axioms AzerothSpec.Gate.dispatchMode_collapse_unit_pin
#print axioms AzerothSpec.Gate.dispatchMode_collapse_self_pin
#print axioms AzerothSpec.Gate.dispatchMode_collapse_nonunit_pin
#print axioms AzerothSpec.Gate.checkTarget_collapse_friendly_pin
#print axioms AzerothSpec.Gate.checkTarget_collapse_hostile_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_mixed_first_mode_pin
#print axioms AzerothSpec.Gate.casterModes_length
#print axioms AzerothSpec.Gate.destModes_length
#print axioms AzerothSpec.Gate.explicitUnitModes_length
#print axioms AzerothSpec.Gate.mode_counts_sum
#print axioms AzerothSpec.Gate.mode_lists_nodup
#print axioms AzerothSpec.Gate.inModes_iff_mem
#print axioms AzerothSpec.Gate.mode_lists_disjoint
#print axioms AzerothSpec.Gate.isScriptNearMode_iff
#print axioms AzerothSpec.Gate.scriptNear_not_listed
#print axioms AzerothSpec.Gate.mode_total

/-! ## P-GAT-18 destination arm -/
#print axioms AzerothSpec.Gate.gateDest_non_dest_pin
#print axioms AzerothSpec.Gate.gateDest_range_pin
#print axioms AzerothSpec.Gate.gateDestLos_pin
#print axioms AzerothSpec.Gate.gateDestLos_creature_pin
#print axioms AzerothSpec.Gate.gateDestLos_ignore_pin
#print axioms AzerothSpec.Gate.gateDestLos_non_dest_pin
#print axioms AzerothSpec.Gate.gateDest_unset_skip_pin
#print axioms AzerothSpec.Gate.gateDest_min_pin
#print axioms AzerothSpec.Gate.gateDest_max_before_min_pin
#print axioms AzerothSpec.Gate.gateDestLos_unset_skip_pin
#print axioms AzerothSpec.Gate.gateDest_triggered_range_pin
#print axioms AzerothSpec.Gate.gateDest_byaura_range_pin
#print axioms AzerothSpec.Gate.gateDest_triggered_min_pin

/-! ## Dest geometry pins (EXC-GAT-24 close) -/
#print axioms AzerothSpec.Gate.destCoordsSet_set_pin
#print axioms AzerothSpec.Gate.destCoordsSet_unset_pin
#print axioms AzerothSpec.Gate.destRangeExceeded_boundary_pin
#print axioms AzerothSpec.Gate.destRangeExceeded_inside_pin
#print axioms AzerothSpec.Gate.destTooClose_fires_pin
#print axioms AzerothSpec.Gate.destTooClose_at_min_pin
#print axioms AzerothSpec.Gate.destTooClose_min_zero_pin
#print axioms AzerothSpec.Gate.destTooClose_radius_window_pin

/-! ## P-GAT-14 explicit-unit arm (written order) -/
#print axioms AzerothSpec.Gate.checkExplicitUnit_pass_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_script38_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_nonunit_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_nonunit_triggered_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_dest_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_item_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_friendly_self_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_unpositioned_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_dead_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_deathOnly_live_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_deathOnly_targets_live_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_triggered_deathOnly_live_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_dead_allowDead_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_dead_deathOnly_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_los_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_self_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_ctype_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_ctype_player_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_immune_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_damage_immune_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_self_spell_immune_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_hostile_dispel_starts_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_friendly_dispel_immune_pin
#print axioms AzerothSpec.Gate.isPositiveSpellFor_passthrough_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_faces_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_lowlevel_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_lowlevel_before_hostile_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_lowlevel_before_dead_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_lowlevel_before_ctype_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_lowlevel_before_immune_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_lowlevel_before_faces_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_enemy_friendly_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_friend_hostile_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_friend_friendly_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_enemy53_friendly_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_enemy53_hostile_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_friend35_hostile_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_friend35_friendly_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_friendly35_self_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_pet_positive_hostile_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_pet_negative_friendly_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_behind_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_xor_before_behind_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_triggered_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_group_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_neither_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_shapeshift_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_mount_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_unflagged_mounted_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_vote_before_interrupt_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_nonpositive_shift_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_bounced_nonpositive_unflagged_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_combat_face_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_range_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_combat_range_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_too_close_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_custom_face_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_next_swing_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_triggered_range_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_byaura_range_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_triggered_min_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_byaura_combat_face_pin
#print axioms AzerothSpec.Gate.checkExplicitUnit_triggered_faces_pin

/-! ## Range geometry pins (EXC-GAT-22/23 close) -/
#print axioms AzerothSpec.Gate.strictRangeBonus_player
#print axioms AzerothSpec.Gate.strictRangeBonus_creature
#print axioms AzerothSpec.Gate.combatDist_z_separation_pin
#print axioms AzerothSpec.Gate.combatDist_overlap_floor_pin
#print axioms AzerothSpec.Gate.unitRangeExceeded_bonus_edge_pin
#print axioms AzerothSpec.Gate.unitRangeExceeded_no_bonus_pin
#print axioms AzerothSpec.Gate.unitTooClose_raw_min_pin
#print axioms AzerothSpec.Gate.unitTooClose_at_min_pin
#print axioms AzerothSpec.Gate.landingRangeBonus_player
#print axioms AzerothSpec.Gate.landingRangeBonus_creature
#print axioms AzerothSpec.Gate.unitRangeExceeded_landing_window_pin
#print axioms AzerothSpec.Gate.unitRangeExceeded_strict_deny_pin
#print axioms AzerothSpec.Gate.unitRangeExceeded_landing_creature_window_pin
#print axioms AzerothSpec.Gate.unitRangeExceeded_landing_creature_trip_pin
#print axioms AzerothSpec.Gate.unitRangeExceeded_landing_player_trip_pass_pin
#print axioms AzerothSpec.Gate.meleeSpellReach_flat_pin
#print axioms AzerothSpec.Gate.meleeSpellInReach_23_pin

/-! ## Whole target validation (dispatch arms) -/
#print axioms AzerothSpec.Gate.checkTarget_loot_started_pin
#print axioms AzerothSpec.Gate.checkTarget_loot_failed_pin
#print axioms AzerothSpec.Gate.checkTarget_caster_mode_pin
#print axioms AzerothSpec.Gate.checkTarget_dest_mode_pin
#print axioms AzerothSpec.Gate.checkTarget_dest_los_before_range_pin
#print axioms AzerothSpec.Gate.checkTarget_dest_los_before_min_pin
#print axioms AzerothSpec.Gate.checkTarget_dest_los_before_reagents_pin
#print axioms AzerothSpec.Gate.checkTarget_dest_reagents_before_range_pin
#print axioms AzerothSpec.Gate.checkTarget_dest_triggered_los_pin
#print axioms AzerothSpec.Gate.checkTarget_script_near_pin
#print axioms AzerothSpec.Gate.checkTarget_script_rows_pin
#print axioms AzerothSpec.Gate.checkTarget_explicit_pin
#print axioms AzerothSpec.Gate.checkTarget_unknown_mode_pin
#print axioms AzerothSpec.Gate.checkTarget_behind_caster_pin
#print axioms AzerothSpec.Gate.checkTarget_behind_behind_pass_pin
#print axioms AzerothSpec.Gate.checkTarget_behind_nonunit_pin
#print axioms AzerothSpec.Gate.checkTarget_behind_explicit_xor_pin
#print axioms AzerothSpec.Gate.checkTarget_of_loot_started
#print axioms AzerothSpec.Gate.checkTarget_of_loot_failed

/-! ## Post-target gates (P-GAT-20..P-GAT-21) -/
#print axioms AzerothSpec.Gate.scriptCheckCastNames_length
#print axioms AzerothSpec.Gate.gateScriptHook_eq
#print axioms AzerothSpec.Gate.avTeamIndex_pins
#print axioms AzerothSpec.Gate.avAllowed_of_not_shredder
#print axioms AzerothSpec.Gate.avAllowed_no_owner_pin
#print axioms AzerothSpec.Gate.avAllowed_blocked_pin
#print axioms AzerothSpec.Gate.avAllowed_creature_pin
#print axioms AzerothSpec.Gate.avStampedOwner_pins
#print axioms AzerothSpec.Gate.gateBattleground_of_not_bg
#print axioms AzerothSpec.Gate.gateBattleground_blocked_pin
#print axioms AzerothSpec.Gate.gateBattleground_of_triggered
#print axioms AzerothSpec.Gate.gateBattleground_of_triggeredByAura

/-! ## Composed pipeline: first-failure order -/
#print axioms AzerothSpec.Gate.gatesAfterSlot_first_gcd
#print axioms AzerothSpec.Gate.gatesAfterSlot_first_shapeshift
#print axioms AzerothSpec.Gate.gatesAfterSlot_first_aura20
#print axioms AzerothSpec.Gate.gatesAfterSlot_first_target
#print axioms AzerothSpec.Gate.gatesAfterSlot_first_power
#print axioms AzerothSpec.Gate.gatesAfterSlot_first_control
#print axioms AzerothSpec.Gate.gatesAfterSlot_first_combo
#print axioms AzerothSpec.Gate.gatesAfterSlot_first_battleground
#print axioms AzerothSpec.Gate.gatesAfterSlot_last_script
#print axioms AzerothSpec.Gate.gatesAfterSlot_none_iff

/-! ## Composed pipeline: `checkCast` totality -/
#print axioms AzerothSpec.Gate.checkCast_unknown_iff
#print axioms AzerothSpec.Gate.checkCast_failed_of_dead
#print axioms AzerothSpec.Gate.checkCast_unknown_of_known
#print axioms AzerothSpec.Gate.checkCast_failed_of_selfneg
#print axioms AzerothSpec.Gate.checkCast_failed_of_slot
#print axioms AzerothSpec.Gate.checkCast_failed_of_spellcd
#print axioms AzerothSpec.Gate.checkCast_failed_of_tail
#print axioms AzerothSpec.Gate.checkCast_started_iff
#print axioms AzerothSpec.Gate.checkCast_started_all_gates
#print axioms AzerothSpec.Gate.checkCast_cases
#print axioms AzerothSpec.Gate.checkCast_disjoint
#print axioms AzerothSpec.Gate.checkCast_exactly_one
#print axioms AzerothSpec.Gate.checkCast_failed_iff
#print axioms AzerothSpec.Gate.checkCast_started_pin
#print axioms AzerothSpec.Gate.checkCast_dead_first_pin
#print axioms AzerothSpec.Gate.checkCast_spellcd_before_dead_pin
#print axioms AzerothSpec.Gate.checkCast_dead_before_gcd_pin
#print axioms AzerothSpec.Gate.checkCast_known_before_control_pin
#print axioms AzerothSpec.Gate.checkCast_reagents_before_target_pin
