//! Spell-script target-lane arms + dispatch (`OnSetTargetMap`, `OnCheckTarget`).

#[allow(clippy::wildcard_imports)]
use super::*;

impl Map {
    /// `spell_script_on_set_target_map` dispatch (before the target switch):
    /// arms mutate mode/radius/max-targets/closest-selection for
    /// `collect_targets`.
    #[allow(clippy::too_many_arguments)] // Hook signature
    pub(crate) fn spell_script_on_set_target_map(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        target_mode: &mut u32,
        radius: &mut f32,
        max_targets: &mut u32,
        select_closest: &mut bool,
    ) {
        match spell.script_name.as_str() {
            "spell_sapphiron_life_drain" => {
                *max_targets = self.sapphiron_life_drain_max_targets();
            }
            "spell_noth_curse_of_the_plaguebringer" => {
                *select_closest = Self::noth_curse_of_the_plaguebringer_select_closest_targets();
            }
            "spell_heigan_mana_burn" => {
                *radius = Self::heigan_mana_burn_radius();
            }
            "spell_faerlina_poison_bolt_volley" => {
                *max_targets = Self::faerlina_poison_bolt_volley_max_targets();
            }
            "spell_emperor_mutate_bug" => {
                self.emperor_mutate_bug_on_set_target_map(max_targets);
            }
            "spell_emperor_explode_bug" => {
                self.emperor_explode_bug_on_set_target_map(max_targets);
            }
            "spell_huhuran_wyvern_sting" => {
                self.huhuran_wyvern_sting_on_set_target_map(select_closest);
            }
            "spell_huhuran_poison_bolt_volley" => {
                self.huhuran_poison_bolt_volley_on_set_target_map(select_closest);
            }
            "spell_aq20_drain_mana" => {
                self.aq20_drain_mana_on_set_target_map(max_targets);
            }
            "spell_aq40_drain_mana" => {
                self.aq40_drain_mana_on_set_target_map(max_targets);
            }
            "spell_emerald_dragons_dream_fog" => {
                self.emerald_dragons_dream_fog_on_set_target_map(max_targets);
            }
            "spell_uldaman_awaken_vault_warder" => {
                self.uldaman_awaken_vault_warder_on_set_target_map(max_targets);
            }
            "spell_shazzrah_gate" => {
                self.shazzrah_gate_on_set_target_map(max_targets);
            }
            "spell_grobbulus_cloud_poison" => {
                self.grobbulus_cloud_poison_on_set_target_map(caster, spell, eff_index, radius);
            }
            _ => {
                let _ = (caster, eff_index, target_mode);
            }
        }
    }

    /// `spell_script_on_check_target` (Unit) dispatch (called during
    /// target-map fill): `false` drops tMgr.he candidate. `main_target` is the
    /// cast's explicit unit target.
    pub(crate) fn spell_script_on_check_target(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        main_target: Option<ObjectGuid>,
        target: ObjectGuid,
        eff_index: usize,
    ) -> bool {
        let _ = caster;
        match spell.script_name.as_str() {
            "spell_warrior_intimidating_shout" => {
                self.warrior_intimidating_shout_on_check_target(main_target, target, eff_index)
            }
            "spell_maexxna_web_spray" => self.maexxna_web_spray_on_check_target(target),
            "spell_unrelenting_rider_shadow_bolt_volley" => {
                self.unrelenting_rider_shadow_bolt_volley_on_check_target(target)
            }
            "spell_aq20_drain_mana" => self.aq20_drain_mana_on_check_target(target),
            "spell_aq40_drain_mana" => self.aq40_drain_mana_on_check_target(target),
            "spell_death_from_below_cannon_fire" => {
                self.death_from_below_cannon_fire_on_check_target(target)
            }
            _ => true,
        }
    }

    // ===== spell_warrior_intimidating_shout spells: 5246

    /// `spell_warrior_intimidating_shout`: the `AoE` fear does not apply to
    /// the spell main target (stunned by another aura).
    #[allow(clippy::unused_self)]
    fn warrior_intimidating_shout_on_check_target(
        &self,
        main_target: Option<ObjectGuid>,
        target: ObjectGuid,
        _eff_index: usize,
    ) -> bool {
        // Exception: Intimidating Shout — main target exempt.
        Some(target) != main_target
    }

