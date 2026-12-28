import AzerothSpec.CooldownTheorems

/-!
Axiom audit for the CD3 cooldown/GCD theorems (CD seam, slice CD3).

Every theorem in `AzerothSpec.CooldownTheorems` is listed below
with `#print axioms`. A clean audit prints, per theorem, either
"does not depend on any axioms" or a dependency list drawn only
from `propext`, `Classical.choice`, and `Quot.sound`. Any other
entry (a stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the gate that slice CD5 wires from this
list. This file is imported by the library root so `lake build`
prints the full audit on every build.
-/

/-! ## Recorded constants -/
#print axioms AzerothSpec.Cooldown.failedNotReady_eq
#print axioms AzerothSpec.Cooldown.excGate7FailedDontReport_eq
#print axioms AzerothSpec.Cooldown.spellmod_ids
#print axioms AzerothSpec.Cooldown.u32Span_eq
#print axioms AzerothSpec.Cooldown.categoryKeyTag_eq
#print axioms AzerothSpec.Cooldown.timedEntry_fields
#print axioms AzerothSpec.Cooldown.mapUpdateInterval_eq

/-! ## Store algebra -/
#print axioms AzerothSpec.Cooldown.lookup_emptyStore
#print axioms AzerothSpec.Cooldown.lookup_insert_self
#print axioms AzerothSpec.Cooldown.lookup_remove_self
#print axioms AzerothSpec.Cooldown.lookup_remove_other
#print axioms AzerothSpec.Cooldown.lookup_insert_other
#print axioms AzerothSpec.Cooldown.lookup_insert_insert
#print axioms AzerothSpec.Cooldown.lookup_dropCaster
#print axioms AzerothSpec.Cooldown.categoryKeyTag_le_categoryKey
#print axioms AzerothSpec.Cooldown.ne_categoryKey_of_lt_tag

/-! ## CD-1 `entryActive` -/
#print axioms AzerothSpec.Cooldown.entryActive_eq_true_iff
#print axioms AzerothSpec.Cooldown.entryActive_eq_false_iff
#print axioms AzerothSpec.Cooldown.entryActive_of_permanent
#print axioms AzerothSpec.Cooldown.entryActive_of_lt_expiry
#print axioms AzerothSpec.Cooldown.entryActive_at_own_expiry
#print axioms AzerothSpec.Cooldown.entryActive_expiry_sub_one
#print axioms AzerothSpec.Cooldown.entryActive_at_expiry_of_not_permanent
#print axioms AzerothSpec.Cooldown.timedEntry_boundary
#print axioms AzerothSpec.Cooldown.optionActive_none
#print axioms AzerothSpec.Cooldown.optionActive_of_permanent
#print axioms AzerothSpec.Cooldown.entryActive_antitone_now
#print axioms AzerothSpec.Cooldown.entryActive_eq_false_mono_now
#print axioms AzerothSpec.Cooldown.optionActive_antitone_now
#print axioms AzerothSpec.Cooldown.optionActive_eq_false_mono_now
#print axioms AzerothSpec.Cooldown.entryActive_mono_expiry

/-! ## GCD counter `gcdActive` -/
#print axioms AzerothSpec.Cooldown.gcdActive_eq_true_iff
#print axioms AzerothSpec.Cooldown.gcdActive_self
#print axioms AzerothSpec.Cooldown.gcdActive_sub_one
#print axioms AzerothSpec.Cooldown.gcdActive_eq_false_of_le
#print axioms AzerothSpec.Cooldown.gcdActive_zero
#print axioms AzerothSpec.Cooldown.gcdActive_antitone_now
#print axioms AzerothSpec.Cooldown.gcdActive_eq_false_mono_now
#print axioms AzerothSpec.Cooldown.gcdActive_mono_until

/-! ## GCD-2/GCD-4 `moddedDuration` -/
#print axioms AzerothSpec.Cooldown.spellModApply_factor
#print axioms AzerothSpec.Cooldown.truncToNat_natCast
#print axioms AzerothSpec.Cooldown.moddedDuration_of_not_player
#print axioms AzerothSpec.Cooldown.moddedDuration_of_ignoresCasterMods
#print axioms AzerothSpec.Cooldown.moddedDuration_of_zero_mods
#print axioms AzerothSpec.Cooldown.moddedDuration_flat_pin
#print axioms AzerothSpec.Cooldown.moddedDuration_floor_zero_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_of_not_player
#print axioms AzerothSpec.Cooldown.gcdHasteApplies_true_pin
#print axioms AzerothSpec.Cooldown.gcdHasteApplies_nonglobal_pin
#print axioms AzerothSpec.Cooldown.gcdHasteApplies_creature_pin
#print axioms AzerothSpec.Cooldown.gcdHasteApplies_melee_pin
#print axioms AzerothSpec.Cooldown.gcdHasteApplies_slot_pin
#print axioms AzerothSpec.Cooldown.gcdHasteApplies_modded_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_haste_half_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_haste_double_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_haste_one_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_nonglobal_ignores_haste_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_player_subtracts_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_creature_no_subtract_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_zero_stays_zero_pin
#print axioms AzerothSpec.Cooldown.gcdDuration_min_one_pin

/-! ## GCD-1/GCD-3 `armGcd` per-category (EXC-GCD-2 CLOSED, EXC-GCD-6 CLOSED) -/
#print axioms AzerothSpec.Cooldown.armGcd_of_triggered
#print axioms AzerothSpec.Cooldown.armGcd_of_startRecoveryTime_zero
#print axioms AzerothSpec.Cooldown.armGcd_armed_absent
#print axioms AzerothSpec.Cooldown.armGcd_preserve_active
#print axioms AzerothSpec.Cooldown.now_le_armGcd_armed
#print axioms AzerothSpec.Cooldown.armGcd_armed_absent_eq_now_iff
#print axioms AzerothSpec.Cooldown.gcdActiveCat_armGcd_of_pos
#print axioms AzerothSpec.Cooldown.gcdActiveCat_armGcd_of_zero
#print axioms AzerothSpec.Cooldown.armGcd_preserve_pin
#print axioms AzerothSpec.Cooldown.armGcd_zero_duration_absent_pin
#print axioms AzerothSpec.Cooldown.armGcd_different_category_pin
#print axioms AzerothSpec.Cooldown.armGcd_haste_half_pin
#print axioms AzerothSpec.Cooldown.gcdActiveCat_same_active_pin
#print axioms AzerothSpec.Cooldown.gcdActiveCat_different_inactive_pin

/-! ## EXC-CD-5 `armGcdCategory` + `rearmAfterPlain` (JEF-558 CD-5 CLOSED) -/
#print axioms AzerothSpec.Cooldown.scfCooldownIsGlobal_eq
#print axioms AzerothSpec.Cooldown.spellCategoryFlags_351_pin
#print axioms AzerothSpec.Cooldown.spellCategoryFlags_other_pin
#print axioms AzerothSpec.Cooldown.armGcdCategory_flagged_arms_pin
#print axioms AzerothSpec.Cooldown.armGcdCategory_unflagged_skips_pin
#print axioms AzerothSpec.Cooldown.armGcdCategory_creature_skips_pin
#print axioms AzerothSpec.Cooldown.armGcdCategory_zero_rec_skips_pin
#print axioms AzerothSpec.Cooldown.armGcdCategory_preserves_active_pin
#print axioms AzerothSpec.Cooldown.armGcdCategory_overwrites_expired_pin
#print axioms AzerothSpec.Cooldown.armGcdCategory_no_subtraction_pin
#print axioms AzerothSpec.Cooldown.rearmAfterPlain_flagged_arms_pin
#print axioms AzerothSpec.Cooldown.rearmAfterPlain_unflagged_no_arm_pin
#print axioms AzerothSpec.Cooldown.rearmAfterPlain_passive_skips_pin
#print axioms AzerothSpec.Cooldown.rearmAfterPlain_permanent_skips_pin
#print axioms AzerothSpec.Cooldown.rearmAfterPlain_guard_blocks_pin

/-! ## EXC-CD-10 + item tail (JEF-558 CD-10 CLOSED) -/
#print axioms AzerothSpec.Cooldown.augmented_base_of_zero_ms
#print axioms AzerothSpec.Cooldown.attrEx2DoNotResetCombatTimers_eq
#print axioms AzerothSpec.Cooldown.rangedBonus_applies_pin
#print axioms AzerothSpec.Cooldown.rangedBonus_creature_skips_pin
#print axioms AzerothSpec.Cooldown.rangedBonus_nonranged_skips_pin
#print axioms AzerothSpec.Cooldown.rangedBonus_ex2_skips_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_ranged_adds_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_ranged_forced_skips_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_ranged_zero_rec_arms_pin
#print axioms AzerothSpec.Cooldown.addCooldownsItem_ranged_adds_pin
#print axioms AzerothSpec.Cooldown.startEventCooldown_ranged_adds_pin
#print axioms AzerothSpec.Cooldown.rearmAfterItem_flagged_arms_pin
#print axioms AzerothSpec.Cooldown.rearmAfterItem_unflagged_no_arm_pin
#print axioms AzerothSpec.Cooldown.rearmAfterItem_ranged_augmented_pin
#print axioms AzerothSpec.Cooldown.rearmAfterItem_guard_blocks_pin
#print axioms AzerothSpec.Cooldown.rearmAfterItem_permanent_skips_pin
#print axioms AzerothSpec.Cooldown.rearmAfterPlain_ranged_augmented_pin

/-! ## CD-2 `hasCooldown` -/
#print axioms AzerothSpec.Cooldown.hasCooldown_emptyStore
#print axioms AzerothSpec.Cooldown.hasCooldown_of_spell_active
#print axioms AzerothSpec.Cooldown.hasCooldown_of_category_active
#print axioms AzerothSpec.Cooldown.hasCooldown_eq_false_of_inactive
#print axioms AzerothSpec.Cooldown.hasCooldown_antitone_now
#print axioms AzerothSpec.Cooldown.hasCooldown_eq_false_mono_now
#print axioms AzerothSpec.Cooldown.hasCooldown_insert_permanent

/-! ## GCD-5 `castGate` per-category (EXC-GCD-2 CLOSED;
EXC-GATE-7 CLOSED by JEF-559; EXC-GATE-11 CLOSED by JEF-560) -/
#print axioms AzerothSpec.Cooldown.castGate_of_triggered
#print axioms AzerothSpec.Cooldown.castGate_denied_of_gcd
#print axioms AzerothSpec.Cooldown.castGate_denied_of_cooldown
#print axioms AzerothSpec.Cooldown.castGate_creature_pin
#print axioms AzerothSpec.Cooldown.castGate_autorepeat_pin
#print axioms AzerothSpec.Cooldown.castGate_allowed_of_inactive
#print axioms AzerothSpec.Cooldown.castGate_different_category_allow_pin
#print axioms AzerothSpec.Cooldown.castGate_same_category_deny_pin
#print axioms AzerothSpec.Cooldown.castGate_some_code
#print axioms AzerothSpec.Cooldown.castGate_eq_some_dontReport_iff
#print axioms AzerothSpec.Cooldown.castGate_onEvent_pin
#print axioms AzerothSpec.Cooldown.castGate_byAura_cooldown_pin
#print axioms AzerothSpec.Cooldown.castGate_byAura_gcd_only_pin
#print axioms AzerothSpec.Cooldown.castGate_gcd_boundary_denied
#print axioms AzerothSpec.Cooldown.castGate_gcd_boundary_allowed
#print axioms AzerothSpec.Cooldown.castGate_entry_boundary_denied
#print axioms AzerothSpec.Cooldown.castGate_entry_boundary_allowed

