//! Creature AI: proximity aggro, the basic combat
//! loop over the `mangos-threat` manager, white
//! melee with the outcome table, creature spell-list
//! casting, and evade/home. The event runtime (event
//! holders, 500 ms cadence, phases) drives the DB
//! script engine in `scripts.rs`, plus scripted flee.
//!
//! Recorded subset deviations: no assistance calls,
//! no pet/charm handling, proximity aggro uses the
//! faction-reaction hostile bit but spell targeting
//! still uses the player-vs-creature
//! `is_hostile_pair` approximation, static
//! creature flags beyond critter/totem types are not
//! consulted, spell-list target types outside
//! self/victim/random-threat fall back to the victim,
//! ranged-spell kiting and spell-list scripts are not
//! modeled, in-combat mana regen is identity
//! (out-of-combat max/3 regen is implemented), melee
//! facing/leeway is reach-only, dual wield does not
//! exist (base attack only), the player damage fields
//! are the unarmed bases until item-stat projection
//! lands, and threat-area checks are existence+alive
//! only.

use mangos_entities::creature::Creature;
use mangos_entities::unit::UnitVisibility;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::buffer::PacketWriter;
use mangos_protocol::opcode_table::opcode_id as op;
use mangos_protocol::update_field_table::offsets;
use mangos_protocol::world::WorldPacket;
use mangos_scripts_engine::{
    EFLAG_CHECK_RESULT, EFLAG_NOT_CASTING, EFLAG_RANDOM_ACTION, EFLAG_REPEATABLE,
    EVENT_UPDATE_TIME, EventAiEvent, event_type,
};
use mangos_threat::{AddDecision, ThreatHost, ThreatManager};
use mangos_world_data::creature_spells::CreatureSpellEntry;

use mangos_entities::creature::SpawnRng;

use mangos_spells::defines::proc_ex;

use crate::inventory::SLOT_OFF_HAND;
use crate::map::Map;
use crate::motion::{CHASE_MOTION_TYPE, HOME_MOTION_TYPE};
use crate::spells::{CastOptions, CastOutcome, CastTarget};

/// `CREATURE_FLAG_EXTRA_NO_AGGRO`.
const FLAG_EXTRA_NO_AGGRO: u32 = 0x0000_0002;
/// `CREATURE_FLAG_EXTRA_NO_LEASH_EVADE`.
const FLAG_EXTRA_NO_LEASH_EVADE: u32 = 0x0000_0001;
/// `CREATURE_FLAG_EXTRA_ALWAYS_CRUSH` (`CreatureDefines.h:171`).
const FLAG_EXTRA_ALWAYS_CRUSH: u32 = 0x0000_2000;
/// `CREATURE_STATIC_FLAG_2_NO_CRUSHING_BLOWS` (`CreatureDefines.h:139`).
const STATIC_FLAG2_NO_CRUSHING_BLOWS: u32 = 0x0000_0010;
/// `CREATURE_STATIC_FLAG_NO_DEFENSE` (`CreatureDefines.h:113`,
/// JEF-502): victim defense reads zero.
const STATIC_FLAG_NO_DEFENSE: u32 = 0x0000_4000;
/// `CREATURE_TYPE_CRITTER`.
const CREATURE_TYPE_CRITTER: u32 = 8;
/// `CREATURE_TYPE_TOTEM`.
const CREATURE_TYPE_TOTEM: u32 = 11;
/// `CREATURE_ELITE_WORLDBOSS` (`CreatureDefines.h:93`).
const RANK_WORLDBOSS: u32 = 3;
/// `WorldBossLevelDiff` (`World.cpp:725`, default 3).
const WORLD_BOSS_LEVEL_DIFF: u32 = 3;
/// `UNIT_FLAG_IN_COMBAT`.
const UNIT_FLAG_IN_COMBAT: u32 = 0x0008_0000;
/// `UNIT_FLAG_DISARMED` (`UnitDefines.h:562`).
const UNIT_FLAG_DISARMED: u32 = 0x0020_0000;
/// `ITEM_CLASS_WEAPON` (`ItemPrototype.h:139`).
const ITEM_CLASS_WEAPON: u32 = 2;
/// `SPELL_RANGE_IDX_COMBAT` (`SpellDefines.h:205`).
const SPELL_RANGE_IDX_COMBAT: u32 = 2;
/// `CREATURE_Z_ATTACK_RANGE`.
const CREATURE_Z_ATTACK_RANGE: f32 = 3.0;
/// `MAX_LEVEL_DIFF_FOR_AGGRO_RANGE`.
const MAX_LEVEL_DIFF_FOR_AGGRO_RANGE: i32 = 25;
/// `REGEN_TIME_CREATURE_FULL` fallback (regen tick).
const REGEN_TIME_MS: u32 = 1000;
/// Player combat-drop delay after the last damage.
const PLAYER_COMBAT_DROP_MS: u32 = 5000;

// Hit outcome bits.
const HITINFO_AFFECTS_VICTIM: u32 = 0x0000_0002;
/// Off-hand swing marker (`UnitDefines.h:256`,
/// `Unit.cpp:2160` `AttackerStateUpdate`).
const HITINFO_LEFTSWING: u32 = 0x0000_0004;
const HITINFO_MISS: u32 = 0x0000_0010;
const HITINFO_CRITICALHIT: u32 = 0x0000_0080;
const HITINFO_GLANCING: u32 = 0x0000_4000;
const HITINFO_CRUSHING: u32 = 0x0000_8000;
const HITINFO_SWINGNOHITSOUND: u32 = 0x0008_0000;
// VictimState.
const VICTIMSTATE_UNAFFECTED: u32 = 0;
const VICTIMSTATE_NORMAL: u32 = 1;
const VICTIMSTATE_DODGE: u32 = 2;
const VICTIMSTATE_PARRY: u32 = 3;
const VICTIMSTATE_BLOCKS: u32 = 5;
const VICTIMSTATE_EVADES: u32 = 6;
/// `AI_REACTION_HOSTILE`.
const AI_REACTION_HOSTILE: u32 = 2;
/// `CF_*` creature-spell cast flags used by the subset.
const CF_INTERRUPT_PREVIOUS: u16 = 0x001;
const CF_TRIGGERED: u16 = 0x002;
const CF_AURA_NOT_PRESENT: u16 = 0x020;
const CF_ONLY_IN_MELEE: u16 = 0x040;
const CF_NOT_IN_MELEE: u16 = 0x080;
const CF_TARGET_CASTING: u16 = 0x100;
/// `CREATURE_CASTING_DELAY` (spell-list refresh cadence).
const CREATURE_CASTING_DELAY: u32 = 1200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiKind {
    /// Null / passive templates (critters, totems).
    Null,
    /// Basic combat core.
    Basic,
    /// Event AI: the Basic core plus DB event
    /// processing (`ai_name == "EventAI"`).
    EventAi,
}

/// One event's live state (minus the event copy,
/// which sits beside it).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EventHolder {
    pub time_ms: u32,
    pub enabled: bool,
}

/// Per-creature event runtime.
pub(crate) struct EventAiRuntime {
    pub events: Vec<EventAiEvent>,
    pub holders: Vec<EventHolder>,
    pub event_update_ms: u32,
    pub event_diff_ms: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct SpellRuntime {
    entry: CreatureSpellEntry,
    cooldown_ms: u32,
}

/// Per-creature AI runtime.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct CreatureAi {
    pub kind: AiKind,
    pub threat: ThreatManager,
    pub in_combat: bool,
    pub combat_start: Position,
    pub combat_start_ms: u32,
    pub spells: Vec<SpellRuntime>,
    pub casting_delay_ms: u32,
    pub evading: bool,
    pub regen_timer_ms: u32,
    /// Event phase (0..31).
    pub phase: u8,
    pub eventai: Option<EventAiRuntime>,
    /// Melee-attack toggle.
    pub melee_enabled: bool,
    /// Combat-movement toggle (chase on/off).
    pub combat_movement: bool,
    /// Scripted flee expiry (map ms; 0 = not fleeing).
    pub flee_until_ms: u32,
    pub flee_from: ObjectGuid,
    pub flee_next_ms: u32,
    /// Temporary-pacify expiry (map ms, 0 = not pacified):
    /// `Creature::SetTempPacified` (`Creature.h:537-543`,
    /// max-timer semantics) for the Gothik teleport bundle
    /// (S16). Gated in `creature_attack_ready`.
    pub pacified_until_ms: u32,
    /// Leash-extension write half (home-range model):
    /// map-ms until which the leash stays extended.
    /// The 12 s threat-area consumer is unmodeled
    /// (named remainder at the extension call sites).
    pub leash_extended_until_ms: u32,
    /// Invincibility HP threshold.
    pub invincibility_hp: u32,
    /// Evade-check cooldown: throttle for the
    /// out-of-combat-area evade check (home-range
    /// model).
    pub evade_check_cooldown_ms: u32,
    /// React-state script override.
    pub react_override: Option<u8>,
    /// Creature script state (`script_name` binding).
    pub script: Option<crate::content::CreatureScriptAi>,
}