    // ===== spell_warrior_bloodthirst spells: 23881, 23892, 23893, 23894

    // ===== spell_grobbulus_cloud_poison spells: 28241 (radius from 28158 holder)

    // OnSetTargetMap seam, see block above (wired via
    // `spell_script_on_set_target_map`).
    /// `spell_grobbulus_cloud_poison`: the DBC radius is 30yd, but the
    /// visual grows no further than ~20yd, so cap it there: the cloud
    /// gets 2yd instantly and grows to 20 over the 28158 holder's life.
    fn grobbulus_cloud_poison_on_set_target_map(
        &self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
        radius: &mut f32,
    ) {
        let _ = (spell, eff_index);
        if let Some(cloud) = self
            .aura_holders(caster)
            .into_iter()
            .find(|h| h.spell_id == 28_158)
        {
            if cloud.max_duration_ms > 0 {
                let curr = cloud.max_duration_ms - cloud.duration_ms;
                #[allow(clippy::cast_precision_loss)]
                {
                    *radius = 18.0 / cloud.max_duration_ms as f32 * curr as f32 + 2.0;
                }
            }
        }
    }

    // ===== spell_maexxna_web_spray spells: 29484

    // OnCheckTarget seam (calls it from targeting).
    // Wired via `spell_script_on_check_target`; this predicate stands
    // as the arm body.
    fn maexxna_web_spray_on_check_target(&self, target: ObjectGuid) -> bool {
        // Maexxna Web Spray should not hit players under Web Wrap or Petrification.
        // 17624 Petrification, 28622 Web Wrap (triggered).
        !(self.bot_has_aura(target, 17_624) || self.bot_has_aura(target, 28_622))
    }

    // ===== spell_maexxna_spider_web spells: 28434

    // ===== spell_unrelenting_rider_shadow_bolt_volley spells: 27831

    // OnCheckTarget seam (calls it from targeting).
    // Wired via `spell_script_on_check_target`; this predicate stands
    // as the arm body.
    fn unrelenting_rider_shadow_bolt_volley_on_check_target(&self, target: ObjectGuid) -> bool {
        // Shadow Bolt volley which should only target players with the Shadow Mark debuff.
        // 27825 Shadow Mark.
        self.bot_has_aura(target, 27_825)
    }

    // ===== spell_sapphiron_life_drain spells: 28542

    // ===== spell_sapphiron_life_drain spells: 28542

    // OnSetTargetMap seam (calls it from targeting).
    // Wired via `spell_script_on_set_target_map`; this helper supplies
    // `unMaxTargets`.
    fn sapphiron_life_drain_max_targets(&mut self) -> u32 {
        self.spell_rng().irand(7, 10) as u32
    }

    // ===== spell_noth_curse_of_the_plaguebringer spells: 29213

    // ===== spell_noth_curse_of_the_plaguebringer spells: 29213

    // OnSetTargetMap seam (calls it from targeting).
    // Wired via `spell_script_on_set_target_map`; this helper supplies
    // `selectClosestTargets`.
    fn noth_curse_of_the_plaguebringer_select_closest_targets() -> bool {
        true
    }

    // ===== spell_loatheb_corrupted_mind_aoe spells: 29201

    // ===== spell_heigan_mana_burn spells: 29310

    // OnSetTargetMap seam (calls it from targeting).
    // Wired via `spell_script_on_set_target_map`; this helper supplies
    // `radius`.
    fn heigan_mana_burn_radius() -> f32 {
        // Without a bigger radius its possible to tank heigan in one corner of the platform, and have ranged stay in the other corner.
        28.0
    }

    // ===== spell_gluth_decimate spells: 28375

    // ===== spell_faerlina_poison_bolt_volley spells: 28796

    // OnSetTargetMap seam (calls it from targeting).
    // Wired via `spell_script_on_set_target_map`; this helper supplies
    // `unMaxTargets`.
    fn faerlina_poison_bolt_volley_max_targets() -> u32 {
        10
    }

    // ===== spell_emperor_mutate_bug spells: 802

    // ===== spell_emperor_mutate_bug spells: 802