/-! ## CD-5 guard and CD-4 passive -/
#print axioms AzerothSpec.Cooldown.unexpiredGuardBlocks_of_none
#print axioms AzerothSpec.Cooldown.unexpiredGuardBlocks_of_unexpired
#print axioms AzerothSpec.Cooldown.unexpiredGuardBlocks_of_category_active
#print axioms AzerothSpec.Cooldown.unexpiredGuardBlocks_of_permanent
#print axioms AzerothSpec.Cooldown.unexpiredGuardBlocks_of_expired
#print axioms AzerothSpec.Cooldown.addCooldowns_eq_self_of_guard
#print axioms AzerothSpec.Cooldown.addCooldownsItem_eq_self_of_guard
#print axioms AzerothSpec.Cooldown.lookup_addCooldowns_of_guard
#print axioms AzerothSpec.Cooldown.addCooldowns_eq_self_of_passive
#print axioms AzerothSpec.Cooldown.addCooldownsItem_eq_self_of_passive
#print axioms AzerothSpec.Cooldown.addCooldowns_forced_passive_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_passive_pin

/-! ## CD-3 `cooldownDurations` -/
#print axioms AzerothSpec.Cooldown.cooldownDurations_of_none
#print axioms AzerothSpec.Cooldown.cooldownDurations_of_no_row
#print axioms AzerothSpec.Cooldown.cooldownDurations_item_pin
#print axioms AzerothSpec.Cooldown.cooldownDurations_item_sentinels_pin
#print axioms AzerothSpec.Cooldown.cooldownDurations_other_row_pin

