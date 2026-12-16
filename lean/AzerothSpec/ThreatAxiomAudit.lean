import AzerothSpec.ThreatTheorems

/-!
Axiom audit for the threat-table theorems (threat seam
JEF-329, slice JEF-385).

Every theorem in `AzerothSpec.ThreatTheorems` is listed
below with `#print axioms`. A clean audit prints, per
theorem, either "does not depend on any axioms" or a
dependency list drawn only from `propext`,
`Classical.choice`, and `Quot.sound`. Any other entry (a
stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the CI gate. This file is
imported by the library root so `lake build` prints the
full audit on every build.
-/

/-! ## Vocabulary pins -/
#print axioms AzerothSpec.Threat.vocabulary_pins
#print axioms AzerothSpec.Threat.excThr10_bit_eq
#print axioms AzerothSpec.Threat.excThr3EffectTaunt_eq
#print axioms AzerothSpec.Threat.switch_factors
#print axioms AzerothSpec.Threat.newHostileRef_fields
#print axioms AzerothSpec.Threat.newManager_fields
#print axioms AzerothSpec.Threat.newHatedBy_fields

/-! ## Clamp and dirty predicate (P-THR-2, P-THR-3) -/
#print axioms AzerothSpec.Threat.clampThreat_nonneg
#print axioms AzerothSpec.Threat.clampThreat_of_nonneg
#print axioms AzerothSpec.Threat.clampThreat_of_neg
#print axioms AzerothSpec.Threat.clampThreat_zero
#print axioms AzerothSpec.Threat.clampThreat_idem
#print axioms AzerothSpec.Threat.clampThreat_eq_zero_or_self
#print axioms AzerothSpec.Threat.clampThreat_eq_zero_iff
#print axioms AzerothSpec.Threat.clampThreat_mono
#print axioms AzerothSpec.Threat.clampThreat_add_neg_pin
#print axioms AzerothSpec.Threat.threatensOrder_current_loss
#print axioms AzerothSpec.Threat.threatensOrder_current_gain
#print axioms AzerothSpec.Threat.threatensOrder_other_gain
#print axioms AzerothSpec.Threat.threatensOrder_other_loss
#print axioms AzerothSpec.Threat.threatensOrder_zero

/-! ## Entry-list substrate -/
#print axioms AzerothSpec.Threat.findRef_nil
#print axioms AzerothSpec.Threat.findRef_cons_self
#print axioms AzerothSpec.Threat.findRef_cons_ne
#print axioms AzerothSpec.Threat.mem_of_findRef_eq_some
#print axioms AzerothSpec.Threat.hasRef_of_mem
#print axioms AzerothSpec.Threat.hasRef_eq_true_iff
#print axioms AzerothSpec.Threat.updateFirstRef_length
#print axioms AzerothSpec.Threat.updateFirstRef_of_missing
#print axioms AzerothSpec.Threat.mem_updateFirstRef
#print axioms AzerothSpec.Threat.mem_removeFirstRef
#print axioms AzerothSpec.Threat.removeFirstRef_length_le
#print axioms AzerothSpec.Threat.removeFirstRef_of_missing
#print axioms AzerothSpec.Threat.removeFirstRef_cons_self

/-! ## Stable descending sort (P-THR-12) -/
#print axioms AzerothSpec.Threat.insertDescending_nil
#print axioms AzerothSpec.Threat.insertDescending_length
#print axioms AzerothSpec.Threat.mem_insertDescending
#print axioms AzerothSpec.Threat.insertDescending_head_of_lt
#print axioms AzerothSpec.Threat.insertDescending_tail_of_le
#print axioms AzerothSpec.Threat.insertDescending_sortedDesc
#print axioms AzerothSpec.Threat.sortDescending_nil_singleton
#print axioms AzerothSpec.Threat.sortDescending_pair
#print axioms AzerothSpec.Threat.sortDescending_pair_eq
#print axioms AzerothSpec.Threat.sortDescending_pair_lt
#print axioms AzerothSpec.Threat.sortDescending_triple_eq
#print axioms AzerothSpec.Threat.sortDescending_length
#print axioms AzerothSpec.Threat.mem_sortDescending
#print axioms AzerothSpec.Threat.sortDescending_sortedDesc
#print axioms AzerothSpec.Threat.sortDescending_head_max
#print axioms AzerothSpec.Threat.containerUpdate_dirty
#print axioms AzerothSpec.Threat.containerUpdate_of_clean
#print axioms AzerothSpec.Threat.containerUpdate_of_short
#print axioms AzerothSpec.Threat.containerUpdate_entries_cases
#print axioms AzerothSpec.Threat.containerUpdate_length
#print axioms AzerothSpec.Threat.containerUpdate_sortedDesc_of_dirty
#print axioms AzerothSpec.Threat.managerUpdate_fields

/-! ## Non-negativity preservation (clamp invariant) -/
#print axioms AzerothSpec.Threat.mem_of_findReference_eq_some
#print axioms AzerothSpec.Threat.threatsNonneg_newManager
#print axioms AzerothSpec.Threat.updateFirstRef_threatsNonneg
#print axioms AzerothSpec.Threat.updateLocatedRef_preserves_threatsNonneg
#print axioms AzerothSpec.Threat.setDirty_preserves_threatsNonneg
#print axioms AzerothSpec.Threat.setAccessibleStateOf_preserves_threatsNonneg
#print axioms AzerothSpec.Threat.setOnlineOfflineStateOf_of_missing
#print axioms AzerothSpec.Threat.setOnlineOfflineStateOf_of_same
#print axioms AzerothSpec.Threat.updateOnlineStatusOf_of_missing
#print axioms AzerothSpec.Threat.removeReference_preserves_threatsNonneg

/-! ## Lookups and victim writes (P-THR-15) -/
#print axioms AzerothSpec.Threat.referenceByTarget_online_pin
#print axioms AzerothSpec.Threat.referenceByTarget_offline_none_pin
#print axioms AzerothSpec.Threat.findReference_online_priority_pin
#print axioms AzerothSpec.Threat.findReference_offline_pin
#print axioms AzerothSpec.Threat.findReference_missing_pin
#print axioms AzerothSpec.Threat.getThreat_pins
#print axioms AzerothSpec.Threat.mostHated_unsorted_head_pin
#print axioms AzerothSpec.Threat.isThreatListEmpty_online_only_pin
#print axioms AzerothSpec.Threat.dirty_flag_pins
#print axioms AzerothSpec.Threat.setCurrentVictim_unchecked_exc15
#print axioms AzerothSpec.Threat.setCurrentVictimIfCan_pins
#print axioms AzerothSpec.Threat.clearReferences_pins

/-! ## Threat calculator (P-THR-1) -/
#print axioms AzerothSpec.Threat.calcThreat_zero
#print axioms AzerothSpec.Threat.calcThreat_no_spell
#print axioms AzerothSpec.Threat.calcThreat_spell_no_crit
#print axioms AzerothSpec.Threat.calcThreat_spell_crit
#print axioms AzerothSpec.Threat.calcThreat_calcHost_pins
#print axioms AzerothSpec.Threat.calcThreat_idHost_pins

/-! ## Entry adds: clamp, dirty, pet hook (P-THR-2, P-THR-3) -/
#print axioms AzerothSpec.Threat.entryAdd_of_missing
#print axioms AzerothSpec.Threat.entryAddThreat_eq_core_of_no_pet
#print axioms AzerothSpec.Threat.entryAddCore_preserves_threatsNonneg_of_online
#print axioms AzerothSpec.Threat.entryAddThreat_preserves_threatsNonneg_of_online_no_pet
#print axioms AzerothSpec.Threat.entryAdd_clamp_and_add_pins
#print axioms AzerothSpec.Threat.entryAdd_missing_pin
#print axioms AzerothSpec.Threat.entryAddCore_dirty_pins
#print axioms AzerothSpec.Threat.entryAdd_offline_refresh_pin
#print axioms AzerothSpec.Threat.entryAdd_offline_stays_offline_pin
#print axioms AzerothSpec.Threat.petOwnerToRegister_pins
#print axioms AzerothSpec.Threat.petRegisterGo_stop_pins
#print axioms AzerothSpec.Threat.entryAdd_pet_chain_pins

/-! ## Direct and gated adds (P-THR-4, P-THR-5) -/
#print axioms AzerothSpec.Threat.containerAddThreat_probe_pins
#print axioms AzerothSpec.Threat.addThreatDirectly_self
#print axioms AzerothSpec.Threat.addThreatDirectly_gate_false
#print axioms AzerothSpec.Threat.addThreatDirectly_creation_pins
#print axioms AzerothSpec.Threat.addThreatDirectly_gm_created_offline_pin
#print axioms AzerothSpec.Threat.addThreat_self_and_reject
#print axioms AzerothSpec.Threat.addThreat_zeroed_assist_creates_zero_pin
#print axioms AzerothSpec.Threat.addThreat_noThreat_spell_pins
#print axioms AzerothSpec.Threat.addThreatSimple_eq
#print axioms AzerothSpec.Threat.addThreatSimple_idHost_pins

/-! ## Percent, set, and temp threat (P-THR-6, P-THR-7, P-THR-8) -/
#print axioms AzerothSpec.Threat.percentDelta_neg100
#print axioms AzerothSpec.Threat.percentDelta_of_ne
#print axioms AzerothSpec.Threat.percentDelta_edges
#print axioms AzerothSpec.Threat.percentDelta_raw_pins
#print axioms AzerothSpec.Threat.addThreatPercentTo_of_missing
#print axioms AzerothSpec.Threat.addThreatPercentTo_pins
#print axioms AzerothSpec.Threat.modifyThreatPercent_of_not_online
#print axioms AzerothSpec.Threat.modifyThreatPercent_boundary_pins
#print axioms AzerothSpec.Threat.modifyThreatPercent_offline_below_pin
#print axioms AzerothSpec.Threat.setThreatOf_pins
#print axioms AzerothSpec.Threat.setTempThreatOf_pins
#print axioms AzerothSpec.Threat.temp_zero_asymmetry_pins
#print axioms AzerothSpec.Threat.setTempModifierOf_pin
#print axioms AzerothSpec.Threat.resetTempThreatOf_of_zero_modifier
#print axioms AzerothSpec.Threat.resetTempThreatOf_roundtrip_pin
#print axioms AzerothSpec.Threat.resetTempThreatOf_clamped_no_restore_pin
#print axioms AzerothSpec.Threat.resetThreat_pins

/-! ## Taunt apply and fade events (P-THR-9) -/
#print axioms AzerothSpec.Threat.tauntApply_of_no_online_row
#print axioms AzerothSpec.Threat.tauntApply_of_no_victim
#print axioms AzerothSpec.Threat.tauntApply_of_not_applicable
#print axioms AzerothSpec.Threat.tauntApply_raises_pin
#print axioms AzerothSpec.Threat.tauntApply_second_noop_pin
#print axioms AzerothSpec.Threat.tauntApply_noop_pins
#print axioms AzerothSpec.Threat.tauntApply_offline_current_level_pin
#print axioms AzerothSpec.Threat.tauntFadeOut_of_not_online
#print axioms AzerothSpec.Threat.taunt_fade_roundtrip_pin
#print axioms AzerothSpec.Threat.taunt_fade_after_damage_pin
#print axioms AzerothSpec.Threat.taunt_fade_after_clamped_loss_pin
#print axioms AzerothSpec.Threat.tauntFadeOut_noop_pins
#print axioms AzerothSpec.Threat.effectTauntStep_of_not_creature
#print axioms AzerothSpec.Threat.effectTauntStep_of_dead_victim
#print axioms AzerothSpec.Threat.effectTauntStep_of_absent_taunter
#print axioms AzerothSpec.Threat.effectTauntStep_of_already
#print axioms AzerothSpec.Threat.effectTauntStep_of_no_table
#print axioms AzerothSpec.Threat.effectTauntStep_of_no_victim
#print axioms AzerothSpec.Threat.effectTauntStep_raises_and_switches_pin
#print axioms AzerothSpec.Threat.effectTauntStep_rowless_seats_row_pin
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_of_not_creature
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_of_dead_victim
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_of_dead_taunter
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_of_already
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_of_gm
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_of_no_table
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_raises_pin
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_no_current_noop_pin
#print axioms AzerothSpec.Threat.tauntAuraApplyStep_rowless_noop_pin
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_of_not_creature
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_of_dead_victim
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_of_dead_taunter
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_of_melee_ne
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_of_gm
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_of_no_table
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_evicts_on_empty
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_evict_wipe_pin
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_fade_reselect_pin
#print axioms AzerothSpec.Threat.tauntAuraFadeStep_fade_after_damage_pin

/-! ## Online/offline moves and removal (P-THR-10, P-THR-11, P-THR-27) -/
#print axioms AzerothSpec.Threat.setOnlineOffline_going_offline_pins
#print axioms AzerothSpec.Threat.setOnlineOffline_offline_append_pin
#print axioms AzerothSpec.Threat.setOnlineOffline_coming_online_pin
#print axioms AzerothSpec.Threat.setOnlineOffline_online_dirty_boundary_pins
#print axioms AzerothSpec.Threat.updateOnlineStatusOf_accessible_false_pin
#print axioms AzerothSpec.Threat.setAccessibleStateOf_pins
#print axioms AzerothSpec.Threat.onTargetDestroyed_pins
#print axioms AzerothSpec.Threat.removeReference_of_missing
#print axioms AzerothSpec.Threat.removeReference_pins

/-! ## Victim selection: the 110/130 scan (P-THR-13, P-THR-14) -/
#print axioms AzerothSpec.Threat.scanEntries_nil
#print axioms AzerothSpec.Threat.scanEntries_abort_of_out
#print axioms AzerothSpec.Threat.scanEntries_skip_invalid_drop
#print axioms AzerothSpec.Threat.scanEntries_skip_invalid_keep
#print axioms AzerothSpec.Threat.scanEntries_skip_low_drop
#print axioms AzerothSpec.Threat.scanEntries_found_current_of_le_melee
#print axioms AzerothSpec.Threat.scanEntries_found_current_self
#print axioms AzerothSpec.Threat.scanEntries_found_of_no_current
#print axioms AzerothSpec.Threat.scanEntries_switch_ranged
#print axioms AzerothSpec.Threat.scanEntries_switch_ranged_of_nonneg
#print axioms AzerothSpec.Threat.scanEntries_switch_melee
#print axioms AzerothSpec.Threat.scanEntries_continue_between
#print axioms AzerothSpec.Threat.selectNextVictim_of_empty
#print axioms AzerothSpec.Threat.selectNextVictim_ranged_threshold_pins
#print axioms AzerothSpec.Threat.selectNextVictim_melee_threshold_pins
#print axioms AzerothSpec.Threat.selectNextVictim_current_first_unsorted_pin
#print axioms AzerothSpec.Threat.selectNextVictim_no_current_pins
#print axioms AzerothSpec.Threat.selectNextVictim_invalid_pins
#print axioms AzerothSpec.Threat.selectNextVictim_low_priority_pins
#print axioms AzerothSpec.Threat.selectNextVictim_abort_pins
#print axioms AzerothSpec.Threat.getHostileTarget_sorting_pins
#print axioms AzerothSpec.Threat.getHostileTarget_remembers_none_pin

/-! ## Hated-by fan-outs (P-THR-16, P-THR-17) -/
#print axioms AzerothSpec.Threat.lookupManager_pins
#print axioms AzerothSpec.Threat.updateManager_first_only_pin
#print axioms AzerothSpec.Threat.updateManager_of_missing
#print axioms AzerothSpec.Threat.note_and_forget_hater_pins
#print axioms AzerothSpec.Threat.managersHolding_pin
#print axioms AzerothSpec.Threat.hatedByThreatAssist_noop_gates
#print axioms AzerothSpec.Threat.hatedByThreatAssist_divides_pin
#print axioms AzerothSpec.Threat.hatedByThreatAssist_zero_links_pin
#print axioms AzerothSpec.Threat.addThreatPercentAll_pin
#print axioms AzerothSpec.Threat.addTempThreatAll_lifecycle_pin
#print axioms AzerothSpec.Threat.setOnlineOfflineState_fanout_pins
#print axioms AzerothSpec.Threat.updateThreatTables_pin
#print axioms AzerothSpec.Threat.delete_fanout_pins

/-! ## Live wiring (P-THR-18..P-THR-27) -/
#print axioms AzerothSpec.Threat.live_spellmod_identity_exc9
#print axioms AzerothSpec.Threat.live_total_and_crit
#print axioms AzerothSpec.Threat.live_addGate_exc5
#print axioms AzerothSpec.Threat.live_directGate_exc6
#print axioms AzerothSpec.Threat.live_gm_and_refresh_exc7
#print axioms AzerothSpec.Threat.live_pet_none_exc8
#print axioms AzerothSpec.Threat.live_entryAddThreat_eq_core_exc8
#print axioms AzerothSpec.Threat.live_area_and_valid_exc1_exc12
#print axioms AzerothSpec.Threat.live_lowPriority_pass_eq_exc4
#print axioms AzerothSpec.Threat.live_dead_front_aborts_exc1
#print axioms AzerothSpec.Threat.live_same_kind_invalid_exc12
#print axioms AzerothSpec.Threat.ensureManager_pins_exc11
#print axioms AzerothSpec.Threat.liveAddThreat_pins
#print axioms AzerothSpec.Threat.modifyThreatPercentOf_no_ensure_pin
#print axioms AzerothSpec.Threat.flag_and_school_bit_pins
#print axioms AzerothSpec.Threat.threatSpellFor_pins_exc10
#print axioms AzerothSpec.Threat.spellThreatFacts_eq
#print axioms AzerothSpec.Threat.modThreatAmountAtLevel_pins
#print axioms AzerothSpec.Threat.totalThreatModifier_gates
#print axioms AzerothSpec.Threat.totalThreatModifier_pins_exc16
#print axioms AzerothSpec.Threat.spellThreatEntry_and_multiplier_pins
#print axioms AzerothSpec.Threat.threat_amount_shape_pins
#print axioms AzerothSpec.Threat.liveAssistThreat_zero_no_link_exc13
#print axioms AzerothSpec.Threat.liveAssistThreat_gate_pins
#print axioms AzerothSpec.Threat.liveAssistThreat_divides_pins
#print axioms AzerothSpec.Threat.totalThreatCapture_pin
#print axioms AzerothSpec.Threat.totalThreatAuraFanout_gate_pins
#print axioms AzerothSpec.Threat.totalThreatAuraFanout_lifecycle_pin
#print axioms AzerothSpec.Threat.totalThreatEffectsStep_pins
#print axioms AzerothSpec.Threat.bonusThreatAmount_pins
#print axioms AzerothSpec.Threat.handleThreatSpellsStep_gate_pins
#print axioms AzerothSpec.Threat.handleThreatSpellsStep_arm_pins_exc14
#print axioms AzerothSpec.Threat.effectThreatStep_pins_exc9
#print axioms AzerothSpec.Threat.effectThreatStep_dead_arms
#print axioms AzerothSpec.Threat.evade_and_bg_purge_pins
#print axioms AzerothSpec.Threat.dropManager_lookup_none
#print axioms AzerothSpec.Threat.dropManager_of_missing
#print axioms AzerothSpec.Threat.killUnitThreatStep_eq_drop_purge
#print axioms AzerothSpec.Threat.killUnitThreatStep_pins
#print axioms AzerothSpec.Threat.liveSelectVictim_of_no_casters
#print axioms AzerothSpec.Threat.liveSelectVictim_head_pins
#print axioms AzerothSpec.Threat.liveSelectVictim_skip_pin
#print axioms AzerothSpec.Threat.liveSelectVictim_preempts_abort
#print axioms AzerothSpec.Threat.tauntAuraCasters_pin
#print axioms AzerothSpec.Threat.callerEvadeStep_of_some
#print axioms AzerothSpec.Threat.callerEvadeStep_none_held
#print axioms AzerothSpec.Threat.callerEvadeStep_none_unheld
#print axioms AzerothSpec.Threat.callerEvadeStep_unheld_fresh
#print axioms AzerothSpec.Threat.cthunTauntHead_basic_pins
#print axioms AzerothSpec.Threat.cthunTauntHead_skip_zeroes_pins
