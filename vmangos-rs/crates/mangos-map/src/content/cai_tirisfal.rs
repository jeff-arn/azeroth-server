//! Scarlet Monastery (Tirisfal) creature scripts.
//!
//! Constants, per-script state, and `Map` bodies for
//! Arcanist Doan, High Inquisitor Fairbanks,
//! Houndmaster Loksey, and Interrogator Vishas. Shared
//! content-script dispatch and encounter constants stay
//! in the parent `content` module.

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_tirisfal (consts + state) =====
// Scarlet Monastery (Tirisfal) creature AI: Arcanist Doan, Herod, High
// Inquisitor Fairbanks, Houndmaster Loksey, Interrogator Vishas.
// Shared conventions: content.rs CreatureScriptAi/for_script,
// HerodAi/ScarletTrainee patterns, script_combat_drive,
// do_cast_spell_if_can, instance_* accessors.
//
// Per-script census {script_name, suggested variant, state struct, hooks}
// - boss_arcanist_doan -> ArcanistDoan -> ArcanistDoanAi,
//   hooks: reset / aggro / update.
// - boss_herod -> Herod -> HerodAi (in `cai_herod`): hooks reset / aggro /
//   killed_unit / just_summoned / enter_evade (pre-base) / just_died / update.
// - mob_scarlet_trainee -> ScarletTrainee -> ScarletTraineeAi (in
//   `cai_herod`): hooks reset / update / movement_inform.
// - boss_high_inquisitor_fairbanks -> HighInquisitorFairbanks ->
//   HighInquisitorFairbanksAi, hooks: reset / spell_hit (NO-DISPATCHER-YET) /
//   update.
// - boss_houndmaster_loksey -> HoundmasterLoksey -> HoundmasterLokseyAi,
//   hooks: reset / aggro / update.
// - boss_interrogator_vishas -> InterrogatorVishas -> InterrogatorVishasAi,
//   hooks: reset / aggro / killed_unit / just_died / update.
// - go_herod_lever -> GO kind, implemented as GoAiState::
// HerodLever in content.rs (see other-kinds census).
//
// Reused from content.rs (NOT redefined): GO_STATE_ACTIVE/GO_STATE_READY,
//   SM_DATA_VORREL, SM_SPELL_AB_EFFECT (28441, fairbanks SpellHit gate),
//   SHEATH_UNARMED, STAND_STATE_STAND,
//   CastTarget, CastOptions, Position, offsets, script_combat_drive,
//   do_cast_spell_if_can, do_script_text, cast_spell, instance_get_data64,
//   unit_victim, unit_is_alive, unit_position, object_position,
//   object_get_field, object_set_field, unit_set_byte, bot_has_aura,
//   bot_casting_spell, do_flee, select_random_hostile (lane convention;
//   NOT yet defined in-tree: NEEDS-MAP-HELPER, integrator adds).
//
// Dropped (no const/field emitted; unused = clippy error at integration):
// - GO_HEROD_DOOR (101854): already HL_GO_HEROD_DOOR in content.rs.
// - vishas instance member: instance access is map-level
//   (`instance_get_data64`); no per-script field.
// - fairbanks line-of-sight gate and facing: no Map helper; kept as
// NEEDS-MAP-HELPER comments at the gate position.

// ---- `boss_arcanist_doan` (enum) ----
const DOAN_SAY_AGGRO: i32 = 6199;
const DOAN_SAY_BURN_IN_FIRE: i32 = 6200;
const DOAN_SPELL_POLYMORPH: u32 = 13_323;
const DOAN_SPELL_AOE_SILENCE: u32 = 8988;
const DOAN_SPELL_ARCANE_EXPLOSION: u32 = 9433;
const DOAN_SPELL_FIRE_AOE: u32 = 9435;
const DOAN_SPELL_ARCANE_BUBBLE: u32 = 9438;

/// `ArcanistDoanAi` state (member order).
pub(crate) struct ArcanistDoanAi {
    polymorph_timer_ms: u32,
    aoe_silence_timer_ms: u32,
    arcane_explosion_timer_ms: u32,
    can_detonate: bool,
    shielded: bool,
}

impl ArcanistDoanAi {
    pub(super) fn new() -> Self {
        Self {
            polymorph_timer_ms: 20_000,
            aoe_silence_timer_ms: 15_000,
            arcane_explosion_timer_ms: 3000,
            can_detonate: false,
            shielded: false,
        }
    }
}