/-! ## Add-path expiries and CD-6 holds -/
#print axioms AzerothSpec.Cooldown.addCooldowns_spell_lookup
#print axioms AzerothSpec.Cooldown.addCooldowns_category_lookup
#print axioms AzerothSpec.Cooldown.addCooldowns_category_modded_lookup
#print axioms AzerothSpec.Cooldown.addCooldowns_spell_expiry_mono_now
#print axioms AzerothSpec.Cooldown.addCooldowns_hold_lookup
#print axioms AzerothSpec.Cooldown.addCooldownsItem_hold_lookup

/-! ## Add-path pins (EXC-CD-8 CLOSED) -/
#print axioms AzerothSpec.Cooldown.addCooldowns_plain_spell_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_plain_category_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_plain_spell_mod_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_plain_category_single_mod_pin
#print axioms AzerothSpec.Cooldown.addCooldownsItem_spell_mod_pin
#print axioms AzerothSpec.Cooldown.addCooldownsItem_category_raw_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_modded_zero_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_hold_plain_pin
#print axioms AzerothSpec.Cooldown.addCooldowns_hold_plain_var
#print axioms AzerothSpec.Cooldown.addCooldowns_hold_category_pin
#print axioms AzerothSpec.Cooldown.addCooldownsItem_hold_modded_pin
#print axioms AzerothSpec.Cooldown.hold_asymmetry_ne