impl CreatureAi {
    pub(crate) fn smite(&self) -> Option<&crate::content::SmiteState> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::MrSmite(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn smite_mut(&mut self) -> Option<&mut crate::content::SmiteState> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::MrSmite(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn herod_mut(&mut self) -> Option<&mut crate::content::HerodAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Herod(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn trainee_mut(&mut self) -> Option<&mut crate::content::ScarletTraineeAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::ScarletTrainee(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn anastari(&self) -> Option<&crate::content::BaronessAnastariAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::BaronessAnastari(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn anastari_mut(&mut self) -> Option<&mut crate::content::BaronessAnastariAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::BaronessAnastari(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn ancient_hound_mut(&mut self) -> Option<&mut crate::content::AncientCoreHoundAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::AncientCoreHound(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `archaedas_minion_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn archaedas_minion_mut(
        &mut self,
    ) -> Option<&mut crate::content::ArchaedasMinionAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::ArchaedasMinion(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn barthilas(&self) -> Option<&crate::content::MagistrateBarthilasAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::MagistrateBarthilas(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn barthilas_mut(&mut self) -> Option<&mut crate::content::MagistrateBarthilasAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::MagistrateBarthilas(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `blackhand_veteran_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn blackhand_veteran_mut(
        &mut self,
    ) -> Option<&mut crate::content::BlackhandVeteranAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::BlackhandVeteran(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `commander_felstrom_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn commander_felstrom_mut(
        &mut self,
    ) -> Option<&mut crate::content::CommanderFelstromAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::CommanderFelstrom(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn core_hound_mut(&mut self) -> Option<&mut crate::content::CoreHoundAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::CoreHound(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn core_rager_mut(&mut self) -> Option<&mut crate::content::CoreRagerAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::CoreRager(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn cristal(&self) -> Option<&crate::content::CristalZigguratAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::CristalZiggurat(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn cristal_mut(&mut self) -> Option<&mut crate::content::CristalZigguratAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::CristalZiggurat(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `dark_touched_warrior_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn dark_touched_warrior_mut(
        &mut self,
    ) -> Option<&mut crate::content::DarkTouchedWarriorAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::DarkTouchedWarrior(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn dathrohan(&self) -> Option<&crate::content::DathrohanBalnazzarAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::DathrohanBalnazzar(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn dathrohan_mut(&mut self) -> Option<&mut crate::content::DathrohanBalnazzarAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::DathrohanBalnazzar(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `death_talon_captain_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn death_talon_captain_mut(
        &mut self,
    ) -> Option<&mut crate::content::DeathTalonCaptainAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::DeathTalonCaptain(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `death_talon_seether_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn death_talon_seether_mut(
        &mut self,
    ) -> Option<&mut crate::content::DeathTalonSeetherAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::DeathTalonSeether(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `emperor_thaurissan_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn emperor_thaurissan_mut(
        &mut self,
    ) -> Option<&mut crate::content::EmperorThaurissanAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::EmperorThaurissan(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `eris_peasant_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn eris_peasant_mut(
        &mut self,
    ) -> Option<&mut crate::content::ErisHavenfirePeasantAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::ErisHavenfirePeasant(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn firelord_mut(&mut self) -> Option<&mut crate::content::FirelordAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Firelord(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn firesworn_mut(&mut self) -> Option<&mut crate::content::FireswornAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Firesworn(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn firewalker_mut(&mut self) -> Option<&mut crate::content::FirewalkerAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Firewalker(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn garr_mut(&mut self) -> Option<&mut crate::content::GarrAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Garr(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn geddon_mut(&mut self) -> Option<&mut crate::content::BaronGeddonAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::BaronGeddon(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn gehennas_mut(&mut self) -> Option<&mut crate::content::GehennasAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Gehennas(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `general_angerforge_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn general_angerforge_mut(
        &mut self,
    ) -> Option<&mut crate::content::GeneralAngerforgeAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::GeneralAngerforge(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `gerstahn_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn gerstahn_mut(
        &mut self,
    ) -> Option<&mut crate::content::HighInterrogatorGerstahnAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::HighInterrogatorGerstahn(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `golem_lord_argelmach_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn golem_lord_argelmach_mut(
        &mut self,
    ) -> Option<&mut crate::content::GolemLordArgelmachAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::GolemLordArgelmach(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn golemagg_mut(&mut self) -> Option<&mut crate::content::GolemaggAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Golemagg(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `gorosh_the_dervish_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn gorosh_the_dervish_mut(
        &mut self,
    ) -> Option<&mut crate::content::GoroshTheDervishAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::GoroshTheDervish(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn guardsman(&self) -> Option<&crate::content::CrimsonGuardsmanAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::CrimsonGuardsman(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn guardsman_mut(&mut self) -> Option<&mut crate::content::CrimsonGuardsmanAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::CrimsonGuardsman(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `high_inquisitor_fairbanks_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn high_inquisitor_fairbanks(
        &self,
    ) -> Option<&crate::content::HighInquisitorFairbanksAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::HighInquisitorFairbanks(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `high_inquisitor_fairbanks_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn high_inquisitor_fairbanks_mut(
        &mut self,
    ) -> Option<&mut crate::content::HighInquisitorFairbanksAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::HighInquisitorFairbanks(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `houndmaster_loksey_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn houndmaster_loksey_mut(
        &mut self,
    ) -> Option<&mut crate::content::HoundmasterLokseyAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::HoundmasterLoksey(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `interrogator_vishas_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn interrogator_vishas_mut(
        &mut self,
    ) -> Option<&mut crate::content::InterrogatorVishasAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::InterrogatorVishas(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `jandice_illusion_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn jandice_illusion_mut(
        &mut self,
    ) -> Option<&mut crate::content::JandiceIllusionAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::JandiceIllusion(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `kt_shadow_fissure_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn kt_shadow_fissure_mut(
        &mut self,
    ) -> Option<&mut crate::content::KtShadowFissureAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::KtShadowFissure(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn lava_surger_mut(&mut self) -> Option<&mut crate::content::LavaSurgerAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::LavaSurger(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn lucifron_mut(&mut self) -> Option<&mut crate::content::LucifronAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Lucifron(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn majordomo_mut(&mut self) -> Option<&mut crate::content::MajordomoAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Majordomo(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn maleki(&self) -> Option<&crate::content::MalekiThePallidAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::MalekiThePallid(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn maleki_mut(&mut self) -> Option<&mut crate::content::MalekiThePallidAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::MalekiThePallid(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `malgen_longspear_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn malgen_longspear_mut(
        &mut self,
    ) -> Option<&mut crate::content::MalgenLongspearAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::MalgenLongspear(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `mistress_nagmara_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn mistress_nagmara_mut(
        &mut self,
    ) -> Option<&mut crate::content::MistressNagmaraAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::MistressNagmara(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `moira_bronzebeard_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn moira_bronzebeard_mut(
        &mut self,
    ) -> Option<&mut crate::content::MoiraBronzebeardAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::MoiraBronzebeard(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `naxx_plague_slime_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn naxx_plague_slime_mut(
        &mut self,
    ) -> Option<&mut crate::content::NaxxPlagueSlimeAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::NaxxPlagueSlime(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn nerubenkan(&self) -> Option<&crate::content::NerubenkanAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::Nerubenkan(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn nerubenkan_mut(&mut self) -> Option<&mut crate::content::NerubenkanAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Nerubenkan(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `overlord_wyrmthalak_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn overlord_wyrmthalak_mut(
        &mut self,
    ) -> Option<&mut crate::content::OverlordWyrmthalakAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::OverlordWyrmthalak(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `plugger_spazzring_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn plugger_spazzring_mut(
        &mut self,
    ) -> Option<&mut crate::content::PluggerSpazzringAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::PluggerSpazzring(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn postmaster(&self) -> Option<&crate::content::PostmasterMalownAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::PostmasterMalown(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn postmaster_mut(&mut self) -> Option<&mut crate::content::PostmasterMalownAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::PostmasterMalown(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn ragnaros_mut(&mut self) -> Option<&mut crate::content::RagnarosAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Ragnaros(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn ramstein(&self) -> Option<&crate::content::RamsteinTheGorgerAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::RamsteinTheGorger(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn ramstein_mut(&mut self) -> Option<&mut crate::content::RamsteinTheGorgerAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::RamsteinTheGorger(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn rat(&self) -> Option<&crate::content::RatPestifereAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::RatPestifere(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn rat_mut(&mut self) -> Option<&mut crate::content::RatPestifereAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::RatPestifere(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn restless_soul(&self) -> Option<&crate::content::RestlessSoulAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::RestlessSoul(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn restless_soul_mut(&mut self) -> Option<&mut crate::content::RestlessSoulAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::RestlessSoul(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `sapphiron_blizzard_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn sapphiron_blizzard_mut(
        &mut self,
    ) -> Option<&mut crate::content::SapphironBlizzardAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::SapphironBlizzard(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn shazzrah_mut(&mut self) -> Option<&mut crate::content::ShazzrahAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Shazzrah(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn silver_hand(&self) -> Option<&crate::content::SilverHandBossesAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::SilverHandBosses(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn silver_hand_mut(&mut self) -> Option<&mut crate::content::SilverHandBossesAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::SilverHandBosses(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `snokh_blackspine_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn snokh_blackspine_mut(
        &mut self,
    ) -> Option<&mut crate::content::SnokhBlackspineAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::SnokhBlackspine(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn spectral(&self) -> Option<&crate::content::SpectralGhostlyCitizenAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::SpectralGhostlyCitizen(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn spectral_mut(&mut self) -> Option<&mut crate::content::SpectralGhostlyCitizenAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::SpectralGhostlyCitizen(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `spirit_of_naxxramas_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn spirit_of_naxxramas_mut(
        &mut self,
    ) -> Option<&mut crate::content::SpiritOfNaxxramasAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::SpiritOfNaxxramas(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn sulfuron_mut(&mut self) -> Option<&mut crate::content::SulfuronAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::Sulfuron(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn timmy(&self) -> Option<&crate::content::TimmyTheCruelAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::TimmyTheCruel(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn timmy_mut(&mut self) -> Option<&mut crate::content::TimmyTheCruelAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::TimmyTheCruel(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `twilight_corrupter_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn twilight_corrupter_mut(
        &mut self,
    ) -> Option<&mut crate::content::TwilightCorrupterAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::TwilightCorrupter(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `watcher_blomberg_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn watcher_blomberg_mut(
        &mut self,
    ) -> Option<&mut crate::content::WatcherBlombergAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::WatcherBlomberg(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: uniform-shape spare; hooks dispatch via
    // Map-side `watchman_doomgrip_state_mut`; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    pub(crate) fn watchman_doomgrip_mut(
        &mut self,
    ) -> Option<&mut crate::content::WatchmanDoomgripAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::WatchmanDoomgrip(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn willey(&self) -> Option<&crate::content::CannonMasterWilleyAi> {
        match &self.script {
            Some(crate::content::CreatureScriptAi::CannonMasterWilley(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn willey_mut(&mut self) -> Option<&mut crate::content::CannonMasterWilleyAi> {
        match &mut self.script {
            Some(crate::content::CreatureScriptAi::CannonMasterWilley(s)) => Some(s),
            _ => None,
        }
    }

    // NO-DISPATCHER-YET (S19f: spare constructor; attach sites build the
    // struct inline and insert it; JEF-290 cleanup candidate).
    #[allow(dead_code)]
    fn new(kind: AiKind, owner: ObjectGuid, spells: Vec<SpellRuntime>) -> Self {
        Self {
            kind,
            threat: ThreatManager::new(owner),
            in_combat: false,
            combat_start: Position::default(),
            combat_start_ms: 0,
            spells,
            casting_delay_ms: 0,
            evading: false,
            regen_timer_ms: REGEN_TIME_MS,
            phase: 0,
            eventai: None,
            melee_enabled: true,
            combat_movement: true,
            flee_until_ms: 0,
            flee_from: ObjectGuid::EMPTY,
            flee_next_ms: 0,
            pacified_until_ms: 0,
            leash_extended_until_ms: 0,
            invincibility_hp: 0,
            evade_check_cooldown_ms: 2500,
            react_override: None,
            script: None,
        }
    }
}

/// Read-only threat queries over the map.
pub(crate) struct MapThreatHost<'a> {
    pub(crate) map: &'a Map,
}

impl ThreatHost for MapThreatHost<'_> {
    fn spellmod_threat(&self, _hated: ObjectGuid, _spell_id: u32, threat: f32) -> f32 {
        threat
    }

    fn crit_threat_multiplier(&self, hated: ObjectGuid, school_mask: u32) -> f32 {
        // `ThreatCalcHelper::CalcThreat`
        // (`ThreatManager.cpp:35`): crit-only
        // `MOD_CRITICAL_THREAT` multiplier by school
        // mask (1.0 without the aura — the product
        // helper starts at 1.0).
        #[allow(clippy::cast_possible_wrap)]
        let mask = school_mask as i32;
        self.map.total_aura_multiplier(
            hated,
            mangos_spells::defines::aura::MOD_CRITICAL_THREAT,
            Some(mask),
        )
    }

    fn apply_total_threat_modifier(&self, hated: ObjectGuid, threat: f32, school_mask: u32) -> f32 {
        // `Unit::ApplyTotalThreatModifier`
        // (`Unit.cpp:7515`): per-school `MOD_THREAT`
        // product; 1.0 without the aura, without a
        // school, or off-player.
        threat * self.map.total_threat_modifier(hated, school_mask)
    }

    fn add_gate(&self, _owner: ObjectGuid, victim: ObjectGuid, _is_assist: bool) -> AddDecision {
        if self.map.unit_is_alive(victim) {
            AddDecision::Allow
        } else {
            AddDecision::Reject
        }
    }

    fn direct_gate(&self, _owner: ObjectGuid, victim: ObjectGuid) -> bool {
        self.map.unit_position(victim).is_some()
    }

    fn is_gamemaster_player(&self, _victim: ObjectGuid) -> bool {
        false
    }

    fn refresh_online(&self, _owner: ObjectGuid, victim: ObjectGuid) -> bool {
        self.map.unit_position(victim).is_some()
    }

    fn pet_owner_to_register(&self, _owner: ObjectGuid, _victim: ObjectGuid) -> Option<ObjectGuid> {
        None
    }

    fn out_of_threat_area(&self, _attacker: ObjectGuid, target: ObjectGuid) -> bool {
        !self.map.unit_is_alive(target)
    }

    fn valid_attack_target(&self, attacker: ObjectGuid, target: ObjectGuid) -> bool {
        self.map.unit_is_alive(target)
            && self.map.unit_is_alive(attacker)
            && attacker.is_player() != target.is_player()
    }

    fn low_priority_target(&self, _attacker: ObjectGuid, _target: ObjectGuid) -> bool {
        false
    }

    fn can_reach_with_melee(&self, attacker: ObjectGuid, target: ObjectGuid) -> bool {
        self.map.can_reach_melee(attacker, target)
    }

    fn faction_id(&self, unit: ObjectGuid) -> u32 {
        self.map
            .unit_value_u32(unit, offsets::UNIT_FIELD_FACTIONTEMPLATE)
    }
}

/// One live threat-table row for the WNL VG feed (design §7.2):
/// plain data drawn from the real `mangos-threat` manager, no
/// threat-crate types cross the crate boundary.
#[derive(Clone, Debug)]
pub struct VgThreatRow {
    /// Threatened unit.
    pub target: ObjectGuid,
    /// Display name (player, pet, or NPC name as the map knows it).
    pub name: String,
    /// Live server-side threat value.
    pub threat: f32,
    /// The creature reaches this row's unit with a melee swing
    /// (the 110% arm of the manager's switch rule).
    pub in_melee: bool,
}

/// Live VG snapshot for one creature (design §7.2). Read-only: the
/// service never sorts or dirties the manager through it.
#[derive(Clone, Debug)]
pub struct VgThreatSnapshot {
    /// The threatened creature.
    pub creature: ObjectGuid,
    /// Creature display name (template name).
    pub creature_name: String,
    /// The creature's current victim, if any.
    pub victim: Option<ObjectGuid>,
    /// Creature AI in-combat flag.
    pub in_combat: bool,
    /// Online threat list in current order.
    pub entries: Vec<VgThreatRow>,
}

impl Map {
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn unit_is_alive(&self, guid: ObjectGuid) -> bool {
        if let Some(entry) = self.players.get(&guid) {
            return entry.player.unit.is_alive();
        }
        self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive())
    }

    /// Has a `BasicAI` combat core (Basic or `EventAI`).
    // NO-DISPATCHER-YET (S19f: classifier with no caller; kind is assigned
    // inline at attach (`scripts.rs` Null/EventAi arms); JEF-290 route: wire
    // into attach or delete).
    #[allow(dead_code)]
    pub(crate) fn ai_kind_is_basic(creature: &Creature) -> bool {
        Self::ai_kind_for(creature) != AiKind::Null
    }

    // NO-DISPATCHER-YET (S19f: classifier with no caller; see
    // `ai_kind_is_basic` above; JEF-290 route: wire into attach or delete).
    #[allow(dead_code)]
    fn ai_kind_for(creature: &Creature) -> AiKind {
        let info = &creature.info;
        if info.ai_name == "NullAI"
            || info.ai_name == "TotemAI"
            || info.creature_type == CREATURE_TYPE_CRITTER
            || info.creature_type == CREATURE_TYPE_TOTEM
        {
            return AiKind::Null;
        }
        if info.ai_name == "EventAI" {
            return AiKind::EventAi;
        }
        AiKind::Basic
    }

    /// `ReactStates` subset: 0 passive, 1 defensive,
    /// 2 aggressive (from the ctor/`UpdateEntry` arms
    /// reachable with loaded template data).
    // NO-DISPATCHER-YET (S19f: classifier with no caller; no react-state
    // init at spawn; JEF-290 route: wire into attach or delete).
    #[allow(dead_code)]
    fn react_state_for(creature: &Creature) -> u8 {
        let info = &creature.info;
        if info.creature_type == CREATURE_TYPE_TOTEM {
            return 0;
        }
        if info.flags_extra & FLAG_EXTRA_NO_AGGRO != 0 || info.civilian {
            return 1;
        }
        2
    }

    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn ensure_ai(&mut self, guid: ObjectGuid) {
        if self.ai.contains_key(&guid) {
            return;
        }
        let Some(creature) = self.creatures.get(&guid) else {
            return;
        };
        let kind = Self::ai_kind_for(creature);
        let list_id = creature.info.spell_list_id;
        let entry = creature.info.entry;
        let script_name = creature.info.script_name.clone();
        let spells = self.build_spell_runtime(list_id);
        let mut ai = CreatureAi::new(kind, guid, spells);
        if kind == AiKind::EventAi {
            let events = self
                .stores
                .scripts
                .eventai_events
                .get(&entry)
                .cloned()
                .unwrap_or_default();
            let holders = events
                .iter()
                .map(|_| EventHolder {
                    time_ms: 0,
                    enabled: true,
                })
                .collect();
            ai.eventai = Some(EventAiRuntime {
                events,
                holders,
                event_update_ms: EVENT_UPDATE_TIME,
                event_diff_ms: 0,
            });
        }
        ai.script =
            crate::content::CreatureScriptAi::for_script_gated(&script_name, self.map_id, entry);
        let has_script = ai.script.is_some();
        self.ai.insert(guid, ai);
        if kind == AiKind::EventAi {
            self.eventai_reset(guid);
        }
        if has_script {
            self.creature_script_reset(guid);
        }
    }

    /// Attacking-target selection (no-spell arm) over
    /// the online threat list.
    /// `target`: RANDOM 0, TOPAGGRO 1, BOTTOMAGGRO 2,
    /// NEAREST 3, FARTHEST 4;
    /// `flags`: select-flags bitset.
    /// FARTHEST uses center distance (combat distance
    /// unmodeled).
    pub(crate) fn select_attacking_target(
        &mut self,
        guid: ObjectGuid,
        target: u32,
        position: usize,
        flags: u32,
    ) -> Option<ObjectGuid> {
        self.select_attacking_target_for_spell(guid, target, position, None, flags)
    }

    /// Attacking-target selection, spell arm: same
    /// modes as the no-spell arm, plus the spell
    /// range gate in the requirement check.
    pub(crate) fn select_attacking_target_for_spell(
        &mut self,
        guid: ObjectGuid,
        target: u32,
        position: usize,
        spell_id: Option<u32>,
        flags: u32,
    ) -> Option<ObjectGuid> {
        let list: Vec<ObjectGuid> = self
            .ai
            .get(&guid)?
            .threat
            .threat_list()
            .iter()
            .map(mangos_threat::HostileRef::target)
            .collect();
        if position >= list.len() || list.is_empty() {
            return None;
        }
        let mut suit: Vec<bool> = Vec::with_capacity(list.len());
        for &t in &list {
            suit.push(self.meets_select_requirement(guid, t, flags, spell_id));
        }
        let suitable = |t: ObjectGuid| list.iter().position(|&x| x == t).is_some_and(|i| suit[i]);
        match target {
            0 => {
                let pool: Vec<ObjectGuid> = list[position..]
                    .iter()
                    .copied()
                    .filter(|&t| suitable(t))
                    .collect();
                if pool.is_empty() {
                    return None;
                }
                let hi = u32::try_from(pool.len() - 1).unwrap_or(0);
                let idx = self.rng.urand(0, hi) as usize;
                pool.get(idx).copied()
            }
            1 => list[position..].iter().copied().find(|&t| suitable(t)),
            2 => list[..list.len().saturating_sub(position)]
                .iter()
                .rev()
                .copied()
                .find(|&t| suitable(t)),
            3 | 4 => {
                let me = self.unit_position(guid)?;
                let mut best: Option<(ObjectGuid, f32)> = None;
                for &t in &list[position..] {
                    if !suitable(t) {
                        continue;
                    }
                    let Some(p) = self.unit_position(t) else {
                        continue;
                    };
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    let dz = p.z - me.z;
                    let d = dx * dx + dy * dy + dz * dz;
                    let better = match best {
                        None => true,
                        Some((_, bd)) => {
                            if target == 3 {
                                d < bd
                            } else {
                                d > bd
                            }
                        }
                    };
                    if better {
                        best = Some((t, d));
                    }
                }
                best.map(|(t, _)| t)
            }
            _ => None,
        }
    }

    /// Threat reset: zero every nonzero online threat
    /// entry via `modifyThreatPercent(-100)`. The
    /// `-100` arm keeps the reference at zero threat
    /// (only `< -100` removes), so the entries
    /// survive, the current victim is untouched, and
    /// a guid with no AI entry is a silent no-op
    /// (empty-list early return).
    pub(crate) fn do_reset_threat(&mut self, guid: ObjectGuid) {
        let Some(mut ai) = self.ai.remove(&guid) else {
            return;
        };
        {
            let targets: Vec<ObjectGuid> = ai
                .threat
                .threat_list()
                .iter()
                .filter(|r| r.threat() != 0.0)
                .map(mangos_threat::HostileRef::target)
                .collect();
            let host = MapThreatHost { map: self };
            for target in targets {
                ai.threat.modify_threat_percent(&host, target, -100);
            }
        }
        self.ai.insert(guid, ai);
    }

    /// Temporary pacify (`Creature::SetTempPacified`,
    /// `Creature.cpp`, S16): max-timer semantics — a shorter
    /// timer never shortens a longer one (`Creature.h:538-542`).
    /// Backs the Gothik teleport bundle
    /// (`boss_gothik.cpp:431-524`); gated in
    /// `creature_attack_ready` alongside the stun/feign gates.
    pub(crate) fn set_temp_pacified(&mut self, guid: ObjectGuid, ms: u32) {
        let until = self.now_ms.saturating_add(ms);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.pacified_until_ms = ai.pacified_until_ms.max(until);
        }
    }

    /// Whether the temporary-pacify timer still holds.
    pub(crate) fn is_temp_pacified(&self, guid: ObjectGuid) -> bool {
        self.ai
            .get(&guid)
            .is_some_and(|ai| ai.pacified_until_ms > self.now_ms)
    }

    /// Random-hostile script shorthand (default flags
    /// exclude totems).
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn select_random_hostile(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        self.select_attacking_target(guid, 0, 0, 0x100)
    }

    /// Select-attacking requirement: all flag arms,
    /// then the always-applied dead/mask/friendly
    /// gates, then the spell-range gate when
    /// `spell_id` is set.
    fn meets_select_requirement(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        flags: u32,
        spell_id: Option<u32>,
    ) -> bool {
        const SELECT_FLAG_IN_LOS: u32 = 0x001;
        const SELECT_FLAG_PLAYER: u32 = 0x002;
        const SELECT_FLAG_POWER_MANA: u32 = 0x004;
        const SELECT_FLAG_POWER_RAGE: u32 = 0x008;
        const SELECT_FLAG_POWER_ENERGY: u32 = 0x010;
        const SELECT_FLAG_IN_MELEE_RANGE: u32 = 0x040;
        const SELECT_FLAG_NOT_IN_MELEE_RANGE: u32 = 0x080;
        const SELECT_FLAG_NO_TOTEM: u32 = 0x100;
        const SELECT_FLAG_PLAYER_NOT_GM: u32 = 0x200;
        const SELECT_FLAG_PET: u32 = 0x400;
        const SELECT_FLAG_NOT_PLAYER: u32 = 0x800;
        const SELECT_FLAG_POWER_NOT_MANA: u32 = 0x1000;
        // Untargetable mask bits (spawning, taxi,
        // not-attackable, not-selectable).
        const MASK: u32 = 0x0000_0002 | 0x0000_0080 | 0x0001_0000 | 0x0010_0000 | 0x0200_0000;
        // Power types: mana 0, rage 1, energy 3.
        let power = self
            .unit_base(target)
            .map_or(255, mangos_entities::unit::UnitBase::power_type);
        if flags & SELECT_FLAG_PLAYER != 0 && !target.is_player() {
            return false;
        }
        if flags & SELECT_FLAG_NO_TOTEM != 0
            && self
                .creatures
                .get(&target)
                .is_some_and(|c| c.info.creature_type == CREATURE_TYPE_TOTEM)
        {
            return false;
        }
        if flags & SELECT_FLAG_POWER_MANA != 0 && power != 0 {
            return false;
        }
        if flags & SELECT_FLAG_POWER_NOT_MANA != 0 && power == 0 {
            return false;
        }
        if flags & SELECT_FLAG_POWER_RAGE != 0 && power != 1 {
            return false;
        }
        if flags & SELECT_FLAG_POWER_ENERGY != 0 && power != 3 {
            return false;
        }
        if flags & SELECT_FLAG_IN_MELEE_RANGE != 0 && !self.can_reach_melee(guid, target) {
            return false;
        }
        if flags & SELECT_FLAG_NOT_IN_MELEE_RANGE != 0 && self.can_reach_melee(guid, target) {
            return false;
        }
        if flags & SELECT_FLAG_IN_LOS != 0 {
            let (Some(a), Some(b)) = (self.unit_position(guid), self.unit_position(target)) else {
                return false;
            };
            if !self.heights.vmaps().is_in_line_of_sight(
                a.x,
                a.y,
                a.z + 2.0,
                b.x,
                b.y,
                b.z + 2.0,
                false,
            ) {
                return false;
            }
        }
        // Rejects non-players AND game masters here;
        // the GM bit rides on `player_is_game_master`.
        if flags & SELECT_FLAG_PLAYER_NOT_GM != 0
            && (!target.is_player() || self.player_is_game_master(target))
        {
            return false;
        }
        if flags & SELECT_FLAG_PET != 0 && !self.is_pet(target) {
            return false;
        }
        if flags & SELECT_FLAG_NOT_PLAYER != 0 && target.is_player() {
            return false;
        }
        if !self.unit_is_alive(target) {
            return false;
        }
        let unit_flags = self.unit_value_u32(target, offsets::UNIT_FIELD_FLAGS);
        if unit_flags & MASK != 0 {
            return false;
        }
        // Friendly check: always applied, outside the
        // select-flags block.
        if self.is_friendly_to(guid, target) {
            return false;
        }
        // Spell range gate.
        if let Some(spell) = spell_id
            && !self.spell_target_in_range(guid, target, spell)
        {
            return false;
        }
        true
    }

    /// Which side a unit fights on for the friendly gate below:
    /// players (and their pets) vs everything else. No
    /// faction/reaction system exists yet, so pet ownership is
    /// the only modeled cross-kind hostility: a player-owned
    /// pet shares its owner's side.
    fn combat_side(&self, guid: ObjectGuid) -> bool {
        if guid.is_player() {
            return true;
        }
        if self.is_pet(guid)
            && self
                .pet_owner(guid)
                .is_some_and(mangos_guid::ObjectGuid::is_player)
        {
            return true;
        }
        false
    }

    /// Friendly check for the selector: same-side
    /// pairs are friendly. Creature-vs-creature threat
    /// members that are genuinely hostile (unmodeled
    /// without faction templates) read as friendly
    /// here; totems at unflagged sites are the known
    /// case and totem selection is never correct
    /// behavior.
    fn is_friendly_to(&self, source: ObjectGuid, target: ObjectGuid) -> bool {
        self.combat_side(source) == self.combat_side(target)
    }

    /// Target-in-range selection pre-check: ANYWHERE
    /// (idx 13) always passes, COMBAT (idx 2) is the
    /// melee-spell arm (strict 2D, speed-gated),
    /// `SELF_ONLY` (idx 1) needs the caster itself
    /// (radius/trigger recursion unmodeled);
    /// otherwise 3D center distance must sit in
    /// `[min, max)`, else fail open to cast checks.
    fn spell_target_in_range(&self, source: ObjectGuid, target: ObjectGuid, spell_id: u32) -> bool {
        const RANGE_IDX_SELF_ONLY: u32 = 1;
        const RANGE_IDX_COMBAT: u32 = 2;
        const RANGE_IDX_ANYWHERE: u32 = 13;
        let Some(spell) = self.stores.spells.get(spell_id) else {
            return true;
        };
        match spell.range_index {
            RANGE_IDX_ANYWHERE => return true,
            RANGE_IDX_COMBAT => return self.can_reach_melee_spell(source, target),
            RANGE_IDX_SELF_ONLY => return source == target,
            _ => {}
        }
        let Some(range) = self.stores.spells.tables.ranges.get(&spell.range_index) else {
            return true;
        };
        let (Some(a), Some(b)) = (self.unit_position(source), self.unit_position(target)) else {
            return false;
        };
        let dx = a.x - b.x;
        let dy = a.y - b.y;
        let dz = a.z - b.z;
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        dist < range.max && dist >= range.min
    }

    /// Hostile-target selection over the threat
    /// manager (shared by the generic loop and script
    /// AIs).
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn get_hostile_target(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        // ARM D: taunt-first head (`Unit.cpp:7666`) before the threat
        // list, with no table gate — a winning taunter returns without
        // touching the manager (the oracle taunt path never calls
        // `getHostileTarget`, so no current-victim write lands here).
        if let Some(taunter) = self.select_taunt_target(guid) {
            return Some(taunter);
        }
        let mut ai = self.ai.remove(&guid)?;
        let selected = {
            let host = MapThreatHost { map: self };
            ai.threat.get_hostile_target(&host)
        };
        self.ai.insert(guid, ai);
        selected
    }

    /// Build the runtime rows of one creature spell
    /// list (initial delays rolled).
    #[allow(dead_code)] // generated accessor; lane uses direct match
    /// Build the runtime rows of one creature spell
    /// list (initial delays rolled).
    pub(crate) fn build_spell_runtime(&mut self, list_id: u32) -> Vec<SpellRuntime> {
        let mut spells: Vec<SpellRuntime> = Vec::new();
        if let Some(list) = self.stores.creature_spells.get(&list_id).cloned() {
            for entry in list {
                let cooldown_ms = if entry.delay_initial_max >= entry.delay_initial_min
                    && entry.delay_initial_max > 0
                {
                    self.rng
                        .urand(entry.delay_initial_min, entry.delay_initial_max)
                } else {
                    entry.delay_initial_min
                };
                spells.push(SpellRuntime { entry, cooldown_ms });
            }
        }
        spells
    }

    pub(crate) fn set_creature_spells_list(&mut self, guid: ObjectGuid, list_id: u32) {
        self.ensure_ai(guid);
        let spells = self.build_spell_runtime(list_id);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.spells = spells;
        }
    }

    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn set_in_combat_flag(&mut self, guid: ObjectGuid, on: bool) {
        if let Some(u) = self.unit_base_mut(guid) {
            let flags = u.values().get_u32(offsets::UNIT_FIELD_FLAGS);
            let next = if on {
                flags | UNIT_FLAG_IN_COMBAT
            } else {
                flags & !UNIT_FLAG_IN_COMBAT
            };
            u.values().set_u32(offsets::UNIT_FIELD_FLAGS, next);
        }
    }

    /// `Creature::GetAttackDistance` (detection range
    /// replaces the formula when set; stealth not
    /// modeled; no combat-reach term — the oracle
    /// `Creature.cpp:2063-2110` has none).
    pub(crate) fn attack_distance(&self, creature: ObjectGuid, target: ObjectGuid) -> f32 {
        let Some(c) = self.creatures.get(&creature) else {
            return 0.0;
        };
        #[allow(clippy::cast_possible_wrap)]
        let target_level = self.unit_level(target) as i32;
        #[allow(clippy::cast_possible_wrap)]
        let my_level = self.unit_level(creature) as i32;
        let level_diff = (target_level - my_level).clamp(
            -MAX_LEVEL_DIFF_FOR_AGGRO_RANGE,
            MAX_LEVEL_DIFF_FOR_AGGRO_RANGE,
        );
        #[allow(clippy::cast_precision_loss)]
        let distance = if c.info.detection_range > 0.0 {
            c.info.detection_range
        } else {
            25.0 - level_diff as f32
        };
        distance
    }

    fn can_initiate_attack(&self, creature: ObjectGuid, target: ObjectGuid) -> bool {
        if self.is_pet(creature) {
            return false; // pets engage via PetAI only
        }
        let Some(c) = self.creatures.get(&creature) else {
            return false;
        };
        if !c.unit.is_alive() || self.react_state_of(creature) != 2 {
            return false;
        }
        if !self.unit_is_alive(target) || !target.is_player() {
            return false;
        }
        // Proximity aggro only against reaction-hostile
        // players; friendly/neutral NPCs (town guards,
        // quest givers) never initiate. The extra guard
        // arms (attacking a friendly, hostile-to-players)
        // are not modeled here.
        // Recorded deviation S19g: proximity aggro without the extra
        // guard line-of-sight arms; visibility-notifier + Z + range gates
        // above are the supported behavior, no guard-LOS seam exists here.
        if !self.creature_hostile_to_player(creature, target) {
            return false;
        }
        // Aggro rides visibility notifiers: no aggro
        // before the creature is in the player's view.
        if !self
            .visible_to(target)
            .is_some_and(|v| v.contains(&creature))
        {
            return false;
        }
        let (Some(cp), Some(tp)) = (self.unit_position(creature), self.unit_position(target))
        else {
            return false;
        };
        if (cp.z - tp.z).abs() > CREATURE_Z_ATTACK_RANGE {
            return false;
        }
        self.within_dist(creature, target, self.attack_distance(creature, target))
    }

    /// Proximity aggro scan (`MoveInLineOfSight`):
    /// engage the first attackable visible player.
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn try_proximity_aggro(&mut self, guid: ObjectGuid) {
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            if self.can_initiate_attack(guid, player) {
                self.enter_combat(guid, player);
                break;
            }
        }
    }

    pub(crate) fn react_state_of(&self, guid: ObjectGuid) -> u8 {
        if let Some(state) = self.ai.get(&guid).and_then(|ai| ai.react_override) {
            return state;
        }
        self.creatures.get(&guid).map_or(0, Self::react_state_for)
    }

    /// React-state write (home-range model): mirrored
    /// onto the creature's stored state and the AI
    /// `react_override` (exactly the two writes of the
    /// generic-script set-react-state arm; creatures
    /// without an AI entry keep template reads, same
    /// as the arm).
    pub(crate) fn unit_set_react_state(&mut self, guid: ObjectGuid, state: u8) {
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.react_state = state;
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.react_override = Some(state);
        }
    }

    /// Combat entry (proximity/damage entry into
    /// combat).
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn enter_combat(&mut self, creature: ObjectGuid, target: ObjectGuid) {
        self.ensure_ai(creature);
        let position = self.unit_position(creature).unwrap_or_default();
        let now = self.now_ms;
        let fresh = self.ai.get(&creature).is_some_and(|ai| !ai.in_combat);
        if let Some(ai) = self.ai.get_mut(&creature) {
            if fresh {
                ai.in_combat = true;
                ai.evading = false;
                ai.combat_start = position;
                ai.combat_start_ms = now;
            }
        }
        self.add_threat(creature, target, 0.0);
        self.set_in_combat_flag(creature, true);
        self.set_in_combat_flag(target, true);
        if let Some(u) = self.unit_base_mut(target) {
            u.last_combat_ms = now;
        }
        if fresh {
            // Escort combat-start record.
            self.escort_on_enter_combat(creature);
            self.instance_on_creature_enter_combat(creature);
            self.eventai_enter_combat(creature, target);
            self.creature_script_aggro(creature, target);
            // SMSG_AI_REACTION (raw guid + reaction).
            let mut payload = PacketWriter::new();
            payload.write_u64_le(creature.raw());
            payload.write_u32_le(AI_REACTION_HOSTILE);
            let packet = WorldPacket::with_body(op::SMSG_AI_REACTION, payload.into_vec());
            self.broadcast_movement(creature, &packet);
        }
        self.attack_start(creature, target);
    }

    /// Zone combat-start, reduced: instance maps only,
    /// every living player on the map enters combat
    /// with the creature, closest first (initial
    /// attack-start pulse). Not modeled: the
    /// combat-with-zone leash state, pet
    /// enter-combat-with-target, and the full
    /// valid-attack-target flag/faction screen (alive
    /// only).
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn set_in_combat_with_zone(&mut self, creature: ObjectGuid) {
        if self.instance_id == 0 || !self.unit_is_alive(creature) {
            return;
        }
        let center = self.unit_position(creature).unwrap_or_default();
        let mut players: Vec<(f32, ObjectGuid)> = self
            .players
            .keys()
            .copied()
            .filter(|p| self.unit_is_alive(*p))
            .map(|p| {
                (
                    self.unit_position(p)
                        .map_or(f32::MAX, |pos| crate::visibility::dist3d(pos, center)),
                    p,
                )
            })
            .collect();
        players.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, player) in players {
            self.enter_combat(creature, player);
        }
    }

    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn add_threat(&mut self, creature: ObjectGuid, victim: ObjectGuid, amount: f32) {
        self.ensure_ai(creature);
        let Some(mut ai) = self.ai.remove(&creature) else {
            return;
        };
        {
            let host = MapThreatHost { map: self };
            ai.threat.add_threat_simple(&host, victim, amount);
        }
        self.ai.insert(creature, ai);
    }

    /// `setCurrentVictimIfCan(pVictim)`
    /// (`ThreatManager.cpp:532-538`): remember the victim only
    /// when an online row exists. No table (or no row) is a
    /// silent no-op, and no table is created — the C++ read
    /// side nulls the same way.
    pub(crate) fn set_current_victim_if_can(&mut self, creature: ObjectGuid, victim: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&creature) {
            ai.threat.set_current_victim_if_can(victim);
        }
    }

    /// Full threat add with spell/crit/assist facts
    /// (`ThreatManager.cpp:372` `addThreat`): the spell
    /// entry point for bonus-threat, heal/damage
    /// multiplier, and assist paths.
    #[allow(clippy::too_many_arguments)] // one call per fact
    pub(crate) fn add_threat_full(
        &mut self,
        creature: ObjectGuid,
        victim: ObjectGuid,
        amount: f32,
        crit: bool,
        school_mask: u32,
        spell: &mangos_threat::ThreatSpell,
        is_assist: bool,
    ) {
        self.ensure_ai(creature);
        let Some(mut ai) = self.ai.remove(&creature) else {
            return;
        };
        {
            let host = MapThreatHost { map: self };
            ai.threat.add_threat(
                &host,
                victim,
                amount,
                crit,
                school_mask,
                Some(spell),
                is_assist,
            );
        }
        self.ai.insert(creature, ai);
    }

    /// Total-threat aura fan-out
    /// (`Aura::HandleAuraModTotalThreat`,
    /// `SpellAuras.cpp:3810`): temp threat on every
    /// creature whose threat list holds `victim`,
    /// gated on a live player victim and a live
    /// caster (both gates mirror the oracle's early
    /// returns, including on removal). Apply sets the
    /// raw amount where no temp modifier is active;
    /// removal resets it (`HostileRefManager.cpp:33`).
    /// The caller passes one amount per
    /// `MOD_TOTAL_THREAT` holder effect, matching the
    /// oracle's per-aura apply.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn total_threat_aura_fanout(
        &mut self,
        victim: ObjectGuid,
        caster: ObjectGuid,
        amount: f32,
        apply: bool,
    ) {
        if !victim.is_player() || !self.unit_is_alive(victim) || !self.unit_is_alive(caster) {
            return;
        }
        let haters: Vec<ObjectGuid> = self
            .ai
            .iter()
            .filter(|(_, ai)| ai.threat.find_reference(victim).is_some())
            .map(|(guid, _)| *guid)
            .collect();
        for hater in haters {
            let Some(mut ai) = self.ai.remove(&hater) else {
                continue;
            };
            {
                let host = MapThreatHost { map: self };
                if apply {
                    let temp = ai
                        .threat
                        .find_reference(victim)
                        .map_or(0.0, mangos_threat::HostileRef::temp_modifier);
                    if temp == 0.0 {
                        ai.threat.set_temp_modifier_of(&host, victim, amount);
                    }
                } else {
                    ai.threat.reset_temp_threat_of(&host, victim);
                }
            }
            self.ai.insert(hater, ai);
        }
    }

    /// Taunt-aura apply wrapper (`Unit::TauntApply`,
    /// `Unit.cpp:7546-7572`, reached from `HandleModTaunt`,
    /// `SpellAuras.cpp:3829-3857`): the fear/confuse-gated
    /// facing plus combat entry and `AttackStart`, then the
    /// temp raise. Gates in oracle order: the GM-taunter
    /// early-out (`:7550`, ARM D) first, then the
    /// `CanHaveThreatList` creature-plus-alive shape (the
    /// `MANGOS_ASSERT(IsCreature)` plus the list gate;
    /// totem/pet/charm refinements unmodeled, the
    /// `ATTACK_ME` precedent), live caster
    /// (`HandleModTaunt` `:3845-48`), and the
    /// already-on-taunter early-out (`:7556-59`, before
    /// any temp). The `:7550` `!taunter` null arm is
    /// unreachable (the sole C++ caller pre-gates liveness;
    /// Rust guids are non-null and the live-caster gate
    /// subsumes absence). `attack_start` covers
    /// `OnEnterCombat` plus `AttackStart` (fresh combat
    /// routes through `enter_combat`); the temp raise runs
    /// outside the fear gate, as at `:7571`. Residual: on a
    /// fresh rowless taunter `enter_combat` seats a zero row
    /// where C++ seats none (C++ never adds threat on
    /// this path) — the rowed case is exact.
    pub(crate) fn taunt_aura_apply(&mut self, target: ObjectGuid, taunter: ObjectGuid) {
        use mangos_spells::defines::aura::{MOD_CONFUSE, MOD_FEAR};
        // ARM D (GM): a GM-player taunter returns before any
        // temp or melee effect (`Unit.cpp:7550`).
        if taunter.is_player() && self.player_is_game_master(taunter) {
            return;
        }
        if !target.is_creature() || !self.unit_is_alive(target) {
            return;
        }
        if !self.unit_is_alive(taunter) {
            return;
        }
        if self.current_victim(target) == Some(taunter) {
            return;
        }
        if !self.unit_has_aura_type(target, MOD_FEAR)
            && !self.unit_has_aura_type(target, MOD_CONFUSE)
        {
            // `SetInFront` rides the port facing helper
            // (its moving-noop has no C++ counterpart;
            // `SetInFront` turns unconditionally,
            // `Unit.cpp:3002`).
            self.set_facing_to_object(target, taunter);
            self.attack_start(target, taunter);
        }
        let Some(mut ai) = self.ai.remove(&target) else {
            return;
        };
        {
            let host = MapThreatHost { map: self };
            ai.threat.taunt_apply(&host, taunter);
        }
        self.ai.insert(target, ai);
    }

    /// Taunt-aura fade wrapper (`Unit::TauntFadeOut`,
    /// `Unit.cpp:7576-7612`): the GM-taunter early-out
    /// (`:7580`, ARM D) first, then the melee-still-on-taunter
    /// gate, the empty-list leave-combat arm, else the
    /// temp clear plus reselect. The `:7580` `!taunter` null
    /// arm is unreachable, as on the apply half. The charmed
    /// no-evade carve-out (`:7592-93`) is substrate-absent:
    /// no charm exists in the Rust runtime, so no charmed
    /// creature can reach this arm. A missing table reads as
    /// empty (C++ always owns a manager; production always
    /// seats the entry before melee lands). The reselect runs
    /// the current selector (ARM D head) and the
    /// fear/confuse-gated tail sets facing only: C++ never
    /// `AttackStart`s there (`:7607-11`), so `enter_combat`
    /// (which would switch melee) stays out; the
    /// `OnEnterCombat` attacked-by/group notify has no
    /// counterpart on this path. The leave-combat arm routes
    /// through `enter_evade_mode` (C++ `OnLeaveCombat`
    /// reaches `EnterEvadeMode`, `Creature.cpp:3466-79`),
    /// whose aura strip mirrors `RemoveAurasAtReset`
    /// (`Creature.cpp:3446-64`) from this site; the
    /// linking event (`:7597-98`) is unmodeled.
    pub(crate) fn taunt_aura_fade(&mut self, target: ObjectGuid, taunter: ObjectGuid) {
        use mangos_spells::defines::aura::{MOD_CONFUSE, MOD_FEAR};
        // ARM D (GM): a GM-player taunter returns before any
        // fade effect (`Unit.cpp:7580`).
        if taunter.is_player() && self.player_is_game_master(taunter) {
            return;
        }
        if !target.is_creature() || !self.unit_is_alive(target) {
            return;
        }
        if !self.unit_is_alive(taunter) {
            return;
        }
        if self.current_victim(target) != Some(taunter) {
            return;
        }
        if self
            .ai
            .get(&target)
            .is_none_or(|ai| ai.threat.is_threat_list_empty())
        {
            self.enter_evade_mode(target);
            return;
        }
        let Some(mut ai) = self.ai.remove(&target) else {
            return;
        };
        {
            let host = MapThreatHost { map: self };
            ai.threat.taunt_fade_out(&host, taunter);
        }
        self.ai.insert(target, ai);
        let next = self.get_hostile_target(target);
        if let Some(next) = next
            && next != taunter
            && !self.unit_has_aura_type(target, MOD_FEAR)
            && !self.unit_has_aura_type(target, MOD_CONFUSE)
        {
            self.set_facing_to_object(target, next);
        }
    }

    /// Threat for `victim` on `creature` (tests).
    #[must_use]
    pub fn threat_on(&self, creature: ObjectGuid, victim: ObjectGuid) -> f32 {
        self.ai
            .get(&creature)
            .map_or(0.0, |ai| ai.threat.get_threat(victim, true))
    }

    /// Live VG snapshot for one creature (design §7.2): the online
    /// threat list in current order with display names, the current
    /// victim, and the in-combat flag. `None` when the creature or
    /// its AI is gone. Read-only: never touches sort/dirty state.
    #[must_use]
    pub fn vg_threat_snapshot(&self, creature: ObjectGuid) -> Option<VgThreatSnapshot> {
        let ai = self.ai.get(&creature)?;
        let victim = ai.threat.current_victim();
        let entries = ai
            .threat
            .threat_list()
            .iter()
            .map(|entry| {
                let target = entry.target();
                VgThreatRow {
                    target,
                    name: self.vg_unit_name(target),
                    threat: entry.threat(),
                    in_melee: self.can_reach_melee(creature, target),
                }
            })
            .collect();
        Some(VgThreatSnapshot {
            creature,
            creature_name: self
                .creatures
                .get(&creature)
                .map_or_else(String::new, |c| c.info.name.clone()),
            victim,
            in_combat: ai.in_combat,
            entries,
        })
    }

    /// Creatures currently in combat with a non-empty online threat
    /// list: `(creature, current victim)`. The VG service scans this
    /// every world tick for victim changes (design §7.2 cadence).
    #[must_use]
    pub fn vg_combat_overview(&self) -> Vec<(ObjectGuid, Option<ObjectGuid>)> {
        self.ai
            .iter()
            .filter(|(guid, ai)| {
                ai.in_combat
                    && !ai.threat.is_threat_list_empty()
                    && self.creatures.get(*guid).is_some_and(|c| c.unit.is_alive())
            })
            .map(|(guid, ai)| (*guid, ai.threat.current_victim()))
            .collect()
    }

    /// Whether `creature` reaches `target` with a melee swing (the
    /// 110% arm of the manager's switch rule; design §7.2 `pullAt`).
    /// False when either unit has no position.
    #[must_use]
    pub fn vg_in_melee(&self, creature: ObjectGuid, target: ObjectGuid) -> bool {
        self.can_reach_melee(creature, target)
    }

    /// Display name for a threat row: players and creatures by unit
    /// name, anything else by guid (never empty, never a separator).
    fn vg_unit_name(&self, target: ObjectGuid) -> String {
        if let Some(entry) = self.players.get(&target) {
            return entry.player.unit.world.name.clone();
        }
        if let Some(creature) = self.creatures.get(&target) {
            if !creature.unit.world.name.is_empty() {
                return creature.unit.world.name.clone();
            }
            return creature.info.name.clone();
        }
        format!("unit {}", target.counter())
    }

    /// Bot query: units melee-attacking `victim`
    /// (`GetAttackers` reduced to the melee-victim
    /// relation the Rust AI maintains).
    #[must_use]
    pub fn bot_attackers_of(&self, victim: ObjectGuid) -> Vec<ObjectGuid> {
        let mut out = Vec::new();
        for (guid, creature) in &self.creatures {
            if creature.unit.melee_victim == Some(victim) && creature.unit.is_alive() {
                out.push(*guid);
            }
        }
        for (guid, entry) in &self.players {
            if entry.player.unit.melee_victim == Some(victim) && entry.player.unit.is_alive() {
                out.push(*guid);
            }
        }
        out
    }

    /// Bot query: `GetIncomingdamage` — reachable
    /// attackers' average weapon damage.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn bot_incoming_damage(&self, victim: ObjectGuid) -> i32 {
        let Some(victim_pos) = self.unit_position(victim) else {
            return 0;
        };
        let mut damage = 0i32;
        for attacker in self.bot_attackers_of(victim) {
            let Some(pos) = self.unit_position(attacker) else {
                continue;
            };
            let dist = ((pos.x - victim_pos.x).powi(2)
                + (pos.y - victim_pos.y).powi(2)
                + (pos.z - victim_pos.z).powi(2))
            .sqrt();
            if dist > 5.0 {
                continue;
            }
            let unit = self
                .creature(attacker)
                .map(|c| &c.unit)
                .or_else(|| self.player(attacker).map(|p| &p.unit));
            if let Some(unit) = unit {
                let values = unit.world.object.values();
                let min = values.get_f32(offsets::UNIT_FIELD_MINDAMAGE);
                let max = values.get_f32(offsets::UNIT_FIELD_MAXDAMAGE);
                damage += f32::midpoint(min, max) as i32;
            }
        }
        damage
    }

    /// Bot query: alive hostile creatures within
    /// `radius` of `center` (player<->creature
    /// hostility, matching `is_hostile_pair`).
    #[must_use]
    pub fn bot_hostile_count_around(&self, center: ObjectGuid, radius: f32) -> u8 {
        let Some(center_pos) = self.unit_position(center) else {
            return 0;
        };
        let mut count = 0u8;
        for (guid, creature) in &self.creatures {
            if !creature.unit.is_alive() || *guid == center {
                continue;
            }
            let pos = creature.unit.world.position();
            let dist = ((pos.x - center_pos.x).powi(2)
                + (pos.y - center_pos.y).powi(2)
                + (pos.z - center_pos.z).powi(2))
            .sqrt();
            if dist <= radius {
                count = count.saturating_add(1);
            }
        }
        count
    }

    /// Bot query: any alive hostile creature
    /// within `radius` of a point (formation
    /// slot/flee safety scans).
    #[must_use]
    pub fn bot_hostiles_near_point(&self, x: f32, y: f32, z: f32, radius: f32) -> bool {
        self.creatures.values().any(|creature| {
            if !creature.unit.is_alive() {
                return false;
            }
            let pos = creature.unit.world.position();
            ((pos.x - x).powi(2) + (pos.y - y).powi(2) + (pos.z - z).powi(2)).sqrt() <= radius
        })
    }

    /// AI combat state probe (tests).
    #[must_use]
    pub fn ai_in_combat(&self, creature: ObjectGuid) -> bool {
        self.ai.get(&creature).is_some_and(|ai| ai.in_combat)
    }

    /// Melee attack start: set the melee victim,
    /// target field and off-hand swing delay
    /// (`Unit.cpp:4742-4744`); `SMSG_ATTACKSTART`.
    pub fn attack_start(&mut self, attacker: ObjectGuid, victim: ObjectGuid) {
        if !self.unit_is_alive(attacker) || !self.unit_is_alive(victim) {
            return;
        }
        // Combat entry: threat entry plus the
        // fresh-combat aggro hook. Script bodies route
        // that call to this helper, so a creature
        // attacker out of combat routes through
        // `enter_combat` (which ends by setting the victim
        // here). Pets keep the plain victim set (pet AI owns
        // their combat entry).
        if attacker.is_creature() && !self.is_pet(attacker) && !self.ai_in_combat(attacker) {
            self.enter_combat(attacker, victim);
            return;
        }
        let already = self
            .unit_base_mut(attacker)
            .is_some_and(|u| u.melee_victim == Some(victim));
        if already {
            return;
        }
        // Combat entry delays the off-hand swing to the next
        // attack time (`Unit.cpp:4741-4744`,
        // `ResetAttackTimer(OFF_ATTACK)`), on fresh entry and on
        // victim switch alike (JEF-542 scope-add closes the 495
        // residual: the oracle tail is unconditional); the main
        // timer stays untouched.
        let delay_offhand = self.have_offhand_weapon(attacker);
        let off_ms = self.offhand_swing_time_ms(attacker);
        if let Some(u) = self.unit_base_mut(attacker) {
            if delay_offhand {
                u.attack_timers[1] = off_ms;
            }
            u.melee_victim = Some(victim);
            u.values().set_guid(offsets::UNIT_FIELD_TARGET, victim);
        }
        self.set_in_combat_flag(attacker, true);
        let mut payload = PacketWriter::new();
        payload.write_u64_le(attacker.raw());
        payload.write_u64_le(victim.raw());
        let packet = WorldPacket::with_body(op::SMSG_ATTACKSTART, payload.into_vec());
        self.broadcast_movement(attacker, &packet);
    }

    /// Queue extra attacks (`Unit.h:1024` `AddExtraAttack`): the
    /// spell-effect half also arms the update flag
    /// (`SpellEffects.cpp:5167` + `Unit.h:1029`), but the Rust
    /// swing path drains inline on the next normal main-hand
    /// swing, so the queued count alone schedules the drain
    /// (JEF-494). Off-hand and extra-attack swings never queue
    /// or drain here (the `:2164` `!extra` arm); the
    /// next-swing melee-spell slot (`:2168-2174`) fires in
    /// the main-hand non-extra arm (JEF-474).
    pub fn queue_extra_attack(&mut self, attacker: ObjectGuid, count: u32) {
        if let Some(u) = self.unit_base_mut(attacker) {
            u.extra_attacks = u.extra_attacks.saturating_add(count);
        }
    }

    /// Melee attack stop + `SMSG_ATTACKSTOP` (packed
    /// guids + trailing 0).
    pub fn attack_stop(&mut self, attacker: ObjectGuid) {
        // Next-swing cancel (`AttackStop` →
        // `InterruptSpell(CURRENT_MELEE_SPELL)`,
        // `Unit.cpp:4797`; JEF-474): the slot clears
        // even with no victim, like the oracle — so
        // death (`kill_unit`, the dead swing arm) and
        // evade always drop a queued spell.
        self.melee_spells.remove(&attacker);
        let victim = self
            .unit_base_mut(attacker)
            .and_then(|u| u.melee_victim.take());
        let Some(victim) = victim else {
            return;
        };
        if let Some(u) = self.unit_base_mut(attacker) {
            u.values()
                .set_guid(offsets::UNIT_FIELD_TARGET, ObjectGuid::EMPTY);
        }
        let mut payload = PacketWriter::new();
        payload.write_bytes(&Self::packed_guid_bytes(attacker));
        payload.write_bytes(&Self::packed_guid_bytes(victim));
        payload.write_u32_le(0);
        let packet = WorldPacket::with_body(op::SMSG_ATTACKSTOP, payload.into_vec());
        self.broadcast_movement(attacker, &packet);
    }

    // ------------------------------------------------ AI update

    /// Home arrivals from this tick's motion step
    /// (`JustReachedHome`): clear the evade flag so the
    /// creature can fight again.
    fn process_home_arrivals(&mut self) {
        let arrived: Vec<ObjectGuid> = self
            .events
            .iter()
            .filter_map(|e| match e {
                crate::map::MapEvent::JustReachedHome { guid } => Some(*guid),
                _ => None,
            })
            .collect();
        for guid in arrived {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.evading = false;
            }
            // `TEMPFACTION_RESTORE_REACH_HOME` restores before
            // the script hook, matching `HomeMovementGenerator::
            // Finalize` order (`HomeMovementGenerator.cpp:82`).
            // S16 (D31).
            if self.temp_faction_flags_of(guid) & crate::state::TEMPFACTION_RESTORE_REACH_HOME != 0
            {
                self.clear_temporary_faction(guid);
            }
            self.eventai_process_type(guid, event_type::REACHED_HOME, None);
            self.eventai_reset(guid);
            self.creature_script_just_reached_home(guid);
        }
    }

    /// Creature-update AI half + basic combat loop +
    /// melee-timer decrement for every unit.
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn update_ai(&mut self, diff_ms: u32) {
        self.process_home_arrivals();
        self.process_movement_informs();
        // Attack timers tick for players and creatures.
        let units: Vec<ObjectGuid> = self
            .players
            .keys()
            .chain(self.creatures.keys())
            .copied()
            .collect();
        for guid in &units {
            if let Some(u) = self.unit_base_mut(*guid) {
                for timer in &mut u.attack_timers {
                    *timer = timer.saturating_sub(diff_ms);
                }
                // Ranged attack-timer slot (`Unit::Update`,
                // `Unit.cpp:309-310`, JEF-492 Opt-3): same tick,
                // same saturating shape as the melee pair; no
                // auto-shot machine rides here.
                u.ranged_attack_timer = u.ranged_attack_timer.saturating_sub(diff_ms);
                // Healthless-20% aura-state maintenance
                // (`Unit::Update`, `Unit.cpp:312-313`,
                // alive-only): sits with the attack-timer
                // arms exactly as in the oracle.
                u.refresh_healthless_20_flag();
            }
        }
        let creature_guids: Vec<ObjectGuid> = self.creatures.keys().copied().collect();
        for guid in creature_guids {
            self.update_creature_ai(guid, diff_ms);
        }
        // Melee swings for everyone with a victim.
        for guid in &units {
            self.update_melee_attacking(*guid);
        }
        self.update_player_combat_drop();
    }

    fn update_creature_ai(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.unit_is_alive(guid) {
            return;
        }
        // The creature update ticks the AI with no
        // visibility gate — only perception is
        // visibility-gated. Attach before the gate so
        // script state exists from the first tick even
        // while hidden.
        self.ensure_ai(guid);
        // Hidden patrol spawns (Deadmines) stay inert
        // (legacy alias folded into `get_visibility`): the generic
        // path below stays gated, but scripted updates run while
        // hidden — those bodies carry their own visibility
        // arms.
        if self.get_visibility(guid) != UnitVisibility::On {
            if self.ai.get(&guid).is_some_and(|ai| ai.script.is_some()) {
                self.creature_script_update(guid, diff_ms);
            }
            return;
        }
        // Controlled pets run the pet subset instead
        // of creature AI.
        if self.is_pet(guid) {
            self.regenerate_creature(guid, diff_ms);
            self.pet_ai_update(guid);
            return;
        }
        // Totems run the TotemAI subset (rooted; lifecycle
        // in `update_totems`).
        if self.totems.contains_key(&guid) {
            self.totem_ai_update(guid);
            return;
        }
        let kind = self.ai.get(&guid).map_or(AiKind::Null, |ai| ai.kind);
        if kind == AiKind::Null {
            return;
        }
        self.regenerate_creature(guid, diff_ms);
        if self.ai.get(&guid).is_some_and(|ai| ai.script.is_some())
            && self.creature_script_update(guid, diff_ms)
        {
            return;
        }

        // Scripted flee drives away-points and suppresses
        // the combat loop (events still tick below via
        // the in-combat path state).
        if self.update_fleeing(guid) {
            self.eventai_update(guid, diff_ms, true);
            return;
        }

        let in_combat = self.ai.get(&guid).is_some_and(|ai| ai.in_combat);
        if !in_combat {
            // EventAI OOC events + OOC line-of-sight
            // scan, then proximity aggro
            // (`MoveInLineOfSight` order).
            self.eventai_update(guid, diff_ms, false);
            self.eventai_ooc_los_scan(guid);
            self.try_proximity_aggro(guid);
            return;
        }

        // Casting creatures skip the rest while a
        // non-melee cast runs (BasicAI gate).
        if self.casts.contains_key(&guid) {
            return;
        }

        // Leash (`Creature::Update` distance arm).
        if self.should_leash_evade(guid) {
            self.enter_evade_mode(guid);
            return;
        }

        // ARM D: taunt-first head (same order as the oracle, `:7666`
        // before `:7669`) ahead of the inlined threat selection.
        let victim = if let Some(taunter) = self.select_taunt_target(guid) {
            Some(taunter)
        } else {
            let Some(mut ai) = self.ai.remove(&guid) else {
                return;
            };
            let selected = {
                let host = MapThreatHost { map: self };
                ai.threat.get_hostile_target(&host)
            };
            self.ai.insert(guid, ai);
            selected
        };
        let Some(victim) = victim else {
            // EXC-THR-3 ARM E: a held `MOD_TAUNT` aura suppresses
            // evade (`SelectHostileTarget`, Unit.cpp:7692) — stay
            // in combat with the table kept. The
            // `GetCharmerGuid` disjunct is NOT ported (named
            // residual). The gate lives at this arm only, never
            // in `enter_evade_mode`, whose scripted/wipe callers
            // must still evade.
            if self.unit_has_aura_type(guid, mangos_spells::defines::aura::MOD_TAUNT) {
                return;
            }
            // `OnCombatStop` before the evade unwind.
            self.eventai_process_type(guid, event_type::LEAVE_COMBAT, None);
            self.enter_evade_mode(guid);
            return;
        };

        // EventAI combat events run after victim
        // selection, before spell lists/melee
        // (`CreatureEventAI::UpdateAI` order).
        self.eventai_update(guid, diff_ms, true);
        if !self.unit_is_alive(guid) {
            return;
        }

        // Victim management + chase.
        let current_victim = self.unit_base_mut(guid).and_then(|u| u.melee_victim);
        if current_victim != Some(victim) {
            self.attack_start(guid, victim);
        }
        let combat_movement = self.ai.get(&guid).is_some_and(|ai| ai.combat_movement);
        if combat_movement
            && (self.motion_type_of(guid) != CHASE_MOTION_TYPE
                || self.chase_target_of(guid) != Some(victim))
        {
            self.creature_move_chase(guid, victim, 0.0, 0.0);
        }
        self.update_spells_list(guid, victim, diff_ms);
    }

    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn should_leash_evade(&self, guid: ObjectGuid) -> bool {
        let Some(ai) = self.ai.get(&guid) else {
            return false;
        };
        let Some(c) = self.creatures.get(&guid) else {
            return false;
        };
        if c.info.flags_extra & FLAG_EXTRA_NO_LEASH_EVADE != 0 || ai.evading {
            return false;
        }
        let leash = c.info.leash_range;
        let Some(pos) = self.unit_position(guid) else {
            return false;
        };
        if leash > 0.0 {
            let dx = pos.x - ai.combat_start.x;
            let dy = pos.y - ai.combat_start.y;
            let dz = pos.z - ai.combat_start.z;
            return (dx * dx + dy * dy + dz * dz).sqrt() > leash;
        }
        // Distance-from-home rule: 2x detection or 50 yd.
        let check_dist = (2.0 * c.info.detection_range).max(50.0);
        let dx = pos.x - ai.combat_start.x;
        let dy = pos.y - ai.combat_start.y;
        (dx * dx + dy * dy).sqrt() > check_dist
    }

    /// Enters evade mode.
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn enter_evade_mode(&mut self, guid: ObjectGuid) {
        // Instance evade hook.
        self.instance_on_creature_evade(guid);
        // Clear the loot recipient on evade.
        self.clear_loot_tap(guid);
        self.attack_stop(guid);
        // `TEMPFACTION_RESTORE_COMBAT_STOP`: evade runs
        // `CombatStop(true)` in the oracle
        // (`ScriptedAI::EnterEvadeMode`, `ScriptedAI.cpp:35`),
        // and this path does not route through `combat_stop`.
        // S16 (D31).
        if self.temp_faction_flags_of(guid) & crate::state::TEMPFACTION_RESTORE_COMBAT_STOP != 0 {
            self.clear_temporary_faction(guid);
        }
        self.cancel_cast(guid, false);
        self.remove_all_auras(guid);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.threat = ThreatManager::new(guid);
            ai.in_combat = false;
            ai.evading = true;
            for spell in &mut ai.spells {
                spell.cooldown_ms = self.rng.urand(
                    spell.entry.delay_initial_min,
                    spell
                        .entry
                        .delay_initial_max
                        .max(spell.entry.delay_initial_min),
                );
            }
        }
        self.set_in_combat_flag(guid, false);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.flee_until_ms = 0;
        }
        // A re-acquired hook (D20) replaces the base walk-home; the
        // creature stays in combat with the new target.
        let re_acquired = self.creature_script_enter_evade(guid);
        self.eventai_process_type(guid, event_type::EVADE, None);
        if let Some(mut master) = self.motion.remove(&guid) {
            master.clear(self, guid);
            self.motion.entry(guid).or_insert(master);
        }
        // Escorting/following creatures return to
        // their escort anchor instead of walking home.
        if !re_acquired && !self.escort_on_evade(guid) {
            self.creature_move_home(guid);
        }
    }

    /// Deletes the threat list.
    pub(crate) fn delete_threat_list(&mut self, guid: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.threat.clear_references();
        }
    }

    /// Evade-mode check subset:
    /// script evade flag + `HOME_MOTION_TYPE`. The pet-owner and
    /// formation-leader arms have no counterpart here.
    pub(crate) fn is_in_evade_mode(&self, guid: ObjectGuid) -> bool {
        if self.ai.get(&guid).is_some_and(|ai| ai.evading) {
            return true;
        }
        self.motion_type_of(guid) == HOME_MOTION_TYPE
    }

    /// Combat-start re-seat: re-seat the leash
    /// anchor at the current position (position only;
    /// the combat-start timestamp is left alone).
    pub(crate) fn creature_set_combat_start(&mut self, guid: ObjectGuid) {
        let Some(pos) = self.unit_position(guid) else {
            return;
        };
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_start = pos;
        }
    }

    /// Leash-extension write half: extend the leash
    /// by the 12 s window. The consumer is unmodeled
    /// (named remainder at the call sites); the store
    /// matches the write exactly.
    pub(crate) fn update_leash_extension_time(&mut self, guid: ObjectGuid) {
        let until = self.now_ms.saturating_add(12_000);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.leash_extended_until_ms = until;
        }
    }

    /// Leash-extension read half for the future `IsOutOfThreatArea`
    /// consumer. No in-tree reader yet (named remainder).
    #[allow(dead_code)]
    pub(crate) fn leash_extension_active(&self, guid: ObjectGuid) -> bool {
        self.ai.get(&guid).is_some_and(|ai| {
            ai.leash_extended_until_ms != 0 && self.now_ms < ai.leash_extended_until_ms
        })
    }

    /// Out-of-combat creature regen (max/3 per regen
    /// tick for health and mana).
    fn regenerate_creature(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(ai) = self.ai.get_mut(&guid) else {
                return;
            };
            if ai.in_combat {
                return;
            }
            ai.regen_timer_ms = ai.regen_timer_ms.saturating_sub(diff_ms);
            if ai.regen_timer_ms > 0 {
                return;
            }
            ai.regen_timer_ms = REGEN_TIME_MS;
            true
        };
        if !due {
            return;
        }
        let max_health = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        let health = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        if health < max_health
            && let Some(u) = self.unit_base_mut(guid)
        {
            u.set_health((health + max_health / 3).min(max_health));
        }
        let max_mana = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXPOWER1);
        let mana = self.unit_value_u32(guid, offsets::UNIT_FIELD_POWER1);
        if mana < max_mana
            && let Some(u) = self.unit_base_mut(guid)
        {
            u.set_power(0, (mana + max_mana / 3).min(max_mana));
        }
    }

    /// Player combat drop: clear `UNIT_FLAG_IN_COMBAT`
    /// and stop swings once nothing references the
    /// player and the drop delay elapsed.
    fn update_player_combat_drop(&mut self) {
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        let now = self.now_ms;
        for player in players {
            let referenced = self
                .ai
                .values()
                .any(|ai| ai.in_combat && ai.threat.get_threat(player, true) > 0.0)
                || self
                    .creatures
                    .values()
                    .any(|c| c.unit.melee_victim == Some(player));
            let last = self.unit_base_mut(player).map_or(0, |u| u.last_combat_ms);
            let victim_alive = self
                .unit_base_mut(player)
                .and_then(|u| u.melee_victim)
                .is_some_and(|v| self.unit_is_alive(v));
            if !referenced && !victim_alive && now.saturating_sub(last) > PLAYER_COMBAT_DROP_MS {
                if self
                    .unit_base_mut(player)
                    .and_then(|u| u.melee_victim)
                    .is_some()
                {
                    self.attack_stop(player);
                }
                self.set_in_combat_flag(player, false);
            }
        }
    }

    // ------------------------------------------------ spell list

    fn resolve_spell_target(
        &mut self,
        creature: ObjectGuid,
        victim: ObjectGuid,
        entry: &CreatureSpellEntry,
    ) -> CastTarget {
        match entry.cast_target {
            // PROVIDED (= self in the spells-list call),
            // OWNER_OR_SELF, and the FRIENDLY_* family
            // (subset resolves friendlies to self).
            0 | 8 | 16..=20 => CastTarget::SelfCast,
            // HOSTILE_RANDOM / RANDOM_NOT_TOP / second
            // aggro: uniform over the threat list subset.
            2 | 4 | 5 => {
                let refs: Vec<ObjectGuid> = self
                    .ai
                    .get(&creature)
                    .map(|ai| {
                        ai.threat
                            .threat_list()
                            .iter()
                            .map(mangos_threat::HostileRef::target)
                            .filter(|g| entry.cast_target != 5 || *g != victim)
                            .collect()
                    })
                    .unwrap_or_default();
                if refs.is_empty() {
                    CastTarget::Unit(victim)
                } else if entry.cast_target == 2 && refs.len() > 1 {
                    CastTarget::Unit(refs[1])
                } else {
                    #[allow(clippy::cast_possible_truncation)]
                    let idx = self.rng.urand(0, refs.len() as u32 - 1) as usize;
                    CastTarget::Unit(refs[idx])
                }
            }
            // HOSTILE (top aggro); every unhandled type
            // also falls back to the victim.
            _ => CastTarget::Unit(victim),
        }
    }

    /// `CreatureAI::UpdateSpellsList` +
    /// `DoSpellsListCasts` subset.
    pub(crate) fn update_spells_list(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
        diff_ms: u32,
    ) {
        let due = {
            let Some(ai) = self.ai.get_mut(&guid) else {
                return;
            };
            if ai.casting_delay_ms <= diff_ms {
                let desync = diff_ms - ai.casting_delay_ms;
                ai.casting_delay_ms = CREATURE_CASTING_DELAY.saturating_sub(desync);
                CREATURE_CASTING_DELAY + desync
            } else {
                ai.casting_delay_ms -= diff_ms;
                return;
            }
        };

        let mut dont_cast = false;
        let spell_count = self.ai.get(&guid).map_or(0, |ai| ai.spells.len());
        for i in 0..spell_count {
            let (entry, cooldown) = {
                let ai = self.ai.get(&guid).expect("ai");
                (ai.spells[i].entry.clone(), ai.spells[i].cooldown_ms)
            };
            if cooldown > due {
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.spells[i].cooldown_ms -= due;
                }
                continue;
            }
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.spells[i].cooldown_ms = 0;
            }
            let triggered = entry.cast_flags & CF_TRIGGERED != 0;
            if !triggered
                && entry.cast_flags & CF_INTERRUPT_PREVIOUS == 0
                && (dont_cast || self.casts.contains_key(&guid))
            {
                continue;
            }
            if entry.cast_flags & CF_ONLY_IN_MELEE != 0 && !self.can_reach_melee(guid, victim) {
                continue;
            }
            if entry.cast_flags & CF_NOT_IN_MELEE != 0 && self.can_reach_melee(guid, victim) {
                continue;
            }
            if entry.cast_flags & CF_AURA_NOT_PRESENT != 0 {
                let target_guid = match entry.cast_target {
                    0 | 8 | 16..=20 => guid,
                    _ => victim,
                };
                if self
                    .aura_holders(target_guid)
                    .iter()
                    .any(|h| h.spell_id == entry.spell_id)
                {
                    continue;
                }
            }
            if entry.cast_flags & CF_TARGET_CASTING != 0 && !self.casts.contains_key(&victim) {
                continue;
            }
            // Probability roll (failures retry).
            let roll = self.rng.frand(0.0, 100.0);
            if roll >= f32::from(entry.probability) {
                self.reset_spell_cooldown(guid, i, &entry);
                continue;
            }
            let target = self.resolve_spell_target(guid, victim, &entry);
            let outcome = self.cast_spell(
                guid,
                entry.spell_id,
                target,
                CastOptions {
                    triggered,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
            if outcome == CastOutcome::Started {
                dont_cast = !triggered;
                self.reset_spell_cooldown(guid, i, &entry);
                // Companion script from the creature
                // spell-scripts store.
                if entry.script_id != 0
                    && let Some(steps) = self
                        .stores
                        .scripts
                        .creature_spells_scripts
                        .get(&entry.script_id)
                        .cloned()
                {
                    let script_target = match target {
                        CastTarget::Unit(g) | CastTarget::Corpse(g) => Some(g),
                        CastTarget::SelfCast | CastTarget::Dest(_) | CastTarget::Item(_) => {
                            Some(guid)
                        }
                    };
                    self.schedule_steps(&steps, Some(guid), script_target);
                }
            }
        }
    }

    fn reset_spell_cooldown(&mut self, guid: ObjectGuid, index: usize, entry: &CreatureSpellEntry) {
        let cooldown = if entry.delay_repeat_max > 0 {
            self.rng.urand(
                entry.delay_repeat_min,
                entry.delay_repeat_max.max(entry.delay_repeat_min),
            )
        } else {
            entry.delay_repeat_min
        };
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.spells[index].cooldown_ms = cooldown;
        }
    }

    // ------------------------------------------------ melee

    pub(crate) fn skill_max_for_level(&self, guid: ObjectGuid) -> i32 {
        #[allow(clippy::cast_possible_wrap)]
        {
            (self.unit_level(guid) * 5) as i32
        }
    }

    /// Attacker weapon skill at a combat ROLL site (JEF-519,
    /// EXC-CBT-19): players read their current skill for the
    /// attack type 0/1/2 (main/offhand/ranged —
    /// `GetWeaponSkillValue`, `SpellCaster.cpp:116-140`: feral
    /// maxed, empty mainhand unarmed, empty offhand/ranged 0);
    /// every other attacker reads the level maxima (creature
    /// `GetUnitMeleeSkill`; the attacker-side boss arm through
    /// `GetLevelForTarget` stays residual per JEF-503 scope).
    /// Victim defense lives in `victim_defense_skill` (JEF-502).
    pub(crate) fn attacker_weapon_skill(&self, attacker: ObjectGuid, att: usize) -> i32 {
        if attacker.is_player() {
            #[allow(clippy::cast_possible_wrap)]
            {
                self.players
                    .get(&attacker)
                    .map_or(self.skill_max_for_level(attacker), |entry| {
                        entry.player.weapon_skill_value(att) as i32
                    })
            }
        } else {
            self.skill_max_for_level(attacker)
        }
    }

    /// Victim defense at a combat ROLL site (JEF-502, EXC-CBT-1
    /// `GetDefenseSkillValue`, `SpellCaster.cpp:143-157`): player
    /// victims read max in `PvP` (attacker is a player) else
    /// current; `NO_DEFENSE` creatures read 0; every other
    /// victim reads the boss-aware level maxima through
    /// `GetUnitMeleeSkill` (`SpellCaster.h:322`, boss arm via
    /// `level_for_target` exactly as JEF-503 landed it).
    pub(crate) fn victim_defense_skill(&self, victim: ObjectGuid, attacker: ObjectGuid) -> i32 {
        if victim.is_player() {
            #[allow(clippy::cast_possible_wrap)]
            {
                self.players
                    .get(&victim)
                    .map_or(self.skill_max_for_level(victim), |entry| {
                        entry.player.defense_skill_value(attacker.is_player()) as i32
                    })
            }
        } else if self
            .creatures
            .get(&victim)
            .is_some_and(|c| c.info.static_flags1 & STATIC_FLAG_NO_DEFENSE != 0)
        {
            0
        } else {
            #[allow(clippy::cast_possible_wrap)]
            {
                (self.level_for_target(victim, attacker) * 5) as i32
            }
        }
    }

    fn is_world_boss(&self, guid: ObjectGuid) -> bool {
        // `Creature::IsWorldBoss` (`Creature.h:206-212`): pets never
        // count; rank `CREATURE_ELITE_WORLDBOSS`.
        if guid.is_player() || self.is_pet(guid) {
            return false;
        }
        self.creatures
            .get(&guid)
            .is_some_and(|c| c.info.rank == RANK_WORLDBOSS)
    }

    fn level_for_target(&self, self_guid: ObjectGuid, target: ObjectGuid) -> u32 {
        // `SpellCaster::GetLevelForTarget` unit-caster arms
        // (`SpellCaster.cpp:70-114`): a world-boss creature counts as
        // the target unit's level + `WORLD_BOSS_LEVEL_DIFF`, clamped
        // to `[1, 255]`; every other unit counts at its own level.
        // Gameobject arms stay out (white swings are unit-vs-unit).
        if self.is_world_boss(self_guid) && target.is_unit() {
            (self.unit_level(target) + WORLD_BOSS_LEVEL_DIFF).clamp(1, 255)
        } else {
            self.unit_level(self_guid)
        }
    }

    /// Melee miss chance with the attacker's current weapon
    /// skill (JEF-519) against current victim defense
    /// (`GetDefenseSkillValue`, JEF-502). Dual-wield white
    /// swings carry the +19% penalty (`Unit.cpp:2613`),
    /// suppressed while a next-swing spell is queued
    /// (`Unit.cpp:2633`
    /// `!m_currentSpells[CURRENT_MELEE_SPELL]`; JEF-584);
    /// the no-penalty-while-casting (`isNormal`) arm is
    /// vacuous here (casting units never swing).
    /// Attacker `MOD_HIT_CHANCE` (weapon-fit for the
    /// swinging hand, `Unit.cpp:2653`) with the deep-red
    /// first-1%-ignored rule, then the victim
    /// attacker-melee-hit aura — oracle order, like the
    /// melee-spell roll. JEF-503: world-boss victims defend at
    /// attacker level +3 (`GetLevelForTarget`,
    /// `SpellCaster.cpp:70-114`, via `GetUnitMeleeSkill`,
    /// `SpellCaster.h:320-322`, into `skillDiff`,
    /// `Unit.cpp:2637`); the symmetric attacker-side boss arm
    /// (boss attacker weapon at victim +3, same function) stays
    /// residual — named, not landed (JEF-507 owns the
    /// melee-spell path, 510/513 wait behind).
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn melee_miss_chance(
        &self,
        attacker: ObjectGuid,
        victim: ObjectGuid,
        offhand: bool,
    ) -> f32 {
        // Victim defense reads current (`GetDefenseSkillValue`,
        // JEF-502): player victims max in PvP else current,
        // `NO_DEFENSE` creatures 0; every other victim defends
        // at the boss-aware level maxima through
        // `level_for_target` (JEF-503 arm, unchanged).
        let attacker_skill = self.attacker_weapon_skill(attacker, usize::from(offhand));
        let victim_defense = self.victim_defense_skill(victim, attacker);
        let skill_diff = attacker_skill - victim_defense;
        let mut miss = if victim.is_player() {
            5.0 - skill_diff as f32 * 0.04
        } else if skill_diff < -10 {
            5.0 - skill_diff as f32 * 0.2
        } else {
            5.0 - skill_diff as f32 * 0.1
        };
        // Dual-wield penalty exemption while a next-swing
        // spell is queued (`Unit.cpp:2633`; JEF-584): the
        // `melee_spells` slot mirrors
        // `m_currentSpells[CURRENT_MELEE_SPELL]`.
        if self.have_offhand_weapon(attacker) && !self.melee_spells.contains_key(&attacker) {
            miss += 19.0;
        }
        let victim_level = self.unit_level(victim);
        if !victim.is_player() && victim_level < 10 {
            miss *= victim_level as f32 / 10.0;
        }
        let mut bonus = self.white_swing_hit_chance(attacker, offhand) as f32;
        if skill_diff < -10 && bonus > 0.0 {
            bonus -= 1.0;
        }
        bonus += self.total_aura_modifier(
            victim,
            mangos_spells::defines::aura::MOD_ATTACKER_MELEE_HIT_CHANCE,
            None,
        ) as f32;
        miss -= bonus;
        miss.clamp(0.0, 60.0)
    }

    /// Victim avoidance zero gate (JEF-510, EXC-CBT-10):
    /// every victim reads 0 avoidance while a non-melee
    /// cast runs or while stunned (`Unit.cpp:2693`,
    /// `:2712`, `:2738`). The `casts` map holds no melee
    /// casts — the next-swing slot lives in `melee_spells`,
    /// never in `casts` (`cast.rs:321-324`) — so the map
    /// read is the non-melee arm (`SpellCaster.cpp:1727-1745`,
    /// channeled/autorepeat/delayed refinements unmodeled).
    /// `UNIT_STATE_STUNNED` rides the shared unit state;
    /// `UNIT_STATE_PENDING_STUNNED` (`UnitDefines.h:421`)
    /// has no Rust counterpart — named residual, not modeled.
    fn victim_avoidance_zeroed(&self, guid: ObjectGuid) -> bool {
        if self.casts.contains_key(&guid) {
            return true;
        }
        self.unit_base(guid)
            .is_some_and(|u| u.has_unit_state(mangos_entities::unit::UNIT_STATE_STUNNED))
    }

    /// Dodge chance (`Unit::GetUnitDodgeChance`,
    /// `Unit.cpp:2691-2708`): 0 while casting or stunned,
    /// else the player percentage field, else 0 for totems,
    /// else 5.0 plus the creature `MOD_DODGE_PERCENT` (49)
    /// aura sum, floored at 0. Player arm untouched (DRV
    /// territory).
    #[allow(clippy::cast_precision_loss)]
    fn unit_dodge_chance(&self, guid: ObjectGuid) -> f32 {
        if self.victim_avoidance_zeroed(guid) {
            return 0.0;
        }
        if guid.is_player() {
            f32::from_bits(self.unit_value_u32(guid, offsets::PLAYER_DODGE_PERCENTAGE))
        } else if self
            .creatures
            .get(&guid)
            .is_some_and(|c| c.info.creature_type == CREATURE_TYPE_TOTEM)
        {
            0.0
        } else {
            (5.0 + self.total_aura_modifier(
                guid,
                mangos_spells::defines::aura::MOD_DODGE_PERCENT,
                None,
            ) as f32)
                .max(0.0)
        }
    }

    /// Parry chance (`Unit::GetUnitParryChance`,
    /// `Unit.cpp:2710-2734`): same victim-zero gate as
    /// dodge; creature arm 5.0 plus the `MOD_PARRY_PERCENT`
    /// (47) aura sum, floored at 0. Player `CanParry` +
    /// parry-weapon gates stay folded into the field read
    /// (no new inputs — DRV territory).
    #[allow(clippy::cast_precision_loss)]
    fn unit_parry_chance(&self, guid: ObjectGuid) -> f32 {
        if self.victim_avoidance_zeroed(guid) {
            return 0.0;
        }
        if guid.is_player() {
            f32::from_bits(self.unit_value_u32(guid, offsets::PLAYER_PARRY_PERCENTAGE))
        } else if self
            .creatures
            .get(&guid)
            .is_some_and(|c| c.info.creature_type == CREATURE_TYPE_TOTEM)
        {
            0.0
        } else {
            (5.0 + self.total_aura_modifier(
                guid,
                mangos_spells::defines::aura::MOD_PARRY_PERCENT,
                None,
            ) as f32)
                .max(0.0)
        }
    }

    /// Block chance (`Unit::GetUnitBlockChance`,
    /// `Unit.cpp:2736-2775`, JEF-510 EXC-CBT-10): same
    /// victim-zero gate as dodge/parry; players run the
    /// gated field read (C++ player arm, `Unit.cpp:2741-2763`)
    /// — the `can_block` latch plus a live unbroken
    /// offhand shield with a Block value, then
    /// `PLAYER_BLOCK_PERCENTAGE`. No sheath
    /// model exists in Rust (C++ reads 0 for
    /// `SHEATH_STATE_UNARMED`, `Unit.cpp:2751`),
    /// and the feral-form `OFF_ATTACK` arm
    /// (`SharedDefines.h:1469`) is not sensed,
    /// so both stay open residuals on the
    /// closed EXC-DRV-6; creatures add the
    /// `MOD_BLOCK_PERCENT` (51) aura sum to 5.0,
    /// floored at 0.
    #[allow(clippy::cast_precision_loss)]
    fn unit_block_chance(&self, guid: ObjectGuid) -> f32 {
        if self.victim_avoidance_zeroed(guid) {
            return 0.0;
        }
        if guid.is_player() {
            let latched = self
                .players
                .get(&guid)
                .is_some_and(|entry| entry.player.can_block);
            if latched && self.offhand_block_shield(guid) {
                f32::from_bits(self.unit_value_u32(guid, offsets::PLAYER_BLOCK_PERCENTAGE))
            } else {
                0.0
            }
        } else if self
            .creatures
            .get(&guid)
            .is_some_and(|c| c.info.creature_type == CREATURE_TYPE_TOTEM)
        {
            0.0
        } else {
            (5.0 + self.total_aura_modifier(
                guid,
                mangos_spells::defines::aura::MOD_BLOCK_PERCENT,
                None,
            ) as f32)
                .max(0.0)
        }
    }

    /// Live offhand-shield gate for the block
    /// reader (C++ `Unit.cpp:2757-2759`): slot 16
    /// holds an armor-class shield-subclass item
    /// with nonzero `Block` and unbroken
    /// durability. Mirrors the
    /// `equipped_bonuses` shield detector
    /// (`player.rs:846`) plus the Block-value
    /// and broken checks the oracle applies at
    /// read time (`Item.h:74`).
    fn offhand_block_shield(&self, guid: ObjectGuid) -> bool {
        let Some(entry) = self.players.get(&guid) else {
            return false;
        };
        entry.player.deferred.inventory.iter().any(|inv| {
            inv.bag == 0
                && inv.slot == SLOT_OFF_HAND
                && self
                    .stores
                    .item_prototypes
                    .get(inv.item.item_id)
                    .is_some_and(|proto| {
                        proto.class == 4
                            && proto.subclass == 6
                            && proto.block != 0
                            && !(proto.max_durability > 0 && inv.item.durability == 0)
                    })
        })
    }

    /// Shield block value (`Player::GetShieldBlockValue`,
    /// `Player.cpp:5178-5185`): the creature arm reads
    /// `level/2 + strength/20`; the player arm reads
    /// `(flat + strength/20 - 1) * pct`, floored at 0.
    /// The flat group is the item-`Block` register; the
    /// pct factor reads the dispatch-maintained
    /// type-150 sum.
    pub(crate) fn unit_block_value(&self, guid: ObjectGuid) -> u32 {
        if guid.is_player() {
            // Player shield-block value: flat group +
            // strength / 20 - 1, times the pct factor.
            let Some(entry) = self.players.get(&guid) else {
                return 0;
            };
            let value = (entry.player.shield_block_flat
                + entry.player.unit.stat(mangos_entities::unit::STAT_STRENGTH) / 20.0
                - 1.0)
                * (100.0 + entry.player.unit.pct_aura_shield_blockvalue)
                / 100.0;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                return if value < 0.0 { 0 } else { value as u32 };
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            self.unit_level(guid) / 2 + (self.unit_stat_f32(guid, 0) / 20.0) as u32
        }
    }

    pub(crate) fn unit_class_of(&self, guid: ObjectGuid) -> u32 {
        self.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_0) >> 8 & 0xFF
    }

    /// Stat word read oracle-true (`GetStat`, `Unit.h:390`:
    /// u32 -> float — stats are int words). DRV-14-finding
    /// remainder: the same `from_bits` wart DRV-14 fixed
    /// in `damage.rs` lived here, feeding this file's
    /// creature block-value arm.
    fn unit_stat_f32(&self, guid: ObjectGuid, stat: u16) -> f32 {
        let index = offsets::UNIT_FIELD_STAT0 + stat;
        #[allow(clippy::cast_precision_loss)]
        {
            self.unit_value_u32(guid, index) as f32
        }
    }

    /// Critical chance: players read the percentage
    /// field, creatures 5% plus their `MOD_CRIT_PERCENT`
    /// (52) aura sum (`Unit::GetUnitCriticalChance`,
    /// `Unit.cpp:2800-2802`, JEF-342), plus the victim
    /// `MOD_ATTACKER_MELEE_CRIT_CHANCE` (187) flat
    /// (`Unit.cpp:2808`, JEF-511; white swings are
    /// BASE/OFF melee, so the 188 ranged arm never
    /// fires here — it lives on the melee-spell path,
    /// JEF-507), plus the skill adjustment off the
    /// attacker's current weapon skill (JEF-519) against
    /// current victim defense (`GetDefenseSkillValue`,
    /// JEF-502; attacker-maxima cap residual).
    #[allow(clippy::cast_precision_loss)]
    fn unit_crit_chance(&self, attacker: ObjectGuid, victim: ObjectGuid, offhand: bool) -> f32 {
        let mut crit = if attacker.is_player() {
            f32::from_bits(self.unit_value_u32(attacker, offsets::PLAYER_CRIT_PERCENTAGE))
        } else {
            5.0 + self.total_aura_modifier(
                attacker,
                mangos_spells::defines::aura::MOD_CRIT_PERCENT,
                None,
            ) as f32
        };
        crit += self.total_aura_modifier(
            victim,
            mangos_spells::defines::aura::MOD_ATTACKER_MELEE_CRIT_CHANCE,
            None,
        ) as f32;
        // Victim defense reads current (JEF-502); the
        // `cappedSkillDiff` min-cap stays collapsed (attacker
        // maxima residual — coincides wherever weapon skill
        // sits at or below max).
        let skill_diff = self.attacker_weapon_skill(attacker, usize::from(offhand))
            - self.victim_defense_skill(victim, attacker);
        #[allow(clippy::cast_precision_loss)]
        {
            crit += if victim.is_player() || skill_diff > 0 {
                skill_diff as f32 * 0.04
            } else {
                skill_diff as f32 * 0.2
            };
        }
        crit.max(0.0)
    }

    /// Dual-wield off-hand presence (`Unit.cpp:472`
    /// `HaveOffhandWeapon`, player arm): an equipped
    /// off-hand item. Creatures stay main-hand only
    /// (no virtual-item runtime).
    pub(crate) fn have_offhand_weapon(&self, attacker: ObjectGuid) -> bool {
        self.players
            .get(&attacker)
            .is_some_and(|entry| entry.player.has_offhand_weapon)
    }

    /// Off-hand swing interval: the +1 attack-time
    /// field (mirrors the base-arm 2000 ms default).
    fn offhand_swing_time_ms(&self, attacker: ObjectGuid) -> u32 {
        let ms =
            f32::from_bits(self.unit_value_u32(attacker, offsets::UNIT_FIELD_BASEATTACKTIME + 1));
        if ms > 0.0 {
            #[allow(clippy::cast_possible_truncation)]
            {
                ms as u32
            }
        } else {
            2000
        }
    }

    /// `DelayAutoAttacks` push-out (`Unit.cpp:378-386`): each ready
    /// hand's timer goes to the 100 ms floor. Shared by the
    /// `NOT_IN_RANGE` arm (JEF-496) and the `BAD_FACING` arm (JEF-543
    /// arm 1); the spell-batching interval is unmodeled (instant
    /// casts apply synchronously), so this is the floor itself.
    fn delay_ready_swing_timers(
        &mut self,
        attacker: ObjectGuid,
        main_ready: bool,
        off_ready: bool,
    ) {
        if main_ready {
            if let Some(u) = self.unit_base_mut(attacker) {
                u.attack_timers[0] = 100;
            }
        }
        if off_ready {
            if let Some(u) = self.unit_base_mut(attacker) {
                u.attack_timers[1] = 100;
            }
        }
    }

    /// Ranged attack interval: the ranged attack-time field
    /// (`UNIT_FIELD_RANGEDATTACKTIME`, `Unit.h:421` + `Unit.cpp:501`
    /// net to the field word on reset; JEF-492 Opt-3 base value).
    fn ranged_attack_time_ms(&self, attacker: ObjectGuid) -> u32 {
        let ms =
            f32::from_bits(self.unit_value_u32(attacker, offsets::UNIT_FIELD_RANGEDATTACKTIME));
        if ms > 0.0 {
            #[allow(clippy::cast_possible_truncation)]
            {
                ms as u32
            }
        } else {
            2000
        }
    }

    /// Ranged readiness (`Unit::IsAttackReady(RANGED_ATTACK)`,
    /// `Unit.cpp:9378`; JEF-492 Opt-3 read, no auto-shot machine).
    #[must_use]
    pub fn is_ranged_attack_ready(&self, attacker: ObjectGuid) -> bool {
        self.unit_base(attacker)
            .is_some_and(|u| u.ranged_attack_timer == 0)
    }

    /// Swing facing check (`CanAutoAttackTarget` `BAD_FACING` arm,
    /// `Unit.cpp:369-373`, EXC-TMR-7 arm 1, JEF-543): beyond 1.4yd
    /// 2D center distance the victim must lie inside the attacker's
    /// 2*PI/3 front arc, else the swing is denied. Center positions
    /// only (no radii, `SizeFactor::None`) + `has_in_arc`, mirroring
    /// `is_facing_target` with the swing arc (cast facing uses PI).
    /// Missing positions fail open (no gate); the reach arm already
    /// refused positionless pairs via `can_reach_melee`.
    fn swing_has_bad_facing(&self, attacker: ObjectGuid, victim: ObjectGuid) -> bool {
        let (Some(apos), Some(vpos)) = (self.unit_position(attacker), self.unit_position(victim))
        else {
            return false;
        };
        if crate::visibility::dist2d(apos, vpos) <= 1.4 {
            return false;
        }
        !self.has_in_arc(attacker, victim, 2.0 * std::f32::consts::PI / 3.0)
    }

    /// Ranged timer reset (`Unit::ResetAttackTimer(RANGED_ATTACK)`,
    /// `Unit.cpp:501`; JEF-492 Opt-3 base value, no auto-shot machine).
    pub fn reset_ranged_attack_timer(&mut self, attacker: ObjectGuid) {
        let ms = self.ranged_attack_time_ms(attacker);
        if let Some(u) = self.unit_base_mut(attacker) {
            u.ranged_attack_timer = ms;
        }
    }

    /// Melee attacking state: each ready hand
    /// swings on its own timer (`Unit.cpp:395-428`
    /// independent hands; JEF-321).
    pub(crate) fn update_melee_attacking(&mut self, attacker: ObjectGuid) {
        // A dead attacker stops even with no victim
        // (the slot must clear: `SetDeathState` →
        // `CombatStop` → `AttackStop`, `Unit.cpp:7421+4797`;
        // JEF-474). Victimless `attack_stop` is otherwise
        // a no-op, so live behavior is unchanged.
        if !self.unit_is_alive(attacker) {
            self.attack_stop(attacker);
            return;
        }
        let Some(victim) = self.unit_base_mut(attacker).and_then(|u| u.melee_victim) else {
            return;
        };
        if !self.unit_is_alive(victim) {
            self.attack_stop(attacker);
            return;
        }
        // Casting units do not swing.
        if self.casts.contains_key(&attacker) {
            return;
        }
        // Script melee toggle + fleeing creatures do
        // not swing.
        if attacker.is_creature()
            && self
                .ai
                .get(&attacker)
                .is_some_and(|ai| !ai.melee_enabled || ai.flee_until_ms > self.now_ms)
        {
            return;
        }
        let main_ready = self
            .unit_base(attacker)
            .is_some_and(|u| u.attack_timers[0] == 0);
        let off_ready = self.have_offhand_weapon(attacker)
            && self
                .unit_base(attacker)
                .is_some_and(|u| u.attack_timers[1] == 0);
        if !main_ready && !off_ready {
            return;
        }
        if !self.can_reach_melee(attacker, victim) {
            // `Unit.cpp:378-386` (`DelayAutoAttacks`) on the
            // `ATTACK_RESULT_NOT_IN_RANGE` arm (`:433`, JEF-496):
            // a swing attempt vs an out-of-reach victim pushes
            // each ready timer out instead of retrying at 0. The
            // spell-batching interval is unmodeled (instant casts
            // apply synchronously, `spells.rs`), so this is the
            // 100 ms floor. The cant-attack arm (`:447`) stays
            // unmodeled (EXC-TMR-6 narrowed); the facing arm
            // (`:440`) is modeled below (EXC-TMR-7 arm 1).
            self.delay_ready_swing_timers(attacker, main_ready, off_ready);
            return;
        }
        // Facing gate (`CanAutoAttackTarget` BAD_FACING arm,
        // `Unit.cpp:369-373` + `:438-444`, EXC-TMR-7 arm 1,
        // JEF-543): a swing attempt at an unfaced victim pushes
        // each ready timer out via `DelayAutoAttacks`
        // (`:378-386`) and suppresses the swing this tick —
        // before the extra-attack drain and before the queued
        // next-swing fire (`AttackerStateUpdate` runs only on
        // the OK arm, so the fire path needs no separate gate;
        // the extra queue and melee-spell slot survive the tick).
        // Arm 2 (creature offhand, EXC-TMR-8) stays untouched.
        if self.swing_has_bad_facing(attacker, victim) {
            self.delay_ready_swing_timers(attacker, main_ready, off_ready);
            return;
        }
        // Extra-attack drain (`Unit.cpp:284-301`, JEF-494): a
        // queued count fires here, on the main-hand slot only,
        // preempting the normal swing for this tick (C++ drains
        // in `Update` and resets the BASE timer, so no normal
        // swing follows). Off-hand and extra-attack swings
        // never drain the queue (the `:2164` `!extra` arm —
        // the 474 (b)(c) mirror); the next-swing melee-spell
        // slot (`:2168-2174`, JEF-474) fires only in the
        // main-hand non-extra arm below.
        // Deviation noted in READY: C++ drains with no
        // timer-readiness gate, so a queue set while the main
        // timer runs still fires that tick; Rust waits for the
        // next main-ready tick (bounded by one swing interval,
        // no golden stages it).
        let mut extra_drained = false;
        if main_ready
            && self
                .unit_base(attacker)
                .is_some_and(|u| u.extra_attacks > 0)
        {
            while self
                .unit_base(attacker)
                .is_some_and(|u| u.extra_attacks > 0)
            {
                self.melee_swing(attacker, victim, false);
                if let Some(u) = self.unit_base_mut(attacker) {
                    if u.extra_attacks > 0 {
                        u.extra_attacks -= 1;
                    }
                }
            }
            let swing_ms = self.swing_time_ms(attacker);
            if let Some(u) = self.unit_base_mut(attacker) {
                u.attack_timers[0] = swing_ms;
            }
            extra_drained = true;
        }
        if main_ready && !extra_drained {
            // Same-tick separation (`Unit.cpp:408-416`,
            // JEF-542): a main-hand swing pushes a nearly-ready
            // off-hand timer out to the 200 ms display floor
            // before swinging (floor only, never hastens).
            if self.have_offhand_weapon(attacker) {
                if let Some(u) = self.unit_base_mut(attacker) {
                    if u.attack_timers[1] < 200 {
                        u.attack_timers[1] = 200;
                    }
                }
            }
            let swing_ms = self.swing_time_ms(attacker);
            if let Some(u) = self.unit_base_mut(attacker) {
                u.attack_timers[0] = swing_ms;
            }
            if !self.fire_queued_melee_spell(attacker, victim) {
                self.melee_swing(attacker, victim, false);
            }
        }
        // Off-hand swing (`Unit.cpp:419-427`): same
        // victim and reach check, off-hand timer and
        // damage, when dual-wielding — independent of
        // the main hand (JEF-321). Readiness is re-checked
        // here (not the stale entry flag): a main-hand swing
        // this same tick pushes the off-hand timer to the
        // display floor first (JEF-542).
        if self.have_offhand_weapon(attacker)
            && self
                .unit_base(attacker)
                .is_some_and(|u| u.attack_timers[1] == 0)
        {
            // Same-tick separation, off-hand half
            // (`Unit.cpp:419-424`): an off-hand swing pushes a
            // nearly-ready main timer out to 200 ms.
            if let Some(u) = self.unit_base_mut(attacker) {
                if u.attack_timers[0] < 200 {
                    u.attack_timers[0] = 200;
                }
            }
            let off_ms = self.offhand_swing_time_ms(attacker);
            if let Some(u) = self.unit_base_mut(attacker) {
                u.attack_timers[1] = off_ms;
            }
            self.melee_swing(attacker, victim, true);
        }
    }

    /// Next-swing fire attempt (`Unit::AttackerStateUpdate`,
    /// `Unit.cpp:2168-2175`; JEF-474 slice A): the main-hand
    /// NON-extra swing fires the queued melee spell,
    /// retargeted at the swing victim, and a fired spell
    /// suppresses the white swing. Off-hand and extra swings
    /// never reach this call site, so the slot survives them
    /// (legs b/c). Returns whether a spell fired.
    fn fire_queued_melee_spell(&mut self, attacker: ObjectGuid, victim: ObjectGuid) -> bool {
        if let Some(mut queued) = self.melee_spells.remove(&attacker) {
            queued.target = CastTarget::Unit(victim);
            self.execute_cast(attacker, queued);
            true
        } else {
            false
        }
    }

    fn swing_time_ms(&self, attacker: ObjectGuid) -> u32 {
        let ms = f32::from_bits(self.unit_value_u32(attacker, offsets::UNIT_FIELD_BASEATTACKTIME));
        if ms > 0.0 {
            #[allow(clippy::cast_possible_truncation)]
            {
                ms as u32
            }
        } else {
            2000
        }
    }

    /// Melee damage + outcome roll + deal-damage subset.
    ///
    /// Chances are integer hundredths over a 0..9999 roll.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::too_many_lines
    )]
    /// Armor-reduced melee base damage before outcome
    /// modifiers: the row sum over [`Self::melee_row_damages`].
    pub(crate) fn melee_base_damage(
        &mut self,
        attacker: ObjectGuid,
        victim: ObjectGuid,
        offhand: bool,
    ) -> u32 {
        self.melee_row_damages(attacker, victim, offhand)
            .iter()
            .map(|row| row.1)
            .sum()
    }

    /// Live damage-row count for a swing
    /// (`m_weaponDamageCount`, `Unit.cpp:1319`): feral
    /// forms swing one row; everyone else the stored
    /// count (creatures never equip, so theirs stays
    /// the 1 default).
    fn melee_row_count(&self, attacker: ObjectGuid, offhand: bool) -> usize {
        let att = usize::from(offhand);
        let count = self
            .unit_base(attacker)
            .map_or(1, |u| u.weapon_damage_count[att.min(2)]);
        if count <= 1 {
            return 1;
        }
        if attacker.is_player() && self.unit_is_feral(attacker) {
            return 1;
        }
        usize::from(count)
    }

    /// Feral-form check (the `IsNoWeaponShapeShift`
    /// arm): cat/bear/direbear read the form byte
    /// (`UNIT_FIELD_BYTES_1` byte 2; values shared with
    /// the entities weapon-skill arm).
    fn unit_is_feral(&self, guid: ObjectGuid) -> bool {
        self.unit_base(guid).is_some_and(|u| {
            matches!(
                u.world
                    .object
                    .values()
                    .get_byte(offsets::UNIT_FIELD_BYTES_1, 2),
                1 | 5 | 8
            )
        })
    }

    /// Attacker melee school (`GetMeleeDamageSchoolMask`,
    /// `SpellCaster.cpp:848` + `Creature.h:234`): creatures
    /// swing their template `damage_school`
    /// (`Creature.cpp:553`); players here (feral — the only
    /// non-row-school player arm, `Unit.cpp:1325`) and pets
    /// (post-1.9 `NORMAL`, `Pet.cpp:1292`) swing `NORMAL`,
    /// the base-class default. Shared thread for
    /// the DRV-23 armor gate (`Unit.cpp:1341`) and the
    /// CBT-12 elemblock gate (`Unit.cpp:2343`, JEF-512).
    fn melee_damage_school(&self, attacker: ObjectGuid) -> u32 {
        if attacker.is_player() || self.is_pet(attacker) {
            return mangos_spells::defines::school::NORMAL;
        }
        self.creatures
            .get(&attacker)
            .map_or(mangos_spells::defines::school::NORMAL, |c| {
                c.info.damage_school
            })
    }

    /// Row schools for a swing (`Unit.cpp:1325`): players
    /// read the stored row schools; creatures and feral
    /// forms swing [`Self::melee_damage_school`].
    fn melee_row_schools(&self, attacker: ObjectGuid, offhand: bool, count: usize) -> Vec<u32> {
        let att = usize::from(offhand);
        if attacker.is_player() && !self.unit_is_feral(attacker) {
            if let Some(u) = self.unit_base(attacker) {
                return u.weapon_damage_school[att.min(2)]
                    .iter()
                    .take(count)
                    .copied()
                    .collect();
            }
        }
        vec![self.melee_damage_school(attacker); count]
    }

    /// Zero-damage rows with live schools + count for
    /// non-damaging outcomes (`SendAttackStateUpdate`
    /// still sends every row, `Unit.cpp:4545-4554`).
    fn zero_swing_rows(&self, attacker: ObjectGuid, offhand: bool) -> Vec<(u32, u32)> {
        let count = self.melee_row_count(attacker, offhand);
        self.melee_row_schools(attacker, offhand, count)
            .into_iter()
            .map(|school| (school, 0))
            .collect()
    }

    /// Per-row (school, damage) for a swing
    /// (`Unit::CalculateMeleeDamage`, `Unit.cpp:1319-1349`):
    /// row 0 rolls the update fields (the `CalculateDamage`
    /// field path, `:2427-2447`); rows 1+ roll the indexed
    /// calc with its AP term zeroed. Armor reduces
    /// `NORMAL`-school rows only (the `:1341` gate, per-row
    /// inside the count loop — DRV-23 CLOSED); elemental
    /// rows pass through. Per-row immunity (`:1327`)
    /// stays unmodeled: Rust has no melee immunity check
    /// at all, single-row included.
    pub(crate) fn melee_row_damages(
        &mut self,
        attacker: ObjectGuid,
        victim: ObjectGuid,
        offhand: bool,
    ) -> Vec<(u32, u32)> {
        let count = self.melee_row_count(attacker, offhand);
        let schools = self.melee_row_schools(attacker, offhand, count);
        let att = usize::from(offhand);
        // Field range roll, then armor, then dither.
        let (min_field, max_field) = if offhand {
            (
                offsets::UNIT_FIELD_MINOFFHANDDAMAGE,
                offsets::UNIT_FIELD_MAXOFFHANDDAMAGE,
            )
        } else {
            (offsets::UNIT_FIELD_MINDAMAGE, offsets::UNIT_FIELD_MAXDAMAGE)
        };
        let victim_armor = self.unit_resistance(victim, 0);
        let attacker_level = self.unit_level(attacker);
        // Attacker armor penetration (live 123 NORMAL-mask
        // sum, `SpellCaster.cpp:856-858`), hoisted above
        // the rng borrows.
        let penetration = self.total_aura_modifier(
            attacker,
            mangos_spells::defines::aura::MOD_TARGET_RESISTANCE,
            Some(1 << mangos_spells::defines::school::NORMAL),
        );
        let mut rows = Vec::with_capacity(count);
        for (i, school) in schools.iter().enumerate() {
            let (min_dmg, max_dmg) = if i == 0 {
                (
                    f32::from_bits(self.unit_value_u32(attacker, min_field)),
                    f32::from_bits(self.unit_value_u32(attacker, max_field)),
                )
            } else {
                self.unit_base(attacker)
                    .map_or((0.0, 0.0), |u| u.calculate_min_max_damage_indexed(att, i))
            };
            let (lo, hi) = if min_dmg > max_dmg {
                (max_dmg, min_dmg)
            } else {
                (min_dmg, max_dmg)
            };
            // Float range roll, armor, then ditheru
            // (`Unit.cpp:1344`): stochastic rounding after
            // armor. Dithering before armor plus a
            // truncating cast collapsed every sub-2.0 roll
            // to 1 (JEF-268).
            let rolled = self
                .rng
                .frand(lo.max(0.0), if hi == 0.0 { 5.0 } else { hi });
            // Armor reduces NORMAL-school rows only
            // (`Unit.cpp:1341`, per-row inside the count
            // loop); elemental rows pass through.
            let reduced = if *school == mangos_spells::defines::school::NORMAL {
                mangos_spells::armor_reduced_damage(
                    rolled,
                    victim_armor,
                    penetration,
                    attacker_level,
                )
            } else {
                rolled
            };
            rows.push((*school, mangos_spells::ditheru(reduced, self.spell_rng())));
        }
        rows
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::too_many_lines
    )]
    fn melee_swing(&mut self, attacker: ObjectGuid, victim: ObjectGuid, offhand: bool) {
        // Victim creature in evade mode: MELEE_HIT_EVADE.
        if victim.is_creature() && self.ai.get(&victim).is_some_and(|ai| ai.evading) {
            let rows = self.zero_swing_rows(attacker, offhand);
            self.send_attacker_state(
                attacker,
                victim,
                HITINFO_MISS | HITINFO_AFFECTS_VICTIM | HITINFO_SWINGNOHITSOUND,
                0,
                VICTIMSTATE_EVADES,
                0,
                &rows,
            );
            return;
        }

        let victim_level = self.unit_level(victim);
        // Attacker weapon reads current (JEF-519). The
        // dodge/parry/block bands difference it against victim
        // maxima (`Unit.cpp:2241-2243`, max-based); the glance
        // band reads current victim defense (JEF-502,
        // `GetDefenseSkillValue`, `Unit.cpp:2239`) uncapped on
        // the weapon side (attacker-maxima residual); the crush
        // band reads the attacker weapon against capped current
        // defense (`min(victimDefense, victimMax)`,
        // `Unit.cpp:2399-2403`, attacker-maxima residual).
        let attacker_weapon = self.attacker_weapon_skill(attacker, usize::from(offhand));
        let victim_max = self.skill_max_for_level(victim);
        let skill_diff = attacker_weapon - victim_max;
        let victim_defense = self.victim_defense_skill(victim, attacker);
        let glancing_diff = victim_defense - attacker_weapon;
        let crush_diff = attacker_weapon - victim_defense.min(victim_max);
        // Hundredths (the dual-wield penalty rides inside
        // `melee_miss_chance`).
        let miss_c = (self.melee_miss_chance(attacker, victim, offhand) * 100.0) as i32;
        let mut dodge_c = (self.unit_dodge_chance(victim) * 100.0) as i32;
        // JEF-343: C++ `RollMeleeOutcomeAgainst` (`Unit.cpp:2294` parry,
        // `:2341` block) enters those bands only when the base chance is
        // positive; the skill adjustment runs inside. A zero base boosted
        // by a downhill difference must not parry/block.
        let parry_base = (self.unit_parry_chance(victim) * 100.0) as i32;
        let mut parry_c = parry_base;
        let block_base = (self.unit_block_chance(victim) * 100.0) as i32;
        let mut block_c = block_base;
        let crit_c = (self.unit_crit_chance(attacker, victim, offhand) * 100.0) as i32;

        let low_level_scale = |chance: i32| -> i32 {
            if !victim.is_player() && victim_level < 10 {
                (chance as f32 * victim_level as f32 / 10.0) as i32
            } else {
                chance
            }
        };
        dodge_c -= if victim.is_player() {
            4 * skill_diff
        } else {
            10 * skill_diff
        };
        dodge_c = low_level_scale(dodge_c);
        parry_c -= if victim.is_player() {
            4 * skill_diff
        } else if skill_diff < -10 {
            60 * skill_diff
        } else {
            20 * skill_diff
        };
        parry_c = low_level_scale(parry_c);
        block_c -= if victim.is_player() {
            4 * skill_diff
        } else {
            10 * skill_diff
        };
        if !victim.is_player() && block_c > 500 {
            block_c = 500;
        }
        block_c = low_level_scale(block_c);

        // JEF-344: C++ `RollMeleeOutcomeAgainst` (`Unit.cpp:2313-2314`)
        // glances only for (player || pet) attackers against non-player,
        // non-pet, non-totem victims. Pets swing as `UNIT` guids tracked
        // in the pets map (`HighGuid::PET` is never minted), so the
        // managed-pet predicate is `self.is_pet`, matching the
        // `melee_damage_school` thread (`ai.rs:3370`).
        let attacker_is_pet = self.is_pet(attacker);
        let victim_is_pet = self.is_pet(victim);
        let victim_is_totem = self
            .creatures
            .get(&victim)
            .is_some_and(|c| c.info.creature_type == CREATURE_TYPE_TOTEM);
        let glancing_c = if (attacker.is_player() || attacker_is_pet)
            && !victim.is_player()
            && !victim_is_pet
            && !victim_is_totem
        {
            // (10 + (current defense - weapon) * 2) percent
            // (JEF-502; the C++ weapon cap at max is an
            // attacker-maxima residual).
            ((10 + glancing_diff * 2) * 100).clamp(0, 4000)
        } else {
            0
        };
        // JEF-513: C++ `RollMeleeOutcomeAgainst`
        // (`Objects/Unit.cpp:2383-2410`) crushes only for non-player,
        // non-pet autoattackers whose `NO_CRUSHING_BLOWS` static-2
        // bit is clear. `ALWAYS_CRUSH` forces the crush outright
        // once the roll reaches the crush position, encoded here as
        // a `10000` band (every roll in `0..9999` wins past the
        // earlier bands). Capped-defense arm (JEF-502): the port
        // differences the attacker weapon against
        // `min(current victimDefense, victimMax)`; C++ differences
        // attacker *max* against the same cap (attacker-maxima
        // residual, named not modeled). Residuals, named not
        // modeled: boss-aware attacker maxima (`GetLevelForTarget`,
        // boss attacker vs near-level victims diverges) and
        // `!SpellCasted` (vacuous on this autoattack path). Pets
        // reuse the JEF-344 `attacker_is_pet` input.
        let attacker_always_crush = self
            .creatures
            .get(&attacker)
            .is_some_and(|c| c.info.flags_extra & FLAG_EXTRA_ALWAYS_CRUSH != 0);
        let attacker_no_crushing = self
            .creatures
            .get(&attacker)
            .is_some_and(|c| c.info.static_flags2 & STATIC_FLAG2_NO_CRUSHING_BLOWS != 0);
        let crushing_c = if attacker.is_player() || attacker_is_pet || attacker_no_crushing {
            0
        } else if attacker_always_crush {
            10_000
        } else if crush_diff >= 15 {
            crush_diff * 200 - 1500
        } else {
            0
        };

        let no_parry = self
            .creatures
            .get(&victim)
            .is_some_and(|c| c.info.flags_extra & 0x0000_0004 != 0);
        let no_block = self
            .creatures
            .get(&victim)
            .is_some_and(|c| c.info.flags_extra & 0x0000_0010 != 0);
        // CBT-12 elemblock gate (`Unit.cpp:2343`): elemental
        // creature melee is unblockable. Players and pets
        // swing `NORMAL` on the shared
        // [`Self::melee_damage_school`] thread, so the
        // single school conjunct below is the whole gate.
        let att_school_normal =
            self.melee_damage_school(attacker) == mangos_spells::defines::school::NORMAL;
        // JEF-504b: C++ `RollMeleeOutcomeAgainst` (`Unit.cpp:2268-2294`,
        // `fromBehind = !pVictim.HasInArc(this)`, default PI arc)
        // suppresses dodge for player victims and parry/block for every
        // victim from behind. Same PI-arc `has_in_arc` read as the
        // melee-spell path; the dodge gate is white-specific (any player
        // victim), unlike the melee-spell PvP-only arm. This closes
        // EXC-CBT-4 (the whole behind block is dodge/parry/block; the
        // white crit band has no rear arm in C++). Missing positions read
        // as behind (shared `has_in_arc` fail-closed shape).
        let from_behind = !self.has_in_arc(victim, attacker, std::f32::consts::PI);

        #[allow(clippy::cast_possible_wrap)]
        let roll = self.rng.urand(0, 9999) as i32;
        // Cumulative bands in outcome order.
        let bands: [(bool, i32, MeleeOutcome); 7] = [
            (miss_c > 0, miss_c, MeleeOutcome::Miss),
            (
                dodge_c > 0 && !(victim.is_player() && from_behind),
                dodge_c,
                MeleeOutcome::Dodge,
            ),
            (
                parry_base > 0 && !no_parry && parry_c > 0 && !from_behind,
                parry_c,
                MeleeOutcome::Parry,
            ),
            (glancing_c > 0, glancing_c, MeleeOutcome::Glancing),
            (
                block_base > 0 && !no_block && att_school_normal && block_c > 0 && !from_behind,
                block_c,
                MeleeOutcome::Block,
            ),
            (crit_c > 0, crit_c, MeleeOutcome::Crit),
            (crushing_c > 0, crushing_c, MeleeOutcome::Crushing),
        ];
        let mut sum = 0i32;
        let mut outcome = MeleeOutcome::Normal;
        for (enabled, width, kind) in bands {
            if !enabled {
                continue;
            }
            sum += width;
            if roll < sum {
                outcome = kind;
                break;
            }
        }
        // JEF-504a: C++ `RollMeleeOutcomeAgainst`
        // (`Unit.cpp:2261-2266`) always crits a sitting player
        // victim with positive crit chance (or any creature
        // attacker) right after the miss band. Rear-arc rules
        // (EXC-CBT-4) are gated on the bands below (JEF-504b).
        if outcome != MeleeOutcome::Miss
            && victim.is_player()
            && (crit_c > 0 || !attacker.is_player())
            && !self
                .unit_base(victim)
                .is_some_and(mangos_entities::unit::UnitBase::is_standing_up)
        {
            outcome = MeleeOutcome::Crit;
        }

        match outcome {
            MeleeOutcome::Miss => {
                self.raise_melee_procs(attacker, victim, proc_ex::MISS, 0, offhand);
                let rows = self.zero_swing_rows(attacker, offhand);
                self.send_attacker_state(
                    attacker,
                    victim,
                    HITINFO_MISS | HITINFO_AFFECTS_VICTIM,
                    0,
                    VICTIMSTATE_UNAFFECTED,
                    0,
                    &rows,
                );
                return;
            }
            MeleeOutcome::Dodge => {
                if attacker != victim {
                    let clean = self.melee_base_damage(attacker, victim, offhand);
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                    self.reward_rage(attacker, (clean as f32 * 0.75) as u32, true);
                }
                self.raise_melee_procs(attacker, victim, proc_ex::DODGE, 0, offhand);
                let rows = self.zero_swing_rows(attacker, offhand);
                self.send_attacker_state(
                    attacker,
                    victim,
                    HITINFO_AFFECTS_VICTIM,
                    0,
                    VICTIMSTATE_DODGE,
                    0,
                    &rows,
                );
                return;
            }
            MeleeOutcome::Parry => {
                if attacker != victim {
                    let clean = self.melee_base_damage(attacker, victim, offhand);
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                    self.reward_rage(attacker, (clean as f32 * 0.75) as u32, true);
                }
                self.raise_melee_procs(attacker, victim, proc_ex::PARRY, 0, offhand);
                // Parry hasten (`Unit.cpp:1604-1638`, JEF-493): the
                // victim's nearer swing timer hastens by 40% of its
                // interval, floored at 20% remaining. Off-hand when
                // armed and strictly nearer, else main-hand.
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                {
                    let (base_remaining, off_remaining) = self
                        .unit_base(victim)
                        .map_or((0, 0), |u| (u.attack_timers[0], u.attack_timers[1]));
                    let use_offhand =
                        self.have_offhand_weapon(victim) && off_remaining < base_remaining;
                    if use_offhand {
                        let base_interval = self.offhand_swing_time_ms(victim) as f32;
                        let percent20 = base_interval * 0.20;
                        let percent60 = 3.0 * percent20;
                        let remaining = off_remaining as f32;
                        if remaining > percent20 && remaining <= percent60 {
                            if let Some(u) = self.unit_base_mut(victim) {
                                u.attack_timers[1] = percent20 as u32;
                            }
                        } else if remaining > percent60 {
                            let hastened = (remaining - 2.0 * percent20).max(0.0);
                            if let Some(u) = self.unit_base_mut(victim) {
                                u.attack_timers[1] = hastened as u32;
                            }
                        }
                    } else {
                        let base_interval = self.swing_time_ms(victim) as f32;
                        let percent20 = base_interval * 0.20;
                        let percent60 = 3.0 * percent20;
                        let remaining = base_remaining as f32;
                        if remaining > percent20 && remaining <= percent60 {
                            if let Some(u) = self.unit_base_mut(victim) {
                                u.attack_timers[0] = percent20 as u32;
                            }
                        } else if remaining > percent60 {
                            let hastened = (remaining - 2.0 * percent20).max(0.0);
                            if let Some(u) = self.unit_base_mut(victim) {
                                u.attack_timers[0] = hastened as u32;
                            }
                        }
                    }
                }
                let rows = self.zero_swing_rows(attacker, offhand);
                self.send_attacker_state(
                    attacker,
                    victim,
                    HITINFO_AFFECTS_VICTIM,
                    0,
                    VICTIMSTATE_PARRY,
                    0,
                    &rows,
                );
                return;
            }
            _ => {}
        }

        let mut rows = self.melee_row_damages(attacker, victim, offhand);
        let mut total: u32 = rows.iter().map(|row| row.1).sum();

        let mut hit_info = if offhand {
            HITINFO_LEFTSWING | HITINFO_AFFECTS_VICTIM
        } else {
            HITINFO_AFFECTS_VICTIM
        };
        let mut victim_state = VICTIMSTATE_NORMAL;
        let mut blocked_amount = 0u32;
        match outcome {
            MeleeOutcome::Crit => {
                hit_info |= HITINFO_CRITICALHIT;
                // Per-row double, total re-summed
                // (`Unit.cpp:1421-1424`).
                for row in &mut rows {
                    row.1 = (row.1 as f32 * 2.0) as u32;
                }
                total = rows.iter().map(|row| row.1).sum();
            }
            MeleeOutcome::Glancing => {
                hit_info |= HITINFO_GLANCING;
                // Baeza reduction band.
                let diff = -skill_diff as f32;
                let mut low = 1.3 - 0.05 * diff;
                let mut high = 1.2 - 0.03 * diff;
                let (mut low_cap, high_cap) = (0.91f32, 0.99f32);
                if matches!(self.unit_class_of(attacker), 5 | 8 | 9) {
                    low -= 0.7;
                    high -= 0.3;
                    low_cap = 0.6;
                }
                low = low.clamp(0.01, low_cap);
                high = high.clamp(0.2, high_cap);
                let reduce = self.rng.frand(low, high.max(low));
                for row in &mut rows {
                    row.1 = (reduce * row.1 as f32) as u32;
                }
                total = rows.iter().map(|row| row.1).sum();
            }
            MeleeOutcome::Crushing => {
                hit_info |= HITINFO_CRUSHING;
                // Per-row 150% (`Unit.cpp:1524-1527`).
                for row in &mut rows {
                    row.1 += row.1 / 2;
                }
                total = rows.iter().map(|row| row.1).sum();
            }
            MeleeOutcome::Block => {
                blocked_amount = self.unit_block_value(victim);
                // Block eats row 0 only (`Unit.cpp:1456-1466`).
                if blocked_amount >= rows[0].1 {
                    blocked_amount = rows[0].1;
                    victim_state = VICTIMSTATE_BLOCKS;
                }
                total -= blocked_amount;
                rows[0].1 -= blocked_amount;
            }
            _ => {}
        }

        // Melee damage auras: attacker percent-Done
        // (normal school mask) then the white-swing
        // Taken arm — flat melee + flat school-mask
        // terms times the Taken pct arms
        // (`MeleeDamageBonusTaken`, `Unit.cpp:5837`).
        if total > 0 {
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            {
                let done_pct = self.total_aura_multiplier(
                    attacker,
                    mangos_spells::defines::aura::MOD_DAMAGE_PERCENT_DONE,
                    Some(1),
                );
                for row in &mut rows {
                    row.1 = (row.1 as f32 * done_pct) as u32;
                }
                total = rows.iter().map(|row| row.1).sum();
            }
        }
        if total > 0 {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            {
                for row in &mut rows {
                    row.1 = self.white_swing_damage_taken(victim, row.1 as f32) as u32;
                }
                total = rows.iter().map(|row| row.1).sum();
            }
        }
        if total > 0 {
            self.deal_damage(attacker, victim, total, false);
            // Damage shields: the victim's damage-shield
            // auras reflect their amount to the attacker
            // (spell hit/immunity rolls and damage-done
            // bonuses unmodeled).
            let shields: Vec<(u32, i32)> = self
                .aura_holders(victim)
                .iter()
                .flat_map(|h| {
                    h.effects
                        .iter()
                        .flatten()
                        .filter(|e| e.aura_type == mangos_spells::defines::aura::DAMAGE_SHIELD)
                        .map(move |e| (h.spell_id, e.amount))
                })
                .collect();
            for (spell_id, amount) in shields {
                if amount > 0 && self.unit_is_alive(victim) {
                    let school_id = self.stores.spells.get(spell_id).map_or(0, |s| s.school);
                    #[allow(clippy::cast_sign_loss)]
                    self.deal_damage_school(
                        victim,
                        attacker,
                        amount as u32,
                        false,
                        school_id,
                        None,
                    );
                }
            }
        }
        let swing_ex = match outcome {
            MeleeOutcome::Crit => proc_ex::CRITICAL_HIT,
            MeleeOutcome::Block => proc_ex::BLOCK,
            _ => proc_ex::NORMAL_HIT,
        };
        self.raise_melee_procs(attacker, victim, swing_ex, total, offhand);
        self.send_attacker_state(
            attacker,
            victim,
            hit_info,
            total,
            victim_state,
            blocked_amount,
            &rows,
        );
    }

    /// Melee-spell hit result (`MeleeSpellHitResult`,
    /// `SpellCaster.cpp:375`): miss, mechanic resist,
    /// then dodge/parry/block on one 0..9999 roll.
    /// Crit is not rolled here (damage-phase only, and
    /// possibly combined with block). Returns the
    /// `SpellMissInfo` byte (`SpellDefines.h:162`).
    /// Caster weapon reads current through the
    /// combat-range/weapon-class gate (JEF-519;
    /// non-weapon spells read maxima); the avoidance bands
    /// difference maxima while the miss band reads current
    /// victim defense (`GetDefenseSkillValue`, JEF-502);
    /// player parry rides the materialized percentage (zero
    /// without the passive, so the band stays shut); player
    /// block rides the gated field read (see
    /// `unit_block_chance`).
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        clippy::too_many_lines
    )]
    pub(crate) fn melee_spell_hit_result(
        &mut self,
        caster: ObjectGuid,
        victim: ObjectGuid,
        spell: &mangos_spells::SpellEntry,
        applied_mods: Option<&mut Vec<(u32, u8)>>,
    ) -> u8 {
        use mangos_spells::defines::{aura as aura_type, dmg_class};
        /// `SPELL_ATTR_NO_ACTIVE_DEFENSE`
        /// (`SpellDefines.h:798`): cannot be
        /// dodged/parried/blocked.
        const NO_ACTIVE_DEFENSE: u32 = 0x0020_0000;
        /// `SPELL_ATTR_EX3_COMPLETELY_BLOCKED`
        /// (`SpellDefines.h:893`): block prevents all
        /// effects (rolled as a miss, not partial).
        const COMPLETELY_BLOCKED: u32 = 0x0000_0008;
        const MISS: u8 = crate::spells::SPELL_MISS_MISS;
        const RESIST: u8 = crate::spells::SPELL_MISS_RESIST;
        const DODGE: u8 = crate::spells::SPELL_MISS_DODGE;
        const PARRY: u8 = crate::spells::SPELL_MISS_PARRY;
        const BLOCK: u8 = crate::spells::SPELL_MISS_BLOCK;
        const NONE: u8 = crate::spells::SPELL_MISS_NONE;
        let ranged = spell.dmg_class == dmg_class::RANGED;
        // Caster weapon gate (`SpellCaster.cpp:381`, JEF-519):
        // combat-range or weapon-class spells read the current
        // weapon skill (ranged arm for ranged spells); every
        // other spell reads the level maxima. This max-based
        // diff feeds the dodge/parry/block bands (`:448-449/452`
        // over victim max); the miss band reads current defense
        // through `melee_spell_hit_chance` (JEF-502).
        let caster_weapon = if spell.range_index == SPELL_RANGE_IDX_COMBAT
            || spell.equipped_item_class == ITEM_CLASS_WEAPON as i32
        {
            self.attacker_weapon_skill(caster, if ranged { 2 } else { 0 })
        } else {
            self.skill_max_for_level(caster)
        };
        let skill_diff = caster_weapon - self.skill_max_for_level(victim);
        let victim_level = self.unit_level(victim);
        let roll = self.rng.urand(0, 9999) as i32;
        // Miss band: the hit-percent complement in
        // hundredths (`MeleeSpellMissChance` already
        // folds always-hit/sitting/spellmod/aura terms).
        let hit = self.melee_spell_hit_chance(caster, victim, spell, applied_mods);
        #[allow(clippy::cast_possible_truncation)]
        let mut tmp = 10_000 - (hit * 100.0) as i32;
        if roll < tmp {
            return MISS;
        }
        // Mechanic resist (`GetTotalAuraModifierByMiscValue`
        // on `MOD_MECHANIC_RESISTANCE`, exact match).
        if spell.mechanic != 0 {
            let resist_mech: i32 = self
                .aura_holders(victim)
                .iter()
                .flat_map(|h| h.effects.iter().flatten())
                .filter(|e| {
                    e.aura_type == aura_type::MOD_MECHANIC_RESISTANCE
                        && e.misc_value == spell.mechanic as i32
                })
                .map(|e| e.amount * 100)
                .sum();
            tmp += resist_mech;
            if roll < tmp {
                return RESIST;
            }
        }
        let mut can_block = spell.attributes_ex3 & COMPLETELY_BLOCKED != 0;
        // Spells that suppress active defense, and all
        // ranged spells, skip dodge/parry/block.
        if spell.attributes & NO_ACTIVE_DEFENSE != 0 || ranged {
            return NONE;
        }
        let from_behind = !self.has_in_arc(victim, caster, std::f32::consts::PI);
        let mut can_dodge = true;
        let mut can_parry = true;
        if from_behind {
            // No dodge from behind in PvP (possible in
            // PvE); never parry or block.
            if caster.is_player() && victim.is_player() {
                can_dodge = false;
            }
            can_parry = false;
            can_block = false;
        }
        if let Some(creature) = self.creatures.get(&victim) {
            if creature.info.flags_extra & 0x0000_0004 != 0 {
                can_parry = false;
            }
            if creature.info.flags_extra & 0x0000_0010 != 0 {
                can_block = false;
            }
        } else if victim.is_player() {
            // Player parry rides the materialized field
            // (zero without the parry passive); player
            // block rides the gated field read (see
            // `unit_block_chance`).
            if self.unit_parry_chance(victim) <= 0.0 {
                can_parry = false;
            }
            if self.unit_block_chance(victim) <= 0.0 {
                can_block = false;
            }
        }
        let low_level_scale = |chance: i32| -> i32 {
            if !victim.is_player() && victim_level < 10 {
                (chance as f32 * victim_level as f32 / 10.0) as i32
            } else {
                chance
            }
        };
        if can_dodge {
            let mut dodge = (self.unit_dodge_chance(victim) * 100.0) as i32;
            dodge -= if victim.is_player() {
                4 * skill_diff
            } else {
                10 * skill_diff
            };
            tmp += low_level_scale(dodge.max(0));
            if roll < tmp {
                return DODGE;
            }
        }
        if can_parry {
            let mut parry = (self.unit_parry_chance(victim) * 100.0) as i32;
            parry -= if victim.is_player() {
                4 * skill_diff
            } else if skill_diff < -10 {
                60 * skill_diff
            } else {
                20 * skill_diff
            };
            tmp += low_level_scale(parry.max(0));
            if roll < tmp {
                return PARRY;
            }
        }
        // Full block only (`RollSpellBlockChanceOutcome`,
        // `Unit.cpp:2515`): partial block stays in the
        // damage calc.
        if can_block {
            let mut block = (self.unit_block_chance(victim) * 100.0) as i32;
            block -= if victim.is_player() {
                (skill_diff as f32 * 0.04 * 100.0) as i32
            } else {
                skill_diff * 10
            };
            if !victim.is_player() && block > 500 {
                block = 500;
            }
            let block = low_level_scale(block.max(0));
            // Percent coin against a percent threshold: the width above
            // is in hundredths (e.g. 500 for 5%), while `frand01() * 100`
            // draws in `[0, 100)`. Comparing directly makes any width of
            // 100 or more always block; the C++ oracle
            // (`RollSpellBlockChanceOutcome`, `Unit.cpp:2515-2533`) rolls
            // the percent chance itself (`roll_chance_f`, EXC-CBT-16).
            #[allow(clippy::cast_precision_loss)]
            if self.spell_rng().frand01() * 100.0 < block as f32 / 100.0 {
                return BLOCK;
            }
        }
        NONE
    }

    /// Attacker-state update (per-row schools from the
    /// swing rows, no absorb/resist).
    #[allow(clippy::too_many_arguments)] // flat wire packet, one arg per field
    fn send_attacker_state(
        &mut self,
        attacker: ObjectGuid,
        victim: ObjectGuid,
        hit_info: u32,
        damage: u32,
        victim_state: u32,
        blocked_amount: u32,
        rows: &[(u32, u32)],
    ) {
        let mut payload = PacketWriter::new();
        payload.write_u32_le(hit_info);
        payload.write_bytes(&Self::packed_guid_bytes(attacker));
        payload.write_bytes(&Self::packed_guid_bytes(victim));
        payload.write_u32_le(damage);
        // Sub-damage count + per-row blocks
        // (`SendAttackStateUpdate`, `Unit.cpp:4542-4554`).
        #[allow(clippy::cast_possible_truncation)]
        payload.write_u8(rows.len() as u8);
        for (school, row_damage) in rows {
            payload.write_u32_le(*school);
            #[allow(clippy::cast_precision_loss)]
            payload.write_f32_le(*row_damage as f32);
            payload.write_u32_le(*row_damage);
            payload.write_u32_le(0); // absorb
            payload.write_u32_le(0); // resist (signed on the wire)
        }
        payload.write_u32_le(victim_state);
        payload.write_u32_le(0);
        payload.write_u32_le(0); // spell id
        payload.write_u32_le(blocked_amount);
        let packet = WorldPacket::with_body(op::SMSG_ATTACKERSTATEUPDATE, payload.into_vec());
        self.broadcast_movement(attacker, &packet);
    }

    // ------------------------------------------------ EventAI

    fn eventai_active(&self, guid: ObjectGuid) -> bool {
        self.ai
            .get(&guid)
            .is_some_and(|ai| ai.kind == AiKind::EventAi && ai.eventai.is_some())
    }

    /// Holder repeat timer: returns false (and
    /// disables) on inverted ranges.
    fn holder_repeat_timer(&mut self, guid: ObjectGuid, idx: usize, min: u32, max: u32) -> bool {
        match min.cmp(&max) {
            std::cmp::Ordering::Equal => {
                if let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) {
                    rt.holders[idx].time_ms = min;
                }
                true
            }
            std::cmp::Ordering::Less => {
                let time = self.rng.urand(min, max);
                if let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) {
                    rt.holders[idx].time_ms = time;
                }
                true
            }
            std::cmp::Ordering::Greater => {
                if let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) {
                    rt.holders[idx].enabled = false;
                }
                false
            }
        }
    }

    /// Event reset (OOC timers re-armed).
    #[allow(dead_code)] // generated accessor; lane uses direct match
    /// Event reset (OOC timers re-armed).
    pub(crate) fn eventai_reset(&mut self, guid: ObjectGuid) {
        if !self.eventai_active(guid) {
            return;
        }
        let count = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        if let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) {
            rt.event_update_ms = EVENT_UPDATE_TIME;
            rt.event_diff_ms = 0;
        }
        for idx in 0..count {
            let (etype, p) = {
                let rt = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| ai.eventai.as_ref())
                    .expect("rt");
                (rt.events[idx].event_type, rt.events[idx].params)
            };
            if etype == event_type::TIMER_OOC
                && self.holder_repeat_timer(guid, idx, p[0], p[1])
                && let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut())
            {
                rt.holders[idx].enabled = true;
            }
        }
    }

    pub(crate) fn eventai_on_spawn(&mut self, guid: ObjectGuid) {
        let is_eventai = self
            .creatures
            .get(&guid)
            .is_some_and(|c| c.info.ai_name == "EventAI");
        if !is_eventai {
            return;
        }
        self.ensure_ai(guid);
        self.eventai_process_type(guid, event_type::SPAWNED, None);
    }

    /// Enters combat (event runtime).
    fn eventai_enter_combat(&mut self, guid: ObjectGuid, enemy: ObjectGuid) {
        if !self.eventai_active(guid) {
            return;
        }
        let count = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        for idx in 0..count {
            let (etype, p) = {
                let rt = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| ai.eventai.as_ref())
                    .expect("rt");
                (rt.events[idx].event_type, rt.events[idx].params)
            };
            match etype {
                event_type::AGGRO => {
                    if let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) {
                        rt.holders[idx].enabled = true;
                    }
                    self.eventai_process_event(guid, idx, Some(enemy));
                }
                event_type::TIMER_IN_COMBAT => {
                    if self.holder_repeat_timer(guid, idx, p[0], p[1])
                        && let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut())
                    {
                        rt.holders[idx].enabled = true;
                    }
                }
                _ => {
                    if let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) {
                        rt.holders[idx].enabled = true;
                        rt.holders[idx].time_ms = 0;
                    }
                }
            }
            if !self.unit_is_alive(guid) {
                return;
            }
        }
        if let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) {
            rt.event_update_ms = EVENT_UPDATE_TIME;
            rt.event_diff_ms = 0;
        }
    }

    /// Process every holder of one event type
    /// (hook-driven types).
    pub(crate) fn eventai_process_type(
        &mut self,
        guid: ObjectGuid,
        etype: u16,
        invoker: Option<ObjectGuid>,
    ) {
        if !self.eventai_active(guid) {
            return;
        }
        let count = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        for idx in 0..count {
            let matches = self
                .ai
                .get(&guid)
                .and_then(|ai| ai.eventai.as_ref())
                .is_some_and(|rt| rt.events[idx].event_type == etype);
            if matches {
                self.eventai_process_event(guid, idx, invoker);
            }
            if !self.creatures.contains_key(&guid) {
                return;
            }
        }
    }

    /// Event-update cadence + per-type dispatch.
    fn eventai_update(&mut self, guid: ObjectGuid, diff_ms: u32, combat: bool) {
        if !self.eventai_active(guid) {
            return;
        }
        let due = {
            let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) else {
                return;
            };
            if rt.event_update_ms < diff_ms {
                rt.event_diff_ms += diff_ms;
                let due = rt.event_diff_ms;
                rt.event_diff_ms = 0;
                rt.event_update_ms = EVENT_UPDATE_TIME;
                due
            } else {
                rt.event_diff_ms += diff_ms;
                rt.event_update_ms -= diff_ms;
                return;
            }
        };
        let phase = self.ai.get(&guid).map_or(0, |ai| ai.phase);
        let count = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        for idx in 0..count {
            // Decrement timers (phase-masked holders hold).
            let (etype, params) = {
                let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) else {
                    return;
                };
                let ev = rt.events[idx].clone();
                let holder = &mut rt.holders[idx];
                if holder.time_ms > 0 {
                    if holder.time_ms > due {
                        if ev.inverse_phase_mask & (1u32 << phase) == 0 {
                            holder.time_ms -= due;
                        }
                        continue;
                    }
                    holder.time_ms = 0;
                }
                (ev.event_type, ev.params)
            };
            let process = match etype {
                event_type::TIMER_OOC | event_type::FRIENDLY_MISSING_BUFF => true,
                event_type::TIMER_IN_COMBAT
                | event_type::MANA
                | event_type::HP
                | event_type::TARGET_HP
                | event_type::TARGET_CASTING
                | event_type::FRIENDLY_HP
                | event_type::FRIENDLY_IS_CC
                | event_type::AURA
                | event_type::TARGET_AURA
                | event_type::MISSING_AURA
                | event_type::TARGET_MISSING_AURA
                | event_type::VICTIM_ROOTED => combat,
                event_type::RANGE => {
                    combat
                        && self.unit_victim(guid).is_some_and(|v| {
                            let raw = self
                                .unit_position(guid)
                                .zip(self.unit_position(v))
                                .map_or(f32::MAX, |(a, b)| crate::visibility::dist2d(a, b));
                            #[allow(clippy::cast_precision_loss)]
                            let dist =
                                (raw - self.bounding_radius_of(guid) - self.bounding_radius_of(v))
                                    .max(0.0);
                            #[allow(clippy::cast_precision_loss)]
                            {
                                dist >= params[0] as f32 && dist <= params[1] as f32
                            }
                        })
                }
                _ => false,
            };
            if process {
                self.eventai_process_event(guid, idx, None);
            }
            if !self.creatures.contains_key(&guid) || !self.unit_is_alive(guid) {
                return;
            }
        }
    }

    /// Out-of-combat line-of-sight scan (polled at AI
    /// tick rate; holder timers gate repeats).
    fn eventai_ooc_los_scan(&mut self, guid: ObjectGuid) {
        if !self.eventai_active(guid) || self.unit_victim(guid).is_some() {
            return;
        }
        let has_los = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.eventai.as_ref())
            .is_some_and(|rt| {
                rt.events
                    .iter()
                    .any(|e| e.event_type == event_type::OOC_LOS)
            });
        if !has_los {
            return;
        }
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            if !self.visible_to(player).is_some_and(|v| v.contains(&guid)) {
                continue;
            }
            let count = self
                .ai
                .get(&guid)
                .and_then(|ai| ai.eventai.as_ref())
                .map_or(0, |rt| rt.events.len());
            for idx in 0..count {
                let ev = {
                    let rt = self
                        .ai
                        .get(&guid)
                        .and_then(|ai| ai.eventai.as_ref())
                        .expect("rt");
                    rt.events[idx].clone()
                };
                if ev.event_type != event_type::OOC_LOS {
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                let max_range = ev.params[1] as f32;
                let hostile = guid.is_player() != player.is_player();
                let reaction_ok = match ev.params[0] {
                    1 => hostile,
                    2 => !hostile,
                    _ => true,
                };
                if reaction_ok && self.within_dist(guid, player, max_range) {
                    self.eventai_process_event(guid, idx, Some(player));
                }
            }
            if !self.creatures.contains_key(&guid) {
                return;
            }
        }
    }

    /// Processes one event.
    #[allow(clippy::too_many_lines)]
    fn eventai_process_event(
        &mut self,
        guid: ObjectGuid,
        idx: usize,
        invoker: Option<ObjectGuid>,
    ) -> bool {
        let (ev, holder, phase) = {
            let Some(ai) = self.ai.get(&guid) else {
                return false;
            };
            let Some(rt) = ai.eventai.as_ref() else {
                return false;
            };
            (rt.events[idx].clone(), rt.holders[idx], ai.phase)
        };
        if !holder.enabled || holder.time_ms > 0 {
            return false;
        }
        if ev.inverse_phase_mask & (1u32 << phase) != 0 {
            return false;
        }
        if ev.flags & EFLAG_NOT_CASTING != 0 && self.casts.contains_key(&guid) {
            return false;
        }
        let victim = self.unit_victim(guid);
        if ev.condition_id != 0
            && !self.condition_satisfied(ev.condition_id, invoker.or(victim), Some(guid))
        {
            return false;
        }
        let p = ev.params;
        let mut action_invoker = invoker;
        let in_combat = self.ai_in_combat(guid);
        let pct = |cur: u32, max: u32| -> u32 {
            if max == 0 {
                0
            } else {
                (u64::from(cur) * 100 / u64::from(max)) as u32
            }
        };
        match ev.event_type {
            event_type::TIMER_IN_COMBAT => {
                if !in_combat {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::TIMER_OOC => {
                let evading = self.ai.get(&guid).is_some_and(|ai| ai.evading);
                if in_combat || evading {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::HP => {
                let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
                if !in_combat || max == 0 {
                    return false;
                }
                let perc = pct(self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH), max);
                if perc > p[0] || perc < p[1] {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::MANA => {
                let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXPOWER1);
                if !in_combat || max == 0 {
                    return false;
                }
                let perc = pct(self.unit_value_u32(guid, offsets::UNIT_FIELD_POWER1), max);
                if perc > p[0] || perc < p[1] {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::KILL => {
                if p[2] != 0 && !invoker.is_some_and(ObjectGuid::is_player) {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[0], p[1]);
            }
            event_type::HIT_BY_SPELL
            | event_type::SPELL_HIT_TARGET
            | event_type::RANGE
            | event_type::OOC_LOS
            | event_type::MOVEMENT_INFORM
            | event_type::HIT_BY_AURA => {
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::TARGET_HP => {
                let Some(v) = victim else { return false };
                let max = self.unit_value_u32(v, offsets::UNIT_FIELD_MAXHEALTH);
                if !in_combat || max == 0 {
                    return false;
                }
                let perc = pct(self.unit_value_u32(v, offsets::UNIT_FIELD_HEALTH), max);
                if perc > p[0] || perc < p[1] {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::TARGET_CASTING => {
                let Some(v) = victim else { return false };
                if !in_combat || !self.casts.contains_key(&v) {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[0], p[1]);
            }
            event_type::TARGET_MANA => {
                let Some(v) = victim else { return false };
                let max = self.unit_value_u32(v, offsets::UNIT_FIELD_MAXPOWER1);
                if !in_combat || max == 0 {
                    return false;
                }
                let perc = pct(self.unit_value_u32(v, offsets::UNIT_FIELD_POWER1), max);
                if perc > p[0] || perc < p[1] {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::FRIENDLY_HP => {
                if !in_combat {
                    return false;
                }
                #[allow(clippy::cast_precision_loss)]
                let Some(unit) = self.lowest_hp_friendly(guid, p[1] as f32, p[0], None) else {
                    return false;
                };
                action_invoker = Some(unit);
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::FRIENDLY_IS_CC => {
                // No CC auras are modeled yet.
                return false;
            }
            event_type::FRIENDLY_MISSING_BUFF => {
                #[allow(clippy::cast_precision_loss)]
                let found = self.get_target_by_type(
                    Some(guid),
                    None,
                    mangos_scripts_engine::script_target::FRIENDLY_MISSING_BUFF,
                    p[1],
                    p[0],
                    None,
                );
                let Some(unit) = found else { return false };
                action_invoker = Some(unit);
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::SUMMONED_UNIT
            | event_type::SUMMONED_JUST_DIED
            | event_type::SUMMONED_JUST_DESPAWN => {
                let Some(inv) = invoker.filter(|g| g.is_creature()) else {
                    return false;
                };
                if self.object_entry(inv) != Some(p[0]) {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[1], p[2]);
            }
            event_type::AURA => {
                if self.aura_stack_of(guid, p[0]) < p[1] {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::TARGET_AURA => {
                let Some(v) = victim else { return false };
                if !in_combat || self.aura_stack_of(v, p[0]) < p[1] {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::MISSING_AURA => {
                if self.aura_stack_of(guid, p[0]) >= p[1] && p[1] > 0 {
                    return false;
                }
                if p[1] == 0 && self.aura_stack_of(guid, p[0]) > 0 {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::TARGET_MISSING_AURA => {
                let Some(v) = victim else { return false };
                if !in_combat {
                    return false;
                }
                let stack = self.aura_stack_of(v, p[0]);
                if stack >= p[1] && (p[1] > 0 || stack > 0) {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[2], p[3]);
            }
            event_type::VICTIM_ROOTED => {
                let Some(v) = victim else { return false };
                let rooted = self.aura_holders(v).iter().any(|h| {
                    h.effects
                        .iter()
                        .flatten()
                        .any(|e| e.aura_type == mangos_spells::defines::aura::MOD_ROOT)
                });
                if !rooted {
                    return false;
                }
                self.holder_repeat_timer(guid, idx, p[0], p[1]);
            }
            event_type::STEALTH_ALERT => {
                self.holder_repeat_timer(guid, idx, p[0], p[1]);
            }
            // AGGRO, DEATH, EVADE, LEAVE_COMBAT, SPAWNED,
            // REACHED_HOME, RECEIVE_EMOTE, SCRIPT,
            // GROUP_MEMBER_DIED: no extra gate.
            _ => {}
        }

        if ev.flags & EFLAG_REPEATABLE == 0
            && let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut())
        {
            rt.holders[idx].enabled = false;
        }
        if u32::from(ev.chance) <= self.rng.urand(0, 99) {
            return false;
        }

        let target = action_invoker.or(victim);
        let mut script_failed = false;
        if ev.flags & EFLAG_RANDOM_ACTION == 0 {
            for script_id in ev.action_scripts {
                if script_id != 0 && self.run_script_direct(script_id, Some(guid), target) {
                    script_failed = true;
                }
                if !self.creatures.contains_key(&guid) {
                    return true;
                }
            }
        } else {
            let present: Vec<u32> = ev
                .action_scripts
                .iter()
                .copied()
                .filter(|id| *id != 0)
                .collect();
            if !present.is_empty() {
                #[allow(clippy::cast_possible_truncation)]
                let pick = present[self.rng.urand(0, present.len() as u32 - 1) as usize];
                script_failed = self.run_script_direct(pick, Some(guid), target);
            }
        }

        if script_failed && ev.flags & EFLAG_CHECK_RESULT != 0 {
            if let Some(rt) = self.ai.get_mut(&guid).and_then(|ai| ai.eventai.as_mut()) {
                rt.holders[idx].enabled = true;
                rt.holders[idx].time_ms = 0;
            }
            return false;
        }
        true
    }

    /// Aura presence as a stack count (holders do not
    /// stack in the slice aura model: 0 or 1).
    fn aura_stack_of(&self, guid: ObjectGuid, spell_id: u32) -> u32 {
        u32::from(
            self.aura_holders(guid)
                .iter()
                .any(|h| h.spell_id == spell_id),
        )
    }

    // -- EventAI hooks called from other systems --

    /// Death hook + the killer's killed-unit hook
    /// (player victims only).
    #[allow(dead_code)] // generated accessor; lane uses direct match
    pub(crate) fn eventai_on_death(&mut self, victim: ObjectGuid, killer: Option<ObjectGuid>) {
        if victim.is_creature() {
            self.ensure_ai(victim);
            self.eventai_reset(victim);
            self.eventai_process_type(victim, event_type::DEATH, killer);
            if let Some(ai) = self.ai.get_mut(&victim) {
                ai.phase = 0;
            }
        }
        if let Some(k) = killer.filter(|g| g.is_creature())
            && victim.is_player()
        {
            self.eventai_process_type(k, event_type::KILL, Some(victim));
        }
    }

    /// Spell-hit hook.
    pub(crate) fn eventai_on_spell_hit(
        &mut self,
        creature: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
        school: u32,
    ) {
        if !self.eventai_active(creature) {
            return;
        }
        let count = self
            .ai
            .get(&creature)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        for idx in 0..count {
            let ev = {
                let rt = self
                    .ai
                    .get(&creature)
                    .and_then(|ai| ai.eventai.as_ref())
                    .expect("rt");
                rt.events[idx].clone()
            };
            if ev.event_type == event_type::HIT_BY_SPELL
                && (ev.params[0] == 0 || ev.params[0] == spell_id)
                && ev.params[1] & (1u32 << school) != 0
            {
                self.eventai_process_event(creature, idx, Some(caster));
            }
            if !self.creatures.contains_key(&creature) {
                return;
            }
        }
    }

    /// Spell-hit-target hook.
    pub(crate) fn eventai_on_spell_hit_target(
        &mut self,
        creature: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
        school: u32,
    ) {
        if !self.eventai_active(creature) {
            return;
        }
        let count = self
            .ai
            .get(&creature)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        for idx in 0..count {
            let ev = {
                let rt = self
                    .ai
                    .get(&creature)
                    .and_then(|ai| ai.eventai.as_ref())
                    .expect("rt");
                rt.events[idx].clone()
            };
            if ev.event_type == event_type::SPELL_HIT_TARGET
                && (ev.params[0] == 0 || ev.params[0] == spell_id)
                && ev.params[1] & (1u32 << school) != 0
            {
                self.eventai_process_event(creature, idx, Some(target));
            }
            if !self.creatures.contains_key(&creature) {
                return;
            }
        }
    }

    /// Hit-by-aura hook (aura applied to the
    /// creature).
    pub(crate) fn eventai_on_hit_by_aura(
        &mut self,
        creature: ObjectGuid,
        aura_type_id: u32,
        caster: ObjectGuid,
    ) {
        if !self.eventai_active(creature) {
            return;
        }
        let count = self
            .ai
            .get(&creature)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        for idx in 0..count {
            let ev = {
                let rt = self
                    .ai
                    .get(&creature)
                    .and_then(|ai| ai.eventai.as_ref())
                    .expect("rt");
                rt.events[idx].clone()
            };
            if ev.event_type == event_type::HIT_BY_AURA && ev.params[0] == aura_type_id {
                self.eventai_process_event(creature, idx, Some(caster));
            }
            if !self.creatures.contains_key(&creature) {
                return;
            }
        }
    }

    /// Movement-inform + waypoint script starts,
    /// drained from the map event queue each AI tick.
    fn process_movement_informs(&mut self) {
        let informs: Vec<(ObjectGuid, u32, u32)> = self
            .events
            .iter()
            .filter_map(|e| match e {
                crate::map::MapEvent::MovementInform {
                    guid,
                    motion_type,
                    point_id,
                } => Some((*guid, *motion_type, *point_id)),
                _ => None,
            })
            .collect();
        for (guid, motion_type, point_id) in informs {
            if motion_type == crate::motion::POINT_MOTION_TYPE {
                // Escort/follower movement-inform (base
                // runs before script overrides).
                self.escort_movement_inform(guid, point_id);
                self.creature_script_movement_inform(guid, point_id);
                self.go_ai_summoned_movement_inform(guid, point_id);
                self.creature_script_summoned_movement_inform(guid, point_id);
            }
            if !self.eventai_active(guid) {
                continue;
            }
            let count = self
                .ai
                .get(&guid)
                .and_then(|ai| ai.eventai.as_ref())
                .map_or(0, |rt| rt.events.len());
            for idx in 0..count {
                let ev = {
                    let rt = self
                        .ai
                        .get(&guid)
                        .and_then(|ai| ai.eventai.as_ref())
                        .expect("rt");
                    rt.events[idx].clone()
                };
                if ev.event_type == event_type::MOVEMENT_INFORM
                    && ev.params[0] == motion_type
                    && ev.params[1] == point_id
                {
                    self.eventai_process_event(guid, idx, None);
                }
                if !self.creatures.contains_key(&guid) {
                    break;
                }
            }
        }
        let scripts: Vec<(ObjectGuid, u32)> = self
            .events
            .iter()
            .filter_map(|e| match e {
                crate::map::MapEvent::WaypointScript {
                    guid, script_id, ..
                } => Some((*guid, *script_id)),
                _ => None,
            })
            .collect();
        for (guid, script_id) in scripts {
            if let Some(steps) = self
                .stores
                .scripts
                .creature_movement_scripts
                .get(&script_id)
                .cloned()
            {
                self.schedule_steps(&steps, Some(guid), None);
            }
        }
    }

    /// Script-event hook.
    pub(crate) fn eventai_on_script_event(
        &mut self,
        creature: ObjectGuid,
        event_id: u32,
        data: u32,
        invoker: Option<ObjectGuid>,
    ) {
        if !self.eventai_active(creature) {
            return;
        }
        let count = self
            .ai
            .get(&creature)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        for idx in 0..count {
            let ev = {
                let rt = self
                    .ai
                    .get(&creature)
                    .and_then(|ai| ai.eventai.as_ref())
                    .expect("rt");
                rt.events[idx].clone()
            };
            if ev.event_type == event_type::SCRIPT
                && ev.params[0] == event_id
                && ev.params[1] == data
            {
                self.eventai_process_event(creature, idx, invoker);
            }
            if !self.creatures.contains_key(&creature) {
                return;
            }
        }
    }

    /// Receive-emote hook for the one creature the
    /// player's text emote targeted.
    pub(crate) fn eventai_receive_emote(
        &mut self,
        creature: ObjectGuid,
        player: ObjectGuid,
        text_emote: u32,
    ) {
        if !self.eventai_active(creature) {
            return;
        }
        let count = self
            .ai
            .get(&creature)
            .and_then(|ai| ai.eventai.as_ref())
            .map_or(0, |rt| rt.events.len());
        for idx in 0..count {
            let ev = {
                let rt = self
                    .ai
                    .get(&creature)
                    .and_then(|ai| ai.eventai.as_ref())
                    .expect("rt");
                rt.events[idx].clone()
            };
            if ev.event_type == event_type::RECEIVE_EMOTE && ev.params[0] == text_emote {
                self.eventai_process_event(creature, idx, Some(player));
            }
            if !self.creatures.contains_key(&creature) {
                return;
            }
        }
    }

    /// Flee driving: relaunch an away-point roughly
    /// every second until the flee timer expires.
    /// Returns true while fleeing.
    fn update_fleeing(&mut self, guid: ObjectGuid) -> bool {
        let (until, from, next) = {
            let Some(ai) = self.ai.get(&guid) else {
                return false;
            };
            (ai.flee_until_ms, ai.flee_from, ai.flee_next_ms)
        };
        if until == 0 || until <= self.now_ms {
            if until != 0
                && let Some(ai) = self.ai.get_mut(&guid)
            {
                ai.flee_until_ms = 0;
            }
            return false;
        }
        if self.now_ms >= next {
            let pos = self.unit_position(guid).unwrap_or_default();
            let from_pos = self.unit_position(from).unwrap_or(pos);
            let (mut dx, mut dy) = (pos.x - from_pos.x, pos.y - from_pos.y);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 0.01 {
                dx = 1.0;
                dy = 0.0;
            } else {
                dx /= len;
                dy /= len;
            }
            let flee_dist = self.rng.frand(12.0, 22.0);
            let jitter = self.rng.frand(-4.0, 4.0);
            let dest = Position {
                x: pos.x + dx * flee_dist - dy * jitter,
                y: pos.y + dy * flee_dist + dx * jitter,
                z: pos.z,
                o: 0.0,
            };
            let dest = Position {
                z: self.ground_z(dest.x, dest.y, dest.z),
                ..dest
            };
            self.creature_move_point(guid, 0, dest, 0, 0.0, -10.0);
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.flee_next_ms = self.now_ms + 1000;
            }
        }
        true
    }

    /// Recompute the mindamage family from the base
    /// ranges and the current AP factor (AP-scale
    /// arm). Players take the player arm instead
    /// (stored weapon ranges and total attack power;
    /// offhand only with the dual-wield latch and
    /// an offhand weapon, melee AP mods never touch
    /// ranged).
    pub(crate) fn refresh_weapon_damage_fields(&mut self, guid: ObjectGuid) {
        if let Some(entry) = self.players.get(&guid) {
            let offhand = entry.player.has_offhand_weapon && entry.player.can_dual_wield;
            let Some(u) = self.unit_base_mut(guid) else {
                return;
            };
            let (min, max) = u.calculate_min_max_damage(0);
            let off = offhand.then(|| u.calculate_min_max_damage(1));
            let v = u.values();
            v.set_f32(offsets::UNIT_FIELD_MINDAMAGE, min);
            v.set_f32(offsets::UNIT_FIELD_MAXDAMAGE, max);
            if let Some((omin, omax)) = off {
                v.set_f32(offsets::UNIT_FIELD_MINOFFHANDDAMAGE, omin);
                v.set_f32(offsets::UNIT_FIELD_MAXOFFHANDDAMAGE, omax);
            }
            return;
        }
        let Some(u) = self.unit_base_mut(guid) else {
            return;
        };
        // Current AP is the field-read total
        // (`GetTotalAttackPowerValue`,
        // `Unit.cpp:8137-8161`): base + mod halves,
        // floored at 0, scaled by 1 + the AP
        // multiplier. EXC-DRV-21.
        let (base_ap, ap_now) = (u.base_attack_power, u.total_attack_power(0));
        let ranges = if let Some(c) = self.creatures.get(&guid) {
            c.base_weapon_damage
        } else {
            [(1.0, 2.0), (0.5, 1.0), (1.0, 2.0)]
        };
        let factor = if base_ap > 0.0 {
            0.7 + 0.3 * (ap_now / base_ap)
        } else {
            1.0
        };
        // Hunter-pet happiness (`Pet::UpdateDamagePhysical`,
        // `StatSystem.cpp:1078-1096`): HAPPY x1.25 / CONTENT x1 /
        // UNHAPPY x0.75, applied after the 30% factor. Hunter
        // pets only; states per `Pet::GetHappinessState`
        // (`Pet.cpp:846-853`, `HAPPINESS_LEVEL_SIZE` 333000).
        let happy_mult = if self
            .pets
            .get(&guid)
            .is_some_and(crate::pets::PetState::is_hunter)
        {
            let happiness = self.unit_power(guid, mangos_spells::defines::power::HAPPINESS);
            if happiness >= 666_000 {
                1.25
            } else if happiness < 333_000 {
                0.75
            } else {
                1.0
            }
        } else {
            1.0
        };
        let factor = factor * happy_mult;
        // Disarm cut (`Creature::UpdateDamagePhysical`,
        // `StatSystem.cpp:904-909`): a weaponed creature
        // that cannot use its BASE weapon deals x0.4.
        // `HasWeapon` is the BASE virtual-item class
        // (`Creature.cpp:4081`); `CanUseEquippedWeapon`
        // is false for BASE only while disarmed
        // (`Unit.h:976-990`) — offhand/ranged keep the
        // uncut factor.
        let base_info = self.unit_value_u32(guid, offsets::UNIT_VIRTUAL_ITEM_INFO);
        let has_weapon = base_info & 0xFF == ITEM_CLASS_WEAPON;
        let disarmed =
            self.unit_value_u32(guid, offsets::UNIT_FIELD_FLAGS) & UNIT_FLAG_DISARMED != 0;
        let base_factor = if has_weapon && disarmed {
            factor * 0.4
        } else {
            factor
        };
        if let Some(u) = self.unit_base_mut(guid) {
            let v = u.values();
            v.set_f32(offsets::UNIT_FIELD_MINDAMAGE, ranges[0].0 * base_factor);
            v.set_f32(offsets::UNIT_FIELD_MAXDAMAGE, ranges[0].1 * base_factor);
            v.set_f32(offsets::UNIT_FIELD_MINOFFHANDDAMAGE, ranges[1].0 * factor);
            v.set_f32(offsets::UNIT_FIELD_MAXOFFHANDDAMAGE, ranges[1].1 * factor);
            v.set_f32(offsets::UNIT_FIELD_MINRANGEDDAMAGE, ranges[2].0 * factor);
            v.set_f32(offsets::UNIT_FIELD_MAXRANGEDDAMAGE, ranges[2].1 * factor);
        }
    }
}

/// Melee outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MeleeOutcome {
    Normal,
    Miss,
    Dodge,
    Parry,
    Glancing,
    Block,
    Crit,
    Crushing,
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use mangos_db::character_load::{
        CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow, SkillRow,
    };
    use mangos_entities::creature::{Creature, CreatureRates, DisplayResolver, SpawnRng};
    use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
    use mangos_entities::unit::STAT_STRENGTH;
    use mangos_guid::ObjectGuid;
    use mangos_protocol::update_field_table::offsets;
    use mangos_spells::defines::{aura as aura_type, effect};
    use mangos_spells::entry::{SpellEffectData, SpellEntry};
    use mangos_threat::{AddDecision, ThreatHost};
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::item_prototype::{ItemPrototype, ItemSpell};
    use mangos_world_data::spawn_support::{
        ClassLevelStats, DisplayInfoAddons, EquipmentTemplates, RespawnTimes,
    };
    use mangos_world_data::spawns::{CreatureSpawn, WorldLocation};

    use super::{AiKind, CreatureAi};
    use crate::WorldRng;
    use crate::inventory::{
        EQUIPMENT_SLOT_END, ERR_CANT_DUAL_WIELD, ERR_TWOHANDED_EQUIPPED, NULL_SLOT, SLOT_MAIN_HAND,
        SLOT_OFF_HAND,
    };
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    fn guid(n: u64) -> ObjectGuid {
        ObjectGuid::from_raw(0xF130_0000_0000_0000 + n)
    }

    /// Seeding host: every gate open, no calc adjustments, so
    /// the manager holds exactly the seeded refs.
    struct OpenHost;

    impl ThreatHost for OpenHost {
        fn spellmod_threat(&self, _hated: ObjectGuid, _spell: u32, threat: f32) -> f32 {
            threat
        }
        fn crit_threat_multiplier(&self, _hated: ObjectGuid, _mask: u32) -> f32 {
            1.0
        }
        fn apply_total_threat_modifier(&self, _hated: ObjectGuid, threat: f32, _mask: u32) -> f32 {
            threat
        }
        fn add_gate(
            &self,
            _owner: ObjectGuid,
            _victim: ObjectGuid,
            _is_assist: bool,
        ) -> AddDecision {
            AddDecision::Allow
        }
        fn direct_gate(&self, _owner: ObjectGuid, _victim: ObjectGuid) -> bool {
            true
        }
        fn is_gamemaster_player(&self, _victim: ObjectGuid) -> bool {
            false
        }
        fn refresh_online(&self, _owner: ObjectGuid, _victim: ObjectGuid) -> bool {
            true
        }
        fn pet_owner_to_register(
            &self,
            _owner: ObjectGuid,
            _victim: ObjectGuid,
        ) -> Option<ObjectGuid> {
            None
        }
        fn out_of_threat_area(&self, _attacker: ObjectGuid, _target: ObjectGuid) -> bool {
            false
        }
        fn valid_attack_target(&self, _attacker: ObjectGuid, _target: ObjectGuid) -> bool {
            true
        }
        fn low_priority_target(&self, _attacker: ObjectGuid, _target: ObjectGuid) -> bool {
            false
        }
        fn can_reach_with_melee(&self, _attacker: ObjectGuid, _target: ObjectGuid) -> bool {
            true
        }
        fn faction_id(&self, _unit: ObjectGuid) -> u32 {
            0
        }
    }

    fn map_with_threat(owner: ObjectGuid, entries: &[(u64, f32)]) -> Map {
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::new(WorldStores::empty()),
            WorldRng::from_seed(42),
        );
        map.ai
            .insert(owner, CreatureAi::new(AiKind::Basic, owner, Vec::new()));
        let host = OpenHost;
        let Some(ai) = map.ai.get_mut(&owner) else {
            panic!("seeded ai missing");
        };
        for (victim, threat) in entries {
            ai.threat
                .add_threat_directly(&host, guid(*victim), *threat, false);
        }
        map
    }

    /// Threat-reset contract: every nonzero online
    /// entry is zeroed via `modifyThreatPercent`
    /// (`-100`); entries survive at zero (only `< -100`
    /// removes), the victim selection and offline list
    /// are untouched, and an unknown guid is a no-op.
    #[test]
    fn do_reset_threat_zeroes_nonzero_entries_fork_exact() {
        let owner = guid(1);
        let mut map = map_with_threat(owner, &[(10, 100.0), (11, 50.0), (12, 0.0)]);
        assert_eq!(
            map.ai.get(&owner).expect("ai").threat.threat_list().len(),
            3
        );

        map.do_reset_threat(owner);

        let ai = map.ai.get(&owner).expect("ai");
        assert_eq!(ai.threat.threat_list().len(), 3, "refs survive at zero");
        for victim in [10, 11, 12] {
            assert_eq!(
                ai.threat.get_threat(guid(victim), false).to_bits(),
                0.0f32.to_bits(),
                "victim {victim}"
            );
            assert!(
                ai.threat.reference_by_target(guid(victim)).is_some(),
                "victim {victim}"
            );
        }
        assert!(ai.threat.offline_list().is_empty());
        assert_eq!(ai.threat.current_victim(), None);

        // Unknown guid: silent no-op, nothing inserted.
        map.do_reset_threat(guid(99));
        assert!(!map.ai.contains_key(&guid(99)));
    }

    // --- JEF-452 red-leg fixture (human warrior L60, stores optional) ---

    fn drv_infos() -> mangos_world_data::player_info::PlayerInfos {
        use mangos_world_data::player_info::{
            PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
        };
        PlayerInfos::from_maps_for_tests(
            60,
            HashMap::from([(
                (1, 1),
                PlayerCreateInfo {
                    map_id: 0,
                    area_id: 14,
                    position_x: -8948.0,
                    position_y: -130.0,
                    position_z: 83.5,
                    orientation: 0.0,
                    display_id_m: 51,
                    display_id_f: 52,
                },
            )]),
            HashMap::from([(
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            )]),
            HashMap::from([((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
            vec![400; 61],
        )
    }

    fn drv_load(guid: u32) -> CharacterLoad {
        CharacterLoad {
            row: CharacterRow {
                guid,
                account: 42,
                name: format!("Probe{guid}"),
                race: 1,
                class: 1,
                gender: 0,
                level: 60,
                xp: 0,
                money: 0,
                skin: 1,
                face: 2,
                hair_style: 3,
                hair_color: 4,
                facial_hair: 5,
                bank_bag_slots: 0,
                character_flags: 0,
                position_x: -8948.0,
                position_y: -130.0,
                position_z: 83.5,
                map: 0,
                orientation: 0.0,
                known_taxi_mask: String::new(),
                played_time_total: 60,
                played_time_level: 60,
                rest_bonus: 0.0,
                logout_time: 0,
                reset_talents_multiplier: 0,
                reset_talents_time: 0,
                transport_guid: 0,
                transport_x: 0.0,
                transport_y: 0.0,
                transport_z: 0.0,
                transport_o: 0.0,
                extra_flags: 0,
                stable_slots: 0,
                death_expire_time: 0,
                current_taxi_path: String::new(),
                instance: 0,
                zone: 0,
                honor_rank_points: 0.0,
                honor_highest_rank: 0,
                honor_standing: 0,
                honor_last_week_hk: 0,
                honor_last_week_cp: 0.0,
                honor_stored_hk: 0,
                honor_stored_dk: 0,
                watched_faction: -1,
                drunk: 0,
                health: 100,
                power1: 100,
                power2: 0,
                power3: 0,
                power4: 0,
                power5: 0,
                explored_zones: String::new(),
                ammo_id: 0,
                action_bars: 0,
                world_phase_mask: 0xFFFF_FFFF,
                create_time: 0,
            },
            group_id: None,
            bound_instances: vec![],
            auras: vec![],
            spells: vec![],
            quest_status: vec![],
            honor_cp: vec![],
            reputation: vec![],
            inventory: vec![],
            item_loot: vec![],
            actions: vec![],
            social: vec![],
            homebind: None,
            spell_cooldowns: vec![],
            guild: None,
            bg_data: None,
            account_data: vec![],
            skills: vec![],
            mails: vec![],
            mailed_items: vec![],
            forgotten_skills: vec![],
            pets: Vec::new(),
        }
    }

    fn drv_materialize(guid: u32, infos: &mangos_world_data::player_info::PlayerInfos) -> Player {
        let inputs = MaterializeInputs {
            infos,
            race: None,
            power_type: 1,
            display_scale: 1.0,
            model: None,
            saved_map_known: true,
            saved_map_is_instance: false,
            max_money: MAX_MONEY_AMOUNT,
            now_unix: 1_800_000_000,
            rest_rates: RestRates::default(),
            skills: None,
            item_prototypes: None,
            quest_templates: None,
            taxi: None,
        };
        Player::materialize(drv_load(guid), &inputs).expect("materialize")
    }

    fn drv_probe_map(stores: WorldStores) -> (Map, ObjectGuid) {
        let infos = drv_infos();
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::new(stores),
            WorldRng::from_seed(7),
        );
        let respawns = RespawnTimes::default();
        let p = drv_materialize(11, &infos);
        let g = p.unit.guid();
        map.add_player(p, &respawns, 1_800_000_000, 0);
        (map, g)
    }

    fn drv_aura_spell(id: u32, aura: u32, base_points: i32, misc_value: i32) -> SpellEntry {
        SpellEntry {
            id,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura,
                    misc_value,
                    base_points,
                    die_sides: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        }
    }

    fn drv_assert_equipped(map: &Map, guid: ObjectGuid, item_guid: u32, what: &str) {
        let equipped = map
            .players
            .get(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .iter()
            .any(|r| r.item.item_guid == item_guid && r.bag == 0 && r.slot < EQUIPMENT_SLOT_END);
        assert!(equipped, "{what} must equip before the probe asserts");
    }

    // PARITY-PROBE JEF-452-DRV-6 (adopted): a shield-bearing,
    // `can_block`-latched player with block field 5.0 must read
    // nonzero block chance (C++ GetUnitBlockChance reads the
    // field). The latch runs through the production equip
    // refresh (`drv6_latch`); the shield row is placed directly
    // per the JEF-563 bypass noted in the body.
    const DRV6_SHIELD: u32 = 8021;

    fn drv6_shield_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: DRV6_SHIELD,
            class: 4,
            subclass: 6, // shield
            inventory_type: 14,
            allowable_class: 1, // warrior
            allowable_race: 1,
            block: 30,
            ..Default::default()
        }
    }

    #[test]
    fn probe_drv6_block_reads_field() {
        let mut stores = WorldStores::empty();
        stores.item_prototypes.insert_for_tests(drv6_shield_proto());
        let (mut map, guid) = drv_probe_map(stores);
        // NOTE: the shield row is placed directly because the live
        // offhand gate wrongly demands dual-wield for shields (filed
        // as JEF-563); this probe covers the block READER, not the gate.
        let item_guid = map.stores.generate_item_guid();
        let shield_row = InventoryRow {
            item: ItemInstanceRow {
                creator_guid: 0,
                gift_creator_guid: 0,
                count: 1,
                duration: 0,
                charges: String::new(),
                flags: 0,
                enchantments: String::new(),
                random_property_id: 0,
                durability: 0,
                text: 0,
                item_guid,
                item_id: DRV6_SHIELD,
                generated_loot: 0,
            },
            bag: 0,
            slot: 16, // SLOT_OFF_HAND
        };
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(shield_row);
        drv_assert_equipped(&map, guid, item_guid, "shield");
        drv6_latch(&mut map, guid);
        map.unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::PLAYER_BLOCK_PERCENTAGE, 5.0);
        let chance = map.unit_block_chance(guid);
        assert!(
            chance > 0.0,
            "shield-bearing block field 5.0 must read nonzero, got {chance}"
        );
    }

    /// Latches `can_block` through the production
    /// equip refresh (shield presence ->
    /// `has_shield` -> latch), as a live equip
    /// would.
    fn drv6_latch(map: &mut Map, guid: ObjectGuid) {
        let stores = map.stores.clone();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
    }

    // JEF-563 (adopted red leg): C++ CanEquipItem
    // gates offhand dual-wield only for weapon
    // types (Player.cpp:9701-9709); shields
    // bypass. RED was Err(14) vs Ok(16).
    #[test]
    fn probe_563_shield_equips_without_dual_wield() {
        let mut stores = WorldStores::empty();
        stores.item_prototypes.insert_for_tests(drv6_shield_proto());
        let (mut map, guid) = drv_probe_map(stores);
        assert!(
            !map.players
                .get(&guid)
                .expect("player")
                .player
                .deferred
                .spells
                .iter()
                .any(|s| s.spell == 674),
            "fixture must lack dual-wield (674)"
        );
        // Shields proficiency so the use-check passes.
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .skills
            .push(SkillRow {
                skill: 433,
                value: 300,
                max: 300,
            });
        let player = map.players.get(&guid).expect("player").player.clone();
        let proto = drv6_shield_proto();
        let got = map.can_equip_item(&player, NULL_SLOT, &proto, None, false);
        assert_eq!(
            got,
            Ok(SLOT_OFF_HAND),
            "shield must equip offhand without 674"
        );
    }

    /// Holdable proto (`INVTYPE_HOLDABLE`,
    /// misc armor: no proficiency skill).
    fn holdable_563_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: 8101,
            class: 4,
            subclass: 0,
            inventory_type: 23,
            allowable_class: 1,
            allowable_race: 1,
            ..Default::default()
        }
    }

    /// Offhand-weapon proto
    /// (`INVTYPE_WEAPONOFFHAND`, 1H sword:
    /// skill 43).
    fn offhand_563_weapon_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: 8102,
            class: 2,
            subclass: 7,
            inventory_type: 22,
            allowable_class: 1,
            allowable_race: 1,
            ..Default::default()
        }
    }

    const TWOHAND_563: u32 = 8103;

    /// Two-hand weapon proto
    /// (`INVTYPE_2HWEAPON`, 2H sword:
    /// skill 55).
    fn twohand_563_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: TWOHAND_563,
            class: 2,
            subclass: 8,
            inventory_type: 17,
            allowable_class: 1,
            allowable_race: 1,
            ..Default::default()
        }
    }

    /// Equipment row for the JEF-563 gate pins
    /// (placed directly; the gate only reads
    /// rows).
    fn equip_563_row(item_id: u32, item_guid: u32, slot: u8) -> InventoryRow {
        InventoryRow {
            item: ItemInstanceRow {
                creator_guid: 0,
                gift_creator_guid: 0,
                count: 1,
                duration: 0,
                charges: String::new(),
                flags: 0,
                enchantments: String::new(),
                random_property_id: 0,
                durability: 100,
                text: 0,
                item_guid,
                item_id,
                generated_loot: 0,
            },
            bag: 0,
            slot,
        }
    }

    /// Seed one proficiency skill at max rank.
    fn seed_563_skill(map: &mut Map, guid: ObjectGuid, skill: u32) {
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .skills
            .push(SkillRow {
                skill,
                value: 300,
                max: 300,
            });
    }

    /// Assert the JEF-563 U1 shape: the fixture
    /// learns dual-wield only via spell 674.
    fn assert_563_no_dual_wield(map: &Map, guid: ObjectGuid) {
        assert!(
            !map.players
                .get(&guid)
                .expect("player")
                .player
                .deferred
                .spells
                .iter()
                .any(|s| s.spell == 674),
            "fixture must lack dual-wield (674)"
        );
    }

    // JEF-563: holdables bypass the dual-wield
    // demand like shields (`Player.cpp:9701-9709`
    // has no arm for `INVTYPE_HOLDABLE`).
    #[test]
    fn equip_563_holdable_equips_without_dual_wield() {
        let mut stores = WorldStores::empty();
        stores
            .item_prototypes
            .insert_for_tests(holdable_563_proto());
        let (map, guid) = drv_probe_map(stores);
        assert_563_no_dual_wield(&map, guid);
        let player = map.players.get(&guid).expect("player").player.clone();
        let proto = holdable_563_proto();
        let got = map.can_equip_item(&player, NULL_SLOT, &proto, None, false);
        assert_eq!(
            got,
            Ok(SLOT_OFF_HAND),
            "holdable must equip offhand without 674"
        );
    }

    // JEF-563: offhand weapons keep the
    // dual-wield demand (`Player.cpp:9701-9705`).
    #[test]
    fn equip_563_weaponoffhand_denied_without_dual_wield() {
        let mut stores = WorldStores::empty();
        stores
            .item_prototypes
            .insert_for_tests(offhand_563_weapon_proto());
        let (mut map, guid) = drv_probe_map(stores);
        assert_563_no_dual_wield(&map, guid);
        seed_563_skill(&mut map, guid, 43);
        let player = map.players.get(&guid).expect("player").player.clone();
        let proto = offhand_563_weapon_proto();
        let got = map.can_equip_item(&player, NULL_SLOT, &proto, None, false);
        assert_eq!(
            got,
            Err(ERR_CANT_DUAL_WIELD),
            "offhand weapon must demand 674"
        );
    }

    // JEF-563: learning 674 opens the offhand
    // weapon arm.
    #[test]
    fn equip_563_weaponoffhand_equips_with_dual_wield() {
        let mut stores = WorldStores::empty();
        stores
            .item_prototypes
            .insert_for_tests(offhand_563_weapon_proto());
        let (mut map, guid) = drv_probe_map(stores);
        seed_563_skill(&mut map, guid, 43);
        // Learn through the production path so the dual-wield
        // latch sets (EXC-DRV-32); a pushed row would bypass it.
        assert!(
            map.players
                .get_mut(&guid)
                .expect("player")
                .player
                .learn_spell(674),
            "fixture must newly learn dual-wield (674)"
        );
        let player = map.players.get(&guid).expect("player").player.clone();
        let proto = offhand_563_weapon_proto();
        let got = map.can_equip_item(&player, NULL_SLOT, &proto, None, false);
        assert_eq!(got, Ok(SLOT_OFF_HAND), "offhand weapon must equip with 674");
    }

    // JEF-563: the 2H arm is untouched — a 2H
    // equip with the offhand occupied stays
    // blocked without swap.
    #[test]
    fn equip_563_twohand_blocked_with_offhand_occupied() {
        let mut stores = WorldStores::empty();
        stores.item_prototypes.insert_for_tests(drv6_shield_proto());
        stores.item_prototypes.insert_for_tests(twohand_563_proto());
        let (mut map, guid) = drv_probe_map(stores);
        seed_563_skill(&mut map, guid, 55);
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(equip_563_row(DRV6_SHIELD, item_guid, SLOT_OFF_HAND));
        let player = map.players.get(&guid).expect("player").player.clone();
        let proto = twohand_563_proto();
        let got = map.can_equip_item(&player, NULL_SLOT, &proto, None, false);
        assert_eq!(
            got,
            Err(ERR_TWOHANDED_EQUIPPED),
            "2H must stay blocked with offhand occupied"
        );
    }

    // JEF-563: the kept two-hand arm still
    // covers shields (`Player.cpp:9711-9712`).
    #[test]
    fn equip_563_shield_blocked_with_twohand_equipped() {
        let mut stores = WorldStores::empty();
        stores.item_prototypes.insert_for_tests(drv6_shield_proto());
        stores.item_prototypes.insert_for_tests(twohand_563_proto());
        let (mut map, guid) = drv_probe_map(stores);
        assert_563_no_dual_wield(&map, guid);
        seed_563_skill(&mut map, guid, 433);
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(equip_563_row(TWOHAND_563, item_guid, SLOT_MAIN_HAND));
        let player = map.players.get(&guid).expect("player").player.clone();
        let proto = drv6_shield_proto();
        let got = map.can_equip_item(&player, NULL_SLOT, &proto, None, false);
        assert_eq!(
            got,
            Err(ERR_TWOHANDED_EQUIPPED),
            "shield must stay blocked with 2H equipped"
        );
    }

    /// Offhand shield row with the given
    /// durability (JEF-563 bypass: placed
    /// directly, like the adopted probe).
    fn drv6_shield_row(item_guid: u32, durability: u16) -> InventoryRow {
        InventoryRow {
            item: ItemInstanceRow {
                creator_guid: 0,
                gift_creator_guid: 0,
                count: 1,
                duration: 0,
                charges: String::new(),
                flags: 0,
                enchantments: String::new(),
                random_property_id: 0,
                durability,
                text: 0,
                item_guid,
                item_id: DRV6_SHIELD,
                generated_loot: 0,
            },
            bag: 0,
            slot: 16, // SLOT_OFF_HAND
        }
    }

    /// Shield proto variant (Block value and max
    /// durability parametrized for the gate arms).
    fn drv6_shield_proto_variant(block: u32, max_durability: u32) -> ItemPrototype {
        ItemPrototype {
            block,
            max_durability,
            ..drv6_shield_proto()
        }
    }

    /// Pokes the sticky `can_block` latch directly,
    /// simulating a latch set while a good shield
    /// was equipped (the oracle latch never
    /// clears). Isolates the reader's LIVE shield
    /// checks from the latch.
    fn drv6_poke_latch(map: &mut Map, guid: ObjectGuid) {
        map.players.get_mut(&guid).expect("player").player.can_block = true;
    }

    fn drv6_set_block_field(map: &mut Map, guid: ObjectGuid, value: f32) {
        map.unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_f32(offsets::PLAYER_BLOCK_PERCENTAGE, value);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact 0.0 read is the pin
    fn drv6_no_shield_reads_zero() {
        let (mut map, guid) = drv_probe_map(WorldStores::empty());
        drv6_set_block_field(&mut map, guid, 5.0);
        assert_eq!(map.unit_block_chance(guid), 0.0);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact 0.0 read is the pin
    fn drv6_unlatched_shield_reads_zero() {
        let mut stores = WorldStores::empty();
        stores.item_prototypes.insert_for_tests(drv6_shield_proto());
        let (mut map, guid) = drv_probe_map(stores);
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv6_shield_row(item_guid, 0));
        drv_assert_equipped(&map, guid, item_guid, "shield");
        // No latch: the shield is present but the
        // gate never ran.
        drv6_set_block_field(&mut map, guid, 5.0);
        assert_eq!(map.unit_block_chance(guid), 0.0);
    }

    #[test]
    #[allow(clippy::float_cmp)] // bit-exact field round-trip is the pin
    fn drv6_latched_shield_reads_field() {
        let mut stores = WorldStores::empty();
        stores.item_prototypes.insert_for_tests(drv6_shield_proto());
        let (mut map, guid) = drv_probe_map(stores);
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv6_shield_row(item_guid, 0));
        drv_assert_equipped(&map, guid, item_guid, "shield");
        drv6_latch(&mut map, guid);
        drv6_set_block_field(&mut map, guid, 7.5);
        assert_eq!(map.unit_block_chance(guid), 7.5);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact 0.0 read is the pin
    fn drv6_broken_shield_reads_zero() {
        let mut stores = WorldStores::empty();
        stores
            .item_prototypes
            .insert_for_tests(drv6_shield_proto_variant(30, 100));
        let (mut map, guid) = drv_probe_map(stores);
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv6_shield_row(item_guid, 0));
        drv_assert_equipped(&map, guid, item_guid, "shield");
        // Sticky latch from when the shield was
        // whole; the live broken check must still
        // shut the read.
        drv6_poke_latch(&mut map, guid);
        drv6_set_block_field(&mut map, guid, 5.0);
        assert_eq!(map.unit_block_chance(guid), 0.0);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact 0.0 read is the pin
    fn drv6_zero_block_value_reads_zero() {
        let mut stores = WorldStores::empty();
        stores
            .item_prototypes
            .insert_for_tests(drv6_shield_proto_variant(0, 0));
        let (mut map, guid) = drv_probe_map(stores);
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv6_shield_row(item_guid, 0));
        drv_assert_equipped(&map, guid, item_guid, "shield");
        drv6_poke_latch(&mut map, guid);
        drv6_set_block_field(&mut map, guid, 5.0);
        assert_eq!(map.unit_block_chance(guid), 0.0);
    }

    #[test]
    #[allow(clippy::float_cmp)] // bit-exact field round-trip is the pin
    fn drv6_worn_shield_reads_field() {
        let mut stores = WorldStores::empty();
        stores
            .item_prototypes
            .insert_for_tests(drv6_shield_proto_variant(30, 100));
        let (mut map, guid) = drv_probe_map(stores);
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv6_shield_row(item_guid, 50));
        drv_assert_equipped(&map, guid, item_guid, "shield");
        drv6_latch(&mut map, guid);
        drv6_set_block_field(&mut map, guid, 5.0);
        assert_eq!(map.unit_block_chance(guid), 5.0);
    }

    // PARITY-PROBE JEF-452-DRV-13 (coordinator pre-fix red leg; fixer
    // adopts): applying a +dodge aura (type 49) then refreshing must
    // move the dodge field (C++ HandleModDodgeChance). Pre-fix RED:
    // aura.rs drops 47/49/51/52 and the field is frozen.
    const DRV13_DODGE_SPELL: u32 = 8031;

    #[test]
    fn probe_drv13_dodge_aura_moves_field() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV13_DODGE_SPELL,
            drv_aura_spell(DRV13_DODGE_SPELL, aura_type::MOD_DODGE_PERCENT, 500, 0),
        );
        let (mut map, guid) = drv_probe_map(stores);
        let before = map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .get_f32(offsets::PLAYER_DODGE_PERCENTAGE);
        map.apply_aura_by_id(guid, DRV13_DODGE_SPELL, guid);
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .refresh_derived_stats();
        let after = map
            .unit_base_mut(guid)
            .expect("unit")
            .values()
            .get_f32(offsets::PLAYER_DODGE_PERCENTAGE);
        assert!(
            after > before,
            "dodge field must move after +dodge aura (frozen {before}=={after})"
        );
    }

    // PARITY-PROBE JEF-452-DRV-15 (adopted): a +block-value-pct
    // aura (type 150, SPELL_AURA_MOD_SHIELD_BLOCKVALUE_PCT) must
    // multiply the block value (C++ Player.cpp:5178-5185). Pre-fix
    // RED: flat+str/20-1 with no pct multiply.
    const DRV15_PCT_SPELL: u32 = 8032;

    #[test]
    fn probe_drv15_blockvalue_pct_multiplies() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV15_PCT_SPELL,
            drv_aura_spell(DRV15_PCT_SPELL, aura_type::MOD_SHIELD_BLOCKVALUE_PCT, 10, 0),
        );
        let (mut map, guid) = drv_probe_map(stores);
        // Seed the flat input (shield block group) so the pct multiply
        // has a nonzero base to move: 29 + 20/20 - 1 = 29 with the
        // fixture strength.
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .shield_block_flat = 29.0;
        let before = map.unit_block_value(guid);
        assert_eq!(before, 29, "flat base must be nonzero for the pct leg");
        map.apply_aura_by_id(guid, DRV15_PCT_SPELL, guid);
        let after = map.unit_block_value(guid);
        assert!(
            after > before,
            "block value must grow under +pct aura (flat {before}=={after})"
        );
    }

    // DRV-15 production: exact pct multiply on a seeded base —
    // flat 29 plus a planted strength word 20 reads 29, and the
    // +10 pct aura lands 29 * 1.1 = 31.9 -> 31. The stored
    // register matches the holder amount exactly.
    #[test]
    fn drv15_pct_multiplies_seeded_base() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV15_PCT_SPELL,
            drv_aura_spell(DRV15_PCT_SPELL, aura_type::MOD_SHIELD_BLOCKVALUE_PCT, 10, 0),
        );
        let (mut map, guid) = drv_probe_map(stores);
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .shield_block_flat = 29.0;
        map.unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_u32(offsets::UNIT_FIELD_STAT0, 20);
        let before = map.unit_block_value(guid);
        assert_eq!(before, 29, "seeded base must read 29, got {before}");
        map.apply_aura_by_id(guid, DRV15_PCT_SPELL, guid);
        let amount = drv13_holder_amount(&map, guid, DRV15_PCT_SPELL);
        assert_eq!(amount, 10, "holder amount must be 10, got {amount}");
        let register = map
            .players
            .get(&guid)
            .expect("player")
            .player
            .unit
            .pct_aura_shield_blockvalue;
        assert!(
            (register - 10.0).abs() < f32::EPSILON,
            "stored pct total must be 10.0, got {register}"
        );
        let after = map.unit_block_value(guid);
        assert_eq!(after, 31, "29 * 1.1 must truncate to 31, got {after}");
    }

    // DRV-15 production: removal restores the flat base and
    // clears the stored total exactly (add/remove symmetry).
    #[test]
    #[allow(clippy::float_cmp)] // exact 0.0 store is the pin
    fn drv15_remove_restores_flat() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV15_PCT_SPELL,
            drv_aura_spell(DRV15_PCT_SPELL, aura_type::MOD_SHIELD_BLOCKVALUE_PCT, 10, 0),
        );
        let (mut map, guid) = drv_probe_map(stores);
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .shield_block_flat = 29.0;
        map.unit_base_mut(guid)
            .expect("unit")
            .values()
            .set_u32(offsets::UNIT_FIELD_STAT0, 20);
        let before = map.unit_block_value(guid);
        assert_eq!(before, 29, "seeded base must read 29, got {before}");
        map.apply_aura_by_id(guid, DRV15_PCT_SPELL, guid);
        let moved = map.unit_block_value(guid);
        assert!(
            moved > before,
            "block value must move under the aura, {before} -> {moved}"
        );
        map.remove_auras_due_to_spell(guid, DRV15_PCT_SPELL);
        let cleared = map.unit_block_value(guid);
        assert_eq!(
            cleared, before,
            "block value must return after removal, {before} -> {moved} -> {cleared}"
        );
        let total = map
            .players
            .get(&guid)
            .expect("player")
            .player
            .unit
            .pct_aura_shield_blockvalue;
        assert_eq!(total, 0.0, "stored pct total must clear exactly");
    }

    // DRV-14-finding remainder (ai.rs unit_stat_f32): a
    // raw-int-planted strength word must read true through
    // the creature block-value arm (`GetStat` u32->float,
    // `Unit.h:390`). Pre-fix the `from_bits` read saw ~0 for
    // any small int, so a level-60/100-str creature read 30.
    #[test]
    fn drv15_creature_arm_reads_raw_int_strength() {
        let (mut map, _) = drv_probe_map(WorldStores::empty());
        let creature = drv15_spawn_creature();
        let victim = creature.unit.guid();
        assert!(!victim.is_player(), "fixture must be a creature");
        map.creatures.insert(victim, creature);
        map.unit_base_mut(victim)
            .expect("creature base")
            .values()
            .set_u32(offsets::UNIT_FIELD_LEVEL, 60);
        map.unit_base_mut(victim)
            .expect("creature base")
            .values()
            .set_u32(offsets::UNIT_FIELD_STAT0, 100);
        // Creature arm: level/2 + strength/20 = 30 + 5.
        assert_eq!(map.unit_block_value(victim), 35);
    }

    // Minimal creature spawn for the DRV-15 creature-arm pin
    // (the `damage.rs` holy-victim shape, trimmed: level and
    // strength plant after spawn, so template stats do not
    // matter).
    struct Drv15Rng;

    impl SpawnRng for Drv15Rng {
        fn urand(&mut self, min: u32, _max: u32) -> u32 {
            min
        }
    }

    fn drv15_creature_info() -> CreatureInfo {
        CreatureInfo {
            entry: 35_015,
            level_min: 60,
            level_max: 60,
            faction: 14,
            inhabit_type: 1,
            creature_type: 1,
            detection_range: 25.0,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            base_attack_time: 2000,
            ranged_attack_time: 2000,
            damage_multiplier: 1.0,
            damage_variance: 0.2,
            armor_multiplier: 1.0,
            health_multiplier: 1.0,
            mana_multiplier: 1.0,
            ..Default::default()
        }
    }

    fn drv15_spawn_creature() -> Creature {
        let templates = CreatureTemplates::from_entries_for_tests(vec![drv15_creature_info()]);
        let equipment = EquipmentTemplates::default();
        let display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
            mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
                display_id: 100,
                ..Default::default()
            },
        ]);
        let resolver = DisplayResolver {
            scale_for_display: &|_| 1.0,
            model_for_display: &|_| None,
        };
        let rates = CreatureRates::default();
        let cls = ClassLevelStats::default();
        let no_items = |_: u32| None;
        let mut data = CreatureSpawn::default();
        data.creature_id[0] = 35_015;
        data.spawntimesecsmin = 300;
        data.spawntimesecsmax = 300;
        data.position = WorldLocation {
            map_id: 0,
            x: -8_948.0,
            y: -130.0,
            z: 83.5,
            o: 0.0,
        };
        Creature::spawn_from_db(
            500_002,
            &data,
            &templates,
            None,
            &equipment,
            &no_items,
            &cls,
            &display_addons,
            &resolver,
            &rates,
            0,
            0,
            false,
            &mut Drv15Rng,
        )
        .expect("spawn drv15 creature")
    }

    // PARITY-PROBE JEF-452-DRV-28 (coordinator pre-fix red leg; fixer
    // adopts): a fire-resist aura must write the fire resist-buff-mod
    // display fields (C++ SpellAuras.cpp:4415+). Pre-fix RED: all zero.
    const DRV28_RESIST_SPELL: u32 = 8033;

    #[test]
    fn probe_drv28_resist_display_written() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV28_RESIST_SPELL,
            drv_aura_spell(DRV28_RESIST_SPELL, aura_type::MOD_RESISTANCE, 100, 4),
        );
        let (mut map, guid) = drv_probe_map(stores);
        map.apply_aura_by_id(guid, DRV28_RESIST_SPELL, guid);
        let unit = map.unit_base_mut(guid).expect("unit");
        let mut total = 0i32;
        for school in 0..7u16 {
            total += unit
                .values()
                .get_i32(offsets::PLAYER_FIELD_RESISTANCEBUFFMODSPOSITIVE + school)
                + unit
                    .values()
                    .get_i32(offsets::PLAYER_FIELD_RESISTANCEBUFFMODSNEGATIVE + school);
        }
        assert!(
            total != 0,
            "resist display fields must record the resist aura (all zero)"
        );
    }

    // DRV-28 production: the resist display halves land per
    // the oracle sign rule (amount-signed half, apply adds,
    // remove subtracts), zeroed at materialize, invisible
    // to the combat roll.
    const DRV28_CURSE_SPELL: u32 = 8034;
    const DRV28_PCT_SPELL: u32 = 8035;
    const DRV28_EXCLUSIVE_SPELL: u32 = 8036;
    const DRV28_FIRE: u16 = 2;

    fn drv28_halves(map: &mut Map, guid: ObjectGuid, school: u16) -> (f32, f32) {
        let values = map.unit_base_mut(guid).expect("unit").values();
        (
            values.get_f32(offsets::PLAYER_FIELD_RESISTANCEBUFFMODSPOSITIVE + school),
            values.get_f32(offsets::PLAYER_FIELD_RESISTANCEBUFFMODSNEGATIVE + school),
        )
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact half pins are the point
    fn drv28_pos_half_lands_on_fire_buff() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV28_RESIST_SPELL,
            drv_aura_spell(DRV28_RESIST_SPELL, aura_type::MOD_RESISTANCE, 100, 4),
        );
        let (mut map, guid) = drv_probe_map(stores);
        map.apply_aura_by_id(guid, DRV28_RESIST_SPELL, guid);
        for school in 0..7u16 {
            let (pos, neg) = drv28_halves(&mut map, guid, school);
            if school == DRV28_FIRE {
                assert_eq!(pos, 100.0, "fire pos half must land 100.0");
                assert_eq!(neg, 0.0, "fire neg half must stay 0.0");
            } else {
                assert_eq!(
                    (pos, neg),
                    (0.0, 0.0),
                    "school {school} halves must stay zero"
                );
            }
        }
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact half pins are the point
    fn drv28_neg_half_lands_on_curse() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV28_CURSE_SPELL,
            drv_aura_spell(DRV28_CURSE_SPELL, aura_type::MOD_RESISTANCE, -40, 4),
        );
        let (mut map, guid) = drv_probe_map(stores);
        map.apply_aura_by_id(guid, DRV28_CURSE_SPELL, guid);
        for school in 0..7u16 {
            let (pos, neg) = drv28_halves(&mut map, guid, school);
            if school == DRV28_FIRE {
                assert_eq!(pos, 0.0, "fire pos half must stay 0.0");
                assert_eq!(neg, -40.0, "fire neg half must land -40.0");
            } else {
                assert_eq!(
                    (pos, neg),
                    (0.0, 0.0),
                    "school {school} halves must stay zero"
                );
            }
        }
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact zero is the pin
    fn drv28_remove_clears_halves() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV28_RESIST_SPELL,
            drv_aura_spell(DRV28_RESIST_SPELL, aura_type::MOD_RESISTANCE, 100, 4),
        );
        let (mut map, guid) = drv_probe_map(stores);
        map.apply_aura_by_id(guid, DRV28_RESIST_SPELL, guid);
        let (pos, _) = drv28_halves(&mut map, guid, DRV28_FIRE);
        assert_eq!(pos, 100.0, "fire pos half must land before removal");
        map.remove_auras_due_to_spell(guid, DRV28_RESIST_SPELL);
        for school in 0..7u16 {
            let (pos, neg) = drv28_halves(&mut map, guid, school);
            assert_eq!(
                (pos, neg),
                (0.0, 0.0),
                "school {school} halves must clear exactly on removal"
            );
        }
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact zero is the pin
    fn drv28_materialize_zeroes_halves() {
        let (mut map, guid) = drv_probe_map(WorldStores::empty());
        for school in 0..7u16 {
            let (pos, neg) = drv28_halves(&mut map, guid, school);
            assert_eq!(
                (pos, neg),
                (0.0, 0.0),
                "school {school} halves must be zero at materialize"
            );
        }
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact half pins are the point
    fn drv28_pct_and_exclusive_record_magnitude() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV28_PCT_SPELL,
            drv_aura_spell(DRV28_PCT_SPELL, aura_type::MOD_RESISTANCE_PCT, 25, 4),
        );
        stores.spells.spells.insert(
            DRV28_EXCLUSIVE_SPELL,
            drv_aura_spell(
                DRV28_EXCLUSIVE_SPELL,
                aura_type::MOD_RESISTANCE_EXCLUSIVE,
                30,
                4,
            ),
        );
        let (mut map, guid) = drv_probe_map(stores);
        map.apply_aura_by_id(guid, DRV28_PCT_SPELL, guid);
        map.apply_aura_by_id(guid, DRV28_EXCLUSIVE_SPELL, guid);
        let (pos, neg) = drv28_halves(&mut map, guid, DRV28_FIRE);
        assert_eq!(pos, 55.0, "fire pos half must sum 25 + 30");
        assert_eq!(neg, 0.0, "fire neg half must stay 0.0");
        map.remove_auras_due_to_spell(guid, DRV28_PCT_SPELL);
        map.remove_auras_due_to_spell(guid, DRV28_EXCLUSIVE_SPELL);
        for school in 0..7u16 {
            let (pos, neg) = drv28_halves(&mut map, guid, school);
            assert_eq!(
                (pos, neg),
                (0.0, 0.0),
                "school {school} halves must clear exactly on removal"
            );
        }
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact half pins are the point
    fn drv28_refresh_preserves_halves() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV28_RESIST_SPELL,
            drv_aura_spell(DRV28_RESIST_SPELL, aura_type::MOD_RESISTANCE, 100, 4),
        );
        let (mut map, guid) = drv_probe_map(stores);
        map.apply_aura_by_id(guid, DRV28_RESIST_SPELL, guid);
        // The load-only seed gate must not re-zero under a
        // live aura: neither refresh entry moves the halves.
        drv13_refresh(&mut map, guid);
        let (pos, _) = drv28_halves(&mut map, guid, DRV28_FIRE);
        assert_eq!(pos, 100.0, "derived refresh must preserve halves");
        let stores = map.stores.clone();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
        let (pos, _) = drv28_halves(&mut map, guid, DRV28_FIRE);
        assert_eq!(pos, 100.0, "equip refresh must preserve halves");
    }

    // DRV-28 boundary: the combat roll reads the composed
    // resist (`unit_resistance` over the field plus the
    // 83/142/22/143 slots, EXC-DRV-12; holy gated to 0) —
    // clobbering every display half must not move it.
    // Display writes change bytes only.
    #[test]
    #[allow(clippy::float_cmp)] // exact half pins are the point
    fn drv28_combat_roll_independent_of_display() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV28_RESIST_SPELL,
            drv_aura_spell(DRV28_RESIST_SPELL, aura_type::MOD_RESISTANCE, 100, 4),
        );
        let (mut map, guid) = drv_probe_map(stores);
        let school = u32::from(DRV28_FIRE);
        let unbuffed = map.unit_resistance(guid, school);
        map.apply_aura_by_id(guid, DRV28_RESIST_SPELL, guid);
        let buffed = map.unit_resistance(guid, school);
        assert_eq!(
            buffed,
            unbuffed + 100,
            "roll input must fold the aura, {unbuffed} -> {buffed}"
        );
        {
            let values = map.unit_base_mut(guid).expect("unit").values();
            for s in 0..7u16 {
                values.set_f32(offsets::PLAYER_FIELD_RESISTANCEBUFFMODSPOSITIVE + s, 9999.0);
                values.set_f32(
                    offsets::PLAYER_FIELD_RESISTANCEBUFFMODSNEGATIVE + s,
                    -9999.0,
                );
            }
        }
        let clobbered = map.unit_resistance(guid, school);
        assert_eq!(
            clobbered, buffed,
            "roll input must ignore the display halves, {buffed} -> {clobbered}"
        );
        let (pos, neg) = drv28_halves(&mut map, guid, DRV28_FIRE);
        assert_eq!(
            (pos, neg),
            (9999.0, -9999.0),
            "clobber must really land (non-vacuous)"
        );
    }

    // DRV-13 production: unrestricted parry/block/crit auras
    // land on their fields through the maintained totals;
    // restricted sources need a fitting weapon; removal
    // clears; refreshes preserve.
    const DRV13_PARRY_SPELL: u32 = 8041;
    const DRV13_BLOCK_SPELL: u32 = 8042;
    const DRV13_CRIT_SPELL: u32 = 8043;
    const DRV13_RESTRICTED_PARRY_SPELL: u32 = 8044;
    const DRV13_RESTRICTED_CRIT_SPELL: u32 = 8045;
    const DRV13_SWORD_ITEM: u32 = 8046;
    const DRV13_BOW_ITEM: u32 = 8048;

    /// Weapon-restricted aura source (swords): the parry/crit
    /// fit arms read these fields, not the effect.
    fn drv13_restricted_spell(id: u32, aura: u32, base_points: i32) -> SpellEntry {
        SpellEntry {
            equipped_item_class: 2,              // weapons
            equipped_item_subclass_mask: 1 << 7, // swords
            ..drv_aura_spell(id, aura, base_points, 0)
        }
    }

    fn drv13_sword_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: DRV13_SWORD_ITEM,
            class: 2,           // weapon
            subclass: 7,        // sword
            inventory_type: 13, // one-hand
            allowable_class: 1,
            allowable_race: 1,
            ..Default::default()
        }
    }

    fn drv13_bow_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: DRV13_BOW_ITEM,
            class: 2,           // weapon
            subclass: 2,        // bow
            inventory_type: 15, // ranged
            allowable_class: 1,
            allowable_race: 1,
            ..Default::default()
        }
    }

    fn drv13_ranged_row(item_guid: u32) -> InventoryRow {
        let mut row = drv13_mainhand_row(item_guid);
        row.item.item_id = DRV13_BOW_ITEM;
        row.slot = 17; // SLOT_RANGED
        row
    }

    fn drv13_mainhand_row(item_guid: u32) -> InventoryRow {
        InventoryRow {
            item: ItemInstanceRow {
                creator_guid: 0,
                gift_creator_guid: 0,
                count: 1,
                duration: 0,
                charges: String::new(),
                flags: 0,
                enchantments: String::new(),
                random_property_id: 0,
                durability: 0,
                text: 0,
                item_guid,
                item_id: DRV13_SWORD_ITEM,
                generated_loot: 0,
            },
            bag: 0,
            slot: 15, // SLOT_MAIN_HAND
        }
    }

    fn drv13_field(map: &mut Map, guid: ObjectGuid, field: u16) -> f32 {
        map.unit_base_mut(guid)
            .expect("unit")
            .values()
            .get_f32(field)
    }

    fn drv13_holder_amount(map: &Map, guid: ObjectGuid, spell_id: u32) -> i32 {
        map.aura_holders(guid)
            .iter()
            .find(|h| h.spell_id == spell_id)
            .expect("holder")
            .effects[0]
            .expect("effect")
            .amount
    }

    fn drv13_refresh(map: &mut Map, guid: ObjectGuid) {
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .refresh_derived_stats();
    }

    /// Seed one skill row at the level-60 max (creation
    /// always seeds defense/unarmed; a skill-less 60 would
    /// floor every field via the (0 - max) deltas — the s9b
    /// precedent). The cascade reads the rows directly, so
    /// a refresh picks them up.
    fn drv13_seed_skill(map: &mut Map, guid: ObjectGuid, skill: u32) {
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .skills
            .push(SkillRow {
                skill,
                value: 300,
                max: 300,
            });
    }

    #[test]
    fn drv13_parry_aura_moves_field() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV13_PARRY_SPELL,
            drv_aura_spell(DRV13_PARRY_SPELL, aura_type::MOD_PARRY_PERCENT, 40, 0),
        );
        let (mut map, guid) = drv_probe_map(stores);
        drv13_seed_skill(&mut map, guid, 95); // defense
        // Latch the parry gate (unlatched gates read 0
        // whatever the totals hold).
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .learn_spell(3127);
        drv13_refresh(&mut map, guid);
        let before = drv13_field(&mut map, guid, offsets::PLAYER_PARRY_PERCENTAGE);
        map.apply_aura_by_id(guid, DRV13_PARRY_SPELL, guid);
        drv13_refresh(&mut map, guid);
        #[allow(clippy::cast_precision_loss)]
        let amount = drv13_holder_amount(&map, guid, DRV13_PARRY_SPELL) as f32;
        let after = drv13_field(&mut map, guid, offsets::PLAYER_PARRY_PERCENTAGE);
        assert!(
            (after - before - amount).abs() < 1e-6,
            "parry must move by the aura amount, {before} -> {after} (amount {amount})"
        );
    }

    #[test]
    fn drv13_block_aura_moves_field() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV13_BLOCK_SPELL,
            drv_aura_spell(DRV13_BLOCK_SPELL, aura_type::MOD_BLOCK_PERCENT, 25, 0),
        );
        stores.item_prototypes.insert_for_tests(drv6_shield_proto());
        let (mut map, guid) = drv_probe_map(stores);
        drv13_seed_skill(&mut map, guid, 95); // defense
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv6_shield_row(item_guid, 0));
        drv_assert_equipped(&map, guid, item_guid, "shield");
        drv6_latch(&mut map, guid);
        let before = drv13_field(&mut map, guid, offsets::PLAYER_BLOCK_PERCENTAGE);
        map.apply_aura_by_id(guid, DRV13_BLOCK_SPELL, guid);
        drv13_refresh(&mut map, guid);
        #[allow(clippy::cast_precision_loss)]
        let amount = drv13_holder_amount(&map, guid, DRV13_BLOCK_SPELL) as f32;
        let after = drv13_field(&mut map, guid, offsets::PLAYER_BLOCK_PERCENTAGE);
        assert!(
            (after - before - amount).abs() < 1e-6,
            "block must move by the aura amount, {before} -> {after} (amount {amount})"
        );
    }