    // OnSetTargetMap seam: runs at target-map setup. Wired via
    // `spell_script_on_set_target_map`, which lets scripts clamp
    // `un_max_targets`.
    fn emperor_mutate_bug_on_set_target_map(&mut self, un_max_targets: &mut u32) {
        // Mutate Bug hits exactly 1 bug target.
        let _ = self;
        *un_max_targets = 1;
    }

    // ===== spell_emperor_explode_bug spells: 804

    // ===== spell_emperor_explode_bug spells: 804

    // OnSetTargetMap seam: calls it from target-map setup
    // Same seam as
    // `emperor_mutate_bug_on_set_target_map` above (wired via
    // `spell_script_on_set_target_map`).
    fn emperor_explode_bug_on_set_target_map(&mut self, un_max_targets: &mut u32) {
        // Explode Bug hits exactly 1 bug target.
        let _ = self;
        *un_max_targets = 1;
    }

    // ===== spell_huhuran_wyvern_sting spells: 26180

    // ===== spell_huhuran_wyvern_sting spells: 26180

    // OnSetTargetMap seam: runs at target-map setup. Wired via
    // `spell_script_on_set_target_map`, which lets scripts force
    // `selectClosestTargets`.
    fn huhuran_wyvern_sting_on_set_target_map(&mut self, select_closest_targets: &mut bool) {
        // Wyvern Sting (AQ40, Princess Huhuran) retargets the closest
        // targets first.
        let _ = self;
        *select_closest_targets = true;
    }

    // ===== spell_huhuran_poison_bolt_volley spells: 26052

    // ===== spell_huhuran_poison_bolt_volley spells: 26052

    // OnSetTargetMap seam: calls it from target-map setup
    // Same seam as
    // `huhuran_wyvern_sting_on_set_target_map` above (wired via
    // `spell_script_on_set_target_map`).
    fn huhuran_poison_bolt_volley_on_set_target_map(&mut self, select_closest_targets: &mut bool) {
        // Poison Bolt Volley (AQ40, Princess Huhuran) retargets the
        // closest targets first.
        let _ = self;
        *select_closest_targets = true;
    }

    // ===== spell_aq20_drain_mana spells: 25676, 25754

    // ===== spell_aq20_drain_mana spells: 25676, 25754

    // OnSetTargetMap seam: runs at target-map setup. Wired via
    // `spell_script_on_set_target_map`, which lets scripts clamp
    // `un_max_targets`.
    fn aq20_drain_mana_on_set_target_map(&mut self, un_max_targets: &mut u32) {
        // Drain Mana (25676 Obsidian Destroyer, 25754 Moam) hits at most
        // 6 targets.
        let _ = self;
        *un_max_targets = 6;
    }

    // ===== spell_aq20_drain_mana spells: 25676, 25754

    // OnCheckTarget (Unit) seam: runs at target validation (the GO
    // overload is untouched by this script). Wired via
    // `spell_script_on_check_target` (per-target accept/reject).
    #[allow(clippy::cast_precision_loss)]
    fn aq20_drain_mana_on_check_target(&self, target: ObjectGuid) -> bool {
        // Avoid targeting players with no mana.
        let Some(unit) = self.unit_base(target) else {
            return false;
        };
        if unit.power_type() != mangos_entities::unit::POWER_MANA as u8 {
            return false;
        }
        let max = unit.max_power(mangos_entities::unit::POWER_MANA);
        if max == 0 {
            return false;
        }
        // Below 1% mana rejects.
        (unit.power(mangos_entities::unit::POWER_MANA) as f32) * 100.0 / (max as f32) >= 1.0
    }

    // ===== spell_rajaxx_thundercrash spells: 25599

    // ===== spell_aq40_drain_mana spells: 26457, 26559

    // OnSetTargetMap seam: runs at target-map setup. Wired via
    // `spell_script_on_set_target_map`, which lets scripts clamp
    // `un_max_targets`.
    fn aq40_drain_mana_on_set_target_map(&mut self, un_max_targets: &mut u32) {
        // Drain Mana (26457 Obsidian Eradicator, 26559 Obsidian Nullifier)
        // hits at most 12 targets.
        let _ = self;
        *un_max_targets = 12;
    }