/-! ## CD-7 `onCastExecuted` -/
#print axioms AzerothSpec.Cooldown.onCastExecuted_fst
#print axioms AzerothSpec.Cooldown.onCastExecuted_snd_none
#print axioms AzerothSpec.Cooldown.onCastExecuted_snd_some
#print axioms AzerothSpec.Cooldown.onCastExecuted_triggered_fst

/-! ## W2b split-phase pins -/
#print axioms AzerothSpec.Cooldown.onCastFinished_fst
#print axioms AzerothSpec.Cooldown.onCastFinished_snd_none
#print axioms AzerothSpec.Cooldown.onCastFinished_snd_some
#print axioms AzerothSpec.Cooldown.resetGcd_erases_pin
#print axioms AzerothSpec.Cooldown.resetGcd_preserves_other_pin
#print axioms AzerothSpec.Cooldown.resetGcd_of_triggered
#print axioms AzerothSpec.Cooldown.resetGcd_of_startRecoveryTime_zero
#print axioms AzerothSpec.Cooldown.start_finish_eq_onCastExecuted
#print axioms AzerothSpec.Cooldown.start_finish_gcd_uses_start

/-! ## CD-9 `startEventCooldown` (EXC-CD-8 fade fold-in CLOSED) -/
#print axioms AzerothSpec.Cooldown.startEventCooldown_of_none
#print axioms AzerothSpec.Cooldown.startEventCooldown_emptyStore
#print axioms AzerothSpec.Cooldown.startEventCooldown_of_not_permanent
#print axioms AzerothSpec.Cooldown.startEventCooldown_conversion_category_pin
#print axioms AzerothSpec.Cooldown.startEventCooldown_conversion_spell_pin
#print axioms AzerothSpec.Cooldown.startEventCooldown_single_mod_spell_pin
#print axioms AzerothSpec.Cooldown.startEventCooldown_single_mod_category_pin
#print axioms AzerothSpec.Cooldown.startEventCooldown_single_mod_zero_spell_pin
#print axioms AzerothSpec.Cooldown.startEventCooldown_single_mod_zero_category_pin

/-! ## Login seeding -/
#print axioms AzerothSpec.Cooldown.seedCooldowns_nil
#print axioms AzerothSpec.Cooldown.seedCooldowns_spell_pin
#print axioms AzerothSpec.Cooldown.seedCooldowns_category_pin
#print axioms AzerothSpec.Cooldown.seedCooldowns_drops_existing_pin

/-! ## Equip on-use lockout -/
#print axioms AzerothSpec.Cooldown.flagNoEquipCooldown_eq
#print axioms AzerothSpec.Cooldown.triggerOnUse_eq
#print axioms AzerothSpec.Cooldown.equipLockoutMs_eq
#print axioms AzerothSpec.Cooldown.applyEquipCooldown_of_flagged
#print axioms AzerothSpec.Cooldown.applyEquipCooldown_nil
#print axioms AzerothSpec.Cooldown.applyEquipCooldown_cons_skip_empty
#print axioms AzerothSpec.Cooldown.applyEquipCooldown_cons_skip_trigger
#print axioms AzerothSpec.Cooldown.applyEquipCooldown_cons_skip_unknown
#print axioms AzerothSpec.Cooldown.applyEquipCooldown_single_pin