// ---- `boss_high_inquisitor_fairbanks` ----
const FAIRBANKS_SPELL_CURSE_OF_BLOOD: u32 = 8282;
const FAIRBANKS_SPELL_DISPEL_MAGIC: u32 = 15_090;
const FAIRBANKS_SPELL_FEAR: u32 = 12_096;
const FAIRBANKS_SPELL_HEAL: u32 = 12_039;
const FAIRBANKS_SPELL_POWER_WORD_SHIELD: u32 = 11_647;
const FAIRBANKS_SPELL_SLEEP: u32 = 8399;
/// Transform-visual cast in `SpellHit` (; spell 28443, triggered).
const FAIRBANKS_SPELL_TRANSFORM: u32 = 28_443;
// `UNIT_NPC_FLAG_GOSSIP` ; read-modify-write through
// `UNIT_NPC_FLAGS` (NAGMARA precedent in cai_brd.rs).
const FAIRBANKS_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;

/// `HighInquisitorFairbanksAi` state (member order).
pub(crate) struct HighInquisitorFairbanksAi {
    curse_of_blood_timer_ms: u32,
    dispel_magic_timer_ms: u32,
    fear_timer_ms: u32,
    heal_timer_ms: u32,
    sleep_timer_ms: u32,
    dispel_timer_ms: u32,
    power_word_shield: bool,
    ashbringer: bool,
}

impl HighInquisitorFairbanksAi {
    pub(super) fn new() -> Self {
        Self {
            curse_of_blood_timer_ms: 10_000,
            dispel_magic_timer_ms: 30_000,
            fear_timer_ms: 40_000,
            heal_timer_ms: 30_000,
            sleep_timer_ms: 30_000,
            dispel_timer_ms: 20_000,
            power_word_shield: false,
            ashbringer: false,
        }
    }
}

// ---- `boss_houndmaster_loksey` ----
const LOKSEY_SAY_AGGRO: i32 = 2655;
const LOKSEY_SPELL_SUMMON_SCARLET_HOUND: u32 = 17_164;
const LOKSEY_SPELL_BLOODLUST: u32 = 6742;

/// `HoundmasterLokseyAi` state.
pub(crate) struct HoundmasterLokseyAi {
    bloodlust_timer_ms: u32,
}

impl HoundmasterLokseyAi {
    pub(super) fn new() -> Self {
        Self {
            bloodlust_timer_ms: 20_000,
        }
    }
}

// ---- `boss_interrogator_vishas` ----
const VISHAS_SAY_AGGRO: i32 = 6204;
const VISHAS_SAY_HEALTH1: i32 = 6206;
const VISHAS_SAY_HEALTH2: i32 = 6207;
const VISHAS_SAY_KILL: i32 = 6205;
const VISHAS_SAY_TRIGGER_VORREL: i32 = 1376;
const VISHAS_SPELL_SHADOW_WORD_PAIN: u32 = 2767;

/// `InterrogatorVishasAi` state (member order).
pub(crate) struct InterrogatorVishasAi {
    yell30: bool,
    yell60: bool,
    shadow_word_pain_timer_ms: u32,
}

impl InterrogatorVishasAi {
    pub(super) fn new() -> Self {
        Self {
            yell30: false,
            yell60: false,
            shadow_word_pain_timer_ms: 5000,
        }
    }
}