    #[test]
    fn drv13_crit_aura_moves_both_fields() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV13_CRIT_SPELL,
            drv_aura_spell(DRV13_CRIT_SPELL, aura_type::MOD_CRIT_PERCENT, 30, 0),
        );
        stores.item_prototypes.insert_for_tests(drv13_bow_proto());
        let (mut map, guid) = drv_probe_map(stores);
        drv13_seed_skill(&mut map, guid, 162); // unarmed
        drv13_seed_skill(&mut map, guid, 45); // bows
        // Bow in the ranged slot: an empty ranged arm reads
        // skill 0 and floors the field.
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv13_ranged_row(item_guid));
        drv_assert_equipped(&map, guid, item_guid, "bow");
        drv6_latch(&mut map, guid);
        let melee_before = drv13_field(&mut map, guid, offsets::PLAYER_CRIT_PERCENTAGE);
        let ranged_before = drv13_field(&mut map, guid, offsets::PLAYER_RANGED_CRIT_PERCENTAGE);
        map.apply_aura_by_id(guid, DRV13_CRIT_SPELL, guid);
        // The add path already re-ran the cascade (the C++
        // handler refreshes on apply): both fields move
        // before any manual refresh.
        let melee_mid = drv13_field(&mut map, guid, offsets::PLAYER_CRIT_PERCENTAGE);
        #[allow(clippy::cast_precision_loss)]
        let amount = drv13_holder_amount(&map, guid, DRV13_CRIT_SPELL) as f32;
        assert!(
            (melee_mid - melee_before - amount).abs() < 1e-6,
            "melee crit must move on apply, {melee_before} -> {melee_mid} (amount {amount})"
        );
        drv13_refresh(&mut map, guid);
        let melee_after = drv13_field(&mut map, guid, offsets::PLAYER_CRIT_PERCENTAGE);
        let ranged_after = drv13_field(&mut map, guid, offsets::PLAYER_RANGED_CRIT_PERCENTAGE);
        assert!(
            (melee_after - melee_before - amount).abs() < 1e-6,
            "melee crit must move by the aura amount, {melee_before} -> {melee_after}"
        );
        assert!(
            (ranged_after - ranged_before - amount).abs() < 1e-6,
            "ranged crit must move by the aura amount, {ranged_before} -> {ranged_after}"
        );
    }

    #[test]
    fn drv13_restricted_parry_needs_mainhand_fit() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV13_RESTRICTED_PARRY_SPELL,
            drv13_restricted_spell(
                DRV13_RESTRICTED_PARRY_SPELL,
                aura_type::MOD_PARRY_PERCENT,
                35,
            ),
        );
        stores.item_prototypes.insert_for_tests(drv13_sword_proto());
        let (mut map, guid) = drv_probe_map(stores);
        drv13_seed_skill(&mut map, guid, 95); // defense
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .learn_spell(3127);
        drv13_refresh(&mut map, guid);
        let before = drv13_field(&mut map, guid, offsets::PLAYER_PARRY_PERCENTAGE);
        // No weapon: the restricted aura lands but counts
        // nothing.
        map.apply_aura_by_id(guid, DRV13_RESTRICTED_PARRY_SPELL, guid);
        drv13_refresh(&mut map, guid);
        let unfitted = drv13_field(&mut map, guid, offsets::PLAYER_PARRY_PERCENTAGE);
        assert!(
            (unfitted - before).abs() < 1e-6,
            "unfitted parry aura must move nothing, {before} -> {unfitted}"
        );
        // Equip a fitting sword through the production
        // inventory path: the recompute picks the live aura
        // up with no manual refresh.
        let pre = map
            .players
            .get(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .clone();
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv13_mainhand_row(item_guid));
        map.sync_inventory(guid, &pre);
        #[allow(clippy::cast_precision_loss)]
        let amount = drv13_holder_amount(&map, guid, DRV13_RESTRICTED_PARRY_SPELL) as f32;
        let fitted = drv13_field(&mut map, guid, offsets::PLAYER_PARRY_PERCENTAGE);
        assert!(
            (fitted - before - amount).abs() < 1e-6,
            "fitted parry aura must move by the amount, {before} -> {fitted} (amount {amount})"
        );
    }

    #[test]
    fn drv13_restricted_crit_splits_arms() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV13_RESTRICTED_CRIT_SPELL,
            drv13_restricted_spell(DRV13_RESTRICTED_CRIT_SPELL, aura_type::MOD_CRIT_PERCENT, 20),
        );
        stores.item_prototypes.insert_for_tests(drv13_sword_proto());
        let (mut map, guid) = drv_probe_map(stores);
        drv13_seed_skill(&mut map, guid, 43); // swords
        // Sword mainhand, empty ranged arm: fit is read at
        // apply from the live rows.
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(drv13_mainhand_row(item_guid));
        drv_assert_equipped(&map, guid, item_guid, "sword");
        // Equip refresh so the weapon-skill routing sees
        // the sword (unarmed fallback would tank the
        // melee delta).
        drv6_latch(&mut map, guid);
        let melee_before = drv13_field(&mut map, guid, offsets::PLAYER_CRIT_PERCENTAGE);
        let ranged_before = drv13_field(&mut map, guid, offsets::PLAYER_RANGED_CRIT_PERCENTAGE);
        map.apply_aura_by_id(guid, DRV13_RESTRICTED_CRIT_SPELL, guid);
        drv13_refresh(&mut map, guid);
        #[allow(clippy::cast_precision_loss)]
        let amount = drv13_holder_amount(&map, guid, DRV13_RESTRICTED_CRIT_SPELL) as f32;
        let melee_after = drv13_field(&mut map, guid, offsets::PLAYER_CRIT_PERCENTAGE);
        let ranged_after = drv13_field(&mut map, guid, offsets::PLAYER_RANGED_CRIT_PERCENTAGE);
        assert!(
            (melee_after - melee_before - amount).abs() < 1e-6,
            "melee crit must move by the fitted amount, {melee_before} -> {melee_after}"
        );
        assert!(
            (ranged_after - ranged_before).abs() < 1e-6,
            "ranged crit must stay without a ranged fit, {ranged_before} -> {ranged_after}"
        );
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact 0.0 store is the pin
    fn drv13_remove_clears_totals() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV13_DODGE_SPELL,
            drv_aura_spell(DRV13_DODGE_SPELL, aura_type::MOD_DODGE_PERCENT, 45, 0),
        );
        let (mut map, guid) = drv_probe_map(stores);
        drv13_seed_skill(&mut map, guid, 95); // defense
        drv13_refresh(&mut map, guid);
        let before = drv13_field(&mut map, guid, offsets::PLAYER_DODGE_PERCENTAGE);
        map.apply_aura_by_id(guid, DRV13_DODGE_SPELL, guid);
        drv13_refresh(&mut map, guid);
        let moved = drv13_field(&mut map, guid, offsets::PLAYER_DODGE_PERCENTAGE);
        assert!(
            moved > before,
            "dodge must move under the aura, {before} -> {moved}"
        );
        // Removal re-runs the cascade itself (the C++
        // handler refreshes on unapply): the field returns
        // with no manual refresh, and the stored total is
        // exactly zero.
        map.remove_auras_due_to_spell(guid, DRV13_DODGE_SPELL);
        let cleared = drv13_field(&mut map, guid, offsets::PLAYER_DODGE_PERCENTAGE);
        assert!(
            (cleared - before).abs() < 1e-6,
            "dodge must return after removal, {before} -> {moved} -> {cleared}"
        );
        let total = map
            .players
            .get(&guid)
            .expect("player")
            .player
            .unit
            .pct_aura_dodge;
        assert_eq!(total, 0.0, "stored dodge total must clear exactly");
    }

    #[test]
    fn drv13_refresh_preserves_totals() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            DRV13_DODGE_SPELL,
            drv_aura_spell(DRV13_DODGE_SPELL, aura_type::MOD_DODGE_PERCENT, 45, 0),
        );
        let (mut map, guid) = drv_probe_map(stores);
        drv13_seed_skill(&mut map, guid, 95); // defense
        drv13_refresh(&mut map, guid);
        let before = drv13_field(&mut map, guid, offsets::PLAYER_DODGE_PERCENTAGE);
        map.apply_aura_by_id(guid, DRV13_DODGE_SPELL, guid);
        drv13_refresh(&mut map, guid);
        let moved = drv13_field(&mut map, guid, offsets::PLAYER_DODGE_PERCENTAGE);
        assert!(
            moved > before,
            "dodge must move under the aura, {before} -> {moved}"
        );
        // Every refresh entry re-reads the produced totals:
        // a default-totals refresh would drop the field back
        // to `before` here.
        drv13_refresh(&mut map, guid);
        let refreshed = drv13_field(&mut map, guid, offsets::PLAYER_DODGE_PERCENTAGE);
        assert!(
            (refreshed - moved).abs() < 1e-6,
            "refresh must preserve aura percentages, {moved} -> {refreshed}"
        );
        let stores = map.stores.clone();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
        let equipped = drv13_field(&mut map, guid, offsets::PLAYER_DODGE_PERCENTAGE);
        assert!(
            (equipped - moved).abs() < 1e-6,
            "equip refresh must preserve aura percentages, {moved} -> {equipped}"
        );
    }

    const EQSP_STR_SPELL: u32 = 92_401;
    const EQSP_PROTO: u32 = 92_402;
    const EQSP_GATED_SPELL: u32 = 92_403;

    fn eqsp_str_spell() -> SpellEntry {
        SpellEntry {
            id: EQSP_STR_SPELL,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_STAT,
                    misc_value: 0, // STAT_STRENGTH
                    base_points: 9,
                    die_sides: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        }
    }

    fn eqsp_proto(spells: &[(u32, u32)]) -> ItemPrototype {
        let mut proto = ItemPrototype {
            item_id: EQSP_PROTO,
            class: 4,          // armor
            subclass: 1,       // cloth
            inventory_type: 5, // chest
            allowable_class: 1,
            allowable_race: 1,
            ..Default::default()
        };
        for (i, (spell_id, trigger)) in spells.iter().enumerate() {
            proto.spells[i] = ItemSpell {
                spell_id: *spell_id,
                trigger: *trigger,
                ..Default::default()
            };
        }
        proto
    }

    fn eqsp_chest_row(item_guid: u32) -> InventoryRow {
        InventoryRow {
            item: ItemInstanceRow {
                creator_guid: 0,
                gift_creator_guid: 0,
                count: 1,
                duration: 0,
                charges: String::new(),
                flags: 0,
                enchantments: String::new(),
                random_property_id: 0,
                durability: 0,
                text: 0,
                item_guid,
                item_id: EQSP_PROTO,
                generated_loot: 0,
            },
            bag: 0,
            slot: 4, // chest
        }
    }

    fn eqsp_strength(map: &Map, guid: ObjectGuid) -> f32 {
        map.players
            .get(&guid)
            .expect("player")
            .player
            .unit
            .stat(STAT_STRENGTH)
    }

    fn eqsp_sync_equip(map: &mut Map, guid: ObjectGuid) -> u32 {
        let pre = map
            .players
            .get(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .clone();
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(eqsp_chest_row(item_guid));
        map.sync_inventory(guid, &pre);
        item_guid
    }

    #[test]
    fn eqsp_equip_casts_real_holder_and_moves_stat() {
        let mut stores = WorldStores::empty();
        stores
            .spells
            .spells
            .insert(EQSP_STR_SPELL, eqsp_str_spell());
        stores
            .item_prototypes
            .insert_for_tests(eqsp_proto(&[(EQSP_STR_SPELL, 1)]));
        let (mut map, guid) = drv_probe_map(stores);
        let before = eqsp_strength(&map, guid);
        eqsp_sync_equip(&mut map, guid);
        let holder = map
            .aura_holders(guid)
            .iter()
            .find(|h| h.spell_id == EQSP_STR_SPELL)
            .expect("equip spell holder")
            .clone();
        assert!(holder.from_equip, "holder must be equip-attributed");
        let amount = holder.effects[0].expect("real effects").amount;
        #[allow(clippy::cast_precision_loss)]
        let want = amount as f32;
        let moved = eqsp_strength(&map, guid) - before;
        assert!(
            (moved - want).abs() < 1e-6,
            "strength must move by the aura amount, {before} -> {} (amount {amount})",
            eqsp_strength(&map, guid),
        );
    }

    #[test]
    fn eqsp_unequip_removes_holder_and_restores_stat() {
        let mut stores = WorldStores::empty();
        stores
            .spells
            .spells
            .insert(EQSP_STR_SPELL, eqsp_str_spell());
        stores
            .item_prototypes
            .insert_for_tests(eqsp_proto(&[(EQSP_STR_SPELL, 1)]));
        let (mut map, guid) = drv_probe_map(stores);
        let before = eqsp_strength(&map, guid);
        let item_guid = eqsp_sync_equip(&mut map, guid);
        assert!(
            map.aura_holders(guid)
                .iter()
                .any(|h| h.spell_id == EQSP_STR_SPELL),
            "equip must land the holder first"
        );
        let pre = map
            .players
            .get(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .clone();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .retain(|row| row.item.item_guid != item_guid);
        map.sync_inventory(guid, &pre);
        assert!(
            !map.aura_holders(guid)
                .iter()
                .any(|h| h.spell_id == EQSP_STR_SPELL),
            "unequip must drop the equip holder"
        );
        assert!(
            (eqsp_strength(&map, guid) - before).abs() < 1e-6,
            "strength must restore, {before} -> {}",
            eqsp_strength(&map, guid),
        );
    }

    // PARITY-PROBE JEF-510 EXC-CBT-10 (staged RED, fixer adopts):
    // creature victims must add their MOD_DODGE/PARRY/BLOCK_PERCENT
    // aura sums to the flat 5.0 (floored at 0), and every victim
    // must read 0 while stunned (`Unit.cpp:2691-2775`).
    const CBT10_DODGE_SPELL: u32 = 91_010;
    const CBT10_PARRY_SPELL: u32 = 91_011;
    const CBT10_BLOCK_SPELL: u32 = 91_012;

    fn cbt10_creature_victim(stores: WorldStores) -> (Map, ObjectGuid) {
        let (mut map, _) = drv_probe_map(stores);
        let creature = drv15_spawn_creature();
        let victim = creature.unit.guid();
        assert!(!victim.is_player(), "fixture must be a creature");
        map.creatures.insert(victim, creature);
        (map, victim)
    }

    #[test]
    fn probe_cbt10_creature_dodge_reads_aura() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            CBT10_DODGE_SPELL,
            drv_aura_spell(CBT10_DODGE_SPELL, aura_type::MOD_DODGE_PERCENT, 10, 0),
        );
        let (mut map, victim) = cbt10_creature_victim(stores);
        map.apply_aura_by_id(victim, CBT10_DODGE_SPELL, victim);
        let chance = map.unit_dodge_chance(victim);
        assert!(
            (chance - 15.0).abs() < 1e-6,
            "creature dodge must add aura 49 (+10 to 5.0), got {chance}"
        );
    }

    #[test]
    fn probe_cbt10_creature_parry_reads_aura() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            CBT10_PARRY_SPELL,
            drv_aura_spell(CBT10_PARRY_SPELL, aura_type::MOD_PARRY_PERCENT, 8, 0),
        );
        let (mut map, victim) = cbt10_creature_victim(stores);
        map.apply_aura_by_id(victim, CBT10_PARRY_SPELL, victim);
        let chance = map.unit_parry_chance(victim);
        assert!(
            (chance - 13.0).abs() < 1e-6,
            "creature parry must add aura 47 (+8 to 5.0), got {chance}"
        );
    }

    #[test]
    fn probe_cbt10_creature_block_reads_aura() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            CBT10_BLOCK_SPELL,
            drv_aura_spell(CBT10_BLOCK_SPELL, aura_type::MOD_BLOCK_PERCENT, 6, 0),
        );
        let (mut map, victim) = cbt10_creature_victim(stores);
        map.apply_aura_by_id(victim, CBT10_BLOCK_SPELL, victim);
        let chance = map.unit_block_chance(victim);
        assert!(
            (chance - 11.0).abs() < 1e-6,
            "creature block must add aura 51 (+6 to 5.0), got {chance}"
        );
    }

    #[test]
    fn probe_cbt10_creature_avoidance_floors_at_zero() {
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            CBT10_DODGE_SPELL,
            drv_aura_spell(CBT10_DODGE_SPELL, aura_type::MOD_DODGE_PERCENT, -80, 0),
        );
        let (mut map, victim) = cbt10_creature_victim(stores);
        map.apply_aura_by_id(victim, CBT10_DODGE_SPELL, victim);
        let chance = map.unit_dodge_chance(victim);
        assert!(
            (chance - 0.0).abs() < 1e-6,
            "creature dodge must floor at 0 (5.0 - 80), got {chance}"
        );
    }

    #[test]
    fn probe_cbt10_stunned_victim_avoidance_zeroed() {
        use mangos_entities::unit::UNIT_STATE_STUNNED;
        let mut stores = WorldStores::empty();
        stores.spells.spells.insert(
            CBT10_DODGE_SPELL,
            drv_aura_spell(CBT10_DODGE_SPELL, aura_type::MOD_DODGE_PERCENT, 10, 0),
        );
        stores.spells.spells.insert(
            CBT10_PARRY_SPELL,
            drv_aura_spell(CBT10_PARRY_SPELL, aura_type::MOD_PARRY_PERCENT, 8, 0),
        );
        stores.spells.spells.insert(
            CBT10_BLOCK_SPELL,
            drv_aura_spell(CBT10_BLOCK_SPELL, aura_type::MOD_BLOCK_PERCENT, 6, 0),
        );
        let (mut map, victim) = cbt10_creature_victim(stores);
        map.apply_aura_by_id(victim, CBT10_DODGE_SPELL, victim);
        map.apply_aura_by_id(victim, CBT10_PARRY_SPELL, victim);
        map.apply_aura_by_id(victim, CBT10_BLOCK_SPELL, victim);
        map.unit_base_mut(victim)
            .expect("creature base")
            .add_unit_state(UNIT_STATE_STUNNED);
        let dodge = map.unit_dodge_chance(victim);
        assert!(
            (dodge - 0.0).abs() < 1e-6,
            "stunned victim dodge must read 0 (Unit.cpp:2691-2694), got {dodge}"
        );
        let parry = map.unit_parry_chance(victim);
        assert!(
            (parry - 0.0).abs() < 1e-6,
            "stunned victim parry must read 0 (Unit.cpp:2710-2714), got {parry}"
        );
        let block = map.unit_block_chance(victim);
        assert!(
            (block - 0.0).abs() < 1e-6,
            "stunned victim block must read 0 (Unit.cpp:2736-2740), got {block}"
        );
    }

    #[test]
    fn eqsp_form_gate_blocks_gated_spell_only() {
        const EQSP_BEAR_SPELL: u32 = 92_404;
        let mut stores = WorldStores::empty();
        stores
            .spells
            .spells
            .insert(EQSP_STR_SPELL, eqsp_str_spell());
        let mut gated = eqsp_str_spell();
        gated.id = EQSP_GATED_SPELL;
        gated.stances_not = 1 << (5 - 1); // bear form 5
        stores.spells.spells.insert(EQSP_GATED_SPELL, gated);
        stores.spells.spells.insert(
            EQSP_BEAR_SPELL,
            SpellEntry {
                id: EQSP_BEAR_SPELL,
                effects: [
                    SpellEffectData {
                        effect: effect::APPLY_AURA,
                        apply_aura_name: aura_type::MOD_SHAPESHIFT,
                        misc_value: 5,
                        ..Default::default()
                    },
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
        stores.shapeshift_forms.insert(5, 0);
        stores
            .item_prototypes
            .insert_for_tests(eqsp_proto(&[(EQSP_STR_SPELL, 1), (EQSP_GATED_SPELL, 1)]));
        let (mut map, guid) = drv_probe_map(stores);
        // Real form, not a poked byte: the nested
        // funnel refreshes re-derive form from live
        // shapeshift holders.
        map.apply_aura_by_id(guid, EQSP_BEAR_SPELL, guid);
        assert_eq!(
            map.unit_base_mut(guid)
                .expect("unit")
                .values()
                .get_byte(offsets::UNIT_FIELD_BYTES_1, 2),
            5,
            "shapeshift aura must drive form 5"
        );
        eqsp_sync_equip(&mut map, guid);
        let holders = map.aura_holders(guid);
        assert!(
            holders.iter().any(|h| h.spell_id == EQSP_STR_SPELL),
            "the fitting spell must land (the path ran)"
        );
        assert!(
            !holders.iter().any(|h| h.spell_id == EQSP_GATED_SPELL),
            "the form-gated spell must not land, minimal or real"
        );
    }
}
