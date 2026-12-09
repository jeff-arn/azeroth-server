//! Spell-script hit/finish-lane arms + dispatch (`OnHit`, `OnSuccessfulStart`,
//! `OnCast`, `OnSuccessfulDispel`, `OnSuccessfulFinish`, `OnAfterHit`).

#[allow(clippy::wildcard_imports)]
use super::*;

impl Map {
    /// `spell_script_on_after_hit` dispatch (after the effect pass for this
    /// unit target).
    /// `spell_script_on_hit` dispatch (per unit target with its miss info;
    /// gated on the can-trigger flag by the caller).
    pub(crate) fn spell_script_on_hit(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        miss_none: bool,
    ) {
        if spell.script_name == "spell_priest_power_word_shield" {
            self.priest_power_word_shield_on_hit(caster, victim, miss_none);
        }
    }

    /// `spell_script_on_successful_start` dispatch (prepare success,
    /// before the spell-start packet).
    /// The only live arm zeroes the cast time (`spell_instant_cast`).
    pub(crate) fn spell_script_on_successful_start(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        cast_time_ms: &mut u32,
    ) {
        if spell.script_name == "spell_instant_cast" {
            self.instant_cast_on_successful_start(caster, spell, cast_time_ms);
        }
    }

    /// `spell_script_on_cast` dispatch (cast after power/reagents).
    pub(crate) fn spell_script_on_cast(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) {
        if spell.script_name == "spell_elunes_candle" {
            self.elunes_candle_on_cast(caster, target, spell);
        }
        // Execute ranks (5308, 20658, 20660, 20661, 20662):
        // rage-scaled base points into 20647 (`spell_warrior.cpp:82-99`).
        if spell.script_name == "spell_warrior_execute_dummy" {
            self.warrior_execute_dummy_on_cast(caster, spell, target);
        }
    }

    /// `spell_script_on_successful_dispel` dispatch (dispel-effect success
    /// path).
    pub(crate) fn spell_script_on_successful_dispel(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        eff_index: usize,
    ) {
        if spell.script_name == "spell_warlock_devour_magic" {
            self.warlock_devour_magic_on_successful_dispel(caster, spell.id, eff_index);
        }
    }

    /// `spell_script_on_successful_finish` dispatch (finish success tail;
    /// channeled spells fire it at channel end — only the immediate-finish
    /// path is wired here).
    pub(crate) fn spell_script_on_successful_finish(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) {
        match spell.script_name.as_str() {
            "spell_priest_holy_nova" => {
                self.priest_holy_nova_on_successful_finish(caster, spell.id);
            }
            "spell_cannibalize" => {
                self.cannibalize_on_successful_finish(
                    caster,
                    matches!(target, CastTarget::Unit(_)),
                );
            }
            "spell_wolfshead_helm" => self.wolfshead_helm_on_successful_finish(caster, spell),
            _ => {}
        }
    }

    pub(crate) fn spell_script_on_after_hit(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
        cast_item: Option<CastItemCtx>,
    ) {
        if spell.script_name == "spell_paladin_bubble" {
            self.paladin_bubble_on_after_hit(caster, spell, victim);
        }
        if spell.script_name == "spell_first_aid" {
            self.first_aid_on_after_hit(caster, victim, spell, cast_item);
        }
    }

    // ===== spell_paladin_bubble spells: 642, 1020, 498, 5573, 1022, 5599, 10278