impl Map {
    // ===== lane cai_tirisfal (bodies) =====
    fn arcanist_doan_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArcanistDoanAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::ArcanistDoan(s)) => Some(s),
            _ => None,
        })
    }

    fn high_inquisitor_fairbanks_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut HighInquisitorFairbanksAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::HighInquisitorFairbanks(s)) => Some(s),
            _ => None,
        })
    }

    fn houndmaster_loksey_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut HoundmasterLokseyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::HoundmasterLoksey(s)) => Some(s),
            _ => None,
        })
    }

    fn interrogator_vishas_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut InterrogatorVishasAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::InterrogatorVishas(s)) => Some(s),
            _ => None,
        })
    }

    /// `arcanist_doan_reset`.
    pub(super) fn arcanist_doan_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.arcanist_doan_state_mut(guid) {
            s.polymorph_timer_ms = 20_000;
            s.aoe_silence_timer_ms = 15_000;
            s.arcane_explosion_timer_ms = 3000;
            s.can_detonate = false;
            s.shielded = false;
        }
    }

    /// `arcanist_doan_aggro`.
    pub(super) fn arcanist_doan_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(DOAN_SAY_AGGRO, guid, None, -1);
    }

    /// `arcanist_doan_update`.
    pub(super) fn arcanist_doan_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Detonate the bubble (ignores the cast result; the aura
        // check below gates further casts while shielded).
        let detonate = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ArcanistDoan(s)) => Some(s.shielded && s.can_detonate),
                _ => None,
            })
            .unwrap_or(false);
        if detonate {
            self.do_script_text(DOAN_SAY_BURN_IN_FIRE, guid, None, -1);
            self.do_cast_spell_if_can(guid, DOAN_SPELL_FIRE_AOE, CastTarget::SelfCast);
            if let Some(s) = self.arcanist_doan_state_mut(guid) {
                s.can_detonate = false;
            }
        }
        // `HasAura(SPELL_ARCANEBUBBLE)` : no bubble interaction
        // while the shield aura is up.
        if self.bot_has_aura(guid, DOAN_SPELL_ARCANE_BUBBLE) {
            return;
        }
        // Shield at <=50% (`IsNonMeleeSpellCasted` ~ active cast;
        // Sets both flags unconditionally after the cast attempt).
        let shielded = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ArcanistDoan(s)) => Some(s.shielded),
                _ => None,
            })
            .unwrap_or(true);
        if !shielded
            && self.creature_health_percent(guid) <= 50.0
            && self.bot_casting_spell(guid).is_none()
        {
            self.do_cast_spell_if_can(guid, DOAN_SPELL_ARCANE_BUBBLE, CastTarget::SelfCast);
            if let Some(s) = self.arcanist_doan_state_mut(guid) {
                s.can_detonate = true;
                s.shielded = true;
            }
        }
        // Polymorph a random target (resets the timer even with no
        // target / failed cast).
        let poly_due = {
            let Some(s) = self.arcanist_doan_state_mut(guid) else {
                return;
            };
            if s.polymorph_timer_ms < diff_ms {
                true
            } else {
                s.polymorph_timer_ms -= diff_ms;
                false
            }
        };
        if poly_due {
            // SelectAttackingTarget(RANDOM, 1), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 1, 0x100) {
                self.do_cast_spell_if_can(guid, DOAN_SPELL_POLYMORPH, CastTarget::Unit(target));
            }
            if let Some(s) = self.arcanist_doan_state_mut(guid) {
                s.polymorph_timer_ms = 20_000;
            }
        }
        // AoE silence on the victim.
        let silence_due = {
            let Some(s) = self.arcanist_doan_state_mut(guid) else {
                return;
            };
            if s.aoe_silence_timer_ms < diff_ms {
                true
            } else {
                s.aoe_silence_timer_ms -= diff_ms;
                false
            }
        };
        if silence_due {
            self.do_cast_spell_if_can(guid, DOAN_SPELL_AOE_SILENCE, CastTarget::Unit(victim));
            let next = self.rng.urand(15_000, 20_000);
            if let Some(s) = self.arcanist_doan_state_mut(guid) {
                s.aoe_silence_timer_ms = next;
            }
        }
        // Arcane explosion on the victim.
        let explosion_due = {
            let Some(s) = self.arcanist_doan_state_mut(guid) else {
                return;
            };
            if s.arcane_explosion_timer_ms < diff_ms {
                true
            } else {
                s.arcane_explosion_timer_ms -= diff_ms;
                false
            }
        };
        if explosion_due {
            self.do_cast_spell_if_can(guid, DOAN_SPELL_ARCANE_EXPLOSION, CastTarget::Unit(victim));
            if let Some(s) = self.arcanist_doan_state_mut(guid) {
                s.arcane_explosion_timer_ms = 8000;
            }
        }
    }

    /// `high_inquisitor_fairbanks_reset`.
    pub(super) fn high_inquisitor_fairbanks_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) {
            s.curse_of_blood_timer_ms = 10_000;
            s.dispel_magic_timer_ms = 30_000;
            s.fear_timer_ms = 40_000;
            s.heal_timer_ms = 30_000;
            s.sleep_timer_ms = 30_000;
            s.dispel_timer_ms = 20_000;
            s.power_word_shield = false;
            s.ashbringer = false;
        }
    }

    /// `high_inquisitor_fairbanks_spell_hit`.
    /// NO-DISPATCHER-YET (no `SpellHit` dispatcher in content.rs).
    pub(super) fn high_inquisitor_fairbanks_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != SM_SPELL_AB_EFFECT {
            return;
        }
        let ashbringer = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::HighInquisitorFairbanks(s)) => Some(s.ashbringer),
                _ => None,
            })
            .unwrap_or(true);
        if ashbringer || caster.is_empty() {
            return;
        }
        // LOS gate (`boss_high_inquisitor_fairbanks.cpp:63`): the
        // transform only fires with the caster in line of sight.
        // `SetSheath(SHEATH_STATE_UNARMED)` via the worn-bytes helper
        // (smite equip precedent).
        if !self.object_los_clear(guid, caster) {
            return;
        }
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, SHEATH_UNARMED);
        // `CastSpell(me, 28443, true)`: triggered self cast.
        let _ = self.cast_spell(
            guid,
            FAIRBANKS_SPELL_TRANSFORM,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        // `set_facing_to_object(pCaster)`.
        self.set_facing_to_object(guid, caster);
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags | FAIRBANKS_UNIT_NPC_FLAG_GOSSIP,
        );
        if let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) {
            s.ashbringer = true;
        }
    }

    /// `high_inquisitor_fairbanks_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn high_inquisitor_fairbanks_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Heal at <=25% (`else` decrements even when the health /
        // cast gate is closed; implemented exactly).
        let low_health = self.creature_health_percent(guid) <= 25.0;
        let casting = self.bot_casting_spell(guid).is_some();
        let heal_due = {
            let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) else {
                return;
            };
            if low_health && !casting && s.heal_timer_ms < diff_ms {
                true
            } else {
                s.heal_timer_ms -= diff_ms;
                false
            }
        };
        if heal_due {
            self.do_cast_spell_if_can(guid, FAIRBANKS_SPELL_HEAL, CastTarget::SelfCast);
            if let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) {
                s.heal_timer_ms = 30_000;
            }
        }
        // Fear a random target.
        let fear_due = {
            let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms < diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if fear_due {
            // SelectAttackingTarget(RANDOM, 1), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 1, 0x100) {
                self.do_cast_spell_if_can(guid, FAIRBANKS_SPELL_FEAR, CastTarget::Unit(target));
            }
            if let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) {
                s.fear_timer_ms = 40_000;
            }
        }
        // Sleep the top-aggro target.
        let sleep_due = {
            let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) else {
                return;
            };
            if s.sleep_timer_ms < diff_ms {
                true
            } else {
                s.sleep_timer_ms -= diff_ms;
                false
            }
        };
        if sleep_due {
            // SelectAttackingTarget(TOPAGGRO, 0), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 1, 0, 0x100) {
                self.do_cast_spell_if_can(guid, FAIRBANKS_SPELL_SLEEP, CastTarget::Unit(target));
            }
            if let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) {
                s.sleep_timer_ms = 30_000;
            }
        }
        // Shield at <=25%, once (sets the flag unconditionally
        // after the cast attempt).
        let shielded = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::HighInquisitorFairbanks(s)) => Some(s.power_word_shield),
                _ => None,
            })
            .unwrap_or(true);
        if !shielded && self.creature_health_percent(guid) <= 25.0 {
            self.do_cast_spell_if_can(
                guid,
                FAIRBANKS_SPELL_POWER_WORD_SHIELD,
                CastTarget::SelfCast,
            );
            if let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) {
                s.power_word_shield = true;
            }
        }
        // Dispel a random target. BUG: the due branch
        // resets `DispelMagic_Timer` while the check and the `else`
        // decrement run against `Dispel_Timer`, so `Dispel_Timer` never
        // ticks down; implemented exactly.
        let dispel_due = {
            let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) else {
                return;
            };
            if s.dispel_timer_ms < diff_ms {
                true
            } else {
                s.dispel_magic_timer_ms -= diff_ms;
                false
            }
        };
        if dispel_due {
            // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                self.do_cast_spell_if_can(
                    guid,
                    FAIRBANKS_SPELL_DISPEL_MAGIC,
                    CastTarget::Unit(target),
                );
            }
            if let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) {
                s.dispel_magic_timer_ms = 30_000;
            }
        }
        // Curse of Blood on the victim.
        let curse_due = {
            let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) else {
                return;
            };
            if s.curse_of_blood_timer_ms < diff_ms {
                true
            } else {
                s.curse_of_blood_timer_ms -= diff_ms;
                false
            }
        };
        if curse_due {
            self.do_cast_spell_if_can(
                guid,
                FAIRBANKS_SPELL_CURSE_OF_BLOOD,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.high_inquisitor_fairbanks_state_mut(guid) {
                s.curse_of_blood_timer_ms = 25_000;
            }
        }
    }

    /// `houndmaster_loksey_reset`.
    pub(super) fn houndmaster_loksey_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.houndmaster_loksey_state_mut(guid) {
            s.bloodlust_timer_ms = 20_000;
        }
    }

    /// `houndmaster_loksey_aggro`.
    pub(super) fn houndmaster_loksey_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(LOKSEY_SAY_AGGRO, guid, None, -1);
        self.do_cast_spell_if_can(
            guid,
            LOKSEY_SPELL_SUMMON_SCARLET_HOUND,
            CastTarget::SelfCast,
        );
    }

    /// `houndmaster_loksey_update`.
    pub(super) fn houndmaster_loksey_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let bloodlust_due = {
            let Some(s) = self.houndmaster_loksey_state_mut(guid) else {
                return;
            };
            if s.bloodlust_timer_ms < diff_ms {
                true
            } else {
                s.bloodlust_timer_ms -= diff_ms;
                false
            }
        };
        if bloodlust_due {
            self.do_cast_spell_if_can(guid, LOKSEY_SPELL_BLOODLUST, CastTarget::SelfCast);
            if let Some(s) = self.houndmaster_loksey_state_mut(guid) {
                s.bloodlust_timer_ms = 20_000;
            }
        }
    }

    /// `interrogator_vishas_reset`.
    pub(super) fn interrogator_vishas_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.interrogator_vishas_state_mut(guid) {
            s.yell30 = false;
            s.yell60 = false;
            s.shadow_word_pain_timer_ms = 5000;
        }
    }

    /// `interrogator_vishas_aggro`.
    pub(super) fn interrogator_vishas_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(VISHAS_SAY_AGGRO, guid, None, -1);
    }

    /// `interrogator_vishas_killed_unit`.
    pub(super) fn interrogator_vishas_killed_unit(
        &mut self,
        guid: ObjectGuid,
        _victim: ObjectGuid,
    ) {
        self.do_script_text(VISHAS_SAY_KILL, guid, None, -1);
    }

    /// `interrogator_vishas_just_died`: Vorrel speaks
    /// his trigger line. `m_pInstance` null-guard ~ missing instance data.
    pub(super) fn interrogator_vishas_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        let Some(vorrel) = self.instance_get_data64(SM_DATA_VORREL) else {
            return;
        };
        // `GetMap->GetUnit` (`interrogator_vishas`, `GetUnit` any-type
        // arm): Vorrel is `SM_NPC_VORREL_SENGUTZ`, so the creature arm is
        // the live one (players never carry his guid) via the S6 typed
        // lookup.
        if self.lookup_creature(vorrel).is_none() {
            return;
        }
        self.do_script_text(VISHAS_SAY_TRIGGER_VORREL, vorrel, None, -1);
    }

    /// `interrogator_vishas_update`.
    pub(super) fn interrogator_vishas_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Health yells, once each.
        let yell60 = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::InterrogatorVishas(s)) => Some(s.yell60),
                _ => None,
            })
            .unwrap_or(true);
        if !yell60 && self.creature_health_percent(guid) <= 60.0 {
            self.do_script_text(VISHAS_SAY_HEALTH1, guid, None, -1);
            if let Some(s) = self.interrogator_vishas_state_mut(guid) {
                s.yell60 = true;
            }
        }
        let yell30 = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::InterrogatorVishas(s)) => Some(s.yell30),
                _ => None,
            })
            .unwrap_or(true);
        if !yell30 && self.creature_health_percent(guid) <= 30.0 {
            self.do_script_text(VISHAS_SAY_HEALTH2, guid, None, -1);
            if let Some(s) = self.interrogator_vishas_state_mut(guid) {
                s.yell30 = true;
            }
        }
        // Shadow Word: Pain on the victim.
        let pain_due = {
            let Some(s) = self.interrogator_vishas_state_mut(guid) else {
                return;
            };
            if s.shadow_word_pain_timer_ms < diff_ms {
                true
            } else {
                s.shadow_word_pain_timer_ms -= diff_ms;
                false
            }
        };
        if pain_due {
            self.do_cast_spell_if_can(
                guid,
                VISHAS_SPELL_SHADOW_WORD_PAIN,
                CastTarget::Unit(victim),
            );
            let next = self.rng.urand(5000, 15_000);
            if let Some(s) = self.interrogator_vishas_state_mut(guid) {
                s.shadow_word_pain_timer_ms = next;
            }
        }
    }
}