    // ===== spell_aq40_drain_mana spells: 26457, 26559

    // OnCheckTarget (Unit) seam: runs at target validation (the GO
    // overload is untouched by this script). Wired via
    // `spell_script_on_check_target` (per-target accept/reject).
    #[allow(clippy::cast_precision_loss)]
    fn aq40_drain_mana_on_check_target(&self, target: ObjectGuid) -> bool {
        // Avoid targeting players with no mana.
        let Some(unit) = self.unit_base(target) else {
            return false;
        };
        if unit.power_type() != mangos_entities::unit::POWER_MANA as u8 {
            return false;
        }
        let max = unit.max_power(mangos_entities::unit::POWER_MANA);
        if max == 0 {
            return false;
        }
        // Below 1% mana rejects.
        (unit.power(mangos_entities::unit::POWER_MANA) as f32) * 100.0 / (max as f32) >= 1.0
    }

    // ===== spell_simone_seductress_chain_lightning spells: 23206

    // ===== spell_emerald_dragons_dream_fog spells: 24781

    // OnSetTargetMap seam: runs at target-map setup. Wired via
    // `spell_script_on_set_target_map`, which lets scripts clamp
    // `un_max_targets`.
    fn emerald_dragons_dream_fog_on_set_target_map(&mut self, un_max_targets: &mut u32) {
        // Dream Fog (Emerald Dragons) hits exactly 1 target.
        let _ = self;
        *un_max_targets = 1;
    }

    // ===== spell_haunting_phantoms spells: 16336

    // ===== spell_eye_of_naxxramas_summon_rockwing_gargoyles spells: 16381

    // ===== spell_uldaman_awaken_vault_warder spells: 10258

    // OnSetTargetMap seam: calls it from target-map setup
    // . Wired via `spell_script_on_set_target_map`,
    // which lets scripts clamp `un_max_targets`.
    // Modeled (S19f; `uldaman.cpp:228`): `unMaxTargets = 2`, verbatim.
    #[allow(clippy::unused_self)]
    fn uldaman_awaken_vault_warder_on_set_target_map(&mut self, un_max_targets: &mut u32) {
        // Cap the warder awakening at 2 targets.
        *un_max_targets = 2;
    }

    // ===== spell_gnomeregan_collecting_fallout spells: 12709

    // ===== spell_shazzrah_gate spells: 23138

    // OnSetTargetMap seam: calls it from target-map setup
    // . Same seam as
    // `uldaman_awaken_vault_warder_on_set_target_map` above (wired via
    // `spell_script_on_set_target_map`).
    // Modeled (S19f; `boss_shazzrah.cpp:145`): `unMaxTargets = 1`, verbatim.
    #[allow(clippy::unused_self)]
    fn shazzrah_gate_on_set_target_map(&mut self, un_max_targets: &mut u32) {
        // Gate of Shazzrah blinks to exactly 1 target.
        *un_max_targets = 1;
    }

    // ===== spell_golemaggs_trust spells: 20556 (casts 20553)

    // ===== spell_ubrs_freeze_rookery_egg spells: 15748, 16028

    // ===== spell_five_fat_finger_exploding_heart_technique spells: 27673 (triggers 27676)

    // ===== spell_death_from_below_cannon_fire spells: <id not stated comments>

    // OnCheckTarget (Unit) seam: runs at target validation. Wired via `spell_script_on_check_target` (per-target accept/reject).
    // UNMODELED body (S19f; JEF-290: charmer/owner chain — the host only
    // splits player-vs-creature via `script_is_friendly`; kept as
    // reject-all-hostile placeholder until owner tracking exists, see below).
    #[allow(clippy::unused_self)]
    fn death_from_below_cannon_fire_on_check_target(&self, target: ObjectGuid) -> bool {
        // `return !target->IsCharmerOrOwnerPlayerOrPlayerItself;` — the
        // cannon fire must not hit players / player-owned units.
        // S19g follow-up JEF-290: charmer/owner chain has no Rust runtime
        // (host only splits player-vs-creature via `script_is_friendly`);
        // kept as reject-all-hostile placeholder until owner tracking exists.
        // Player arm modeled; charmed/owned-by-player
        // creatures still pass (owner chain subset).
        !target.is_player()
    }
}
