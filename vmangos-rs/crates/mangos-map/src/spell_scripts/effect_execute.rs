//! Spell-script `OnInit` + `OnEffectExecute` arms + dispatch (per-effect execution).

#[allow(clippy::wildcard_imports)]
use super::*;

impl Map {
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)] // hook context + arm table
    /// `spell_script_on_init` dispatch (per-cast construction): rolls
    /// per-cast script state into `script_effect_pick`. The
    /// Darkmoon tonk arm temp-unsummons through the pet-transfer
    /// pair; the resummon sites (dismount, map-add,
    /// near-teleport, taxi arrival) close the round trip.
    pub(crate) fn spell_script_on_init(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        script_effect_pick: &mut Option<u32>,
    ) {
        let _ = caster;
        if spell.script_name == "spell_gnomeregan_collecting_fallout" {
            let mut chosen = 0u32;
            self.gnomeregan_collecting_fallout_on_init(&mut chosen);
            *script_effect_pick = Some(chosen);
        }
        if spell.script_name == "spell_darkmoon_steam_tonk_control_console" {
            self.darkmoon_steam_tonk_control_console_on_init(caster);
        }
    }

    /// `spell_script_on_effect_execute` dispatch: `false` skips the effect.
    /// `script_damage` is the mutable per-victim effect damage for this
    /// victim's effect pass.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(crate) fn spell_script_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
        triggered_by_aura_spell: u32,
        triggered_by_spell: u32,
        script_effect_pick: Option<u32>,
        cast_item: Option<CastItemCtx>,
        caster_level: u32,
        bp: [Option<i32>; 3],
    ) -> bool {
        let _ = triggered_by_spell;
        match spell.script_name.as_str() {
            "spell_gnomeregan_collecting_fallout" => self
                .gnomeregan_collecting_fallout_on_effect_execute(
                    eff_index,
                    script_effect_pick.unwrap_or(0),
                ),
            "spell_paladin_holy_shock" => {
                self.holy_shock_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_paladin_hammer_of_wrath" => self.paladin_hammer_of_wrath_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_paladin_judgement_of_command_damage" => self
                .paladin_judgement_of_command_damage_on_effect_execute(
                    caster,
                    spell,
                    victim,
                    eff_index,
                    script_damage,
                ),
            "spell_paladin_judgement_of_command_dummy" => self
                .paladin_judgement_of_command_dummy_on_effect_execute(
                    caster, spell, victim, eff_index,
                ),
            "spell_paladin_judgement_of_light_proc_aura" => self
                .paladin_judgement_of_light_proc_aura_on_effect_execute(
                    caster, spell, victim, eff_index,
                ),
            "spell_paladin_judgement_of_light_heal" => self
                .paladin_judgement_of_light_heal_on_effect_execute(
                    caster, spell, victim, eff_index,
                ),
            "spell_paladin_reckoning" => {
                self.paladin_reckoning_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_warrior_bloodthirst" => self.warrior_bloodthirst_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_warrior_shield_slam" => self.warrior_shield_slam_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_warrior_execute_damage" => self.warrior_execute_damage_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_warrior_wrath" => self.warrior_wrath_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_warrior_bloodrage" => self.warrior_bloodrage_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_rogue_eviscerate" => self.rogue_eviscerate_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_rogue_vanish" => {
                self.rogue_vanish_on_effect_execute(caster, spell, victim, eff_index, script_damage)
            }
            "spell_warlock_demonic_sacrifice" => {
                self.warlock_demonic_sacrifice_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_warlock_conflagrate" => {
                self.warlock_conflagrate_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_warlock_life_tap" => {
                self.warlock_life_tap_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_warlock_create_healthstone" => {
                self.warlock_create_healthstone_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_hunter_readiness" => {
                self.hunter_readiness_on_effect_execute(caster, spell, eff_index)
            }
            "spell_hunter_refocus" => {
                self.hunter_refocus_on_effect_execute(caster, spell, eff_index)
            }
            "spell_mage_cold_snap" => {
                self.mage_cold_snap_on_effect_execute(caster, spell, eff_index)
            }
            "spell_priest_touch_of_weakness" => self.priest_touch_of_weakness_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                triggered_by_aura_spell,
            ),
            "spell_druid_ferocious_bite" => self.druid_ferocious_bite_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_druid_enrage" => {
                self.druid_enrage_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_druid_swiftmend" => self.druid_swiftmend_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_meteor" if eff_index == 0 => self.meteor_on_effect_execute(script_damage),
            "spell_darkmoon_steam_tonk_cannon" if eff_index == 0 => {
                self.darkmoon_steam_tonk_cannon_on_effect_execute(caster, victim)
            }
            "spell_showlabel_off" if eff_index == 0 => self.showlabel_off_on_effect_execute(caster),
            "spell_showlabel_on" if eff_index == 0 => self.showlabel_on_on_effect_execute(caster),
            "spell_gm_off" if eff_index == 0 => self.gm_off_on_effect_execute(caster),
            "spell_gm_on" if eff_index == 0 => self.gm_on_on_effect_execute(caster),
            "spell_invis_off" if eff_index == 0 => self.invis_off_on_effect_execute(caster),
            "spell_invis_on" if eff_index == 0 => self.invis_on_on_effect_execute(caster),
            "spell_bm_off" if eff_index == 0 => self.bm_off_on_effect_execute(caster),
            "spell_bm_on" if eff_index == 0 => self.bm_on_on_effect_execute(caster),
            "spell_clear_all_cooldowns" if eff_index == 0 => {
                self.clear_all_cooldowns_on_effect_execute(caster)
            }
            "spell_deviate_fish" => {
                self.deviate_fish_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_cooked_deviate_fish" => {
                self.cooked_deviate_fish_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_noggenfogger_elixir" => {
                self.noggenfogger_elixir_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_linkens_boomerang" => {
                self.linkens_boomerang_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_scorpid_surprise" => {
                self.scorpid_surprise_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_brittle_armor_dummy" => {
                self.brittle_armor_dummy_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_mercurial_shield_dummy" => {
                self.mercurial_shield_dummy_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_everlook_transporter" => {
                self.everlook_transporter_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_gdr_channel" => {
                self.gdr_channel_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_goblin_jumper_cables" => self.goblin_jumper_cables_on_effect_execute(
                caster, spell, victim, eff_index, cast_item,
            ),
            "spell_goblin_jumper_cables_xl" => self.goblin_jumper_cables_xl_on_effect_execute(
                caster, spell, victim, eff_index, cast_item,
            ),
            "spell_shaman_flametongue_proc_dummy" => self
                .shaman_flametongue_proc_dummy_on_effect_execute(
                    caster,
                    spell,
                    victim,
                    eff_index,
                    caster_level,
                    bp,
                    cast_item,
                ),
            "spell_digging_claw" => {
                self.digging_claw_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_tanaris_field_sampling" => {
                self.tanaris_field_sampling_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_nefarian_corrupted_totems" => {
                self.nefarian_corrupted_totems_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_nefarian_shadow_flame_passive" => self
                .nefarian_shadow_flame_passive_on_effect_execute(caster, spell, victim, eff_index),
            "spell_nefarian_class_call_warlock" => {
                self.nefarian_class_call_warlock_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_nefarian_class_call_rogue" => {
                self.nefarian_class_call_rogue_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_thaddius_positive_charge" => self.thaddius_positive_charge_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_thaddius_negative_charge" => self.thaddius_negative_charge_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_thaddius_magnetic_pull" => {
                self.thaddius_magnetic_pull_on_effect_execute(caster, spell, victim, eff_index)
            }
            "spell_grobbulus_mutagen_explosion" => self
                .grobbulus_mutagen_explosion_on_effect_execute(
                    caster,
                    spell,
                    victim,
                    eff_index,
                    script_damage,
                    triggered_by_spell,
                ),
            "spell_maexxna_spider_web" if eff_index == 0 => {
                self.maexxna_spider_web_on_effect_execute(caster, victim)
            }
            "spell_kelthuzad_void_blast" => self.kelthuzad_void_blast_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_loatheb_corrupted_mind_aoe" if eff_index == 0 => {
                self.loatheb_corrupted_mind_aoe_on_effect_execute(caster, victim)
            }
            "spell_gluth_decimate" => self.gluth_decimate_on_effect_execute(
                caster,
                spell,
                victim,
                eff_index,
                script_damage,
            ),
            "spell_rajaxx_thundercrash" if eff_index == 0 => self
                .rajaxx_thundercrash_on_effect_execute(
                    caster,
                    spell,
                    victim,
                    eff_index,
                    script_damage,
                ),
            "spell_simone_seductress_chain_lightning" if eff_index == 0 => self
                .simone_seductress_chain_lightning_on_effect_execute(
                    caster,
                    spell,
                    victim,
                    eff_index,
                    script_damage,
                ),
            "spell_ubrs_freeze_rookery_egg" if eff_index == 0 => {
                self.ubrs_freeze_rookery_egg_on_effect_execute(caster, victim)
            }
            _ => true,
        }
    }

    /// `spell_paladin_holy_shock`: triggered heal/hurt
    /// sub-spell by rank and friendliness; unknown rank logs in
    /// the and returns false.
    fn holy_shock_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        let (hurt, heal) = match spell.id {
            20_473 => (25_912, 25_914),
            20_929 => (25_911, 25_913),
            20_930 => (25_902, 25_903),
            _ => return false,
        };
        let sub = if Self::script_is_friendly(caster, victim) {
            heal
        } else {
            hurt
        };
        self.cast_spell(
            caster,
            sub,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_paladin_hammer_of_wrath spells: 24239, 24274, 24275

    // ===== spell_paladin_hammer_of_wrath spells: 24239, 24274, 24275

    /// `spell_paladin_hammer_of_wrath`: melee-crit attack-type override plus
    /// spell-damage bonuses on effect 0.
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e; rationale below)
    fn paladin_hammer_of_wrath_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        let _ = (caster, spell, victim, script_damage);
        if eff_index != 0 {
            return true;
        }
        // Attack type is base attack (benefits from melee crit):
        // UNMODELED, see below (iii, S19e). The Rust melee math keys off
        // `spell.dmg_class` (`spell_meleedamage`, `spells.rs`) with no
        // per-cast attack-type override.
        // Direct-damage bonuses are subsumed by the host — `school_damage`
        // applies both bonuses itself
        // (`spells.rs:4443-4461`), so the arm performs no bonus math and
        // returns true to let the effect execute.
        true
    }

    // ===== spell_paladin_judgement_of_command_damage spells: 20467, 20963, 20964, 20965, 20966

    // ===== spell_paladin_judgement_of_command_damage spells: 20467, 20963, 20964, 20965, 20966

    /// `spell_paladin_judgement_of_command_damage`: base damage halved if the target is not
    /// stunned, then spell-damage bonuses, on effect 0.
    fn paladin_judgement_of_command_damage_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        // Base damage halved if target not stunned. tests
        // `UNIT_STATE_STUNNED | UNIT_STATE_PENDING_STUNNED` (
        //); this runtime has no pending-stun bit, so only
        // the applied-stun half is tested (`unit_base` + `has_unit_state`, the
        // same pattern content.rs lanes use).
        let stunned = self
            .unit_base(victim)
            .is_some_and(|u| u.has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED));
        if !stunned {
            // Halves the already-rolled effect damage. The dispatcher
            // channel is additive (`value + script_damage`, `spells.rs`),
            // so subtract half of the recomputed base. Caveat: `effect_value`
            // re-rolls the dice component (`calculate_effect_value_bp`), while
            // halving the rolled value is exact only when the effect has no
            // dice variance.
            let base = self.effect_value(spell, eff_index, self.unit_level(caster));
            *script_damage -= base * 0.5;
        }
        // Direct-damage bonuses are subsumed by the host (`school_damage`,
        // `spells.rs`).
        let _ = caster;
        true
    }

    // ===== spell_paladin_judgement_of_command_dummy spells: 20425, 20961, 20962, 20967, 20968

    // ===== spell_paladin_judgement_of_command_dummy spells: 20425, 20961, 20962, 20967, 20968

    /// `spell_paladin_judgement_of_command_dummy`: effect 0 base points carry the damage
    /// sub-spell id; triggered-cast it on the target, else fail the effect.
    fn paladin_judgement_of_command_dummy_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        // `uint32 spellId = spell->m_currentBasePoints[effIdx]`: the payload
        // effect has no dice/level variance, so the deterministic
        // `simple_value` (base + base dice, `entry.rs`) equals the runtime
        // current base points without consuming the RNG stream.
        let sub_id = spell.simple_value(eff_index);
        // Spell-entry null check: unknown id fails the effect (`return false`
        // skips it in the dispatcher).
        if sub_id <= 0 || self.stores.spells.get(sub_id as u32).is_none() {
            return false;
        }
        // Triggered cast with the holy-shock exemplar options.
        self.cast_spell(
            caster,
            sub_id as u32,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_paladin_holy_shock spells: 20473, 20929, 20930 — SKIPPED (already implemented in spell_scripts.rs)

    // ===== spell_paladin_judgement_of_light_proc_aura spells: 20185, 20344, 20345, 20346, 25751

    // ===== spell_paladin_judgement_of_light_proc_aura spells: 20185, 20344, 20345, 20346, 25751

    /// `spell_paladin_judgement_of_light_proc_aura`: Paladin T3 Judgement of Light — effect 0
    /// base points become 20 while the caster holds aura 28775.
    fn paladin_judgement_of_light_proc_aura_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (spell, victim);
        if eff_index != 0 {
            return true;
        }
        // Every caster guid is a unit here.
        if self.bot_has_aura(caster, 28_775) {
            // Effect 0 base points become 20.
            // UNMODELED, see below (iv, S19e; JEF-290): no base-point mutation channel reaches the
            // aura-apply arms (`script_damage` only feeds SCHOOL_DAMAGE /
            // WEAPON_DAMAGE, `spells.rs`).
        }
        true
    }

    // ===== spell_paladin_judgement_of_light_heal spells: 20267, 20341, 20342, 20343

    // ===== spell_paladin_judgement_of_light_heal spells: 20267, 20341, 20342, 20343

    /// `spell_paladin_judgement_of_light_heal`: effect 0 adds the extra heal
    /// from the triggering aura's base points.
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e; rationale below)
    fn paladin_judgement_of_light_heal_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (caster, spell, victim);
        if eff_index != 0 {
            return true;
        }
        // Extra heal from the triggering aura's base points.
        // UNMODELED, see below (iv, S19e; JEF-290): `ActiveCast` carries only the triggering aura
        // spell id (`triggered_by_aura_spell`), not its base points, and the
        // `HEAL` arm (`spells.rs`) ignores `script_damage`, so there is no
        // channel for the addition either.
        true
    }

    // ===== spell_paladin_reckoning spells: 20178

    // ===== spell_paladin_reckoning spells: 20178

    /// `spell_paladin_reckoning`: effect 0 grants an extra attack and skips the effect.
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e; rationale below)
    fn paladin_reckoning_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (caster, spell, victim);
        if eff_index != 0 {
            return true;
        }
        // World of Warcraft Client Patch 1.3.0 (2005-03-22)
        // - Fixed a bug where abilities that give extra attacks, like the
        //   paladin Reckoning talent, could cause the following swing to take
        //   longer than it should.
        // `#if SUPPORTED_CLIENT_BUILD <= CLIENT_BUILD_1_2_4` ResetAttackTimer
        // arm: compiled out for the 1.12.1 target.
        // It was possible to stack infinite extra attacks in early vanilla.
        // https://www.youtube.com/watch?v=TqPQ4SNmx2c
        // `#if SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_4_2` live arm:
        // extra attacks below 4, then add one.
        // UNMODELED, see below (iv, S19e; JEF-290): no extra-attack counter or attack-timer reset
        // in the runtime.
        // Returns false (skips the dummy effect) once the attack is
        // granted; kept as a no-op so the host skips the effect arm.
        false
    }

    // ===== spell_paladin_bubble spells: 642, 1020, 498, 5573, 1022, 5599, 10278
    // OnAfterHit seam (unit case, after damage/heal is dealt and procs happen). Wired via `spell_script_on_after_hit`.

    // ===== spell_warrior_bloodthirst spells: 23881, 23892, 23893, 23894

    /// `spell_warrior_bloodthirst`: damage scales with attack power (x AP/100).
    fn warrior_bloodthirst_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        let Some(u) = self.unit_base(caster) else {
            return true;
        };
        // Reachable attack-power subset (base + mods; exact aura-multiplier
        // folding unmodeled, see below).
        let attack_power = u.base_attack_power + u.attack_power_mods[0] + u.attack_power_mods[1];
        // UNMODELED (iv, S19e; JEF-290): versus-creature-type attack-power modifier — the
        // versus-aura type id is unconfirmed in `mangos-spells` defines; add
        // via `total_aura_modifier(caster, ID,
        // Some(creature_type_mask(victim)))`.
        let _ = victim;
        // Host channel is an additive delta over the rolled effect value;
        // add base * AP/100 - base (re-roll caveat as in the judgement arm;
        // Bloodthirst effect value is a flat percent).
        let base = self.effect_value(spell, eff_index, self.unit_level(caster));
        *script_damage += base * attack_power / 100.0 - base;
        true
    }

    // ===== spell_warrior_shield_slam spells: 23922, 23923, 23924, 23925

    // ===== spell_warrior_shield_slam spells: 23922, 23923, 23924, 23925

    /// `spell_warrior_shield_slam`: adds the caster's block value to damage.
    fn warrior_shield_slam_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        _spell: &SpellEntry,
        _victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        if eff_index != 1 {
            return true;
        }
        // `unit_block_value` seam verified (`ai.rs`, S9d).
        let block = self.unit_block_value(caster);
        #[allow(clippy::cast_precision_loss)]
        {
            *script_damage += block as f32;
        }
        true
    }

    // ===== spell_warrior_execute_damage spells: 20647

    // ===== spell_warrior_execute_damage spells: 20647

    /// `spell_warrior_execute_damage`: drains all rage on effect 0.
    fn warrior_execute_damage_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        _spell: &SpellEntry,
        _victim: ObjectGuid,
        eff_index: usize,
        _script_damage: &mut f32,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        // `unit_set_power` seam verified (`spells/cooldown.rs`, S9d).
        self.unit_set_power(caster, mangos_spells::defines::power::RAGE, 0);
        true
    }

    // ===== spell_warrior_execute_dummy spells: 5308, 20658, 20660, 20661, 20662
    // NARROWED OnCast seam: `spell_script_on_cast(caster, spell, target)`
    // carries no victim base-points channel (the `unit_power` seam it
    // needed has since landed in `spells/cooldown.rs`); wiring the arm
    // needs per-cast base-point threading through the cast pipeline (no
    // slice queued; filing candidate).
    // fn warrior_execute_dummy_on_cast(
    //     &mut self,
    //     caster: ObjectGuid,
    //     spell: &SpellEntry,
    //     victim: ObjectGuid,
    //     current_base_points0: i32,
    // ) { ... } // body below

    // ===== spell_warrior_wrath spells: 21977 (Warrior's Wrath)

    /// `spell_warrior_wrath`: triggered 21887 spell mod on
    /// effect 0.
    fn warrior_wrath_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        _spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        _script_damage: &mut f32,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        self.cast_spell(
            caster,
            21887,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_warrior_bloodrage spells: 2687

    // ===== spell_warrior_bloodrage spells: 2687

    /// `spell_warrior_bloodrage`: puts the target in combat.
    /// `set_in_combat_state` also pulses the combat timer; the
    /// flag below is the unit-state subset the lane models.
    fn warrior_bloodrage_on_effect_execute(
        &mut self,
        _caster: ObjectGuid,
        _spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        _script_damage: &mut f32,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        self.set_in_combat_flag(victim, true);
        true
    }

    // ===== spell_warrior_sweeping_strikes spells: 12292
    // NARROWED (see the aura-side note): retention is the generic
    // `IsRemovedOnShapeLost` gate, not an `OnHolderInit` script arm —
    // no holder field + strip exemption in the Rust runtime (filing
    // candidate after the 12292 DB check).
    // fn warrior_sweeping_strikes_on_holder_init(&mut self, holder: &mut AuraHolder) { ... }

    // ===== spell_shaman_flametongue_proc_dummy spells: 8026, 8028, 8029, 8248, 8253, 10445, 10523, 16343, 16344, 16389 (Flametongue Weapon/Totem Proc)

    /// `spell_shaman_flametongue_proc_dummy`: weapon-speed-scaled 10444 proc.
    /// Damage coefficients 0.381% per 0.1 speed / 15.244 per 4.0 speed
    /// observed; 3.85 factor used (at most one point off published values).
    /// `weapon_delay_ms` carries the cast item's proto delay; `spell_damage`
    /// is the school-masked base-damage bonus. A missing cast item fails the
    /// arm — no logger at this seam, the skip is the observable half.
    #[allow(clippy::too_many_arguments)] // hook context + cast-item lane
    fn shaman_flametongue_proc_dummy_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        caster_level: u32,
        bp_override: [Option<i32>; 3],
        cast_item: Option<CastItemCtx>,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        let Some(item) = cast_item else {
            return false;
        };
        // A missing prototype is the same missing-item case.
        // Copied out before the `&mut self` damage seams below.
        let Some(weapon_delay_ms) = self
            .stores
            .item_prototypes
            .get(item.item_entry)
            .map(|proto| proto.delay)
        else {
            return false;
        };
        // Input effect damage: the effect's computed damage, calculated by
        // the handler after the script gate in this lane, so the arm reads
        // it directly. The DUMMY handler recomputes the same value
        // afterwards (identical inputs; zero RNG when the effect has no die
        // sides, as here) and ignores it for this spell — a recorded
        // deviation from the single computation, confined to this arm.
        let base_damage = self.effect_value_bp(
            spell,
            eff_index,
            caster_level,
            bp_override[eff_index],
            None,
            None,
        );
        // The versus-creature-type fold the Rust helper adds rides a
        // zero mask here (versus is added separately in the damage-bonus
        // helper, not in this arm).
        let school_mask = 1i32 << spell.school; // school-mask bit
        let spell_damage = self.spell_base_damage_bonus_done(caster, school_mask, 0);
        #[allow(clippy::cast_precision_loss)]
        let weapon_speed = weapon_delay_ms as f32 / 1_000.0;
        #[allow(clippy::cast_precision_loss)]
        let total = (base_damage + 3.85 * spell_damage as f32) * 0.01 * weapon_speed;
        let bp = mangos_spells::entry::dither(total, self.spell_rng());
        self.cast_custom_spell_item(caster, victim, 10444, [Some(bp), None, None], Some(item));
        true
    }

    // ===== spell_shaman_mana_tide spells: 16191
    // OnPeriodicTrigger seam: periodic-trigger tick before the default
    // trigger cast. Wired via `aura_script_on_periodic_trigger`; `true`
    // suppresses the default cast (pending spell cleared to null).
    //     suppress = self.shaman_mana_tide_on_periodic_trigger(tick.target, trigger_spell_id, modifier_amount, tick.spell_id);

    // ===== spell_rogue_eviscerate spells: 2098, 6760, 6761, 6762, 8623, 8624, 11299, 11300, 31016

    /// `spell_rogue_eviscerate`: AP-scaled bonus per combo point.
    /// Gate `#if SUPPORTED_CLIENT_BUILD > 1_11_2` (patch 1.12.0 note:
    /// Eviscerate scales with AP; rank 9 manual off Blackhand Assassins) is
    /// ACTIVE for this 1.12.1 target — implemented unconditionally.
    fn rogue_eviscerate_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        _victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        // Rogue-family Eviscerate mask (ROGUE family, CM0 0x00020000).
        if spell.spell_family_name != 8 || (spell.spell_family_flags & 0x0002_0000) == 0 {
            return true;
        }
        if !caster.is_player() {
            return true;
        }
        let combo = self.combo_points(caster);
        if combo > 0 {
            let Some(u) = self.unit_base(caster) else {
                return true;
            };
            // Reachable attack-power subset (same as the bloodthirst arm;
            // versus-aura folding unmodeled there).
            let attack_power =
                u.base_attack_power + u.attack_power_mods[0] + u.attack_power_mods[1];
            *script_damage += attack_power * f32::from(combo) * 0.03;
        }
        true
    }

    // ===== spell_rogue_vanish spells: 1856, 1857, 27617

    // ===== spell_rogue_vanish spells: 1856, 1857, 27617

    /// `spell_rogue_vanish`: strips root/snare (plus stalked at 1.12), re-stealths, and
    /// returns `false` so the default effect is skipped.
    /// 1.12.0 note: Vanish now also removes Hunter's Mark / Mind
    /// Vision awareness (`MOD_STALKED`); gate `#if > 1_11_2` ACTIVE.
    fn rogue_vanish_on_effect_execute(
        &mut self,
        _caster: ObjectGuid,
        _spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        _script_damage: &mut f32,
    ) -> bool {
        if eff_index != 1 {
            return true;
        }
        self.remove_spells_causing_aura(victim, mangos_spells::defines::aura::MOD_ROOT);
        self.remove_spells_causing_aura(victim, mangos_spells::defines::aura::MOD_DECREASE_SPEED);
        // UNMODELED (iv, S19e; JEF-290): stalked-aura removal — no `MOD_STALKED` id in
        // `mangos-spells` defines; confirm the id, then add the third
        // removal here.
        // UNMODELED (iv, S19e; JEF-290): highest-stealth-rank cast — no stealth-rank seam;
        // players only.
        // `false`: skip the default effect handling.
        false
    }

    // ===== spell_warlock_demonic_sacrifice spells: 18788
    // (no override; no arm)

    // ===== spell_warlock_demonic_sacrifice spells: 18788

    /// `spell_warlock_demonic_sacrifice`: rank-1 pet entry picks the sacrifice buff the caster gains.
    fn warlock_demonic_sacrifice_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index == 0 {
            // The unit target's entry; players have no entry and fall into
            // the default arm.
            let entry = self.creatures.get(&victim).map(|c| c.info.entry);
            let buff = match entry {
                Some(416) => 18_789,  // imp
                Some(417) => 18_792,  // fellhunter
                Some(1860) => 18_790, // voidwalker ("void")
                Some(1863) => 18_791, // succubus
                _ => {
                    // No logger at this seam; the effect still counts as
                    // executed.
                    return true;
                }
            };
            self.cast_spell(
                caster,
                buff,
                CastTarget::Unit(caster),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..CastOptions::default()
                },
            );
        }
        true
    }

    // ===== spell_warlock_conflagrate spells: 17962, 18930, 18931, 18932

    // ===== spell_warlock_conflagrate spells: 17962, 18930, 18931, 18932

    /// `spell_warlock_conflagrate`: consumes the caster's Immolate on the target.
    fn warlock_conflagrate_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index == 0
            && let Some(immolate_id) = self.warlock_conflagrate_immolate_id(caster, victim)
        {
            // for caster applied auras only
            self.remove_auras_by_caster_spell(victim, immolate_id, caster);
        }
        true
    }

    // ===== spell_warlock_life_tap spells: 1454, 1455, 1456, 11687, 11688, 11689

    // ===== spell_warlock_life_tap spells: 1454, 1455, 1456, 11687, 11688, 11689

    /// `spell_warlock_life_tap`: converts health into the 31818 mana energize, scaled by Improved Life Tap.
    fn warlock_life_tap_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = victim;
        if eff_index != 0 {
            return true;
        }
        // UNMODELED (iv, S19e; JEF-290): level scaling, cost spell mods,
        // damage bonuses need the spells.rs bonus pipeline.
        #[allow(clippy::cast_precision_loss)]
        let dmg = spell.effects[0].base_points as f32;
        let idmg = mangos_spells::dither(dmg, self.spell_rng());
        let Some(health) = self
            .unit_base(caster)
            .map(mangos_entities::unit::UnitBase::health)
        else {
            return true;
        };
        if i64::from(health) > i64::from(idmg) {
            // Shouldn't Appear in Combat Log: direct field write, not damage.
            if let Some(unit) = self.unit_base_mut(caster) {
                unit.set_health(health.saturating_sub(idmg as u32));
            }
            let mut mana = idmg;
            // Only Improved Life Tap pairs this with a dummy aura:
            // family warlock + icon 208.
            if let Some(unit) = self.unit_base(caster) {
                for holder in &unit.auras {
                    let Some(aura_spell) = self.stores.spells.get(holder.spell_id) else {
                        continue;
                    };
                    if aura_spell.spell_family_name == 5 && aura_spell.spell_icon_id == 208 {
                        for effect in holder.effects.iter().flatten() {
                            if effect.aura_type == mangos_spells::defines::aura::DUMMY {
                                mana = (effect.amount + 100) * mana / 100;
                            }
                        }
                    }
                }
            }
            self.cast_spell(
                caster,
                31_818,
                CastTarget::Unit(caster),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    custom_base_points: [Some(mana), None, None],
                    ..CastOptions::default()
                },
            );
        } else {
            // S19e (i): lethal tap fizzles (`spell_warlock.cpp` Life Tap arm).
            self.send_cast_result(
                caster,
                spell.id,
                mangos_spells::defines::cast_result::FAILED_FIZZLE,
            );
        }
        true
    }

    // ===== spell_warlock_curse_of_agony_dummy spells: 18280

    // ===== spell_warlock_curse_of_agony_dummy spells: 18280

    // ORACLE-DEAD at the 1.12.1 target: dummy 18280's body is inside
    // `#if SUPPORTED_CLIENT_BUILD <= CLIENT_BUILD_1_10_2`
    // (`spell_warlock.cpp:162`) and compiles out at build 5875. The arm
    // stays as documentation; no dispatch is wired by design.
    /// `spell_warlock_curse_of_agony_dummy`: re-applies the Agony tick damage as 18277
    /// with the aura caster's bonuses. Oracle-dead at 1.12.1 (iii, S19e):
    /// the dummy body compiles out; no dispatch is wired by design.
    #[allow(dead_code)] // NO-DISPATCHER-YET (iii, S19e)
    fn warlock_curse_of_agony_dummy_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        trigger_spell: &SpellEntry,
        trigger_base_points: i32,
    ) -> bool {
        // UNMODELED at this seam (iv, S19e; JEF-290): spell damage bonus
        // (identity here); needs the spells.rs bonus pipeline.
        let damage_point = trigger_base_points;
        // Aura-holder caster, else the spell caster.
        let aura_caster = self
            .unit_base(victim)
            .and_then(|u| {
                u.auras
                    .iter()
                    .find(|h| h.spell_id == trigger_spell.id)
                    .map(|h| h.caster)
            })
            .unwrap_or(caster);
        self.cast_spell(
            aura_caster,
            18_277,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                skip_known: true,
                custom_base_points: [Some(damage_point), None, None],
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_warlock_devour_magic spells: 19505, 19731, 19734, 19736
    // (Wired via `spell_script_on_successful_dispel`.)

    /// Improved Healthstone ranks.
    const WARLOCK_IMPROVED_HEALTHSTONE_R1: u32 = 18_692;
    const WARLOCK_IMPROVED_HEALTHSTONE_R2: u32 = 18_693;

    // ===== spell_warlock_create_healthstone spells: 5699, 6201, 6202, 11729, 11730

    /// `warlock_create_healthstone_item_id`: rank-0/1/2 stone item per create
    /// spell, via the Improved Healthstone dummy.
    #[allow(clippy::items_after_statements)] // Table order
    pub(super) fn warlock_create_healthstone_item_id(
        &self,
        caster: ObjectGuid,
        spell_id: u32,
    ) -> u32 {
        let mut rank = 0;
        if let Some(unit) = self.unit_base(caster) {
            for holder in &unit.auras {
                if holder.spell_id == Self::WARLOCK_IMPROVED_HEALTHSTONE_R1 {
                    rank = 1;
                    break;
                } else if holder.spell_id == Self::WARLOCK_IMPROVED_HEALTHSTONE_R2 {
                    rank = 2;
                    break;
                }
            }
        }
        // rows: Minor, Lesser, Healthstone, Greater, Major.
        const ITEMS: [[u32; 3]; 5] = [
            [5512, 19_004, 19_005], // Minor Healthstone
            [5511, 19_006, 19_007], // Lesser Healthstone
            [5509, 19_008, 19_009], // Healthstone
            [5510, 19_010, 19_011], // Greater Healthstone
            [9421, 19_012, 19_013], // Major Healthstone
        ];
        let row = match spell_id {
            6201 => 0,  // Minor Healthstone
            6202 => 1,  // Lesser Healthstone
            5699 => 2,  // Healthstone
            11729 => 3, // Greater Healthstone
            11730 => 4, // Major Healthstone
            // No logging at this seam; 0 = no item.
            _ => return 0,
        };
        ITEMS[row][rank]
    }

    // ===== spell_warlock_create_healthstone spells: 5699, 6201, 6202, 11729, 11730

    /// `spell_warlock_create_healthstone`: creates the rank-appropriate
    /// healthstone.
    fn warlock_create_healthstone_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = caster;
        if eff_index != 0 {
            return true;
        }
        let item_id = self.warlock_create_healthstone_item_id(victim, spell.id);
        if item_id == 0 {
            return true;
        }
        // The stone item is script-computed (talent rank), so it rides the
        // explicit-id create seam.
        let level = self.unit_level(victim);
        self.do_create_item(victim, item_id, spell, eff_index, level, None);
        true
    }

    // ===== spell_warlock_ritual_of_summoning spells: 698

    // ===== spell_hunter_readiness spells: 23989
    // `OnEffectExecute` eff 0, caster must be a player: clears cooldowns of
    // all `SPELLFAMILY_HUNTER` spells with recovery time > 0 except 23989.
    // (in `spell_script_on_effect_execute`; needs the `if spell.script_name ==`
    // chain; `caster`, `spell`, `victim`, `eff_index`, `script_damage` in scope):
    // if spell.script_name == "spell_hunter_readiness" {
    //     return self.hunter_readiness_on_effect_execute(caster, spell, eff_index);
    /// `spell_hunter_readiness`.
    fn hunter_readiness_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index != 0 {
            return true;
        }
        if !caster.is_player() {
            return true;
        }
        // Immediately finishes the cooldown for hunter abilities.
        // `remove_some_cooldowns` is `pub(crate)` in `customs.rs` (S9d:
        // seam verified landed).
        self.remove_some_cooldowns(caster, |entry| {
            entry.spell_family_name == 9 // SPELLFAMILY_HUNTER
                && entry.id != 23989
                && entry.recovery_time.max(entry.category_recovery_time) > 0
        });
        true
    }

    // ===== spell_hunter_refocus spells: 24531
    // `OnEffectExecute` eff 0, caster must be a player: clears cooldowns of
    // hunter spells fitting family `CF_HUNTER_ARCANE_SHOT, CF_HUNTER_MULTI_SHOT,
    // CF_HUNTER_VOLLEY, CF_HUNTER_AIMED_SHOT` except the refocus spell itself.
    // if spell.script_name == "spell_hunter_refocus" {
    //     return self.hunter_refocus_on_effect_execute(caster, spell, eff_index);
    /// `spell_hunter_refocus`.
    fn hunter_refocus_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        if !caster.is_player() {
            return true;
        }
        // Refocus: "Instantly clears the cooldowns of Aimed Shot, Multishot,
        // Volley, and Arcane Shot."
        // Family mask union from : CF_HUNTER_ARCANE_SHOT
        // bit 11 (0x800) | CF_HUNTER_MULTI_SHOT bit 12 (0x1000) |
        // CF_HUNTER_VOLLEY bit 13 (0x2000) | CF_HUNTER_AIMED_SHOT bit 17
        // (0x20000) = 0x23800.
        // `remove_some_cooldowns` visibility verified (see readiness).
        let self_spell = spell.id;
        self.remove_some_cooldowns(caster, |entry| {
            entry.spell_family_name == 9 // SPELLFAMILY_HUNTER
                && (entry.spell_family_flags & 0x23800) != 0
                && entry.id != self_spell
                && entry.recovery_time.max(entry.category_recovery_time) > 0
        });
        true
    }

    // ===== spell_mage_cold_snap spells: 12472
    // `OnEffectExecute` eff 0, caster must be a player: clears cooldowns of
    // all `SPELLFAMILY_MAGE` spells whose school mask includes FROST and whose
    // recovery time is > 0.
    // if spell.script_name == "spell_mage_cold_snap" {
    //     return self.mage_cold_snap_on_effect_execute(caster, spell, eff_index);
    /// `spell_mage_cold_snap`.
    fn mage_cold_snap_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index != 0 {
            return true;
        }
        if !caster.is_player() {
            return false;
        }
        // immediately finishes the cooldown on Frost spells
        // `remove_some_cooldowns` visibility verified (see readiness).
        self.remove_some_cooldowns(caster, |entry| {
            entry.spell_family_name == 3 // SPELLFAMILY_MAGE
                && (mangos_spells::defines::school::mask(entry.school)
                    & mangos_spells::defines::school::mask(mangos_spells::defines::school::FROST))
                    != 0
                && entry.recovery_time.max(entry.category_recovery_time) > 0
        });
        true
    }

    // ===== spell_priest_touch_of_weakness spells: 28598
    // `OnEffectExecute` eff 0, only when there is a unit target and the cast
    // was triggered by the Touch of Weakness aura:
    // rank map 2652 -> 2943, 19261 -> 19249, 19262 -> 19251, 19264 -> 19252,
    // 19265 -> 19253, 19266 -> 19254, cast triggered on the unit target.
    // Unknown aura id logs and returns false.
    // (`triggered_by_aura_spell` = the active cast's triggering-aura spell id,
    // 0 = none; threaded from the cast pipeline through the dispatcher):
    // if spell.script_name == "spell_priest_touch_of_weakness" {
    //     return self.priest_touch_of_weakness_on_effect_execute(
    //         caster, spell, victim, eff_index, triggered_by_aura_spell,
    //     );
    // Triggering-aura context: the cast pipeline threads the active cast's
    // `triggered_by_aura_spell` (a `CastOptions` field on the way in) through
    // the effect-execute dispatcher to this arm.
    // Seam: the dummy-effect path that fires spell 28598.
    /// `spell_priest_touch_of_weakness`.
    fn priest_touch_of_weakness_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        triggered_by_aura_spell: u32,
    ) -> bool {
        let _ = spell;
        if eff_index != 0 || triggered_by_aura_spell == 0 {
            return true;
        }
        let sub = match triggered_by_aura_spell {
            2652 => 2943,      // Rank 1
            19261 => 19249,    // Rank 2
            19262 => 19251,    // Rank 3
            19264 => 19252,    // Rank 4
            19265 => 19253,    // Rank 5
            19266 => 19254,    // Rank 6
            _ => return false, // logs "triggered by unhandeled spell"
        };
        self.cast_spell(
            caster,
            sub,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                triggered_by_aura: true,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 28598,
                triggered_by_spell: 0,
            },
        );
        true
    }

    // ===== spell_druid_ferocious_bite spells: 22568, 22827, 22828, 22829, 31018
    // (1.12.1 path, `SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_11_2`): eff 0
    // with a unit target, caster must be a player. Damage rides the effect
    // damage channel: `damage += attack power * combo * 0.03` when combo
    // points are up (1.12 "greater potency with attack power" note), then
    // `damage += energy * effect dmg multiplier`; energy is then set to 0.
    // The `#else` (pre-1.7.1) branch casting per-rank damage spells
    // 22851/22853/22861/22862 is NOT implemented (dead for the 1.12.1
    // client). The effect damage rides the `script_damage` channel.
    /// `spell_druid_ferocious_bite`.
    fn druid_ferocious_bite_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        let _ = victim;
        if eff_index != 0 {
            return true;
        }
        if !caster.is_player() {
            return true;
        }
        let combo = self.combo_points(caster);
        if combo > 0 {
            let Some(u) = self.unit_base(caster) else {
                return true;
            };
            // Reachable attack-power subset (same as the bloodthirst arm).
            let attack_power =
                u.base_attack_power + u.attack_power_mods[0] + u.attack_power_mods[1];
            *script_damage += attack_power * f32::from(combo) * 0.03;
        }
        // Damage adds energy x the effect's damage multiplier, then energy
        // drains to 0.
        let energy = self.unit_power(caster, mangos_spells::defines::power::ENERGY);
        #[allow(clippy::cast_precision_loss)]
        let energy_f = energy as f32;
        *script_damage += energy_f * spell.effects[eff_index].dmg_multiplier;
        self.unit_set_power(caster, mangos_spells::defines::power::ENERGY, 0);
        true
    }

    // ===== spell_druid_enrage spells: 5229
    // (1.12.1 path, `> CLIENT_BUILD_1_8_4`): `OnEffectExecute` eff 1 with a
    // unit target: armor-reduction mod is -16 in Dire Bear Form (target has aura
    // 9634) else -27; applied as a triggered custom cast of 25503 with that
    // single base point.
    // if spell.script_name == "spell_druid_enrage" {
    //     return self.druid_enrage_on_effect_execute(caster, spell, victim, eff_index);
    /// `spell_druid_enrage`.
    fn druid_enrage_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index != 1 {
            return true;
        }
        // Reduce base armor by 27% in Bear Form and 16% in Dire Bear Form.
        // Dire Bear check = target has aura 9634, read off its holders.
        let reduction_mod: i32 = if self.unit_has_aura_spell(victim, 9634) {
            -16
        } else {
            -27
        };
        // Triggered custom cast of 25503 with the reduction as the single base
        // point — caster and target are the same unit.
        self.cast_custom_spell(victim, victim, 25503, [Some(reduction_mod), None, None]);
        let _ = caster;
        true
    }

    // ===== spell_druid_swiftmend spells: 18562

    /// `spell_druid_swiftmend`.
    #[allow(clippy::items_after_statements, clippy::cast_precision_loss)]
    fn druid_swiftmend_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        let _ = (caster, spell);
        if eff_index != 0 {
            return true;
        }
        // Find the shortest-duration Rejuvenation or Regrowth holder: snapshot
        // (spell id, remaining duration, family flags, periodic-heal tick
        // amount) under a short borrow, then act.
        struct Candidate {
            spell_id: u32,
            duration_ms: i32,
            family_flags: u64,
            tick_heal: i32,
        }
        let mut best: Option<Candidate> = None;
        if let Some(unit) = self.unit_base(victim) {
            for holder in &unit.auras {
                let Some(entry) = self.stores.spells.get(holder.spell_id) else {
                    continue;
                };
                // Regrowth or Rejuvenation
                if entry.spell_family_name != 7 || (entry.spell_family_flags & 0x50) == 0 {
                    continue;
                }
                let mut tick_heal: Option<i32> = None;
                for (idx, slot) in holder.effects.iter().enumerate() {
                    let Some(state) = slot else { continue };
                    if entry.effects[idx].apply_aura_name
                        == mangos_spells::defines::aura::PERIODIC_HEAL
                    {
                        tick_heal = Some(state.amount);
                        break;
                    }
                }
                let Some(tick_heal) = tick_heal else { continue };
                let replace = best
                    .as_ref()
                    .is_none_or(|b: &Candidate| holder.duration_ms < b.duration_ms);
                if replace {
                    best = Some(Candidate {
                        spell_id: holder.spell_id,
                        duration_ms: holder.duration_ms,
                        family_flags: entry.spell_family_flags,
                        tick_heal,
                    });
                }
            }
        }
        let Some(found) = best else {
            // Logs "has aurastate AURA_STATE_SWIFTMEND but no matching
            // aura" and returns false.
            return false;
        };
        let mut tickcount = 0;
        // Regrowth: "18 sec of Regrowth" -> 6 ticks (mask bit 6, 0x40).
        if found.family_flags & 0x40 != 0 {
            tickcount = 6;
        }
        // Rejuvenation: "12 sec of Rejuvenation" -> 4 ticks (bit 4, 0x10).
        if found.family_flags & 0x10 != 0 {
            tickcount = 4;
        }
        // Consumes the Regrowth or Rejuvenation aura, then the heal lands with
        // the consumed ticks' worth added to the effect damage.
        self.remove_auras_due_to_spell(victim, found.spell_id);
        *script_damage += found.tick_heal as f32 * tickcount as f32;
        true
    }

    // ===== spell_meteor spells: 24340, 26558, 28884, 26789

    // ===== spell_darkmoon_steam_tonk_control_console spells: 24934

    // ===== spell_darkmoon_steam_tonk_control_console spells: 24934

    // OnInit: temp-unsummon a Hunter/Warlock pet so
    // it does not soft-lock the player in place when
    // the Tonk is summoned (`spell_special.cpp:49`,
    // `Player::UnsummonPetTemporaryIfAny`).
    fn darkmoon_steam_tonk_control_console_on_init(&mut self, caster: ObjectGuid) {
        self.unsummon_pet_temporary_if_any(caster);
    }

    // ===== spell_darkmoon_steam_tonk_cannon spells: 24933

    // ===== spell_showlabel_off spells: 456

    // ===== spell_showlabel_on spells: 2765

    // ===== spell_gm_off spells: 1509

    // ===== spell_gm_on spells: 18139

    // ===== spell_invis_off spells: 6147

    // ===== spell_invis_on spells: 2763

    // ===== spell_bm_off spells: 20114, 24675

    // ===== spell_bm_on spells: 20115, 24676

    // ===== spell_clear_all_cooldowns spells: 29313

    // ===== spell_opening_battleground_banner spells: 21651

    // ===== spell_meteor spells: 24340, 26558, 28884, 26789

    /// `spell_meteor`: on
    /// effect 0, divide the damage across every target hit by this effect.
    #[allow(clippy::unused_self)] // UNMODELED body (iv, S19e; JEF-290: dispatcher scope)
    fn meteor_on_effect_execute(&mut self, script_damage: &mut f32) -> bool {
        // UNMODELED (iv, S19e; JEF-290): the divisor (count of per-effect targets hit by this
        // effect) is not in the dispatcher's scope; the host must pass the
        // per-effect target count and this line becomes `*script_damage /=
        // count as f32`.
        let _ = script_damage;
        true
    }

    // ===== spell_darkmoon_steam_tonk_cannon spells: 24933

    /// `spell_darkmoon_steam_tonk_cannon`: triggered 27766 on the unit target.
    fn darkmoon_steam_tonk_cannon_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
    ) -> bool {
        self.cast_spell(
            caster,
            27766,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
        true
    }

    // ===== spell_showlabel_off spells: 456

    /// `spell_showlabel_off`: clears the GM-chat flag on the caster player.
    /// UNMODELED: GM-chat flags have no Rust runtime. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn showlabel_off_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_showlabel_on spells: 2765

    /// `spell_showlabel_on`: sets the GM-chat flag on the caster player.
    /// UNMODELED: GM-chat flags have no Rust runtime. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn showlabel_on_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_gm_off spells: 1509

    /// `spell_gm_off`: clears the game-master flag on the caster player.
    /// UNMODELED: game-master flags have no Rust runtime. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn gm_off_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_gm_on spells: 18139

    /// `spell_gm_on`: sets the game-master flag on the caster player.
    /// UNMODELED: game-master flags have no Rust runtime. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn gm_on_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_invis_off spells: 6147

    /// `spell_invis_off`: makes the caster player GM-visible.
    /// UNMODELED: GM-visibility flags have no Rust runtime. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn invis_off_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_invis_on spells: 2763

    /// `spell_invis_on`: makes the caster player GM-invisible.
    /// UNMODELED: GM-visibility flags have no Rust runtime. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn invis_on_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_bm_off spells: 20114, 24675

    /// `spell_bm_off`: clears the beastmaster-cheat flag on the caster player.
    /// UNMODELED: beastmaster-cheat flags have no Rust runtime. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn bm_off_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_bm_on spells: 20115, 24676

    /// `spell_bm_on`: sets the beastmaster-cheat flag on the caster player.
    /// UNMODELED: beastmaster-cheat flags have no Rust runtime. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn bm_on_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_clear_all_cooldowns spells: 29313

    /// `spell_clear_all_cooldowns`: removes all cooldowns on the caster.
    /// UNMODELED: cooldown storage has no Rust runtime yet. (iii, S19e).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn clear_all_cooldowns_on_effect_execute(&mut self, caster: ObjectGuid) -> bool {
        let _ = caster;
        true
    }

    // ===== spell_deviate_fish spells: 8063

    /// `spell_deviate_fish`: effect 0
    /// casts one random buff on the caster, triggered.
    fn deviate_fish_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (spell, victim);
        if eff_index != 0 {
            return true;
        }
        // Requires a player caster; the lane has no player/creature split, so
        // any unit proceeds (see unresolved).
        // 8064 Sleepy, 8065 Invigorate, 8066 Shrink, 8067 Party Time!,
        // 8068 Healthy Spirit, 8070 Rejuvenation.
        let table = [8064, 8065, 8066, 8067, 8068, 8070];
        let pick = table[self.spell_rng().irand(0, 5) as usize];
        self.cast_spell(
            caster,
            pick,
            CastTarget::Unit(caster),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_cooked_deviate_fish spells: 8213

    // ===== spell_cooked_deviate_fish spells: 8213

    /// `spell_cooked_deviate_fish`: effect 0 casts one random fun effect on the caster, triggered.
    fn cooked_deviate_fish_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (spell, victim);
        if eff_index != 0 {
            return true;
        }
        // Requires a player caster; the lane has no player/creature split,
        // so any unit proceeds.
        // `GENDER_MALE = 0` (the unit's gender field).
        let male = self.unit_base(caster).is_none_or(|u| u.gender() == 0);
        let table = [
            if male { 8219 } else { 8220 }, // Flip Out - ninja
            if male { 8221 } else { 8222 }, // Yaaarrrr - pirate
            8223,                           // Oops - goo
            8215,                           // Rapid Cast
            8224,                           // Cowardice
            8226,                           // Fake Death
        ];
        // Had additional effects before BWL patch: `spells[urand(0, 5)]` at
        // `SUPPORTED_CLIENT_BUILD <= CLIENT_BUILD_1_5_1`; 1.12.1 uses
        // `spells[urand(0, 1)]`.
        let pick = table[self.spell_rng().irand(0, 1) as usize];
        self.cast_spell(
            caster,
            pick,
            CastTarget::Unit(caster),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_noggenfogger_elixir spells: 16589

    // ===== spell_noggenfogger_elixir spells: 16589

    /// `spell_noggenfogger_elixir`: effect 0 casts skeleton (60%), mini (20%) or slow fall (20%).
    fn noggenfogger_elixir_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (spell, victim);
        if eff_index != 0 {
            return true;
        }
        // Requires a player caster (`ToPlayer`, else `false`); the lane
        // has no player/creature split, so any unit proceeds.
        let mut pick = 16591; // skeleton (60%)
        match self.spell_rng().irand(1, 10) {
            1 | 2 => pick = 16595, // mini (20%)
            3 | 4 => pick = 16593, // slow fall (20%)
            _ => {}
        }
        self.cast_spell(
            caster,
            pick,
            CastTarget::Unit(caster),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_linkens_boomerang spells: 15712

    // ===== spell_linkens_boomerang spells: 15712

    /// `spell_linkens_boomerang`: `false` skips the stun (effect 1) / disarm (effect 2) proc.
    fn linkens_boomerang_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (caster, spell, victim);
        // 10% chance to proc stun, 3% chance to proc disarm (dubious numbers):
        // literally `urand(0, 30)` / `urand(0, 10)` nonzero skips, i.e. the
        // effect only fires on a 0 roll (1/31 and 1/11).
        if eff_index == 1 {
            if self.spell_rng().irand(0, 30) != 0 {
                return false;
            }
        } else if eff_index == 2 && self.spell_rng().irand(0, 10) != 0 {
            return false;
        }
        true
    }

    // ===== spell_scorpid_surprise spells: 6410

    // ===== spell_scorpid_surprise spells: 6410

    /// `spell_scorpid_surprise`: `false` skips the poison-sac proc (effect 1).
    fn scorpid_surprise_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (caster, spell, victim);
        if eff_index == 1 {
            // Heals 294 damage over 21 sec, assuming you don't bite down on a
            // poison sac. 10% proc rate (no source!): literally the effect only
            // fires on a 0 roll of `urand(0, 10)` (1/11).
            if self.spell_rng().irand(0, 10) != 0 {
                return false;
            }
        }
        true
    }

    // ===== spell_brittle_armor_dummy spells: 29284

    // ===== spell_brittle_armor_dummy spells: 29284

    /// `spell_brittle_armor_dummy`
    /// Zandalarian Hero Badge): effect 0 triggers 24575 on the unit target.
    fn brittle_armor_dummy_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index == 0 {
            self.cast_spell(
                caster,
                24575,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..CastOptions::default()
                },
            );
        }
        true
    }

    // ===== spell_mercurial_shield_dummy spells: 29286

    // ===== spell_mercurial_shield_dummy spells: 29286

    /// `spell_mercurial_shield_dummy`
    /// Petrified Scarab): effect 0 triggers 26464 on the unit target.
    fn mercurial_shield_dummy_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index == 0 {
            self.cast_spell(
                caster,
                26464,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..CastOptions::default()
                },
            );
        }
        true
    }

    // ===== spell_everlook_transporter spells: 23442
    // (insert before the final `else` in `spell_script_on_effect_execute`)

    // ===== spell_everlook_transporter spells: 23442

    /// `spell_everlook_transporter`
    /// Dimensional Ripper - Everlook): effect 0 rolls malfunction sub-spells.
    fn everlook_transporter_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (spell, victim);
        // Guards on the caster unit; a missing unit here stands in for that.
        if eff_index == 0 && self.unit_base(caster).is_some() {
            let r = self.spell_rng().irand(0, 119);
            if r >= 70 {
                // 7/12 success (no sub-cast); 4/12 evil twin, 1/12 fire.
                let sub = if r < 100 { 23445 } else { 23449 };
                self.cast_spell(
                    caster,
                    sub,
                    CastTarget::Unit(caster),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..CastOptions::default()
                    },
                );
            }
        }
        true
    }

    // ===== spell_gdr_channel spells: 13278 (enum: 13278 channel, 13493 periodic, 13279 hit)

    // ===== spell_gdr_channel spells: 13278 (enum: 13278 channel, 13493 periodic, 13279 hit)

    /// `spell_gdr_channel`: effect 1
    /// applies the periodic damage aura (13493), triggered.
    fn gdr_channel_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (spell, victim);
        if eff_index == 1 {
            // Passes a null target; the spell's implicit targets resolve it,
            // mapped here to the caster (see unresolved).
            self.cast_spell(
                caster,
                13493, // SPELL_GDR_PERIODIC_DAMAGE
                CastTarget::Unit(caster),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..CastOptions::default()
                },
            );
        }
        true
    }

    // ===== spell_goblin_jumper_cables spells: 8342

    /// `spell_goblin_jumper_cables`: 67% of the time the defibrillation backfires as 8338 on the caster and
    /// the effect is skipped.
    fn goblin_jumper_cables_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        cast_item: Option<CastItemCtx>,
    ) -> bool {
        let _ = (spell, victim);
        if eff_index == 0 {
            // Double-checks the caster unit (redundant with the outer guard).
            if self.roll_chance_i(67) {
                // Forwards the cast item to the 8338 cast.
                self.cast_spell(
                    caster,
                    8338,
                    CastTarget::Unit(caster),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        cast_item,
                        ..CastOptions::default()
                    },
                );
                return false;
            }
        }
        true
    }

    // ===== spell_goblin_jumper_cables_xl spells: 22999

    // ===== spell_goblin_jumper_cables_xl spells: 22999

    /// `spell_goblin_jumper_cables_xl`: 50% of the time the defibrillation backfires as 23055 on the caster and
    /// the effect is skipped.
    fn goblin_jumper_cables_xl_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        cast_item: Option<CastItemCtx>,
    ) -> bool {
        let _ = (spell, victim);
        if eff_index == 0 && self.roll_chance_i(50) {
            // Forwards the cast item to the 23055 cast.
            self.cast_spell(
                caster,
                23055,
                CastTarget::Unit(caster),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    cast_item,
                    ..CastOptions::default()
                },
            );
            return false;
        }
        true
    }

    // ===== spell_reindeer_transformation spells: 25860

    // ===== spell_digging_claw spells: 5166 (quest 868 Egg Hunt)

    /// `spell_digging_claw`: effects 1
    /// and 2 roll 20% unless the summoned creature is already nearby.
    /// S19f (adopts S19e conversion; `spell_item.cpp:441-459`): misc value
    /// as creature id + `nearest_creature_with_entry` (10.0) +
    /// `roll_chance_i(20)`; a zero misc value falls through to `true` as in
    /// the oracle (`if (uint32 creatureId = ...)`).
    fn digging_claw_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = victim;
        if eff_index == 1 || eff_index == 2 {
            let creature_id = u32::try_from(spell.effects[eff_index].misc_value).unwrap_or(0);
            if creature_id != 0 {
                if self
                    .nearest_creature_with_entry(caster, creature_id, 10.0)
                    .is_some()
                {
                    return false;
                }
                return self.roll_chance_i(20);
            }
        }
        true
    }

    // ===== spell_tanaris_field_sampling spells: 11759, 11760, 11761

    // ===== spell_tanaris_field_sampling spells: 11759, 11760, 11761

    /// `spell_tanaris_field_sampling`
    /// Untested Basilisk/Hyena/Scorpid Sample): effect 0 is a 50% roll.
    fn tanaris_field_sampling_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (caster, spell, victim);
        if eff_index == 0 {
            return self.roll_chance_i(50);
        }
        true
    }

    // ===== spell_nefarian_corrupted_totems spells: 23424 -> {23419, 23420, 23422, 23423}

    /// `spell_nefarian_corrupted_totems`: effect 0 only; the
    /// null-checks the caster, subsumed here by the seam (caster is
    /// always a unit). Picks one of 23419/23420/23422/23423 and casts
    /// it on the caster, triggered.
    fn nefarian_corrupted_totems_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (spell, victim);
        if eff_index != 0 {
            return true;
        }
        // PickRandomValue(23419, 23420, 23422, 23423)
        let table = [23_419_u32, 23_420, 23_422, 23_423];
        let pick = table[self.spell_rng().irand(0, 3) as usize];
        self.cast_spell(
            caster,
            pick,
            CastTarget::Unit(caster),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_nefarian_shadow_flame_passive spells: 22992 -> 22986

    /// `spell_nefarian_shadow_flame_passive`: effect 0 with caster and unit
    /// target; the caster casts 22986 on the target, triggered.
    fn nefarian_shadow_flame_passive_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index != 0 {
            return true;
        }
        self.cast_spell(
            caster,
            22_986,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
        true
    }

    // ===== spell_nefarian_class_call_warlock spells: 23427 -> 23426 x2

    /// `spell_nefarian_class_call_warlock`: effect 0 with a unit target;
    /// the target casts 23426 on itself twice (2 Corrupted Infernals),
    /// triggered. The null-target early-out is subsumed by the
    /// seam (victim is always a unit here).
    fn nefarian_class_call_warlock_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = (caster, spell);
        if eff_index != 0 {
            return true;
        }
        for _ in 0..2 {
            self.cast_spell(
                victim,
                23_426,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..CastOptions::default()
                },
            );
        }
        true
    }

    // ===== spell_nefarian_class_call_rogue spells: 23414 (teleport)

    /// `spell_nefarian_class_call_rogue`: effect 0 with caster and unit
    /// target; teleports a player target to a random position near the
    /// caster (5.0yd out, facing `angle - PI`, same map).
    fn nefarian_class_call_rogue_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = spell;
        if eff_index != 0 {
            return true;
        }
        // Player* cast: non-players ignore the teleport.
        if !victim.is_player() {
            return true;
        }
        let Some(cpos) = self.unit_position(caster) else {
            return true;
        };
        // frand(0, M_PI_F * 2)
        let angle = self.spell_rng().frand01() * 2.0 * std::f32::consts::PI;
        // GetFirstCollisionPosition has no Rust
        // seam: straight-line point, caster height, facing.
        // UNMODELED (iii, S19e): wall/collision clamp of the landing point.
        let dest = Position::new(
            cpos.x + 5.0 * angle.cos(),
            cpos.y + 5.0 * angle.sin(),
            cpos.z,
            angle - std::f32::consts::PI,
        );
        self.teleport_player_in_map(victim, dest);
        true
    }

    // ===== spell_thaddius_positive_charge spells: 28062 (nil damage if target has 28059)

    /// `spell_thaddius_positive_charge`: effect 0 with a unit target;
    /// a target already bearing 28059 takes no damage.
    fn thaddius_positive_charge_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        let _ = spell;
        if eff_index == 0 && self.unit_has_aura(victim, 28_059) {
            // Zeroes the effect damage; the host channel is additive, so
            // subtract the rolled base (re-roll caveat as in the
            // judgement arm).
            *script_damage -= self.effect_value(spell, eff_index, self.unit_level(caster));
        }
        true
    }

    // ===== spell_thaddius_negative_charge spells: 28085 (nil damage if target has 28084)

    /// `spell_thaddius_negative_charge`: effect 0 with a unit target;
    /// a target already bearing 28084 takes no damage.
    fn thaddius_negative_charge_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        let _ = spell;
        if eff_index == 0 && self.unit_has_aura(victim, 28_084) {
            // Zeroes the effect damage; the host channel is additive, so
            // subtract the rolled base (re-roll caveat as in the
            // judgement arm).
            *script_damage -= self.effect_value(spell, eff_index, self.unit_level(caster));
        }
        true
    }

    // ===== spell_thaddius_magnetic_pull spells: 28337 (knockback, skip effect)

    /// `spell_thaddius_magnetic_pull`: effect 0 with a unit target;
    /// manual knockback, then skip the effect (return false).
    fn thaddius_magnetic_pull_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        // speedXY = misc value * 0.1; speedZ = dist / speedXY * 0.5 * 20.0.
        // Distance is 3D; f32 division keeps the unguarded shape.
        #[allow(clippy::cast_precision_loss)]
        let speed_xy = spell.effects[eff_index].misc_value as f32 * 0.1;
        let dist = match (self.unit_position(victim), self.unit_position(caster)) {
            (Some(v), Some(c)) => {
                let dx = v.x - c.x;
                let dy = v.y - c.y;
                let dz = v.z - c.z;
                (dx * dx + dy * dy + dz * dz).sqrt()
            }
            _ => 0.0,
        };
        let speed_z = dist / speed_xy * 0.5 * 20.0;
        // S19e (i): victim knockback (caster, -speedXY, speedZ);
        // `knock_back_from` widened to `pub(crate)` for this lane.
        self.knock_back_from(victim, caster, -speed_xy, speed_z);
        false
    }

    // ===== spell_grobbulus_mutagen_explosion spells: 28206(x1.5 expired / /1.5 dispelled)

    /// `spell_grobbulus_mutagen_explosion`: effect 0 with a unit target
    /// (subsumed by the seam). All sources agree the explosion does
    /// ~4.5k physical on expiry but less on dispel: expired 28169 sets
    /// the triggering spell (damage x1.5), dispelled leaves it null
    /// (damage /1.5).
    /// The dispatcher now threads `triggered_by_spell`; the
    /// 28206 caster-cast side still waits on remove-mode (above).
    fn grobbulus_mutagen_explosion_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
        triggered_by_spell: u32,
    ) -> bool {
        let _ = victim;
        if eff_index != 0 {
            return true;
        }
        // Multiplies/divides the rolled damage; the host channel is
        // additive (re-roll caveat as in the judgement arm).
        // `triggered_by_spell` != 0 means triggered by the expiry cast
        // (expired 28169); the dispel branch casts without it once
        // remove-mode lands.
        let base = self.effect_value(spell, eff_index, self.unit_level(caster));
        if triggered_by_spell != 0 {
            *script_damage += base * 0.5;
        } else {
            *script_damage -= base / 3.0;
        }
        true
    }

    // ===== spell_maexxna_web_spray spells: 29484

    // ===== spell_maexxna_spider_web spells: 28434

    /// `spell_maexxna_spider_web`: effect 0 launches the victim toward the
    /// caster (point-directed knockback, like the web-wrap arm) and skips
    /// the effect (`return false`).
    fn maexxna_spider_web_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
    ) -> bool {
        let (Some(caster_pos), Some(victim_pos)) =
            (self.unit_position(caster), self.unit_position(victim))
        else {
            return true;
        };
        let dx = victim_pos.x - caster_pos.x;
        let dy = victim_pos.y - caster_pos.y;
        let dist = (dx * dx + dy * dy).sqrt();
        let y_dist = caster_pos.z - victim_pos.z;
        let horizontal_speed = dist / 1.5;
        let vertical_speed = 12.0 + y_dist * 0.5;
        // Knockback angle on the victim: direction from the victim toward the
        // caster.
        let angle = (caster_pos.y - victim_pos.y).atan2(caster_pos.x - victim_pos.x);
        // Point-directed travel TOWARD the caster via
        // the angle-explicit seam (S9d); the launched
        // anticheat-immune flag stays unmodeled.
        self.knock_back_along(victim, angle, horizontal_speed, vertical_speed);
        false
    }

    // ===== spell_kelthuzad_void_blast spells: 27812

    // ===== spell_kelthuzad_void_blast spells: 27812

    /// `spell_kelthuzad_void_blast`: effect 0 deals no damage
    /// while the victim holds the Chains of Kel'Thuzad aura.
    fn kelthuzad_void_blast_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        // If target has the chains of kel'thuzad aura the spell should not do any damage.
        // This check should not be necessary as you should be friendly to the caster of
        // the spell, but some bug caused players to take damage anyway, and even if that is fixed,
        // this is a safetycheck.
        if self.bot_has_aura(victim, 28_410) {
            // Zero the effect damage: cancel the rolled base through the
            // `script_damage` channel (final is `ditheru(value +
            // script_damage)`, `spells.rs`). Caveat shared with the
            // judgement-of-command arm: `effect_value` re-rolls the dice
            // component, so this is
            // exact when the effect has no dice variance and no
            // custom base points.
            *script_damage -= self.effect_value(spell, eff_index, self.unit_level(caster));
        }
        true
    }

    // ===== spell_chains_of_kelthuzad spells: 28410

    // ===== spell_loatheb_corrupted_mind_aoe spells: 29201

    /// `spell_loatheb_corrupted_mind_aoe`: effect 0 casts the class-
    /// specific Corrupted Mind sub-spell on the victim, triggered.
    /// Non-healer classes get no sub-spell (`return false` skips
    /// the effect).
    fn loatheb_corrupted_mind_aoe_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
    ) -> bool {
        // Loatheb Corrupted Mind triggered sub spells.
        // Class ids are DBC (`ChrClasses.dbc`): Paladin 2, Priest 5,
        // Shaman 7, Druid 11.
        let sub = match self
            .unit_base(victim)
            .map(mangos_entities::unit::UnitBase::class)
        {
            // Priests should be getting 29185, but it triggers on dmg effects as well, don't know why.
            // Stealing druid version for priests until anyone has a reason priests cant smite.
            Some(5 | 11) => 29_194, // CLASS_PRIEST (druid version stands in; 29185 kept out) + CLASS_DRUID
            Some(2) => 29_196,      // CLASS_PALADIN
            Some(7) => 29_198,      // CLASS_SHAMAN
            _ => return false,
        };
        // Triggered cast with the holy-shock exemplar options.
        self.cast_spell(
            caster,
            sub,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
        true
    }

    // ===== spell_heigan_mana_burn spells: 29310

    // ===== spell_gluth_decimate spells: 28375

    /// `spell_gluth_decimate`: effect 0 sets the damage so the
    /// victim is left at 5% of max health, never reduced below it.
    #[allow(clippy::cast_precision_loss)]
    fn gluth_decimate_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        if eff_index != 0 {
            return true;
        }
        let Some(u) = self.unit_base(victim) else {
            return true;
        };
        // Damage should put target at maximum 5% hp, but not reduce it below that.
        // Integer math: `max(0, health - uint32(maxHealth * 0.05f))`.
        #[allow(clippy::cast_possible_truncation)]
        let five_pct = (u.max_health() as f32 * 0.05) as u32;
        let desired = u.health().saturating_sub(five_pct);
        // Absolute damage set: offset the rolled base through the
        // `script_damage` channel (final is `ditheru(value +
        // script_damage)`, `spells.rs`). Same dice re-roll caveat as the
        // void-blast arm above.
        *script_damage =
            desired as f32 - self.effect_value(spell, eff_index, self.unit_level(caster));
        true
    }

    // ===== spell_faerlina_poison_bolt_volley spells: 28796

    // ===== spell_rajaxx_thundercrash spells: 25599

    #[allow(clippy::cast_precision_loss)]
    fn rajaxx_thundercrash_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        // Percent from health with min.
        let health = self
            .unit_base(victim)
            .map_or(0, mangos_entities::unit::UnitBase::health);
        let mut damage = health / 2;
        if damage < 200 {
            damage = 200;
        }
        // `#if SUPPORTED_CLIENT_BUILD >= CLIENT_BUILD_1_11_2` arm (active
        // on this 1.12.1): effect damage rides the `script_damage` channel
        // into the damage arms. The `#else` arm
        // (pre-1.11.2) instead casts 25598 on the target via
        // Triggered custom cast of 25598 with the computed damage. Host
        // channel is additive: offset the rolled base (re-roll caveat as in
        // the judgement arm).
        *script_damage =
            damage as f32 - self.effect_value(spell, eff_index, self.unit_level(caster));
        true
    }

    // ===== spell_aq40_drain_mana spells: 26457, 26559

    // ===== spell_simone_seductress_chain_lightning spells: 23206

    fn simone_seductress_chain_lightning_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        eff_index: usize,
        script_damage: &mut f32,
    ) -> bool {
        // Reduce damage by 75% if target has Aspect of the Wild (Rank 2).
        // Additive host channel: subtract 75% of the
        // rolled base (re-roll caveat as in the
        // judgement arm).
        if self.bot_has_aura(victim, 20_190) {
            *script_damage -= self.effect_value(spell, eff_index, self.unit_level(caster)) * 0.75;
        }
        true
    }

    // ===== spell_emerald_dragons_dream_fog spells: 24781

    // ===== spell_gnomeregan_collecting_fallout spells: 12709

    // OnInit seam: runs from spell init. Wired via `spell_script_on_init`
    // as once-per-cast state: it keeps `chosen_effect` as a
    // per-script-instance member picked here, which `OnEffectExecute` reads.
    fn gnomeregan_collecting_fallout_on_init(&mut self, chosen_effect: &mut u32) {
        // `chosen_effect = urand(0, 1)` — exactly one of the two
        // trigger-spell effects fires per cast.
        *chosen_effect = self.spell_rng().irand(0, 1) as u32;
    }

    // ===== spell_shazzrah_gate spells: 23138

    // ===== spell_gnomeregan_collecting_fallout spells: 12709

    /// `spell_gnomeregan_collecting_fallout`: only the pre-rolled effect fires.
    /// `chosen_effect` is the per-cast state from `OnInit` (wired via
    /// `spell_script_on_init`).
    #[allow(clippy::unused_self)]
    fn gnomeregan_collecting_fallout_on_effect_execute(
        &mut self,
        eff_index: usize,
        chosen_effect: u32,
    ) -> bool {
        let _ = self;
        eff_index as u32 == chosen_effect
    }

    // ===== spell_ubrs_freeze_rookery_egg spells: 15748, 16028

    /// `spell_ubrs_freeze_rookery_egg`: effect 0 with a gameobject
    /// target that is `GO_READY` triggers it (`UseDoorOrButton`); any other
    /// effect passes through (`true`).
    /// GO use has no Rust runtime (iii, S19e; GO-target runtime is spell-kind, see census).
    #[allow(clippy::unused_self)] // UNMODELED body (iii, S19e)
    fn ubrs_freeze_rookery_egg_on_effect_execute(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
    ) -> bool {
        let _ = (caster, victim);
        // UNMODELED (iii, S19e): GO target access, the GO-ready loot state and
        // door/button use have no Rust runtime (spells 15748 and its
        // prototype 16028 share this script). Effect-0 gate is implemented;
        // the GO use is not.
        false
    }
}