    /// `spell_paladin_bubble`
    /// `SPELL_FORBEARANCE = 25771`, line 190): the bubble target gains
    /// Forbearance via a triggered cast.
    fn paladin_bubble_on_after_hit(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        victim: ObjectGuid,
    ) {
        let _ = spell;
        // Triggered Forbearance (25771) on the unit target.
        self.cast_spell(
            caster,
            25_771,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
    }

    // ===== spell_warrior_intimidating_shout spells: 5246
    // OnCheckTarget seam: runs at target validation. Wired via
    // `spell_script_on_check_target`; `main_target` is the spell's unit
    // target.

    // ===== spell_warrior_execute_dummy spells: 5308, 20658, 20660, 20661, 20662

    /// `spell_warrior_execute_dummy` (5308, 20658, 20660, 20661, 20662):
    /// forwards rage-scaled base points into 20647
    /// (`spell_warrior.cpp:82-99`: `OnCast` reads `GetUnitTarget`,
    /// `m_currentBasePoints[0]` (`CalculateSimpleValue` =
    /// base + dice), and rage × `DmgMultiplier[0]`
    /// dithered, then `CastCustomSpell` 20647; rage is
    /// drained in 20647, not here). Wired via
    /// `spell_script_on_cast` (F2/D47: the victim
    /// channel is the dispatch target, the current-base-points
    /// channel is `SpellEntry::simple_value(0)` — the
    /// constructor-filled `m_currentBasePoints` equivalent
    /// (`Spell.cpp:290`, `SpellEntry.h:1074`).
    fn warrior_execute_dummy_on_cast(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        target: CastTarget,
    ) {
        let Some(victim) = Self::script_unit_target(target) else {
            return;
        };
        if self.unit_base(caster).is_none() {
            return;
        }
        let rage = self.unit_power(caster, mangos_spells::defines::power::RAGE);
        #[allow(clippy::cast_precision_loss)]
        let rage_f = rage as f32;
        let base_points0 = spell.simple_value(0)
            + mangos_spells::entry::dither(
                rage_f * spell.effects[0].dmg_multiplier,
                self.spell_rng(),
            );
        // Rage is drained in spell 20647.
        self.cast_custom_spell(caster, victim, 20647, [Some(base_points0), None, None]);
    }

    // ===== spell_warrior_wrath spells: 21977 (Warrior's Wrath)

    // ===== spell_warlock_devour_magic spells: 19505, 19731, 19734, 19736

    // OnSuccessfulDispel seam (wired): dispel-effect success path
    // (caster unit + spell id in scope).
    /// `spell_warlock_devour_magic`: a dispelled debuff heals the felhunter.
    fn warlock_devour_magic_on_successful_dispel(
        &mut self,
        caster: ObjectGuid,
        spell_id: u32,
        eff_index: usize,
    ) {
        if eff_index != 0 {
            return;
        }
        let heal_spell = match spell_id {
            19_505 => 19_658,
            19_731 => 19_732,
            19_734 => 19_733,
            19_736 => 19_735,
            // `sLog.Out(LOG_SCRIPTS, LOG_LVL_DEBUG, ...)`; no logger at this seam.
            _ => return,
        };
        self.cast_spell(
            caster,
            heal_spell,
            CastTarget::Unit(caster),
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
    }

    // ===== spell_warlock_inferno spells: 1122, 24670
    // (Wired via `spell_script_on_summon`.)

    // ===== spell_priest_power_word_shield spells: 17, 592, 600, 3747, 6065, 6066, 10898, 10899, 10900, 10901, 27607
    // `OnHit`: when the hit lands (`miss_none`) on a unit target, the
    // caster applies Weakened Soul (6788) triggered on that target.
    // OnHit seam: runs from the effect dispatch for the unit case (the
    // gameobject-target path is separate). Wired via `spell_script_on_hit`.
    /// `spell_priest_power_word_shield`.
    /// `miss_none`: true when the hit landed (no miss).
    fn priest_power_word_shield_on_hit(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        miss_none: bool,
    ) {
        const WEAKENED_SOUL: u32 = 6788;
        if !miss_none {
            return;
        }
        self.cast_spell(
            caster,
            WEAKENED_SOUL,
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
    }

    // ===== spell_priest_holy_nova spells: 15237, 15430, 15431, 27799, 27800, 27801
    // `OnSuccessfulFinish`: fires the rank-matched heal sub-spell on the
    // original spell targets: 15237 -> 23455, 15430 -> 23458, 15431 -> 23459,
    // 27799 -> 27803, 27800 -> 27804, 27801 -> 27805. Unknown id logs and
    // returns; the host builds a raw triggered spell on the caster with
    // the original targets and prepares it.
    // OnSuccessfulFinish seam: runs from the finish path. Wired via
    // `spell_script_on_successful_finish`.
    /// `spell_priest_holy_nova`.
    /// `caster` = the caster unit; the heal must reuse the original
    /// targets. Recorded deviation S19g: one triggered self-cast re-derives
    /// the set; a target that left range between the nova and here is the
    /// only divergence, no original-target channel exists in this lane.
    fn priest_holy_nova_on_successful_finish(&mut self, caster: ObjectGuid, spell_id: u32) {
        let sub = match spell_id {
            15237 => 23455, // Holy Nova, rank 1
            15430 => 23458, // Holy Nova, rank 2
            15431 => 23459, // Holy Nova, rank 3
            27799 => 27803, // Holy Nova, rank 4
            27800 => 27804, // Holy Nova, rank 5
            27801 => 27805, // Holy Nova, rank 6
            _ => return,    // logs "assigned to unhandled spell id"
        };
        // Re-prepares a raw Spell on the
        // original targets; the sub-spells collect
        // friendlies around the caster themselves,
        // so one triggered self-cast re-derives the
        // same set (a target that left range between
        // the nova and here is the only divergence).
        self.cast_spell(
            caster,
            sub,
            CastTarget::Unit(caster),
            CastOptions {
                triggered: true,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: spell_id,
            },
        );
    }

    // ===== spell_opening_battleground_banner spells: 21651

    // OnSuccessfulStart seam (called on prepare success): the
    // `spell_script_on_successful_start` dispatch exists but does not wire
    // this arm (GO-target/lock-store runtime missing).
    // NO-DISPATCHER-YET (S19f; JEF-290: wire into
    // `spell_script_on_successful_start` once GO-target/lock-store (S12 GO
    // entity) lands; seam named in the note above).
    #[allow(dead_code)]
    #[allow(clippy::unused_self)] // UNMODELED body (S19f; JEF-290: GO-target/lock-store/S12; rationale below)
    fn opening_battleground_banner_on_successful_start(&mut self, caster: ObjectGuid) {
        // With a valid GO target whose lock has `Index[1] ==
        // LOCKTYPE_SLOW_OPEN`, prepare a triggered visual spell 24390.
        // (comment: `SPELL_EFFECT_OPEN_LOCK` can succeed with lockId 0,
        // so the lock check guards the visual.)
        // S19g follow-up JEF-290: GO-target/lock-store seam — GO targets
        // (`m_targets.getGOTarget`), the lock store (`sLockStore`), and
        // `LOCKTYPE_SLOW_OPEN` need the S12 GO entity (D37(3) routes GO
        // shapes there); the gated cast below is the reachable part.
        // self.cast_spell(caster, 24390, CastTarget::Unit(caster), CastOptions {
        //     triggered: true, triggered_by_aura: false, skip_known: true,
        //     cast_item: None, custom_base_points: [None; 3],
        //     triggered_by_aura_spell: 0, triggered_by_spell: 0,
        // });
        let _ = caster;
    }

    // ===== spell_cannibalize spells: 20577

    // ===== spell_cannibalize spells: 20577

    // OnSuccessfulFinish seam (called inside the finish path; for channels
    // only after a full channel). Wired via
    // `spell_script_on_successful_finish`.
    fn cannibalize_on_successful_finish(
        &mut self,
        caster: ObjectGuid,
        has_unit_or_corpse_target: bool,
    ) {
        // SPELL_CANNIBALIZE_AURA = 20578.
        if has_unit_or_corpse_target {
            self.cast_spell(
                caster,
                20578,
                CastTarget::Unit(caster),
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
        }
    }

    // ===== spell_cannibalize_aura spells: 20578

    // ===== spell_instant_cast spells: 4067, 13237
    // OnSuccessfulStart seam: prepare success path (zero cast time and
    // reset timer). Wired via `spell_script_on_successful_start`.
    #[allow(clippy::unused_self)]
    fn instant_cast_on_successful_start(
        &mut self,
        caster: ObjectGuid,
        spell: &SpellEntry,
        cast_time_ms: &mut u32,
    ) {
        let _ = (caster, spell);
        // Zero cast time and reset timer — the Big Bronze Bomb / Goblin
        // Mortar fires instantly.
        *cast_time_ms = 0;
    }

    // ===== spell_digging_claw spells: 5166 (quest 868 Egg Hunt)

    // ===== spell_elunes_candle spells: 26374
    // OnCast seam: cast post-checks path. Wired via `spell_script_on_cast`.
    fn elunes_candle_on_cast(
        &mut self,
        caster: ObjectGuid,
        target: CastTarget,
        spell: &SpellEntry,
    ) {
        // Omen spells for entry 15467.
        const OMEN: [u32; 5] = [26622, 26623, 26624, 26625, 26649];
        let _ = spell;
        let mut sub = 26636;
        // Keys off the unit target's entry:
        // 15467 (Omen) -> random OMEN spell,
        // 15466 -> 26624.
        if let CastTarget::Unit(victim) = target {
            match victim.entry() {
                15467 => sub = OMEN[self.spell_rng().irand(0, 4) as usize],
                15466 => sub = 26624,
                _ => {}
            }
        }
        self.cast_spell(
            caster,
            sub,
            target,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..CastOptions::default()
            },
        );
    }

    // ===== spell_first_aid spells: 746, 1159, 3267, 3268, 7926, 7927, 10838, 10839, 18608, 18610, 20803, 23567, 23568, 23569, 23696, 24412, 24413, 24414, 30020
    // OnAfterHit seam: `do_all_effect_on_target` post damage/heal
    // path . Wired via `spell_script_on_after_hit`.
    fn first_aid_on_after_hit(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &SpellEntry,
        cast_item: Option<CastItemCtx>,
    ) {
        let _ = spell;
        // Casts 11196 Recently Bandaged on the unit target, triggered with
        // the cast item.
        self.cast_spell(
            caster,
            11196, // SPELL_RECENTLY_BANDAGED
            CastTarget::Unit(victim),
            CastOptions {
                triggered: true,
                skip_known: true,
                cast_item,
                ..CastOptions::default()
            },
        );
    }

    // ===== spell_wolfshead_helm spells: 17770
    // OnSuccessfulFinish seam: finish success path. Wired via
    // `spell_script_on_successful_finish`.
    fn wolfshead_helm_on_successful_finish(&mut self, caster: ObjectGuid, spell: &SpellEntry) {
        let _ = spell;
        // Guards on the caster unit; cast 29940 on self, triggered.
        if self.unit_base(caster).is_some() {
            self.cast_spell(
                caster,
                29940, // SPELL_WOLFSHEAD_HELM_ENERGY
                CastTarget::Unit(caster),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..CastOptions::default()
                },
            );
        }
    }

    // ===== spell_kodo_kombobulator spells: 18153
}
