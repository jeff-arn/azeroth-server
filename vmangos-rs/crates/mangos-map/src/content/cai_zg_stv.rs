//! Zul'Gurub + Stranglethorn Vale creature scripts.
//!
//! Lane `cai_zg_stv`: per-script consts + state (25 `*Ai` structs) and the
//! `Map` bodies for the ZG/STV creature scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*` arms)
//! stays in the parent `content` module and routes here.
//!
//!
//! Covers the Zul'Gurub bosses plus the Stranglethorn Vale scripts (census
//! below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_zg_stv (consts + state) =====
// Mechanical transcription of VMaNGOS Zul'Gurub + Stranglethorn Vale CreatureAI
// scripts. Integration landed:
// `CreatureScriptAi` variants + `for_script` arms + local `*_state_mut`
// accessors + `creature_script_*` dispatcher arms all present (parent
// routes here).
//
// Per-script census { script_name, suggested variant, state struct, hooks }:
// - mob_yenniku -> Yenniku, YennikuAi, reset/update/spell_hit
// - mob_assistant_kryll -> AssistantKryll, AssistantKryllAi, reset/update
// (AddSC registration commented out; still implemented)
// - npc_pats_hellfire_guy -> PatsHellfireGuy, PatsHellfireGuyAi, reset/update
// - npc_witch_doctor_unbagwa -> WitchDoctorUnbagwa, WitchDoctorUnbagwaAi,
//   reset(+reset_creature)/just_summoned/summoned_creature_just_died/
//   summoned_creature_despawn/update(+start_event helper)
// - boss_arlokk -> Arlokk, ArlokkAi,
//   reset/aggro/just_died/just_summoned/update/just_reached_home
// - mob_prowler -> Prowler, ProwlerAi, reset/just_died/update
// - boss_gahzranka -> Gahzranka, GahzrankaAi,
//   reset/aggro/just_died/just_respawned/movement_inform/update
// - boss_hakkar -> Hakkar, HakkarAi, reset/aggro/just_died/update
// - boss_jeklik -> Jeklik, JeklikAi,
//   reset/aggro/just_died/just_reached_home/update(+enter_evade
//   pre-base; ctor channeling cast has no hook, see unresolved)
// - mob_batrider -> Batrider, BatriderAi, reset/update/spell_hit_target
// - npc_guru_bat_rider -> GuruBatRider, GuruBatRiderAi, reset/aggro/update
// - boss_jindo -> Jindo, JindoAi,
//   reset/aggro/just_died/just_summoned/update/spell_hit_target
// - mob_shade_of_jindo -> ShadeOfJindo, ShadeOfJindoAi,
//   reset/update/damage_taken
// - mob_brain_wash -> BrainWashTotem, BrainWashTotemAi, reset/update
// - boss_mandokir -> Mandokir, MandokirAi,
//   reset/aggro/killed_unit/just_summoned/move_in_line_of_sight/
//   spell_hit_target/update
// - mob_ohgan -> Ohgan, OhganAi, reset/just_died/killed_unit/update
// - mob_chained_spirit -> ChainedSpirit, ChainedSpiritAi,
//   reset/update/movement_inform/spell_hit_target
//   (GetData(0) has no hook; mandokir reads the state directly)
// - mob_vilebranche -> Vilebranche, STATELESS, update
// (AddSC registration commented out; JustDied empty)
// - boss_marli -> Marli, MarliAi,
//   reset/aggro/just_summoned/just_died/spell_hit_target/update
// - boss_renataki -> Renataki, RenatakiAi, reset/just_died/update
// - boss_venoxis -> Venoxis, VenoxisAi,
//   reset/aggro/enter_evade/just_reached_home/just_died/update
// - npc_gurubashi_axethrower -> GurubashiAxeThrower, GurubashiAxeThrowerAi,
// reset/aggro/update (AddSC registration commented out)
// - npc_gurubashi_berserker -> GurubashiBerserker, GurubashiBerserkerAi,
//   reset/aggro/update
// - npc_hakkari_doctor -> HakkariDoctor, HakkariDoctorAi,
//   reset/just_died/update
// - npc_esprit_vaudou -> EspritVaudou, STATELESS, reset/update
// - npc_fils_hakkar -> FilsHakkar, FilsHakkarAi, reset/just_died/update
// (AddSC registration commented out)
// - npc_jinxed_voodoo_pile -> JinxedVoodooPile, JinxedVoodooPileAi,
//   reset/update (no hostile head; charm-gated)
//
// Reused from content.rs (NOT redefined): DONE, IN_PROGRESS, GO_STATE_ACTIVE,
// GO_STATE_READY, ZG_TYPE_*/ZG_DATA_* set, ZG_SPELL_THEKAL_...,
// ZG_NPC_* entries. SPELL_HAKKAR_POWER_DOWN (24693) has no shared const in
// content.rs, so per-script ARLOKK_/JEKLIK_/MARLI_/VENOXIS_ consts are defined
// below. ZG_NOT_STARTED/ZG_FAIL equivalents are also missing (only
// ZF_/SCH_/ULD_/etc. variants exist), so ZG_NOT_STARTED and JEKLIK_FAIL are
// defined here; the integrator may replace them with shared consts.

// ---- ----
const YENNIKU_SPELL_RELEASE: u32 = 3607;
const YENNIKU_RESET_DELAY_MS: u32 = 60_000;

const KRYLL_SPEECH_DELAY_MS: u32 = 360_000;

const HELLFIRE_GUY_SPELL_HELLFIRE_CAST_VISUAL: u32 = 24_207;
const HELLFIRE_GUY_CAST_DELAY_MS: u32 = 2000;

const UNBAGWA_NPC_ENRAGED_SILVERBACK_GORILLA: u32 = 1511;
const UNBAGWA_NPC_KONDA: u32 = 1516;
const UNBAGWA_NPC_MOKK_THE_SAVAGE: u32 = 1514;
const UNBAGWA_MAX_WAVE_COUNT: u8 = 3;
const UNBAGWA_MOB_WAVE_DELAY_MS: u32 = 10_000;
const UNBAGWA_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
/// `UNIT_NPC_FLAG_QUESTGIVER` for the reset/start flag flips.
const UNBAGWA_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
/// `FACTION_ESCORT_N_NEUTRAL_PASSIVE` for the start-event sticky
/// faction.
const UNBAGWA_FACTION_ESCORT_NEUTRAL_PASSIVE: u32 = 113;
const UNBAGWA_APES_SPAWN: [f32; 4] = [-13_773.62, -3.885_6, 41.564_1, 5.7];

// ---- ----
const ARLOKK_SAY_AGGRO: i32 = 10_461;
const ARLOKK_SAY_FEAST_PANTHER: i32 = 10_472;
const ARLOKK_SAY_DEATH: i32 = 10_450;
const ARLOKK_SPELL_SHADOWWORDPAIN: u32 = 24_212;
const ARLOKK_SPELL_GOUGE: u32 = 12_540;
const ARLOKK_SPELL_MARK: u32 = 24_210;
const ARLOKK_SPELL_PANTHER_TRANSFORM: u32 = 24_190;
const ARLOKK_SPELL_BACKSTAB: u32 = 15_582;
const ARLOKK_SPELL_TOURBILLON: u32 = 15_589;
const ARLOKK_SPELL_ROSSER: u32 = 3391;
const ARLOKK_SPELL_RAVAGE: u32 = 24_213;
const ARLOKK_NPC_ZULIAN_PROWLER: u32 = 15_101;
const ARLOKK_MAX_PANTHER_COUNT: u32 = 30;
const ARLOKK_GO_FORCE_FIELD: u32 = 180_497;
/// `UNIT_FLAG_NOT_SELECTABLE` for the reset unflag.
const ARLOKK_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const ARLOKK_GO_GONG: u32 = 180_526;
const ARLOKK_DISABLE_TIMER: u32 = 1_000_000;
const ARLOKK_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;
const ARLOKK_PROWLER_SPELL_SELF_VISUAL: u32 = 22_766;

// ---- ----
const GAHZRANKA_SPELL_FROSTBREATH: u32 = 16_099;
const GAHZRANKA_SPELL_MASSIVEGEYSER: u32 = 22_421;
const GAHZRANKA_SPELL_SLAM: u32 = 24_326;

// ---- ----
const HAKKAR_SAY_AGGRO: i32 = 10_447;
const HAKKAR_SPELL_BLOODSIPHON_STUN: u32 = 24_324;
const HAKKAR_SPELL_CORRUPTEDBLOOD: u32 = 24_328;
const HAKKAR_SPELL_CAUSEINSANITY: u32 = 24_327;
const HAKKAR_SPELL_BERSERK: u32 = 27_680;
const HAKKAR_SPELL_ASPECT_OF_JEKLIK: u32 = 24_687;
const HAKKAR_SPELL_ASPECT_OF_VENOXIS: u32 = 24_688;
const HAKKAR_SPELL_ASPECT_OF_MARLI: u32 = 24_686;
const HAKKAR_SPELL_ASPECT_OF_THEKAL: u32 = 24_689;
const HAKKAR_SPELL_ASPECT_OF_ARLOKK: u32 = 24_690;

// ---- ----
const JEKLIK_SAY_AGGRO: i32 = 10_027;
const JEKLIK_SAY_RAIN_FIRE: i32 = 10_369;
const JEKLIK_SAY_DEATH: i32 = 10_452;
const JEKLIK_TEXT_GREAT_HEAL: i32 = 10_494;
const JEKLIK_TEXT_SUMMON_BATS: i32 = 10_370;
const JEKLIK_SPELL_CHARGE: u32 = 24_408;
const JEKLIK_SPELL_GREENCHANNELING: u32 = 13_540;
const JEKLIK_SPELL_BAT_FORM: u32 = 23_966;
const JEKLIK_SPELL_SWOOP: u32 = 23_919;
const JEKLIK_SPELL_SONICBURST: u32 = 23_918;
const JEKLIK_SPELL_PIERCEARMOR: u32 = 12_097;
const JEKLIK_SPELL_SHADOW_WORD_PAIN: u32 = 23_952;
const JEKLIK_SPELL_MIND_FLAY: u32 = 23_953;
const JEKLIK_SPELL_GREAT_HEAL: u32 = 23_954;
const JEKLIK_SPELL_CURSE_OF_BLOOD: u32 = 16_098;
const JEKLIK_SPELL_SCREECH: u32 = 6605;
const JEKLIK_NPC_CAVE_BAT: u32 = 11_368;
const JEKLIK_NPC_FLYING_BAT: u32 = 14_965;
const JEKLIK_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;
const JEKLIK_FAIL: u32 = 2;
const BATRIDER_SPELL_THROW_LIQUID_FIRE: u32 = 23_970;
const BATRIDER_SPELL_BOMB: u32 = 19_629;
const BATRIDER_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const GURU_SPELL_EXPLOSION: u32 = 24_024;
const GURU_SPELL_DEMORALIZING_SHOUT: u32 = 23_511;
const GURU_SPELL_BATTLE_COMBAT: u32 = 5115;
const GURU_SPELL_INFECTED_BITE: u32 = 16_128;
const GURU_SPELL_THRASH: u32 = 3391;

// ---- ----
const JINDO_SAY_AGGRO: i32 = 10_449;
const JINDO_SPELL_BRAIN_WASH_TOTEM: u32 = 24_262;
const JINDO_SPELL_POWERFULL_HEALING_WARD: u32 = 24_309;
const JINDO_SPELL_HEX: u32 = 17_172;
const JINDO_SPELL_DELUSIONS_OF_JINDO: u32 = 24_306;
const JINDO_SPELL_SHADE_OF_JINDO: u32 = 24_308;
const JINDO_SPELL_BANISH: u32 = 24_466;
const JINDO_SPELL_BRAINWASH: u32 = 24_261;
const JINDO_SPELL_SHADOWSHOCK: u32 = 24_458;
const JINDO_SPELL_INVISIBLE: u32 = 24_307;
const JINDO_SPELL_AVOIDANCE: u32 = 23_198;
const JINDO_NPC_SHADE: u32 = 14_986;
const JINDO_NPC_BRAINWASH_TOTEM: u32 = 15_112;
const JINDO_NPC_POWERFULL_HEALING_WARD: u32 = 14_987;

// ---- ----
const MANDOKIR_SAY_AGGRO: i32 = 10_446;
const MANDOKIR_NPC_MANDOKIR: u32 = 11_382;
const MANDOKIR_SAY_DING_KILL: i32 = 10_505;
const MANDOKIR_SAY_GRATS_JINDO: i32 = 10_601;
const MANDOKIR_SAY_WATCH: i32 = 10_604;
const MANDOKIR_SAY_WATCH_WHISPER: i32 = 10_628;
const MANDOKIR_EMOTE_RAGE: i32 = 10_545;
const MANDOKIR_NPC_OHGAN: u32 = 14_988;
const MANDOKIR_NPC_CHAINED_SPIRIT: u32 = 15_117;
const MANDOKIR_NPC_VILEBRANCH: u32 = 11_391;
/// `START_FLAGS` for the vilebranch-state flip:
/// `UNIT_FLAG_PACIFIED`
/// `| SPAWNING | NOT_SELECTABLE |
/// IMMUNE_TO_PLAYER`.
const MANDOKIR_START_FLAGS: u32 = 0x0002_0000 | 0x0000_0002 | 0x0200_0000 | 0x0000_0100;
/// Vilebranch home from the state flip (literal `3.14f`).
#[allow(clippy::approx_constant)] // Literal
const MANDOKIR_VILEBRANCH_HOME: (f32, f32, f32, f32) = (-12_195.0, -1948.0, 130.0, 3.14);
const MANDOKIR_SPELL_CHARGE: u32 = 24_408;
const MANDOKIR_SPELL_FEAR: u32 = 19_134;
const MANDOKIR_SPELL_WHIRLWIND: u32 = 13_736;
const MANDOKIR_SPELL_MORTAL_STRIKE: u32 = 16_856;
const MANDOKIR_SPELL_ENRAGE: u32 = 24_318;
const MANDOKIR_SPELL_WATCH: u32 = 24_314;
const MANDOKIR_SPELL_DECAPITATE: u32 = 24_315;
const MANDOKIR_SPELL_LEVEL_UP: u32 = 24_312;
const MANDOKIR_SPELL_MOUNT: u32 = 23_243;
const MANDOKIR_SPELL_SUNDERARMOR: u32 = 24_317;
const MANDOKIR_SPELL_THRASH: u32 = 3391;
const MANDOKIR_SPELL_EXECUTE: u32 = 7160;
const MANDOKIR_SPELL_REVIVE: u32 = 24_341;
const MANDOKIR_TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;
const MANDOKIR_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;
const MANDOKIR_SPIRITS: [[f32; 4]; 19] = [
    [-12_150.9, -1956.24, 133.407, 2.578_35],
    [-12_157.1, -1972.78, 133.947, 2.649_03],
    [-12_172.3, -1982.63, 134.061, 1.486_64],
    [-12_194.0, -1979.54, 132.194, 1.459_16],
    [-12_211.3, -1978.49, 133.58, 1.357_05],
    [-12_228.4, -1977.1, 132.728, 1.254_95],
    [-12_250.0, -1964.78, 135.066, 0.929_01],
    [-12_264.0, -1953.08, 134.072, 0.626_63],
    [-12_289.0, -1924.0, 132.62, 5.378_29],
    [-12_267.3, -1902.26, 131.328, 5.327_24],
    [-12_255.3, -1893.53, 134.026, 5.064_13],
    [-12_229.9, -1891.39, 134.704, 4.400_47],
    [-12_215.9, -1889.09, 137.273, 4.702_85],
    [-12_200.5, -1890.69, 135.777, 4.844_22],
    [-12_186.0, -1890.12, 134.261, 4.365_13],
    [-12_246.3, -1890.09, 135.475, 4.734_27],
    [-12_170.7, -1894.85, 133.852, 3.516_9],
    [-12_279.0, -1931.92, 136.13, 0.041_51],
    [-12_266.1, -1940.72, 132.606, 0.709_1],
];
pub(crate) const ZG_NOT_STARTED: u32 = 0;

// ---- ----
const MARLI_GO_EGG: u32 = 179_985;
const MARLI_NPC_SPAWN_OF_MARLI: u32 = 15_041;
const MARLI_SAY_TRANSFORM: i32 = 10_443;
const MARLI_SAY_SPIDER_SPAWN: i32 = 10_448;
const MARLI_SAY_DEATH: i32 = 10_459;
const MARLI_SPELL_CHARGE: u32 = 22_911;
const MARLI_SPELL_ENVELOPINGWEBS: u32 = 24_110;
const MARLI_SPELL_POISONVOLLEY: u32 = 24_099;
const MARLI_SPELL_SPIDER_FORM: u32 = 24_084;
const MARLI_SPELL_DRAIN_LIFE: u32 = 24_300;
const MARLI_SPELL_CORROSIVE_POISON: u32 = 24_111;
const MARLI_SPELL_TRANSFORM_BACK: u32 = 24_085;
const MARLI_SPELL_TRASH: u32 = 3391;
const MARLI_SPELL_HATCH: u32 = 24_083;
const MARLI_SPELL_AGGRANDIR: u32 = 24_109;
const MARLI_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;

// ---- ----
const RENATAKI_SPELL_TRASH: u32 = 3391;
const RENATAKI_SPELL_ENRAGE: u32 = 8269;
const RENATAKI_SPELL_RED_LIGHTNING: u32 = 24_240;
const RENATAKI_SPELL_THOUSANDBLADES: u32 = 24_649;
const RENATAKI_SPELL_SURINER_ZONE: u32 = 24_698;
/// `SPELL_AMBUSH` (`boss_renataki.cpp:30`): the vanish-break opener.
const RENATAKI_SPELL_AMBUSH: u32 = 24_337;

// ---- ----
const VENOXIS_NPC_RAZZASHI_COBRA: u32 = 11_373;
const VENOXIS_NPC_PARASITIC_SERPENT: u32 = 14_884;
const VENOXIS_SAY_TRANSFORM: i32 = 10_026;
const VENOXIS_SAY_DEATH: i32 = 10_460;
const VENOXIS_SPELL_HOLY_NOVA: u32 = 23_858;
const VENOXIS_SPELL_DISPELL: u32 = 23_859;
const VENOXIS_SPELL_HOLY_FIRE: u32 = 23_860;
const VENOXIS_SPELL_RENEW: u32 = 23_895;
const VENOXIS_SPELL_HOLY_WRATH: u32 = 23_979;
const VENOXIS_SPELL_SNAKE_FORM: u32 = 23_849;
const VENOXIS_SPELL_TRASH: u32 = 3391;
const VENOXIS_SPELL_POISON_CLOUD: u32 = 23_861;
const VENOXIS_SPELL_VENOMSPIT: u32 = 23_862;
const VENOXIS_SPELL_FRENZY: u32 = 8269;
// Kind for `SummonCreatureAndAttack` is not stated; 6
// (CORPSE_TIMED) assumed pending confirmation.
const VENOXIS_TEMPSUMMON_CORPSE_TIMED_DESPAWN: u32 = 6;
const VENOXIS_SPELL_PARASITIC: u32 = 23_865;

// ---- ----
const AXETHROWER_SPELL_THROW: u32 = 16_075;
const AXETHROWER_SPELL_AXE_FLURRY: u32 = 24_018;
const AXETHROWER_SPELL_FRENZY: u32 = 8269;
/// `UNIT_FLAG_DISARMED` (`UnitDefines.h:562`).
const AXETHROWER_UNIT_FLAG_DISARMED: u32 = 0x0020_0000;
const BERSERKER_SPELL_THUNDERCLAP: u32 = 15_588;
const BERSERKER_SPELL_FEAR: u32 = 16_508;
const BERSERKER_SPELL_ENRAGE: u32 = 8269;
const BERSERKER_SPELL_KNOCKBACK: u32 = 11_130;
const HAKKARI_SPELL_MALEFICE: u32 = 24_053;
const HAKKARI_NPC_CRAPAUD: u32 = 15_010;
const HAKKARI_NPC_ESPRIT_VAUDOU: u32 = 15_009;
const HAKKARI_SPELL_CRAPAUD_LIBERATION: u32 = 24_065;
const HAKKARI_SPELL_OMBRE: u32 = 17_289;
const HAKKARI_TEMPSUMMON_CORPSE_TIMED_DESPAWN: u32 = 6;
const VAUDOU_SPELL_EXPLOSION: u32 = 24_050;
const VAUDOU_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const VAUDOU_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const FILS_SPELL_TRASH: u32 = 3391;
const FILS_SPELL_KNOCKDOWN: u32 = 16_790;
const FILS_SPELL_DEATH: u32 = 24_320;
/// `SPELL_WILL_OF_HAKKAR` (`zulgurub_trash.cpp:324`): the pile's
/// mind-control cast.
const VOODOO_PILE_SPELL_WILL_OF_HAKKAR: u32 = 24_178;
const ARLOKK_SPELL_HAKKAR_POWER_DOWN: u32 = 24_693;
const JEKLIK_SPELL_HAKKAR_POWER_DOWN: u32 = 24_693;
const MARLI_SPELL_HAKKAR_POWER_DOWN: u32 = 24_693;
const VENOXIS_SPELL_HAKKAR_POWER_DOWN: u32 = 24_693;

// ---- state structs (member order) ----
pub(crate) struct YennikuAi {
    reset_timer_ms: u32,
    reset_pending: bool,
}

impl YennikuAi {
    pub(super) fn new() -> Self {
        Self {
            reset_timer_ms: 0,
            reset_pending: false,
        }
    }
}

pub(crate) struct AssistantKryllAi {
    speech_timer_ms: u32,
}

impl AssistantKryllAi {
    pub(super) fn new() -> Self {
        Self {
            speech_timer_ms: 360_000,
        }
    }
}

pub(crate) struct PatsHellfireGuyAi {
    cast_delay_ms: u32,
}

impl PatsHellfireGuyAi {
    pub(super) fn new() -> Self {
        Self {
            cast_delay_ms: 2000,
        }
    }
}

pub(crate) struct WitchDoctorUnbagwaAi {
    wave_count: u8,
    attackers_count: u8,
    mob_wave_timer_ms: u32,
    start_event: bool,
    reset_event: bool,
}

impl WitchDoctorUnbagwaAi {
    pub(super) fn new() -> Self {
        Self {
            wave_count: 1,
            attackers_count: 0,
            mob_wave_timer_ms: 10_000,
            start_event: false,
            reset_event: false,
        }
    }
}

pub(crate) struct ArlokkAi {
    shadow_word_pain_timer_ms: u32,
    gouge_timer_ms: u32,
    mark_timer_ms: u32,
    thrash_timer_ms: u32,
    vanish_timer_ms: u32,
    visible_timer_ms: u32,
    backstab_timer_ms: u32,
    tourbillon_timer_ms: u32,
    rosser_timer_ms: u32,
    ravage_timer_ms: u32,
    switch_to_troll_timer_ms: u32,
    summon_timer_ms: u32,
    summon_count: u32,
    marked_guid: ObjectGuid,
    phase_two: bool,
    vanished: bool,
}

impl ArlokkAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_word_pain_timer_ms: 8000,
            gouge_timer_ms: 14_000,
            mark_timer_ms: 35_000,
            thrash_timer_ms: 0,
            vanish_timer_ms: 35_000,
            visible_timer_ms: 6000,
            backstab_timer_ms: 6000,
            tourbillon_timer_ms: 4000,
            rosser_timer_ms: 0,
            ravage_timer_ms: 15_000,
            switch_to_troll_timer_ms: ARLOKK_DISABLE_TIMER,
            summon_timer_ms: 5000,
            summon_count: 0,
            marked_guid: ObjectGuid::EMPTY,
            phase_two: false,
            vanished: false,
        }
    }
}

pub(crate) struct ProwlerAi {
    arlokk_guid: ObjectGuid,
    thrash_timer_ms: u32,
    update_target_timer_ms: u32,
}

impl ProwlerAi {
    pub(super) fn new() -> Self {
        Self {
            arlokk_guid: ObjectGuid::EMPTY,
            thrash_timer_ms: 0,
            update_target_timer_ms: 0,
        }
    }
}

#[allow(clippy::struct_field_names)]
pub(crate) struct GahzrankaAi {
    frostbreath_timer_ms: u32,
    massive_geyser_timer_ms: u32,
    slam_timer_ms: u32,
}

impl GahzrankaAi {
    pub(super) fn new() -> Self {
        Self {
            frostbreath_timer_ms: 8000,
            massive_geyser_timer_ms: 25_000,
            slam_timer_ms: 17_000,
        }
    }
}

pub(crate) struct HakkarAi {
    bloodsiphon_timer_ms: u32,
    corrupted_blood_timer_ms: u32,
    cause_insanity_timer_ms: u32,
    insane_player_guid: ObjectGuid,
    insane_player_aggro: f32,
    berserk_timer_ms: u32,
    cc_delay_insanity_timer_ms: u32,
    aspect_of_jeklik_timer_ms: u32,
    aspect_of_venoxis_timer_ms: u32,
    aspect_of_marli_timer_ms: u32,
    aspect_of_thekal_timer_ms: u32,
    aspect_of_arlokk_timer_ms: u32,
}

impl HakkarAi {
    pub(super) fn new() -> Self {
        Self {
            bloodsiphon_timer_ms: 90_000,
            corrupted_blood_timer_ms: 15_000,
            cause_insanity_timer_ms: 17_000,
            insane_player_guid: ObjectGuid::EMPTY,
            insane_player_aggro: 0.0,
            berserk_timer_ms: 600_000,
            cc_delay_insanity_timer_ms: 4000,
            aspect_of_jeklik_timer_ms: 4000,
            aspect_of_venoxis_timer_ms: 7000,
            aspect_of_marli_timer_ms: 12_000,
            aspect_of_thekal_timer_ms: 8000,
            aspect_of_arlokk_timer_ms: 18_000,
        }
    }
}

pub(crate) struct JeklikAi {
    charge_timer_ms: u32,
    sonic_burst_timer_ms: u32,
    swoop_timer_ms: u32,
    pierce_armor_timer_ms: u32,
    spawn_bats_timer_ms: u32,
    shadow_word_pain_timer_ms: u32,
    curse_of_blood_timer_ms: u32,
    mind_flay_timer_ms: u32,
    great_heal_timer_ms: u32,
    screech_timer_ms: u32,
    spawn_flying_bats_timer_ms: u32,
    global_cooldown_ms: u32,
    diff_add_ms: u32,
    skill_started: bool,
    phase_two: bool,
}

impl JeklikAi {
    pub(super) fn new() -> Self {
        Self {
            charge_timer_ms: 10_000,
            sonic_burst_timer_ms: 12_000,
            swoop_timer_ms: 8000,
            pierce_armor_timer_ms: 9000,
            spawn_bats_timer_ms: 40_000,
            shadow_word_pain_timer_ms: 9000,
            curse_of_blood_timer_ms: 26_000,
            mind_flay_timer_ms: 2000,
            great_heal_timer_ms: 20_000,
            spawn_flying_bats_timer_ms: 10_000,
            screech_timer_ms: 12_000,
            global_cooldown_ms: 0,
            diff_add_ms: 0,
            skill_started: false,
            phase_two: false,
        }
    }
}

pub(crate) struct BatriderAi {
    bomb_timer_ms: u32,
}

impl BatriderAi {
    pub(super) fn new() -> Self {
        Self {
            bomb_timer_ms: 2000,
        }
    }
}

pub(crate) struct GuruBatRiderAi {
    going_to_explode: bool,
    combat_timer_ms: u32,
    infected_bite_timer_ms: u32,
    thrash_timer_ms: u32,
}

impl GuruBatRiderAi {
    pub(super) fn new() -> Self {
        Self {
            going_to_explode: false,
            combat_timer_ms: 8000,
            infected_bite_timer_ms: 6500,
            thrash_timer_ms: 6000,
        }
    }
}

pub(crate) struct JindoAi {
    brain_wash_totem_timer_ms: u32,
    healing_ward_timer_ms: u32,
    hex_timer_ms: u32,
    delusions_timer_ms: u32,
    summon_shade_timer_ms: u32,
    banish_timer_ms: u32,
    check_brain_wash_timer_ms: u32,
    hex_guid: ObjectGuid,
    delusion_guid: ObjectGuid,
    hex_aggro: f32,
    brain_washed_guids: Vec<ObjectGuid>,
    brain_washed_aggros: Vec<f32>,
    summoned_creatures: Vec<ObjectGuid>,
}

impl JindoAi {
    pub(super) fn new() -> Self {
        Self {
            brain_wash_totem_timer_ms: 0,
            healing_ward_timer_ms: 0,
            hex_timer_ms: 0,
            delusions_timer_ms: 0,
            summon_shade_timer_ms: 0,
            banish_timer_ms: 0,
            check_brain_wash_timer_ms: 1000,
            hex_guid: ObjectGuid::EMPTY,
            delusion_guid: ObjectGuid::EMPTY,
            hex_aggro: 0.0,
            brain_washed_guids: Vec::new(),
            brain_washed_aggros: Vec::new(),
            summoned_creatures: Vec::new(),
        }
    }
}

pub(crate) struct ShadeOfJindoAi {
    shadow_shock_timer_ms: u32,
}

impl ShadeOfJindoAi {
    pub(super) fn new() -> Self {
        Self {
            shadow_shock_timer_ms: 1000,
        }
    }
}

pub(crate) struct BrainWashTotemAi {
    player_mc_guid: ObjectGuid,
    check_timer_ms: u32,
}

impl BrainWashTotemAi {
    pub(super) fn new() -> Self {
        Self {
            player_mc_guid: ObjectGuid::EMPTY,
            check_timer_ms: 0,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
pub(crate) struct MandokirAi {
    global_cooldown_ms: u32,
    watch_timer_ms: u32,
    charge_timer_ms: u32,
    whirlwind_timer_ms: u32,
    fear_timer_ms: u32,
    mortal_strike_timer_ms: u32,
    raptor_dead: bool,
    raptor_guid: ObjectGuid,
    charged_player_guid: ObjectGuid,
    vilebranch_dead: bool,
    target_x: f32,
    target_y: f32,
    watch_target: ObjectGuid,
    target_to_kill: ObjectGuid,
    target_moved: bool,
    watched_target_allowed_move_range: f32,
    target_acted: bool,
    target_threat: f32,
    fear_after_charge: bool,
    charge_casted: bool,
    charge_casted_timer_ms: u32,
    player_to_rez: ObjectGuid,
    spirits: Vec<ObjectGuid>,
}

impl MandokirAi {
    pub(super) fn new() -> Self {
        Self {
            global_cooldown_ms: 0,
            watch_timer_ms: 33_000,
            charge_timer_ms: 15_000,
            whirlwind_timer_ms: 20_000,
            fear_timer_ms: 1000,
            mortal_strike_timer_ms: 1000,
            raptor_dead: false,
            raptor_guid: ObjectGuid::EMPTY,
            charged_player_guid: ObjectGuid::EMPTY,
            vilebranch_dead: false,
            target_x: 0.0,
            target_y: 0.0,
            watch_target: ObjectGuid::EMPTY,
            target_to_kill: ObjectGuid::EMPTY,
            target_moved: false,
            watched_target_allowed_move_range: 2.0,
            target_acted: false,
            target_threat: 0.0,
            fear_after_charge: false,
            charge_casted: false,
            charge_casted_timer_ms: 0,
            player_to_rez: ObjectGuid::EMPTY,
            spirits: Vec::new(),
        }
    }
}

#[allow(clippy::struct_field_names)]
pub(crate) struct OhganAi {
    sunder_armor_timer_ms: u32,
    thrash_timer_ms: u32,
    execute_timer_ms: u32,
}

impl OhganAi {
    pub(super) fn new() -> Self {
        Self {
            sunder_armor_timer_ms: 5000,
            thrash_timer_ms: 0,
            execute_timer_ms: 1000,
        }
    }
}

pub(crate) struct ChainedSpiritAi {
    target_rez_guid: ObjectGuid,
    rez_timer_ms: u32,
}

impl ChainedSpiritAi {
    pub(super) fn new() -> Self {
        Self {
            target_rez_guid: ObjectGuid::EMPTY,
            rez_timer_ms: 0,
        }
    }
}

pub(crate) struct MarliAi {
    aspect_timer_ms: u32,
    poison_volley_timer_ms: u32,
    spawn_spider_timer_ms: u32,
    charge_timer_ms: u32,
    transform_back_timer_ms: u32,
    drain_life_timer_ms: u32,
    corrosive_poison_timer_ms: u32,
    webs_timer_ms: u32,
    trash_timer_ms: u32,
    aggrandir_timer_ms: u32,
    first_spiders_spawned: bool,
    phase_two: bool,
    has_webbed: bool,
}

impl MarliAi {
    pub(super) fn new() -> Self {
        Self {
            aspect_timer_ms: 12_000,
            poison_volley_timer_ms: 15_000,
            spawn_spider_timer_ms: 20_000,
            charge_timer_ms: 0,
            transform_back_timer_ms: 35_000,
            drain_life_timer_ms: 30_000,
            corrosive_poison_timer_ms: 1000,
            webs_timer_ms: 5000,
            trash_timer_ms: 5000,
            aggrandir_timer_ms: 0,
            first_spiders_spawned: false,
            phase_two: false,
            has_webbed: false,
        }
    }
}

pub(crate) struct RenatakiAi {
    tick_timer_ms: u32,
    invisible_timer_ms: u32,
    suriner_timer_ms: u32,
    visible_timer_ms: u32,
    aggro_timer_ms: u32,
    thousand_blades_timer_ms: u32,
    invisible: bool,
    light: bool,
}

impl RenatakiAi {
    pub(super) fn new() -> Self {
        Self {
            tick_timer_ms: 1000,
            invisible_timer_ms: 0,
            suriner_timer_ms: 0,
            visible_timer_ms: 20_000,
            aggro_timer_ms: 0,
            thousand_blades_timer_ms: 0,
            invisible: false,
            light: false,
        }
    }
}

pub(crate) struct VenoxisAi {
    holy_fire_timer_ms: u32,
    holy_wrath_timer_ms: u32,
    venom_spit_timer_ms: u32,
    renew_timer_ms: u32,
    poison_cloud_timer_ms: u32,
    holy_nova_timer_ms: u32,
    dispell_timer_ms: u32,
    parasitic_timer_ms: u32,
    trash_timer_ms: u32,
    adds_guids: Vec<ObjectGuid>,
    phase_two: bool,
    frenzy: bool,
}

impl VenoxisAi {
    pub(super) fn new() -> Self {
        Self {
            holy_fire_timer_ms: 10_000,
            holy_wrath_timer_ms: 30_000,
            venom_spit_timer_ms: 5500,
            renew_timer_ms: 30_500,
            poison_cloud_timer_ms: 2000,
            holy_nova_timer_ms: 7500,
            dispell_timer_ms: 35_000,
            parasitic_timer_ms: 10_000,
            trash_timer_ms: 5000,
            adds_guids: Vec::new(),
            phase_two: false,
            frenzy: false,
        }
    }
}

pub(crate) struct GurubashiAxeThrowerAi {
    throw_timer_ms: u32,
    axe_flurry_timer_ms: u32,
    enrage: bool,
}

impl GurubashiAxeThrowerAi {
    pub(super) fn new() -> Self {
        Self {
            throw_timer_ms: 5000,
            axe_flurry_timer_ms: 10_000,
            enrage: false,
        }
    }
}

pub(crate) struct GurubashiBerserkerAi {
    knockback_timer_ms: u32,
    thunderclap_timer_ms: u32,
    fear_timer_ms: u32,
    enrage: bool,
}

impl GurubashiBerserkerAi {
    pub(super) fn new() -> Self {
        Self {
            knockback_timer_ms: 10_000,
            thunderclap_timer_ms: 5000,
            fear_timer_ms: 15_000,
            enrage: false,
        }
    }
}

#[allow(clippy::struct_field_names)]
pub(crate) struct HakkariDoctorAi {
    malefice_timer_ms: u32,
    crapauds_timer_ms: u32,
    crapauds_liberation_timer_ms: u32,
    ombre_timer_ms: u32,
}

impl HakkariDoctorAi {
    pub(super) fn new() -> Self {
        Self {
            malefice_timer_ms: 5000,
            crapauds_timer_ms: 15_000,
            crapauds_liberation_timer_ms: 15_000,
            ombre_timer_ms: 4000,
        }
    }
}

pub(crate) struct FilsHakkarAi {
    knockdown_timer_ms: u32,
    trash_timer_ms: u32,
}

impl FilsHakkarAi {
    pub(super) fn new() -> Self {
        Self {
            knockdown_timer_ms: 10_000,
            trash_timer_ms: 5000,
        }
    }
}

pub(crate) struct JinxedVoodooPileAi {
    casted_mind_control: bool,
}

impl JinxedVoodooPileAi {
    pub(super) fn new() -> Self {
        Self {
            casted_mind_control: false,
        }
    }
}

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn yenniku_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut YennikuAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Yenniku(s)) => Some(s),
            _ => None,
        }
    }

    /// `yenniku_reset`.
    pub(super) fn yenniku_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.yenniku_state_mut(guid) {
            s.reset_timer_ms = 0;
        }
        // Stun-pose clear (`EMOTE_STATE_NONE` = 30).
        let _ = self.unit_set_emote_state(guid, 30);
    }

    /// `yenniku_spell_hit` (routed via `creature_script_spell_hit`).
    pub(super) fn yenniku_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        let _ = caster;
        let pending = self
            .yenniku_state_mut(guid)
            .is_some_and(|s| !s.reset_pending);
        if !pending || spell_id != YENNIKU_SPELL_RELEASE {
            return;
        }
        // Subdue : stun emotestate
        // (`EMOTE_STATE_STUN` = 64), combat stop, threat wipe, and
        // horde-generic faction (83). The player/quest-592 gate stays
        // approximate (quest seam, unported): the writes below ride
        // the existing trigger, same as the state change above.
        let _ = self.unit_set_emote_state(guid, 64);
        self.attack_stop(guid);
        self.do_reset_threat(guid);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 83);
        if let Some(s) = self.yenniku_state_mut(guid) {
            s.reset_pending = true;
            s.reset_timer_ms = YENNIKU_RESET_DELAY_MS;
        }
    }

    /// `yenniku_update`.
    pub(super) fn yenniku_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (pending, due) = self.yenniku_state_mut(guid).map_or((false, false), |s| {
            if s.reset_pending && s.reset_timer_ms < diff_ms {
                (true, true)
            } else {
                if s.reset_pending {
                    s.reset_timer_ms -= diff_ms;
                }
                (s.reset_pending, false)
            }
        });
        if !pending {
            // Fall through to the hostile head below.
        } else if due {
            self.enter_evade_mode(guid);
            if let Some(s) = self.yenniku_state_mut(guid) {
                s.reset_pending = false;
            }
            // `set_faction_template_id(28)` troll/bloodscalp.
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 28);
            // Falls through to the hostile head (no return).
        } else {
            return;
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    fn kryll_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AssistantKryllAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::AssistantKryll(s)) => Some(s),
            _ => None,
        }
    }

    /// `kryll_reset`.
    pub(super) fn kryll_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.kryll_state_mut(guid) {
            s.speech_timer_ms = KRYLL_SPEECH_DELAY_MS;
        }
    }

    /// `kryll_update` (no hostile head).
    pub(super) fn kryll_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.kryll_state_mut(guid) else {
                return;
            };
            if s.speech_timer_ms < diff_ms {
                true
            } else {
                s.speech_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Random pitch.
            let pick = self.rng.urand(0, 2);
            let line = match pick {
                0 => "Psst... go to Booty Bay, Kryll needs hands...",
                1 => "Kryll needs your help in Booty Bay!",
                _ => "Kryll's invention may drastically change your life... Help him in Booty Bay!",
            };
            self.monster_say_text(guid, MonsterSayKind::Say, line, None);
            let next = self.rng.urand(15, 40) * 60 * 1000;
            if let Some(s) = self.kryll_state_mut(guid) {
                s.speech_timer_ms = next;
            }
        }
    }

    fn hellfire_guy_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut PatsHellfireGuyAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::PatsHellfireGuy(s)) => Some(s),
            _ => None,
        }
    }

    /// `hellfire_guy_reset`.
    pub(super) fn hellfire_guy_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.hellfire_guy_state_mut(guid) {
            s.cast_delay_ms = HELLFIRE_GUY_CAST_DELAY_MS;
        }
    }

    /// `hellfire_guy_update` (OOC one-shot, no hostile head).
    pub(super) fn hellfire_guy_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let delay = self.hellfire_guy_state_mut(guid).map(|s| s.cast_delay_ms);
        let Some(delay) = delay else { return };
        if delay == 0 {
            return;
        }
        if delay <= diff_ms {
            self.do_cast_spell_if_can(
                guid,
                HELLFIRE_GUY_SPELL_HELLFIRE_CAST_VISUAL,
                CastTarget::SelfCast,
            );
            if let Some(s) = self.hellfire_guy_state_mut(guid) {
                s.cast_delay_ms = 0;
            }
        } else if let Some(s) = self.hellfire_guy_state_mut(guid) {
            s.cast_delay_ms -= diff_ms;
        }
    }

    fn unbagwa_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WitchDoctorUnbagwaAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::WitchDoctorUnbagwa(s)) => Some(s),
            _ => None,
        }
    }

    /// `unbagwa_reset` (empty; the ctor chains
    /// `ResetCreature` right after, so dispatch runs both back-to-back).
    pub(super) fn unbagwa_reset(&mut self, guid: ObjectGuid) {
        self.unbagwa_reset_creature(guid);
    }

    /// `unbagwa_reset_creature` (called from the ctor;
    /// runs as part of reset dispatch here).
    /// Already-equivalent (ii, S19e): the ctor chains it right after
    /// `ResetCreature`, so dispatch runs both back-to-back.
    #[allow(dead_code)] // NO-DISPATCHER-YET (ii, S19e)
    fn unbagwa_reset_creature(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.unbagwa_state_mut(guid) {
            s.start_event = false;
            s.reset_event = false;
            s.wave_count = 1;
            s.attackers_count = 0;
            s.mob_wave_timer_ms = UNBAGWA_MOB_WAVE_DELAY_MS;
        }
        // Reset (S19c, `stranglethorn_vale.cpp` `ResetCreature`):
        // questgiver flag plus `ClearTemporaryFaction` (recorded
        // original wins, else the template faction — the oracle
        // arm exactly).
        let _ = self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            UNBAGWA_UNIT_NPC_FLAG_QUESTGIVER,
        );
        self.clear_temporary_faction(guid);
    }

    /// `unbagwa_start_event` (gossip-rewarded entry).
    pub(crate) fn unbagwa_start_event(&mut self, guid: ObjectGuid) {
        // Start : questgiver
        // flag off plus sticky neutral-passive faction (113,
        // `TEMPFACTION_NONE`: no restore rule, so the sticky write
        // is exact).
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            UNBAGWA_UNIT_NPC_FLAG_QUESTGIVER,
        );
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            UNBAGWA_FACTION_ESCORT_NEUTRAL_PASSIVE,
        );
        if let Some(s) = self.unbagwa_state_mut(guid) {
            s.start_event = true;
            s.reset_event = false;
        }
    }

    /// `unbagwa_summoned_creature_despawn` (routed via
    /// `creature_script_summoned_creature_despawn`).
    pub(super) fn unbagwa_summoned_creature_despawn(&mut self, guid: ObjectGuid) {
        let active = self.unbagwa_state_mut(guid).is_some_and(|s| s.start_event);
        if !active {
            return;
        }
        // Recorded deviation (S19c, `stranglethorn_vale.cpp`
        // `SummonedCreatureDespawn`): the oracle gates on the
        // despawned creature's own liveness, but the dispatcher
        // hands only the summoner guid — the despawned guid is
        // unknown here, so the supported behavior treats every
        // despawn callback as a live-despawn count-down.
        let reset = self.unbagwa_state_mut(guid).is_some_and(|s| {
            s.reset_event = true;
            if s.attackers_count > 0 {
                s.attackers_count -= 1;
            }
            let reset = s.attackers_count == 0;
            if reset {
                // `ResetCreature` inline (borrow already released below).
                s.start_event = false;
                s.reset_event = false;
                s.wave_count = 1;
                s.attackers_count = 0;
                s.mob_wave_timer_ms = UNBAGWA_MOB_WAVE_DELAY_MS;
            }
            reset
        });
        if reset {
            // Implemented (S19c, `stranglethorn_vale.cpp`
            // `ResetCreature`): the questgiver-flag restore +
            // `ClearTemporaryFaction` ride the flag/object seam
            // (same pair as `unbagwa_reset_creature`).
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNBAGWA_UNIT_NPC_FLAG_QUESTGIVER,
            );
            self.clear_temporary_faction(guid);
        }
    }

    /// `unbagwa_summoned_creature_just_died` (routed via
    /// `creature_script_summoned_creature_just_died`).
    pub(super) fn unbagwa_summoned_creature_just_died(&mut self, guid: ObjectGuid) {
        let (active, wave, reset_event) =
            self.unbagwa_state_mut(guid).map_or((false, 0, false), |s| {
                (s.start_event, s.wave_count, s.reset_event)
            });
        if !active {
            return;
        }
        let reset = self.unbagwa_state_mut(guid).is_some_and(|s| {
            if s.attackers_count > 0 {
                s.attackers_count -= 1;
            }
            let reset = s.attackers_count == 0 && (reset_event || wave > UNBAGWA_MAX_WAVE_COUNT);
            if reset {
                s.start_event = false;
                s.reset_event = false;
                s.wave_count = 1;
                s.attackers_count = 0;
                s.mob_wave_timer_ms = UNBAGWA_MOB_WAVE_DELAY_MS;
            }
            reset
        });
        if reset {
            // Implemented (S19c, `stranglethorn_vale.cpp`
            // `ResetCreature`): the questgiver-flag restore +
            // `ClearTemporaryFaction` ride the flag/object seam
            // (same pair as `unbagwa_reset_creature`).
            let _ = self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNBAGWA_UNIT_NPC_FLAG_QUESTGIVER,
            );
            self.clear_temporary_faction(guid);
        }
    }

    /// `unbagwa_just_summoned`.
    pub(super) fn unbagwa_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let active = self.unbagwa_state_mut(guid).is_some_and(|s| s.start_event);
        if !active {
            return;
        }
        self.add_threat(guid, created, 5.0);
        self.attack_start(created, guid);
    }

    /// `unbagwa_update`.
    pub(super) fn unbagwa_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Wave spawner (runs with or without a victim, order first).
        let active = self.unbagwa_state_mut(guid).is_some_and(|s| s.start_event);
        if active {
            let attackers = self
                .unbagwa_state_mut(guid)
                .map_or(0, |s| s.attackers_count);
            if attackers == 0 {
                let due = {
                    let Some(s) = self.unbagwa_state_mut(guid) else {
                        return;
                    };
                    if s.mob_wave_timer_ms < diff_ms {
                        true
                    } else {
                        s.mob_wave_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    let wave = self.unbagwa_state_mut(guid).map_or(1, |s| s.wave_count);
                    let count: u8 = match wave {
                        1 => 3,
                        2 => 5,
                        3 => 6,
                        _ => 0,
                    };
                    for i in 0..count {
                        let mut entry = UNBAGWA_NPC_ENRAGED_SILVERBACK_GORILLA;
                        if wave > 1 && i == count - 1 {
                            entry = match wave {
                                2 => UNBAGWA_NPC_KONDA,
                                3 => UNBAGWA_NPC_MOKK_THE_SAVAGE,
                                _ => entry,
                            };
                        }
                        let jx = self.rng.frand(-3.0, 3.0);
                        let jy = self.rng.frand(-3.0, 3.0);
                        self.summon_creature(
                            entry,
                            Position::new(
                                UNBAGWA_APES_SPAWN[0] + jx,
                                UNBAGWA_APES_SPAWN[1] + jy,
                                UNBAGWA_APES_SPAWN[2],
                                UNBAGWA_APES_SPAWN[3],
                            ),
                            guid,
                            UNBAGWA_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                            180_000,
                        );
                    }
                    if let Some(s) = self.unbagwa_state_mut(guid) {
                        s.attackers_count = count;
                        s.mob_wave_timer_ms = UNBAGWA_MOB_WAVE_DELAY_MS;
                        s.wave_count = s.wave_count.saturating_add(1);
                    }
                }
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    fn arlokk_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArlokkAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Arlokk(s)) => Some(s),
            _ => None,
        }
    }

    /// `arlokk_reset` (RNG rolls belong here, herod pattern).
    pub(super) fn arlokk_reset(&mut self, guid: ObjectGuid) {
        let thrash = self.rng.urand(5000, 9000);
        let rosser = self.rng.urand(5000, 9000);
        if let Some(s) = self.arlokk_state_mut(guid) {
            s.shadow_word_pain_timer_ms = 8000;
            s.gouge_timer_ms = 14_000;
            s.mark_timer_ms = 35_000;
            s.thrash_timer_ms = thrash;
            s.vanish_timer_ms = 35_000;
            s.switch_to_troll_timer_ms = ARLOKK_DISABLE_TIMER;
            s.visible_timer_ms = 6000;
            s.backstab_timer_ms = 6000;
            s.rosser_timer_ms = rosser;
            s.tourbillon_timer_ms = 4000;
            s.ravage_timer_ms = 15_000;
            s.summon_timer_ms = 5000;
            s.summon_count = 0;
            s.phase_two = false;
            s.vanished = false;
            s.marked_guid = ObjectGuid::EMPTY;
        }
        // Reset : unflag, stat reset,
        // spawn-scale restore. `ResetStats` damage recompute is
        // unmodeled (aura wipe below is the portable half).
        let _ = self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            ARLOKK_UNIT_FLAG_NOT_SELECTABLE,
        );
        self.remove_all_auras(guid);
        self.unit_reset_scale(guid);
    }

    /// `arlokk_aggro`.
    pub(super) fn arlokk_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(ARLOKK_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
        let me = self.unit_position(guid).unwrap_or_default();
        let door = self
            .gameobjects
            .iter()
            .filter(|(_, g)| g.info.id == ARLOKK_GO_FORCE_FIELD)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 100.0 * 100.0)
            .map(|(g, _)| g);
        if let Some(door) = door {
            self.use_door(door);
        }
    }

    /// `arlokk_just_reached_home` (routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn arlokk_just_reached_home(&mut self, guid: ObjectGuid) {
        let done = self.instance_get_data(ZG_TYPE_ARLOKK) == Some(DONE);
        if !done {
            self.instance_set_data(ZG_TYPE_ARLOKK, ZG_NOT_STARTED);
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let find_go = |entry: u32| {
            self.gameobjects
                .iter()
                .filter(move |(_, g)| g.info.id == entry)
                .filter_map(|(g, _)| {
                    self.object_position(*g).map(|p| {
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        (*g, dx * dx + dy * dy)
                    })
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, d)| *d <= 100.0 * 100.0)
                .map(|(g, _)| g)
        };
        // Both GO resolutions complete before any write: the lookup
        // closure borrows `self` immutably.
        let door = find_go(ARLOKK_GO_FORCE_FIELD);
        let gong = find_go(ARLOKK_GO_GONG);
        if let Some(door) = door {
            // Implemented (S19c, `boss_arlokk.cpp` `JustReachedHome`):
            // `ResetDoorOrButton` on the force-field door rides one
            // READY write (S12 `go_ai` precedent).
            let _ =
                self.object_set_field(door, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
        }
        if let Some(gong) = gong {
            // `GameObject::Respawn` for the gong : the cleared
            // timer re-spawns it now.
            self.set_gameobject_respawn_time(gong, 0);
        }
        // Is summoned, so it despawns on reaching home.
        self.despawn_creature_now(guid, 0);
    }

    /// `arlokk_just_died`.
    pub(super) fn arlokk_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(ARLOKK_SAY_DEATH, guid, None, -1);
        self.cancel_aura(guid, ARLOKK_SPELL_PANTHER_TRANSFORM);
        // Death : vanish leave plus
        // spawn-scale restore. Vanish-state exit is unmodeled
        // (no vanish helper on `Map`); the scale write is exact.
        self.unit_reset_scale(guid);
        self.instance_set_data(ZG_TYPE_ARLOKK, DONE);
        let me = self.unit_position(guid).unwrap_or_default();
        let door = self
            .gameobjects
            .iter()
            .filter(|(_, g)| g.info.id == ARLOKK_GO_FORCE_FIELD)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 100.0 * 100.0)
            .map(|(g, _)| g);
        if let Some(door) = door {
            // Implemented (S19c, `boss_arlokk.cpp` `JustDied`): same
            // READY write as the reach-home arm above.
            let _ =
                self.object_set_field(door, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
        }
        let _ = self.cast_spell(
            guid,
            ARLOKK_SPELL_HAKKAR_POWER_DOWN,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `arlokk_summon_single_phanter`.
    fn arlokk_summon_single_phanter(
        &mut self,
        guid: ObjectGuid,
        x: f32,
        y: f32,
        z: f32,
        target: Option<ObjectGuid>,
    ) {
        let summoned = self.summon_creature(
            ARLOKK_NPC_ZULIAN_PROWLER,
            Position::new(x, y, z, 0.0),
            guid,
            ARLOKK_TEMPSUMMON_TIMED_OOC_DESPAWN,
            15_000,
        );
        if let (Some(summoned), Some(target)) = (summoned, target) {
            self.attack_start(summoned, target);
        }
    }

    /// `arlokk_summon_phanters`.
    fn arlokk_summon_phanters(&mut self, guid: ObjectGuid) {
        let marked = self
            .arlokk_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.marked_guid);
        let marked_alive = !marked.is_empty() && self.unit_is_alive(marked);
        let target = if marked_alive {
            Some(marked)
        } else {
            // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM)
            // (lane commit lands the leftover).
            self.select_attacking_target(guid, 0, 0, 0x100)
        };
        self.arlokk_summon_single_phanter(guid, -11_532.79, -1649.673, 41.48, target);
        self.arlokk_summon_single_phanter(guid, -11_532.99, -1606.484, 41.297_9, target);
    }

    /// `arlokk_just_summoned`.
    pub(super) fn arlokk_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let marked = self
            .arlokk_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.marked_guid);
        if !marked.is_empty() && self.unit_is_alive(marked) {
            self.attack_start(created, marked);
            if let Some(s) = self.arlokk_state_mut(guid) {
                s.summon_count = s.summon_count.saturating_add(1);
            }
            return;
        }
        // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
        if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
            self.attack_start(created, target);
            if let Some(s) = self.arlokk_state_mut(guid) {
                s.summon_count = s.summon_count.saturating_add(1);
            }
            return;
        }
        self.despawn_creature_now(created, 0);
        self.enter_evade_mode(guid);
    }

    /// `arlokk_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn arlokk_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let (phase_two, vanished) = self
            .arlokk_state_mut(guid)
            .map_or((false, false), |s| (s.phase_two, s.vanished));
        if !phase_two && !vanished {
            // P1: troll.
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.shadow_word_pain_timer_ms < diff_ms {
                    true
                } else {
                    s.shadow_word_pain_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    ARLOKK_SPELL_SHADOWWORDPAIN,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.arlokk_state_mut(guid)
            {
                s.shadow_word_pain_timer_ms = 15_000;
            }
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.backstab_timer_ms < diff_ms {
                    true
                } else {
                    s.backstab_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(guid, ARLOKK_SPELL_BACKSTAB, CastTarget::Unit(victim))
            {
                let next = self.rng.urand(6000, 12_000);
                if let Some(s) = self.arlokk_state_mut(guid) {
                    s.backstab_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.mark_timer_ms < diff_ms {
                    true
                } else {
                    s.mark_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                    let old_marked = self
                        .arlokk_state_mut(guid)
                        .map_or(ObjectGuid::EMPTY, |s| s.marked_guid);
                    if !old_marked.is_empty() {
                        self.cancel_aura(old_marked, ARLOKK_SPELL_MARK);
                    }
                    // `get_charmer_or_owner_player_or_player_itself` player
                    // resolution : players mark themselves, pets
                    // mark their owner (charmed-unit resolution unmodeled).
                    let mark_target = if target.is_player() {
                        Some(target)
                    } else {
                        self.pet_owner(target)
                    };
                    if let Some(mark_target) = mark_target
                        && self.do_cast_spell_if_can(
                            guid,
                            ARLOKK_SPELL_MARK,
                            CastTarget::Unit(mark_target),
                        )
                    {
                        if let Some(s) = self.arlokk_state_mut(guid) {
                            s.marked_guid = mark_target;
                            s.mark_timer_ms = 15_000;
                        }
                        self.do_script_text(ARLOKK_SAY_FEAST_PANTHER, guid, Some(mark_target), -1);
                    }
                } else {
                    // Recorded deviation (S19c, `boss_arlokk.cpp` mark
                    // arm): the `s_log` error line is dropped — no log
                    // helper on `Map`, and the state clear below is the
                    // observable half.
                    if let Some(s) = self.arlokk_state_mut(guid) {
                        if !s.marked_guid.is_empty() {
                            s.marked_guid = ObjectGuid::EMPTY;
                        }
                    }
                }
            }
        } else if !vanished {
            // P2: panther.
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.thrash_timer_ms < diff_ms {
                    true
                } else {
                    s.thrash_timer_ms -= diff_ms;
                    false
                }
            };
            if due && self.do_cast_spell_if_can(guid, ARLOKK_SPELL_ROSSER, CastTarget::Unit(victim))
            {
                let next = self.rng.urand(5000, 9000);
                if let Some(s) = self.arlokk_state_mut(guid) {
                    s.thrash_timer_ms = next;
                }
            }
            // Ravage (uses `<=`).
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.ravage_timer_ms <= diff_ms {
                    true
                } else {
                    s.ravage_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(guid, ARLOKK_SPELL_RAVAGE, CastTarget::Unit(victim))
                && let Some(s) = self.arlokk_state_mut(guid)
            {
                s.ravage_timer_ms = 16_000;
            }
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.gouge_timer_ms < diff_ms {
                    true
                } else {
                    s.gouge_timer_ms -= diff_ms;
                    false
                }
            };
            if due && self.do_cast_spell_if_can(guid, ARLOKK_SPELL_GOUGE, CastTarget::Unit(victim))
            {
                if self.threat_on(guid, victim) > 0.0 {
                    self.modify_threat_percent_of(guid, victim, -80);
                }
                let next = self.rng.urand(17_000, 27_000);
                if let Some(s) = self.arlokk_state_mut(guid) {
                    s.gouge_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.tourbillon_timer_ms < diff_ms {
                    true
                } else {
                    s.tourbillon_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    ARLOKK_SPELL_TOURBILLON,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.arlokk_state_mut(guid)
            {
                s.tourbillon_timer_ms = 16_000;
            }
        }
        // Panther summons (both phases while under the cap).
        let summon_count = self
            .arlokk_state_mut(guid)
            .map_or(u32::MAX, |s| s.summon_count);
        if summon_count < ARLOKK_MAX_PANTHER_COUNT {
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.summon_timer_ms < diff_ms {
                    true
                } else {
                    s.summon_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.arlokk_summon_phanters(guid);
                if let Some(s) = self.arlokk_state_mut(guid) {
                    s.summon_timer_ms = 5000;
                }
            }
        }
        // Troll -> Vanish.
        let vanish_due = {
            let Some(s) = self.arlokk_state_mut(guid) else {
                return;
            };
            if s.vanish_timer_ms < diff_ms {
                true
            } else {
                s.vanish_timer_ms -= diff_ms;
                false
            }
        };
        if vanish_due {
            self.cancel_aura(guid, ARLOKK_SPELL_PANTHER_TRANSFORM);
            // Recorded deviation (S19c, `boss_arlokk.cpp:316-323`):
            // `EnterVanish` (visual + untargetability) has no vanish
            // helper; the supported behavior keeps the phase flag
            // machine (`vanished`, timers) which drives the
            // vanish-to-panther arm below.
            let next = self.rng.urand(35_000, 50_000);
            if let Some(s) = self.arlokk_state_mut(guid) {
                s.vanished = true;
                s.visible_timer_ms = next;
                s.vanish_timer_ms = ARLOKK_DISABLE_TIMER;
            }
        }
        let vanished = self.arlokk_state_mut(guid).is_some_and(|s| s.vanished);
        if vanished {
            // Vanish -> Panther.
            let due = {
                let Some(s) = self.arlokk_state_mut(guid) else {
                    return;
                };
                if s.visible_timer_ms < diff_ms {
                    true
                } else {
                    s.visible_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                let _ = self.cast_spell(
                    guid,
                    ARLOKK_SPELL_PANTHER_TRANSFORM,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: false,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                // Panther damage bump (`GetDefaultDamageRange` /
                // `SetBaseWeaponDamage(+35%)` / `UpdateDamagePhysical`,
                //) stays: no base-damage writer on `Map`.
                // Scale implemented below.
                let _ = self.object_set_float_value(
                    guid,
                    u32::from(offsets::OBJECT_FIELD_SCALE_X),
                    1.7,
                );
                // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                let vanish_target = self.select_attacking_target(guid, 0, 0, 0x100);
                // Implemented (S19c, `boss_arlokk.cpp:348-350`):
                // the `Ambush` opener rides a backstab cast on the
                // selected target. Recorded deviation: `LeaveVanish`
                // has no vanish-state helper — the flag flip below
                // is the supported behavior.
                if let Some(vanish_target) = vanish_target {
                    let _ = self.do_cast_spell_if_can(
                        guid,
                        ARLOKK_SPELL_BACKSTAB,
                        CastTarget::Unit(vanish_target),
                    );
                }
                if let Some(s) = self.arlokk_state_mut(guid) {
                    s.phase_two = true;
                    s.vanished = false;
                    s.switch_to_troll_timer_ms = 45_000;
                    s.vanish_timer_ms = 45_000 + 30_000;
                }
            }
        }
        // Panther -> Troll after 45s in panther form.
        let (phase_two, troll_due) = self.arlokk_state_mut(guid).map_or((false, false), |s| {
            if s.phase_two && s.switch_to_troll_timer_ms < diff_ms {
                (true, true)
            } else {
                if s.phase_two {
                    s.switch_to_troll_timer_ms -= diff_ms;
                }
                (s.phase_two, false)
            }
        });
        if phase_two && troll_due {
            self.cancel_aura(guid, ARLOKK_SPELL_PANTHER_TRANSFORM);
            if let Some(s) = self.arlokk_state_mut(guid) {
                s.phase_two = false;
                s.switch_to_troll_timer_ms = ARLOKK_DISABLE_TIMER;
            }
        }
    }

    fn prowler_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ProwlerAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Prowler(s)) => Some(s),
            _ => None,
        }
    }

    /// `prowler_arlokk` (cross-AI lookup by nearest Arlokk).
    fn prowler_arlokk(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let cached = self
            .prowler_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.arlokk_guid);
        if !cached.is_empty() && self.unit_is_alive(cached) {
            return Some(cached);
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let found = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == ZG_NPC_ARLOKK)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 100.0 * 100.0)
            .map(|(g, _)| g);
        if let Some(found) = found
            && self.unit_is_alive(found)
        {
            if let Some(s) = self.prowler_state_mut(guid) {
                s.arlokk_guid = found;
            }
            return Some(found);
        }
        None
    }

    /// `prowler_reset`.
    pub(super) fn prowler_reset(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, ARLOKK_PROWLER_SPELL_SELF_VISUAL, CastTarget::SelfCast);
        let thrash = self.rng.urand(5000, 9000);
        if let Some(s) = self.prowler_state_mut(guid) {
            s.thrash_timer_ms = thrash;
            s.update_target_timer_ms = 2000;
        }
    }

    /// `prowler_just_died`.
    pub(super) fn prowler_just_died(&mut self, guid: ObjectGuid) {
        if let Some(arlokk) = self.prowler_arlokk(guid)
            && let Some(s) = self.arlokk_state_mut(arlokk)
        {
            s.summon_count = s.summon_count.saturating_sub(1);
        }
    }

    /// `prowler_update`.
    pub(super) fn prowler_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Retarget timer (uses `<=`).
        let due = {
            let Some(s) = self.prowler_state_mut(guid) else {
                return;
            };
            if s.update_target_timer_ms <= diff_ms {
                true
            } else {
                s.update_target_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let Some(arlokk) = self.prowler_arlokk(guid) else {
                self.despawn_creature_now(guid, 0);
                return;
            };
            let marked = self
                .arlokk_state_mut(arlokk)
                .map_or(ObjectGuid::EMPTY, |s| s.marked_guid);
            if let Some(victim) = self.unit_victim(guid)
                && self.threat_on(guid, victim) > 0.0
            {
                self.modify_threat_percent_of(guid, victim, -100);
            }
            if !marked.is_empty() {
                self.attack_start(guid, marked);
                self.do_cast_spell_if_can(
                    guid,
                    ARLOKK_PROWLER_SPELL_SELF_VISUAL,
                    CastTarget::SelfCast,
                );
            }
            if let Some(s) = self.prowler_state_mut(guid) {
                s.update_target_timer_ms = 2000;
            }
        }
        // Thrash (uses `<=`).
        let due = {
            let Some(s) = self.prowler_state_mut(guid) else {
                return;
            };
            if s.thrash_timer_ms <= diff_ms {
                true
            } else {
                s.thrash_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `do_cast(m_creature, SPELL_ROSSER)` (non-checking self cast).
            let _ = self.cast_spell(
                guid,
                ARLOKK_SPELL_ROSSER,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            let next = self.rng.urand(5000, 9000);
            if let Some(s) = self.prowler_state_mut(guid) {
                s.thrash_timer_ms = next;
            }
        }
    }

    fn gahzranka_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GahzrankaAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Gahzranka(s)) => Some(s),
            _ => None,
        }
    }

    /// `gahzranka_reset`.
    pub(super) fn gahzranka_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.gahzranka_state_mut(guid) {
            s.frostbreath_timer_ms = 8000;
            s.massive_geyser_timer_ms = 25_000;
            s.slam_timer_ms = 17_000;
        }
        if self.instance_get_data(ZG_TYPE_GAHZRANKA) != Some(DONE) {
            self.instance_set_data(ZG_TYPE_GAHZRANKA, ZG_NOT_STARTED);
        }
    }

    /// `gahzranka_check_spawn_status` (ctor + `JustRespawned`).
    fn gahzranka_check_spawn_status(&mut self, guid: ObjectGuid) {
        if self.instance_get_data(ZG_TYPE_GAHZRANKA) == Some(IN_PROGRESS) {
            self.creature_move_point(
                guid,
                0,
                Position::new(-11_709.34, -1749.965, 8.733, 5.347_8),
                0,
                0.0,
                0.0,
            );
            // `SetHomePosition(-11688.95, -1777.21, 12.593, 5.81)`.
            self.creature_set_home_position(guid, Position::new(-11688.95, -1777.21, 12.593, 5.81));
        } else {
            // `DisappearAndDie` + `SetRespawnTime(259200)`.
            self.despawn_creature_now(guid, 259_200);
        }
    }

    /// `gahzranka_aggro`.
    pub(super) fn gahzranka_aggro(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(ZG_TYPE_GAHZRANKA, IN_PROGRESS);
    }

    /// `gahzranka_just_died`.
    pub(super) fn gahzranka_just_died(&mut self, _guid: ObjectGuid) {
        self.instance_set_data(ZG_TYPE_GAHZRANKA, DONE);
    }

    /// `gahzranka_just_respawned` (routed via
    /// `creature_script_just_respawned`).
    pub(super) fn gahzranka_just_respawned(&mut self, guid: ObjectGuid) {
        self.gahzranka_check_spawn_status(guid);
    }

    /// `gahzranka_movement_inform`.
    pub(super) fn gahzranka_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `uiType != POINT_MOTION_TYPE`; the dispatcher hands
        // only point motion.
        if point_id == 0 {
            self.creature_move_point(
                guid,
                1,
                Position::new(-11_688.95, -1777.21, 12.593, 5.81),
                0,
                0.0,
                0.0,
            );
        }
    }

    /// `gahzranka_update`.
    pub(super) fn gahzranka_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.gahzranka_state_mut(guid) else {
                return;
            };
            if s.frostbreath_timer_ms < diff_ms {
                true
            } else {
                s.frostbreath_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(
                guid,
                GAHZRANKA_SPELL_FROSTBREATH,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(8000, 20_000);
            if let Some(s) = self.gahzranka_state_mut(guid) {
                s.frostbreath_timer_ms = next;
            }
        }
        let due = {
            let Some(s) = self.gahzranka_state_mut(guid) else {
                return;
            };
            if s.massive_geyser_timer_ms < diff_ms {
                true
            } else {
                s.massive_geyser_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                if self.do_cast_spell_if_can(
                    guid,
                    GAHZRANKA_SPELL_MASSIVEGEYSER,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(16_000, 24_000);
                    if let Some(s) = self.gahzranka_state_mut(guid) {
                        s.massive_geyser_timer_ms = next;
                    }
                    self.do_reset_threat(guid);
                }
            }
        }
        let due = {
            let Some(s) = self.gahzranka_state_mut(guid) else {
                return;
            };
            if s.slam_timer_ms < diff_ms {
                true
            } else {
                s.slam_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, GAHZRANKA_SPELL_SLAM, CastTarget::Unit(victim)) {
            let next = self.rng.urand(12_000, 20_000);
            if let Some(s) = self.gahzranka_state_mut(guid) {
                s.slam_timer_ms = next;
            }
        }
    }

    fn hakkar_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HakkarAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Hakkar(s)) => Some(s),
            _ => None,
        }
    }

    /// `hakkar_reset`.
    pub(super) fn hakkar_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.hakkar_state_mut(guid) {
            s.bloodsiphon_timer_ms = 90_000;
            s.corrupted_blood_timer_ms = 15_000;
            s.cause_insanity_timer_ms = 17_000;
            s.insane_player_guid = ObjectGuid::EMPTY;
            s.insane_player_aggro = 0.0;
            s.berserk_timer_ms = 600_000;
            s.cc_delay_insanity_timer_ms = 4000;
            s.aspect_of_jeklik_timer_ms = 4000;
            s.aspect_of_venoxis_timer_ms = 7000;
            s.aspect_of_marli_timer_ms = 12_000;
            s.aspect_of_thekal_timer_ms = 8000;
            s.aspect_of_arlokk_timer_ms = 18_000;
        }
        self.instance_set_data(ZG_TYPE_HAKKAR, ZG_NOT_STARTED);
    }

    /// `hakkar_aggro` (ends with the base `aggro` base call).
    pub(super) fn hakkar_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(ZG_TYPE_HAKKAR, IN_PROGRESS);
        self.do_script_text(HAKKAR_SAY_AGGRO, guid, None, -1);
    }

    /// `hakkar_just_died`.
    pub(super) fn hakkar_just_died(&mut self, _guid: ObjectGuid) {
        self.instance_set_data(ZG_TYPE_HAKKAR, DONE);
    }

    /// `hakkar_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn hakkar_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.zul_gurub().is_none() {
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Exploit guard : z outside [45.8, 57.28] evades.
        let z = self.unit_position(guid).map_or(50.0, |p| p.z);
        if z > 57.28 || z < 45.8 {
            self.enter_evade_mode(guid);
            return;
        }
        // Insanity restore check (CC delay gate).
        let cc_due = {
            let Some(s) = self.hakkar_state_mut(guid) else {
                return;
            };
            if s.cc_delay_insanity_timer_ms < diff_ms {
                true
            } else {
                s.cc_delay_insanity_timer_ms -= diff_ms;
                false
            }
        };
        if cc_due {
            let insane = self
                .hakkar_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.insane_player_guid);
            if !insane.is_empty() {
                // Insanity restore : the
                // typed `GetMap->GetPlayer` lookup (`Map::player`,
                // pre-existing in `map.rs`) decides. Gone player
                // clears; present player without the insanity aura gets
                // `modifyThreatPercent(-100)` + `addThreatDirectly(saved)`
                // then clears; aura still up keeps waiting (no clear).
                // `modify_threat_percent_of` only touches the online
                // container (recorded deviation from the raw
                // manager when the victim already dropped offline).
                if self.player(insane).is_none() {
                    if let Some(s) = self.hakkar_state_mut(guid) {
                        s.insane_player_guid = ObjectGuid::EMPTY;
                        s.insane_player_aggro = 0.0;
                    }
                } else if !self.unit_has_aura(insane, HAKKAR_SPELL_CAUSEINSANITY) {
                    let saved = self
                        .hakkar_state_mut(guid)
                        .map_or(0.0, |s| s.insane_player_aggro);
                    self.modify_threat_percent_of(guid, insane, -100);
                    self.add_threat(guid, insane, saved);
                    if let Some(s) = self.hakkar_state_mut(guid) {
                        s.insane_player_guid = ObjectGuid::EMPTY;
                        s.insane_player_aggro = 0.0;
                    }
                }
            }
        }
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        // Blood Siphon stun on self.
        let due = {
            let Some(s) = self.hakkar_state_mut(guid) else {
                return;
            };
            if s.bloodsiphon_timer_ms < diff_ms {
                true
            } else {
                s.bloodsiphon_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, HAKKAR_SPELL_BLOODSIPHON_STUN, CastTarget::SelfCast)
            && let Some(s) = self.hakkar_state_mut(guid)
        {
            s.bloodsiphon_timer_ms = 90_000;
        }
        // Corrupted Blood on a random target.
        let due = {
            let Some(s) = self.hakkar_state_mut(guid) else {
                return;
            };
            if s.corrupted_blood_timer_ms < diff_ms {
                true
            } else {
                s.corrupted_blood_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                if self.do_cast_spell_if_can(
                    guid,
                    HAKKAR_SPELL_CORRUPTEDBLOOD,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(14_000, 16_000);
                    if let Some(s) = self.hakkar_state_mut(guid) {
                        s.corrupted_blood_timer_ms = next;
                    }
                }
            }
        }
        // Cause Insanity on the victim.
        let due = {
            let Some(s) = self.hakkar_state_mut(guid) else {
                return;
            };
            if s.cause_insanity_timer_ms < diff_ms {
                true
            } else {
                s.cause_insanity_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let aggro = self.threat_on(guid, victim);
            if let Some(s) = self.hakkar_state_mut(guid) {
                s.insane_player_guid = victim;
                s.insane_player_aggro = aggro;
            }
            if self.do_cast_spell_if_can(guid, HAKKAR_SPELL_CAUSEINSANITY, CastTarget::Unit(victim))
            {
                // `DoScriptText(SAY_FLEEING, ...)` is commented out.
                let next = self.rng.urand(20_000, 25_000);
                if let Some(s) = self.hakkar_state_mut(guid) {
                    s.cc_delay_insanity_timer_ms = 4000;
                    s.cause_insanity_timer_ms = next;
                }
            }
        }
        // Berserk (has no 5% enrage gate active; `Enraged` unused).
        let due = {
            let Some(s) = self.hakkar_state_mut(guid) else {
                return;
            };
            if s.berserk_timer_ms < diff_ms {
                true
            } else {
                s.berserk_timer_ms -= diff_ms;
                false
            }
        };
        if due
            // `CF_AURA_NOT_PRESENT` has no cast option; the re-cast lands on
            // the 2000ms retry while the aura persists.
            && self.do_cast_spell_if_can(guid, HAKKAR_SPELL_BERSERK, CastTarget::SelfCast)
            && let Some(s) = self.hakkar_state_mut(guid)
        {
            s.berserk_timer_ms = 2000;
        }
        // Aspect of Jeklik (victim) while Jeklik lives.
        if self.instance_get_data(ZG_TYPE_JEKLIK) != Some(DONE) {
            let due = {
                let Some(s) = self.hakkar_state_mut(guid) else {
                    return;
                };
                if s.aspect_of_jeklik_timer_ms < diff_ms {
                    true
                } else {
                    s.aspect_of_jeklik_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    HAKKAR_SPELL_ASPECT_OF_JEKLIK,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(10_000, 14_000);
                if let Some(s) = self.hakkar_state_mut(guid) {
                    s.aspect_of_jeklik_timer_ms = next;
                }
            }
        }
        // Aspect of Venoxis (victim) while Venoxis lives.
        if self.instance_get_data(ZG_TYPE_VENOXIS) != Some(DONE) {
            let due = {
                let Some(s) = self.hakkar_state_mut(guid) else {
                    return;
                };
                if s.aspect_of_venoxis_timer_ms < diff_ms {
                    true
                } else {
                    s.aspect_of_venoxis_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    HAKKAR_SPELL_ASPECT_OF_VENOXIS,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.hakkar_state_mut(guid)
            {
                s.aspect_of_venoxis_timer_ms = 8000;
            }
        }
        // Aspect of Marli (victim) while Marli lives.
        if self.instance_get_data(ZG_TYPE_MARLI) != Some(DONE) {
            let due = {
                let Some(s) = self.hakkar_state_mut(guid) else {
                    return;
                };
                if s.aspect_of_marli_timer_ms < diff_ms {
                    true
                } else {
                    s.aspect_of_marli_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    HAKKAR_SPELL_ASPECT_OF_MARLI,
                    CastTarget::Unit(victim),
                )
                && let Some(s) = self.hakkar_state_mut(guid)
            {
                s.aspect_of_marli_timer_ms = 10_000;
            }
        }
        // Aspect of Thekal (self) while Thekal lives.
        if self.instance_get_data(ZG_TYPE_THEKAL) != Some(DONE) {
            let due = {
                let Some(s) = self.hakkar_state_mut(guid) else {
                    return;
                };
                if s.aspect_of_thekal_timer_ms < diff_ms {
                    true
                } else {
                    s.aspect_of_thekal_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    HAKKAR_SPELL_ASPECT_OF_THEKAL,
                    CastTarget::SelfCast,
                )
                && let Some(s) = self.hakkar_state_mut(guid)
            {
                s.aspect_of_thekal_timer_ms = 15_000;
            }
        }
        // Aspect of Arlokk (self) while Arlokk lives.
        if self.instance_get_data(ZG_TYPE_ARLOKK) != Some(DONE) {
            let due = {
                let Some(s) = self.hakkar_state_mut(guid) else {
                    return;
                };
                if s.aspect_of_arlokk_timer_ms < diff_ms {
                    true
                } else {
                    s.aspect_of_arlokk_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    HAKKAR_SPELL_ASPECT_OF_ARLOKK,
                    CastTarget::SelfCast,
                )
            {
                let next = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.hakkar_state_mut(guid) {
                    s.aspect_of_arlokk_timer_ms = next;
                }
            }
        }
    }

    fn jeklik_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut JeklikAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Jeklik(s)) => Some(s),
            _ => None,
        }
    }

    /// `jeklik_reset`.
    pub(super) fn jeklik_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jeklik_state_mut(guid) {
            s.spawn_bats_timer_ms = 40_000;
            s.charge_timer_ms = 10_000;
            s.sonic_burst_timer_ms = 12_000;
            s.swoop_timer_ms = 8000;
            s.pierce_armor_timer_ms = 9000;
            s.screech_timer_ms = 12_000;
            s.shadow_word_pain_timer_ms = 9000;
            s.curse_of_blood_timer_ms = 26_000;
            s.mind_flay_timer_ms = 2000;
            s.great_heal_timer_ms = 20_000;
            s.spawn_flying_bats_timer_ms = 10_000;
            s.global_cooldown_ms = 0;
            s.phase_two = false;
            s.skill_started = false;
        }
        if self.unit_is_alive(guid) {
            self.instance_set_data(ZG_TYPE_JEKLIK, JEKLIK_FAIL);
        }
        // `set_object_scale(1.5)`.
        let _ = self.object_set_float_value(guid, u32::from(offsets::OBJECT_FIELD_SCALE_X), 1.5);
    }

    /// `jeklik_just_reached_home` (routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn jeklik_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = self.cast_spell(
            guid,
            JEKLIK_SPELL_GREENCHANNELING,
            CastTarget::SelfCast,
            CastOptions {
                triggered: false,
                skip_known: true,
                ..Default::default()
            },
        );
        // `set_object_scale(1.0)`.
        let _ = self.object_set_float_value(guid, u32::from(offsets::OBJECT_FIELD_SCALE_X), 1.0);
    }

    /// `jeklik_aggro` (ends with the base `aggro` base call).
    pub(super) fn jeklik_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_IGNORE_PATHFINDING);
        }
        self.do_script_text(JEKLIK_SAY_AGGRO, guid, None, -1);
        self.apply_aura_by_id(guid, JEKLIK_SPELL_BAT_FORM, guid);
        // `set_fly(true)` + `SetObjectScale(2.0)`.
        self.unit_set_fly(guid, true);
        let _ = self.object_set_float_value(guid, u32::from(offsets::OBJECT_FIELD_SCALE_X), 2.0);
        self.instance_set_data(ZG_TYPE_JEKLIK, IN_PROGRESS);
    }

    /// `jeklik_just_died`.
    pub(super) fn jeklik_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(JEKLIK_SAY_DEATH, guid, None, -1);
        self.instance_set_data(ZG_TYPE_JEKLIK, DONE);
        let _ = self.cast_spell(
            guid,
            JEKLIK_SPELL_HAKKAR_POWER_DOWN,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `jeklik_enter_evade` (pre-base work ONLY; the dispatcher
    /// runs base evade + `jeklik_reset` after).
    pub(super) fn jeklik_enter_evade(&mut self, guid: ObjectGuid) {
        // `Respawn` + `NearTeleportTo(GetHomePosition)`.
        self.respawn_creature(guid);
        self.teleport_home(guid);
    }

    /// `jeklik_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn jeklik_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.zul_gurub().is_none() {
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Phase transition at 50% (order: before everything else).
        if !self.jeklik_state_mut(guid).is_some_and(|s| s.phase_two)
            && self.creature_health_percent(guid) < 50.0
        {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.invincibility_hp = 0;
            }
            self.cancel_aura(guid, JEKLIK_SPELL_BAT_FORM);
            // `set_fly(false)` + `SetObjectScale(1.5)`
            //.
            self.unit_set_fly(guid, false);
            let _ =
                self.object_set_float_value(guid, u32::from(offsets::OBJECT_FIELD_SCALE_X), 1.5);
            self.do_reset_threat(guid);
            if let Some(s) = self.jeklik_state_mut(guid) {
                s.phase_two = true;
            }
        }
        let phase_two = self.jeklik_state_mut(guid).is_some_and(|s| s.phase_two);
        if !phase_two && self.creature_health_percent(guid) > 50.0 {
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.spawn_bats_timer_ms < diff_ms {
                    true
                } else {
                    s.spawn_bats_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_script_text(JEKLIK_TEXT_SUMMON_BATS, guid, None, -1);
                for _ in 0..6 {
                    let jx = self.rng.frand(0.0, 5.0);
                    let jy = self.rng.frand(0.0, 5.0);
                    let summoned = self.summon_creature(
                        JEKLIK_NPC_CAVE_BAT,
                        Position::new(-12_294.0 + jx, -1382.0 + jy, 144.830_4, 5.483),
                        guid,
                        JEKLIK_TEMPSUMMON_TIMED_OOC_DESPAWN,
                        15_000,
                    );
                    // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                    if let (Some(summoned), Some(target)) =
                        (summoned, self.select_attacking_target(guid, 0, 0, 0x100))
                    {
                        self.attack_start(summoned, target);
                    }
                }
                if let Some(s) = self.jeklik_state_mut(guid) {
                    s.spawn_bats_timer_ms = 65_000;
                }
            }
        }
        if phase_two {
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.spawn_flying_bats_timer_ms < diff_ms {
                    true
                } else {
                    s.spawn_flying_bats_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                    let pos = self.unit_position(target).unwrap_or_default();
                    let summoned = self.summon_creature(
                        JEKLIK_NPC_FLYING_BAT,
                        Position::new(pos.x, pos.y, pos.z + 15.0, 0.0),
                        guid,
                        JEKLIK_TEMPSUMMON_TIMED_OOC_DESPAWN,
                        1_800_000,
                    );
                    if let Some(summoned) = summoned {
                        self.attack_start(summoned, target);
                        self.do_script_text(JEKLIK_SAY_RAIN_FIRE, guid, None, -1);
                    }
                }
                if let Some(s) = self.jeklik_state_mut(guid) {
                    s.spawn_flying_bats_timer_ms = 10_000;
                }
            }
        }
        if self.bot_casting_spell(guid).is_some() {
            if let Some(s) = self.jeklik_state_mut(guid) {
                s.diff_add_ms += diff_ms;
            }
            return;
        }
        // Global cooldown gate (adds the casting overflow to `diff`).
        let global = self
            .jeklik_state_mut(guid)
            .map_or(0, |s| s.global_cooldown_ms);
        if global > diff_ms {
            if let Some(s) = self.jeklik_state_mut(guid) {
                s.diff_add_ms += diff_ms;
                s.global_cooldown_ms -= diff_ms;
            }
            return;
        }
        let (diff_add, _) = self
            .jeklik_state_mut(guid)
            .map_or((0, 0), |s| (s.diff_add_ms, s.global_cooldown_ms));
        let diff = diff_add + diff_ms;
        if let Some(s) = self.jeklik_state_mut(guid) {
            s.diff_add_ms = 0;
            s.skill_started = false;
        }
        let phase_two = self.jeklik_state_mut(guid).is_some_and(|s| s.phase_two);
        if phase_two {
            // Shadow Word: Pain (random).
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.shadow_word_pain_timer_ms < diff {
                    true
                } else {
                    s.shadow_word_pain_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started {
                    // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                    if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                        if self.do_cast_spell_if_can(
                            guid,
                            JEKLIK_SPELL_SHADOW_WORD_PAIN,
                            CastTarget::Unit(target),
                        ) {
                            let next = self.rng.urand(8000, 12_000);
                            if let Some(s) = self.jeklik_state_mut(guid) {
                                s.shadow_word_pain_timer_ms = next;
                                s.global_cooldown_ms = 1000;
                                s.skill_started = true;
                            }
                        }
                    }
                }
            }
            // Great Heal (self).
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.great_heal_timer_ms < diff {
                    true
                } else {
                    s.great_heal_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started {
                    // `InterruptNonMeleeSpells(false)`.
                    self.interrupt_non_melee_spells(guid, false, 0);
                    if self.do_cast_spell_if_can(
                        guid,
                        JEKLIK_SPELL_GREAT_HEAL,
                        CastTarget::SelfCast,
                    ) {
                        self.do_script_text(JEKLIK_TEXT_GREAT_HEAL, guid, None, -1);
                        let next = self.rng.urand(20_000, 25_000);
                        if let Some(s) = self.jeklik_state_mut(guid) {
                            s.skill_started = true;
                            s.great_heal_timer_ms = next;
                        }
                    }
                }
            }
            // Mind Flay (random).
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.mind_flay_timer_ms < diff {
                    true
                } else {
                    s.mind_flay_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started {
                    // `InterruptNonMeleeSpells(false)`
                    // + exact random-target semantics
                    // unmodeled).
                    self.interrupt_non_melee_spells(guid, false, 0);
                    if let Some(target) = self.select_random_hostile(guid) {
                        if self.do_cast_spell_if_can(
                            guid,
                            JEKLIK_SPELL_MIND_FLAY,
                            CastTarget::Unit(target),
                        ) {
                            let next = self.rng.urand(25_000, 30_000);
                            if let Some(s) = self.jeklik_state_mut(guid) {
                                s.mind_flay_timer_ms = next;
                                s.skill_started = true;
                            }
                        }
                    }
                }
            }
            // Curse of Blood (random).
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.curse_of_blood_timer_ms < diff {
                    true
                } else {
                    s.curse_of_blood_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started {
                    // `InterruptNonMeleeSpells(false)`
                    // + exact random-target semantics
                    // unmodeled).
                    self.interrupt_non_melee_spells(guid, false, 0);
                    if let Some(target) = self.select_random_hostile(guid) {
                        if self.do_cast_spell_if_can(
                            guid,
                            JEKLIK_SPELL_CURSE_OF_BLOOD,
                            CastTarget::Unit(target),
                        ) {
                            let next = self.rng.urand(25_000, 30_000);
                            if let Some(s) = self.jeklik_state_mut(guid) {
                                s.curse_of_blood_timer_ms = next;
                                s.skill_started = true;
                            }
                        }
                    }
                }
            }
        } else {
            // Charge: nearest-victim charge 10-40yd.
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.charge_timer_ms < diff {
                    true
                } else {
                    s.charge_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started {
                    // Charge (`boss_jeklik.cpp:231`): nearest victim in
                    // 10..40; success latches the skill with a 15..30s
                    // re-arm, an empty band retries in 2s.
                    if let Some(target) = self.nearest_victim_in_range(guid, 10.0, 40.0) {
                        if self.do_cast_spell_if_can(
                            guid,
                            JEKLIK_SPELL_CHARGE,
                            CastTarget::Unit(target),
                        ) {
                            let next = self.rng.urand(15_000, 30_000);
                            if let Some(s) = self.jeklik_state_mut(guid) {
                                s.skill_started = true;
                                s.charge_timer_ms = next;
                                s.global_cooldown_ms = 1000;
                            }
                        }
                    } else if let Some(s) = self.jeklik_state_mut(guid) {
                        s.charge_timer_ms = 2000;
                    }
                }
            }
            // Screech.
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.screech_timer_ms < diff {
                    true
                } else {
                    s.screech_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started
                    && self.do_cast_spell_if_can(
                        guid,
                        JEKLIK_SPELL_SCREECH,
                        CastTarget::Unit(victim),
                    )
                {
                    if let Some(s) = self.jeklik_state_mut(guid) {
                        s.skill_started = true;
                        s.screech_timer_ms = 30_000;
                        s.global_cooldown_ms = 1000;
                    }
                } else if !started {
                    // Bug : failure resets Charge, not Screech.
                    if let Some(s) = self.jeklik_state_mut(guid) {
                        s.charge_timer_ms = 1000;
                    }
                }
            }
            // Sonic Burst.
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.sonic_burst_timer_ms < diff {
                    true
                } else {
                    s.sonic_burst_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started
                    && self.do_cast_spell_if_can(
                        guid,
                        JEKLIK_SPELL_SONICBURST,
                        CastTarget::Unit(victim),
                    )
                {
                    let next = self.rng.urand(20_000, 24_000);
                    if let Some(s) = self.jeklik_state_mut(guid) {
                        s.skill_started = true;
                        s.sonic_burst_timer_ms = next;
                        s.global_cooldown_ms = 1000;
                    }
                }
            }
            // Swoop.
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.swoop_timer_ms < diff {
                    true
                } else {
                    s.swoop_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started
                    && self.do_cast_spell_if_can(guid, JEKLIK_SPELL_SWOOP, CastTarget::Unit(victim))
                {
                    let next = self.rng.urand(12_000, 15_000);
                    if let Some(s) = self.jeklik_state_mut(guid) {
                        s.skill_started = true;
                        s.swoop_timer_ms = next;
                        s.global_cooldown_ms = 1000;
                    }
                }
            }
            // Pierce Armor.
            let due = {
                let Some(s) = self.jeklik_state_mut(guid) else {
                    return;
                };
                if s.pierce_armor_timer_ms < diff {
                    true
                } else {
                    s.pierce_armor_timer_ms -= diff;
                    false
                }
            };
            if due {
                let started = self.jeklik_state_mut(guid).is_some_and(|s| s.skill_started);
                if !started
                    && self.do_cast_spell_if_can(
                        guid,
                        JEKLIK_SPELL_PIERCEARMOR,
                        CastTarget::Unit(victim),
                    )
                {
                    let next = self.rng.urand(16_000, 18_000);
                    if let Some(s) = self.jeklik_state_mut(guid) {
                        s.skill_started = true;
                        s.pierce_armor_timer_ms = next;
                        s.global_cooldown_ms = 1000;
                    }
                }
            }
        }
    }

    fn batrider_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BatriderAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Batrider(s)) => Some(s),
            _ => None,
        }
    }

    /// `batrider_reset` (also sets the unselectable flag from the ctor).
    pub(super) fn batrider_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.batrider_state_mut(guid) {
            s.bomb_timer_ms = 2000;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | BATRIDER_UNIT_FLAG_NOT_SELECTABLE,
        );
    }

    /// `batrider_do_attack`.
    fn batrider_do_attack(&mut self, guid: ObjectGuid) {
        let ready = self
            .batrider_state_mut(guid)
            .is_some_and(|s| s.bomb_timer_ms == 0);
        if !ready {
            return;
        }
        let next = self.rng.urand(5000, 10_000);
        if let Some(s) = self.batrider_state_mut(guid) {
            s.bomb_timer_ms = next;
        }
        // Nearest Jeklik within 150yd (herod door pattern).
        let me = self.unit_position(guid).unwrap_or_default();
        let jeklik = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == ZG_NPC_JEKLIK)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 150.0 * 150.0)
            .map(|(g, _)| g);
        let Some(jeklik) = jeklik else {
            // Recorded deviation (S19c, `boss_jeklik.cpp:425`): the
            // "Jeklik not found" log line is dropped — no log helper
            // on `Map`; the early return is the observable half.
            return;
        };
        // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
        if let Some(target) = self.select_attacking_target(jeklik, 0, 0, 0x100) {
            self.do_cast_spell_if_can(
                guid,
                BATRIDER_SPELL_THROW_LIQUID_FIRE,
                CastTarget::Unit(target),
            );
        } else {
            // Recorded deviation (S19c, `boss_jeklik.cpp:422`): the
            // "Unable to find a target" log line is dropped — no log
            // helper on `Map`; the no-cast fallthrough stands.
        }
    }

    /// `batrider_spell_hit_target` (ground-bomb trigger; routed via
    /// `creature_script_spell_hit_target`).
    pub(super) fn batrider_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != BATRIDER_SPELL_THROW_LIQUID_FIRE {
            return;
        }
        if let Some(pos) = self.object_position(target) {
            let _ = self.cast_spell(
                guid,
                BATRIDER_SPELL_BOMB,
                CastTarget::Dest(pos),
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `batrider_update` (instance-gated; no hostile head).
    pub(super) fn batrider_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.zul_gurub().is_none() {
            return;
        }
        let due = {
            let Some(s) = self.batrider_state_mut(guid) else {
                return;
            };
            if s.bomb_timer_ms < diff_ms {
                true
            } else {
                s.bomb_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            if let Some(s) = self.batrider_state_mut(guid) {
                s.bomb_timer_ms = 0;
            }
        }
        match self.instance_get_data(ZG_TYPE_JEKLIK) {
            Some(IN_PROGRESS) => self.batrider_do_attack(guid),
            _ => self.despawn_creature_now(guid, 0),
        }
    }

    fn guru_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GuruBatRiderAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::GuruBatRider(s)) => Some(s),
            _ => None,
        }
    }

    /// `guru_reset`.
    pub(super) fn guru_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.guru_state_mut(guid) {
            s.going_to_explode = false;
            s.combat_timer_ms = 8000;
            s.infected_bite_timer_ms = 6500;
            s.thrash_timer_ms = 6000;
        }
    }

    /// `guru_aggro` (ends with the base `aggro` base).
    pub(super) fn guru_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = self.cast_spell(
            guid,
            GURU_SPELL_DEMORALIZING_SHOUT,
            CastTarget::SelfCast,
            CastOptions {
                triggered: false,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `guru_update`.
    pub(super) fn guru_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if !self
            .guru_state_mut(guid)
            .is_some_and(|s| s.going_to_explode)
            && self.creature_health_percent(guid) < 40.0
        {
            if let Some(s) = self.guru_state_mut(guid) {
                s.going_to_explode = true;
            }
            // Explode/crazed call :
            // `if (urand(0, 1))` takes the engulfed arm on 1.
            let engulfed = self.rng.urand(0, 1) == 1;
            let line = if engulfed {
                "Gurubashi Bat Rider becomes fully engulfed in flames."
            } else {
                "Gurubashi Bat Rider gets a crazed look in his eye."
            };
            self.monster_say_text(guid, MonsterSayKind::TextEmote, line, None);
            // Recorded deviation (S19c, `boss_jeklik.cpp:509`): the
            // fear immunity has no mechanic-immune helper; the
            // supported behavior casts the explosion without it
            // (fear can interrupt the 3 s cast, unlike the oracle).
            let _ = self.cast_spell(
                guid,
                GURU_SPELL_EXPLOSION,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        let due = {
            let Some(s) = self.guru_state_mut(guid) else {
                return;
            };
            if s.combat_timer_ms < diff_ms {
                true
            } else {
                s.combat_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, GURU_SPELL_BATTLE_COMBAT, CastTarget::SelfCast)
            && let Some(s) = self.guru_state_mut(guid)
        {
            s.combat_timer_ms = 25_000;
        }
        let due = {
            let Some(s) = self.guru_state_mut(guid) else {
                return;
            };
            if s.infected_bite_timer_ms < diff_ms {
                true
            } else {
                s.infected_bite_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, GURU_SPELL_INFECTED_BITE, CastTarget::Unit(victim))
            && let Some(s) = self.guru_state_mut(guid)
        {
            s.infected_bite_timer_ms = 15_000;
        }
        let due = {
            let Some(s) = self.guru_state_mut(guid) else {
                return;
            };
            if s.thrash_timer_ms < diff_ms {
                true
            } else {
                s.thrash_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, GURU_SPELL_THRASH, CastTarget::Unit(victim))
            && let Some(s) = self.guru_state_mut(guid)
        {
            s.thrash_timer_ms = 6000;
        }
    }

    fn jindo_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut JindoAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Jindo(s)) => Some(s),
            _ => None,
        }
    }

    /// `jindo_despawn_all_summons`.
    fn jindo_despawn_all_summons(&mut self, guid: ObjectGuid) {
        let summoned = self
            .jindo_state_mut(guid)
            .map(|s| std::mem::take(&mut s.summoned_creatures))
            .unwrap_or_default();
        for g in summoned {
            let entry = self.creatures.get(&g).map(|c| c.info.entry);
            if let Some(
                JINDO_NPC_BRAINWASH_TOTEM | JINDO_NPC_SHADE | JINDO_NPC_POWERFULL_HEALING_WARD,
            ) = entry
            {
                self.despawn_creature_now(g, 0);
            }
        }
        // Nearest brainwash totem within 150yd (`DisappearAndDie`).
        let me = self.unit_position(guid).unwrap_or_default();
        let totem = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == JINDO_NPC_BRAINWASH_TOTEM)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 150.0 * 150.0)
            .map(|(g, _)| g);
        if let Some(totem) = totem {
            self.despawn_creature_now(totem, 0);
        }
    }

    /// `jindo_reset` (RNG rolls belong here, herod pattern).
    pub(super) fn jindo_reset(&mut self, guid: ObjectGuid) {
        let brain_wash = self.rng.urand(10, 20) * 1000;
        let ward = self.rng.urand(20, 30) * 1000;
        let hex = self.rng.urand(20, 50) * 1000;
        let delusions = self.rng.urand(3, 6) * 1000;
        let shade = self.rng.urand(6, 8) * 1000;
        let banish = self.rng.urand(15, 30) * 1000;
        if let Some(s) = self.jindo_state_mut(guid) {
            s.brain_wash_totem_timer_ms = brain_wash;
            s.healing_ward_timer_ms = ward;
            s.hex_timer_ms = hex;
            s.delusions_timer_ms = delusions;
            s.summon_shade_timer_ms = shade;
            s.banish_timer_ms = banish;
            s.check_brain_wash_timer_ms = 1000;
            s.hex_aggro = 0.0;
            s.brain_washed_guids.clear();
            s.brain_washed_aggros.clear();
        }
        self.jindo_despawn_all_summons(guid);
        self.instance_set_data(ZG_TYPE_JINDO, ZG_NOT_STARTED);
    }

    /// `jindo_spell_hit_target` (HEX landing on the victim; the
    /// `pCaster` param is actually the spell target; routed via
    /// `creature_script_spell_hit_target`).
    pub(super) fn jindo_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != JINDO_SPELL_HEX {
            return;
        }
        // `pCaster->GetTypeId != TYPEID_PLAYER` gate.
        if !target.is_player() {
            return;
        }
        let aggro = self.threat_on(guid, target);
        if let Some(s) = self.jindo_state_mut(guid) {
            s.hex_guid = target;
            s.hex_aggro = aggro;
        }
        self.modify_threat_percent_of(guid, target, -100);
    }

    /// `jindo_just_died`.
    pub(super) fn jindo_just_died(&mut self, guid: ObjectGuid) {
        self.jindo_despawn_all_summons(guid);
        self.instance_set_data(ZG_TYPE_JINDO, DONE);
    }

    /// `jindo_aggro`.
    pub(super) fn jindo_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(JINDO_SAY_AGGRO, guid, None, -1);
        self.instance_set_data(ZG_TYPE_JINDO, IN_PROGRESS);
    }

    /// `jindo_just_summoned`.
    pub(super) fn jindo_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let entry = self.creatures.get(&created).map(|c| c.info.entry);
        if entry == Some(JINDO_NPC_SHADE) {
            // Implemented (S19c, `boss_jindo.cpp:100`): the full
            // threat-list copy rides `threat_targets_sorted` +
            // `threat_on` + `add_threat` (each of Jindo's
            // threatened targets lands on the shade at the same
            // value).
            for target in self.threat_targets_sorted(guid) {
                let amount = self.threat_on(guid, target);
                self.add_threat(created, target, amount);
            }
            let delusion = self
                .jindo_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.delusion_guid);
            // `GetMap()->GetUnit(m_delusionGuid)` + `IsValidAttackTarget`
            // (`boss_jindo.cpp:101-102`, targetability half unmodeled —
            // S4 family): the kind gate rides `lookup_unit`.
            if self
                .lookup_unit(delusion)
                .is_some_and(|u| self.unit_is_alive(u))
                && self.bot_has_aura(delusion, JINDO_SPELL_DELUSIONS_OF_JINDO)
            {
                self.attack_start(created, delusion);
            }
        }
        if let Some(s) = self.jindo_state_mut(guid) {
            s.summoned_creatures.push(created);
        }
    }

    /// `jindo_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn jindo_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Hex-threat restore for the previously hexed target (: restore +
        // clear once the aura is gone; clear when the player is gone).
        let hex = self
            .jindo_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.hex_guid);
        if !hex.is_empty() {
            // `GetMap()->GetPlayer(m_hexGuid)` (`boss_jindo.cpp:172`):
            // the kind gate rides `lookup_player`; liveness still stands
            // in for presence (dead-but-online with the aura still up is
            // cleared early).
            if self
                .lookup_player(hex)
                .is_none_or(|u| !self.unit_is_alive(u))
                || !self.bot_has_aura(hex, JINDO_SPELL_HEX)
            {
                if self.unit_is_alive(hex) {
                    let aggro = self.jindo_state_mut(guid).map_or(0.0, |s| s.hex_aggro);
                    self.add_threat(guid, hex, aggro);
                }
                if let Some(s) = self.jindo_state_mut(guid) {
                    s.hex_guid = ObjectGuid::EMPTY;
                    s.hex_aggro = 0.0;
                }
            }
        }
        // Brain Wash Totem (needs 2+ threat entries: TOPAGGRO offset 1).
        let due = {
            let Some(s) = self.jindo_state_mut(guid) else {
                return;
            };
            if s.brain_wash_totem_timer_ms < diff_ms {
                true
            } else {
                s.brain_wash_totem_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let second = self.threat_targets_sorted(guid).get(1).copied();
            if second.is_some()
                && self.do_cast_spell_if_can(
                    guid,
                    JINDO_SPELL_BRAIN_WASH_TOTEM,
                    CastTarget::SelfCast,
                )
            {
                let next = self.rng.urand(10, 30) * 1000;
                if let Some(s) = self.jindo_state_mut(guid) {
                    s.brain_wash_totem_timer_ms = next;
                }
            }
        }
        // Mind-controlled player aggro bookkeeping.
        let tracked = self
            .jindo_state_mut(guid)
            .is_some_and(|s| !s.brain_washed_guids.is_empty());
        if tracked {
            let due = {
                let Some(s) = self.jindo_state_mut(guid) else {
                    return;
                };
                if s.check_brain_wash_timer_ms < diff_ms {
                    true
                } else {
                    s.check_brain_wash_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // Brainwash wear-off scan (`boss_jindo.cpp:197-240`,
                // S16): first dead/aura-less entry is dropped; a live
                // aura-less entry gets its saved threat restored via
                // `modifyThreatPercent(-100)` + `addThreatDirectly(saved)`.
                // Typed `GetPlayer` lookups ride `lookup_player`.
                // Offline guids are skipped but kept (the oracle
                // `continue`s past null `GetPlayer` without removing).
                // Deliberate deviation, recorded: the oracle indexes
                // the saved-aggro list by the online-only counter
                // `var` (`:206-232`), so an offline entry ahead of
                // the worn-off one restores the wrong slot's aggro;
                // here the aggro rides the entry's own list index
                // (identical whenever no offline entry precedes,
                // self-consistent otherwise).
                let guids = self
                    .jindo_state_mut(guid)
                    .map(|s| s.brain_washed_guids.clone())
                    .unwrap_or_default();
                let mut found: Option<(usize, ObjectGuid, bool)> = None;
                for (i, g) in guids.iter().enumerate() {
                    let Some(p) = self.lookup_player(*g) else {
                        continue;
                    };
                    let dead = !self.unit_is_alive(p);
                    let worn_off =
                        self.unit_is_alive(p) && !self.bot_has_aura(p, JINDO_SPELL_BRAINWASH);
                    if dead || worn_off {
                        found = Some((i, p, worn_off));
                        break;
                    }
                }
                if let Some((i, player, worn_off)) = found {
                    if worn_off {
                        let saved = self.jindo_state_mut(guid).map_or(0.0, |s| {
                            s.brain_washed_aggros.get(i).copied().unwrap_or(0.0)
                        });
                        self.modify_threat_percent_of(guid, player, -100);
                        self.add_threat(guid, player, saved);
                    }
                    if let Some(s) = self.jindo_state_mut(guid) {
                        if i < s.brain_washed_guids.len() {
                            s.brain_washed_guids.remove(i);
                        }
                        if i < s.brain_washed_aggros.len() {
                            s.brain_washed_aggros.remove(i);
                        }
                    }
                }
                if let Some(s) = self.jindo_state_mut(guid) {
                    s.check_brain_wash_timer_ms = 1000;
                }
            }
        }
        // Healing Ward (only if none nearby; spell summon unmodeled).
        let due = {
            let Some(s) = self.jindo_state_mut(guid) else {
                return;
            };
            if s.healing_ward_timer_ms < diff_ms {
                true
            } else {
                s.healing_ward_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let me = self.unit_position(guid).unwrap_or_default();
            let ward = self
                .creatures
                .iter()
                .filter(|(_, c)| c.info.entry == JINDO_NPC_POWERFULL_HEALING_WARD)
                .filter_map(|(g, _)| {
                    self.object_position(*g).map(|p| {
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        (*g, dx * dx + dy * dy)
                    })
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, d)| *d <= 200.0 * 200.0)
                .map(|(g, _)| g);
            if ward.is_none() {
                self.do_cast_spell_if_can(
                    guid,
                    JINDO_SPELL_POWERFULL_HEALING_WARD,
                    CastTarget::SelfCast,
                );
                let next = self.rng.urand(20, 30) * 1000;
                if let Some(s) = self.jindo_state_mut(guid) {
                    s.healing_ward_timer_ms = next;
                }
            }
        }
        // Hex on the victim.
        let due = {
            let Some(s) = self.jindo_state_mut(guid) else {
                return;
            };
            if s.hex_timer_ms < diff_ms {
                true
            } else {
                s.hex_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, JINDO_SPELL_HEX, CastTarget::Unit(victim)) {
            let next = self.rng.urand(20, 60) * 1000;
            if let Some(s) = self.jindo_state_mut(guid) {
                s.hex_timer_ms = next;
            }
        }
        // Delusions curse on a random player.
        let due = {
            let Some(s) = self.jindo_state_mut(guid) else {
                return;
            };
            if s.delusions_timer_ms < diff_ms {
                true
            } else {
                s.delusions_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `SelectAttackingTarget(RANDOM, 0, nullptr,
            // SELECT_FLAG_PLAYER)`.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x002) {
                if self.do_cast_spell_if_can(
                    guid,
                    JINDO_SPELL_DELUSIONS_OF_JINDO,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.jindo_state_mut(guid) {
                        s.delusion_guid = target;
                    }
                    let next = self.rng.urand(3, 9) * 1000;
                    if let Some(s) = self.jindo_state_mut(guid) {
                        s.delusions_timer_ms = next;
                    }
                }
            }
        }
        // Shade summon on the delusion target.
        let due = {
            let Some(s) = self.jindo_state_mut(guid) else {
                return;
            };
            if s.summon_shade_timer_ms < diff_ms {
                true
            } else {
                s.summon_shade_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let delusion = self
                .jindo_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.delusion_guid);
            // `GetMap()->GetUnit(m_delusionGuid)` (`boss_jindo.cpp:280`):
            // the missing presence gate rides `lookup_unit`.
            if self.lookup_unit(delusion).is_some()
                && self.do_cast_spell_if_can(
                    guid,
                    JINDO_SPELL_SHADE_OF_JINDO,
                    CastTarget::Unit(delusion),
                )
            {
                let next = self.rng.urand(7, 8) * 1000;
                if let Some(s) = self.jindo_state_mut(guid) {
                    s.summon_shade_timer_ms = next;
                }
            }
        }
        // Banish on a random player.
        let due = {
            let Some(s) = self.jindo_state_mut(guid) else {
                return;
            };
            if s.banish_timer_ms < diff_ms {
                true
            } else {
                s.banish_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `SelectAttackingTarget(RANDOM, 0,
            // SPELL_BANISH, SELECT_FLAG_PLAYER)`.
            if let Some(target) =
                self.select_attacking_target_for_spell(guid, 0, 0, Some(JINDO_SPELL_BANISH), 0x002)
            {
                if self.do_cast_spell_if_can(guid, JINDO_SPELL_BANISH, CastTarget::Unit(target)) {
                    let next = self.rng.urand(15, 35) * 1000;
                    if let Some(s) = self.jindo_state_mut(guid) {
                        s.banish_timer_ms = next;
                    }
                }
            }
        }
    }

    fn shade_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ShadeOfJindoAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::ShadeOfJindo(s)) => Some(s),
            _ => None,
        }
    }

    /// `shade_reset`.
    pub(super) fn shade_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.shade_state_mut(guid) {
            s.shadow_shock_timer_ms = 1000;
        }
        self.apply_aura_by_id(guid, JINDO_SPELL_INVISIBLE, guid);
    }

    /// `shade_damage_taken` (routed via
    /// `creature_script_damage_taken`).
    pub(super) fn shade_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let _ = guid;
        if !attacker.is_empty() && !self.bot_has_aura(attacker, JINDO_SPELL_DELUSIONS_OF_JINDO) {
            *damage = 0;
        }
    }

    /// `shade_update`.
    pub(super) fn shade_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.bot_has_aura(victim, JINDO_SPELL_HEX) {
            self.modify_threat_percent_of(guid, victim, -100);
        }
        let due = {
            let Some(s) = self.shade_state_mut(guid) else {
                return;
            };
            if s.shadow_shock_timer_ms < diff_ms {
                true
            } else {
                s.shadow_shock_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.do_cast_spell_if_can(guid, JINDO_SPELL_SHADOWSHOCK, CastTarget::Unit(victim));
            if let Some(s) = self.shade_state_mut(guid) {
                s.shadow_shock_timer_ms = 2000;
            }
        }
    }

    fn brain_wash_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BrainWashTotemAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::BrainWashTotem(s)) => Some(s),
            _ => None,
        }
    }

    /// `brain_wash_reset`.
    pub(super) fn brain_wash_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.brain_wash_state_mut(guid) {
            s.player_mc_guid = ObjectGuid::EMPTY;
            s.check_timer_ms = 0;
        }
        self.apply_aura_by_id(guid, JINDO_SPELL_AVOIDANCE, guid);
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        // Relies on root to hold the totem still; the Rust root flag
        // does not gate motion yet, so stop explicitly (herod pattern).
        self.stop_moving(guid);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `brain_wash_update` (no hostile head: despawns when
    /// targetless instead of evading).
    pub(super) fn brain_wash_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        if self.zul_gurub().is_none() {
            self.despawn_creature_now(guid, 0);
            return;
        }
        // `SelectHostileTarget` refresh is folded into the victim read;
        // targetless (or victimless) despawns instead of evading.
        if self.unit_victim(guid).is_none() {
            self.despawn_creature_now(guid, 0);
            return;
        }
        if let Some(u) = self.unit_base_mut(guid) {
            u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
        }
        if !self.ai_in_combat(guid) {
            self.set_in_combat_with_zone(guid);
        }
        let mc = self
            .brain_wash_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_mc_guid);
        if !mc.is_empty() && self.unit_is_alive(mc) && self.bot_has_aura(mc, JINDO_SPELL_BRAINWASH)
        {
            return;
        }
        let jindo = self
            .instance_get_data64(ZG_DATA_JINDO)
            .unwrap_or(ObjectGuid::EMPTY);
        if jindo.is_empty() || !self.unit_is_alive(jindo) {
            return;
        }
        // Needs 2+ Jindo threat entries (TOPAGGRO offset 1).
        let second = self.threat_targets_sorted(jindo).get(1).copied();
        if second.is_none() {
            return;
        }
        // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — ;
        // gates IsPlayer + no HEX/BRAINWASH aura.
        if let Some(target) = self.select_attacking_target(jindo, 0, 0, 0x100)
            && target.is_player()
            && !self.bot_has_aura(target, JINDO_SPELL_HEX)
            && !self.bot_has_aura(target, JINDO_SPELL_BRAINWASH)
        {
            let aggro = self.threat_on(jindo, target);
            let check = self
                .jindo_state_mut(jindo)
                .map(|s| {
                    s.brain_washed_guids.push(target);
                    s.brain_washed_aggros.push(aggro);
                })
                .is_some();
            if check
                && self.do_cast_spell_if_can(guid, JINDO_SPELL_BRAINWASH, CastTarget::Unit(target))
            {
                if let Some(s) = self.brain_wash_state_mut(guid) {
                    s.player_mc_guid = target;
                }
                if let Some(s) = self.jindo_state_mut(jindo) {
                    s.check_brain_wash_timer_ms = 1000;
                }
            }
        }
    }

    fn mandokir_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MandokirAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Mandokir(s)) => Some(s),
            _ => None,
        }
    }

    /// `mandokir_reset`.
    pub(super) fn mandokir_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.mandokir_state_mut(guid) {
            s.global_cooldown_ms = 0;
            s.charged_player_guid = ObjectGuid::EMPTY;
            s.fear_after_charge = false;
            s.charge_casted = false;
            s.charge_casted_timer_ms = 0;
            s.watch_timer_ms = 33_000;
            s.charge_timer_ms = 15_000;
            s.whirlwind_timer_ms = 20_000;
            s.fear_timer_ms = 1000;
            s.mortal_strike_timer_ms = 1000;
            s.raptor_dead = false;
            s.watch_target = ObjectGuid::EMPTY;
            s.target_to_kill = ObjectGuid::EMPTY;
            s.target_moved = false;
            s.watched_target_allowed_move_range = 2.0;
            s.target_acted = false;
            s.target_threat = 0.0;
            s.player_to_rez = ObjectGuid::EMPTY;
        }
        // Recorded deviation (S19c, `boss_mandokir.cpp:164`):
        // `SetLevel(63)` + `ResetStats` have no level/stats writers;
        // the supported behavior keeps the reset timers, mount cast,
        // and instance writes below at the spawn level/stats.
        self.do_cast_spell_if_can(guid, MANDOKIR_SPELL_MOUNT, CastTarget::SelfCast);
        self.mandokir_despawn_raptor(guid);
        self.instance_set_data(ZG_TYPE_OHGAN, ZG_NOT_STARTED);
        self.mandokir_despawn_spirits(guid);
        self.mandokir_check_vilebranch_state(guid, true);
    }

    /// `mandokir_killed_unit`.
    pub(super) fn mandokir_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // `pVictim->GetTypeId == TYPEID_PLAYER` gate.
        if !victim.is_player() {
            return;
        }
        let _ = self.cast_spell(
            guid,
            MANDOKIR_SPELL_LEVEL_UP,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        // Recorded deviation (S19c, `boss_mandokir.cpp:182`):
        // `SetLevel(GetLevel() + 1)` has no level writer; the
        // supported behavior keeps the level-up cast, rez target
        // store, and emote below without the +1.
        if let Some(s) = self.mandokir_state_mut(guid) {
            s.player_to_rez = victim;
        }
        self.do_script_text(MANDOKIR_SAY_DING_KILL, guid, None, -1);
        if self.rng.urand(0, 2) == 0 {
            let jindo = self
                .instance_get_data64(ZG_DATA_JINDO)
                .unwrap_or(ObjectGuid::EMPTY);
            if !jindo.is_empty() && self.unit_is_alive(jindo) {
                self.do_script_text(MANDOKIR_SAY_GRATS_JINDO, jindo, None, -1);
            } else {
                self.do_script_text(MANDOKIR_SAY_GRATS_JINDO, guid, None, -1);
            }
        }
    }

    /// `mandokir_aggro`.
    pub(super) fn mandokir_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(MANDOKIR_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
        self.mandokir_spawn_spirits(guid);
    }

    /// `mandokir_check_raptor` (runs each update before the timers).
    fn mandokir_check_raptor(&mut self, guid: ObjectGuid) {
        self.cancel_aura(guid, MANDOKIR_SPELL_MOUNT);
        let raptor_dead = self.mandokir_state_mut(guid).is_some_and(|s| s.raptor_dead);
        if !raptor_dead {
            self.mandokir_spawn_raptor(guid);
        }
        let raptor_dead = self.mandokir_state_mut(guid).is_some_and(|s| s.raptor_dead);
        if !raptor_dead
            && self.instance_get_data(ZG_TYPE_OHGAN) == Some(DONE)
            && self.do_cast_spell_if_can(guid, MANDOKIR_SPELL_ENRAGE, CastTarget::SelfCast)
        {
            self.do_script_text(MANDOKIR_EMOTE_RAGE, guid, None, -1);
            if let Some(s) = self.mandokir_state_mut(guid) {
                s.raptor_dead = true;
            }
        }
    }

    /// `mandokir_check_vilebranch_state`.
    fn mandokir_check_vilebranch_state(&mut self, guid: ObjectGuid, reset: bool) {
        // Nearest Vilebranch Speaker (11391) within 100yd.
        let me = self.unit_position(guid).unwrap_or_default();
        let vilebranch = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == MANDOKIR_NPC_VILEBRANCH)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 100.0 * 100.0)
            .map(|(g, _)| g);
        let dead = vilebranch.is_none_or(|v| !self.unit_is_alive(v));
        let known_dead = self
            .mandokir_state_mut(guid)
            .is_some_and(|s| s.vilebranch_dead);
        if reset || known_dead != dead {
            if let Some(s) = self.mandokir_state_mut(guid) {
                s.vilebranch_dead = dead;
            }
            // Vilebranch-state flip: flag + home per branch.
            // `MoveTargetedHome` in both arms stays: no targeted-home
            // motion helper (motion seam). `ResetHomePosition` in the
            // alive arm is identity here (home is still the spawn home).
            if dead {
                let _ = self.object_remove_flag(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    MANDOKIR_START_FLAGS,
                );
                if let Some(c) = self.creatures.get_mut(&guid) {
                    let h = MANDOKIR_VILEBRANCH_HOME;
                    c.home_position = Position::new(h.0, h.1, h.2, h.3);
                }
            } else {
                let _ = self.object_add_flag(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    MANDOKIR_START_FLAGS,
                );
            }
        }
    }

    /// `mandokir_check_watched_player`.
    fn mandokir_check_watched_player(&mut self, guid: ObjectGuid) {
        let watch = self
            .mandokir_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.watch_target);
        // `GetMap()->GetUnit(m_uiWatchTarget)` (`boss_mandokir.cpp:261`):
        // the kind gate rides `lookup_unit`.
        if self
            .lookup_unit(watch)
            .is_none_or(|u| !self.unit_is_alive(u))
        {
            return;
        }
        // Aura/position/threat arms (`boss_mandokir.cpp:263-285`) below.
        if self.bot_has_aura(watch, MANDOKIR_SPELL_WATCH) {
            if self.bot_has_aura(watch, MANDOKIR_SPELL_FEAR) {
                if let Some(pos) = self.object_position(watch) {
                    if let Some(s) = self.mandokir_state_mut(guid) {
                        s.watched_target_allowed_move_range = 8.0;
                        s.target_x = pos.x;
                        s.target_y = pos.y;
                    }
                }
            } else {
                let (moved, range) = self.mandokir_state_mut(guid).map_or((true, 0.0), |s| {
                    (s.target_moved, s.watched_target_allowed_move_range)
                });
                if !moved {
                    let dist2 = self
                        .object_position(watch)
                        .zip(
                            self.mandokir_state_mut(guid)
                                .map(|s| (s.target_x, s.target_y)),
                        )
                        .map_or(f32::MAX, |(p, (tx, ty))| {
                            let dx = p.x - tx;
                            let dy = p.y - ty;
                            dx * dx + dy * dy
                        });
                    if dist2 > range * range {
                        if let Some(s) = self.mandokir_state_mut(guid) {
                            s.target_moved = true;
                        }
                    }
                }
                if let Some(s) = self.mandokir_state_mut(guid) {
                    s.watched_target_allowed_move_range = 2.0;
                }
                let acted = self
                    .mandokir_state_mut(guid)
                    .is_some_and(|s| s.target_acted);
                if !acted {
                    let threat = self.threat_on(guid, watch);
                    let saved = self
                        .mandokir_state_mut(guid)
                        .map_or(f32::MAX, |s| s.target_threat);
                    if threat > saved {
                        if let Some(s) = self.mandokir_state_mut(guid) {
                            s.target_acted = true;
                        }
                    }
                }
            }
        } else {
            let (moved, acted) = self
                .mandokir_state_mut(guid)
                .map_or((false, false), |s| (s.target_moved, s.target_acted));
            if let Some(s) = self.mandokir_state_mut(guid) {
                if moved || acted {
                    s.target_to_kill = watch;
                } else {
                    s.target_to_kill = ObjectGuid::EMPTY;
                }
                s.watch_target = ObjectGuid::EMPTY;
            }
        }
    }

    /// `mandokir_despawn_spirits`.
    fn mandokir_despawn_spirits(&mut self, guid: ObjectGuid) {
        let spirits = self
            .mandokir_state_mut(guid)
            .map(|s| std::mem::take(&mut s.spirits))
            .unwrap_or_default();
        for g in spirits {
            if self.unit_is_alive(g) {
                self.despawn_creature_now(g, 0);
            }
        }
    }

    /// `mandokir_spawn_spirits`.
    fn mandokir_spawn_spirits(&mut self, guid: ObjectGuid) {
        let empty = self
            .mandokir_state_mut(guid)
            .is_some_and(|s| s.spirits.is_empty());
        if !empty {
            return;
        }
        for slot in MANDOKIR_SPIRITS {
            let summoned = self.summon_creature(
                MANDOKIR_NPC_CHAINED_SPIRIT,
                Position::new(slot[0], slot[1], slot[2], slot[3]),
                guid,
                MANDOKIR_TEMPSUMMON_CORPSE_DESPAWN,
                0,
            );
            if let (Some(summoned), Some(s)) = (summoned, self.mandokir_state_mut(guid)) {
                s.spirits.push(summoned);
            }
        }
    }

    /// `mandokir_despawn_raptor`.
    fn mandokir_despawn_raptor(&mut self, guid: ObjectGuid) {
        let raptor = self
            .mandokir_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.raptor_guid);
        if !raptor.is_empty() && self.unit_is_alive(raptor) {
            self.despawn_creature_now(raptor, 0);
        }
        if let Some(s) = self.mandokir_state_mut(guid) {
            s.raptor_guid = ObjectGuid::EMPTY;
        }
    }

    /// `mandokir_spawn_raptor` (summons at 0,0,0,0).
    fn mandokir_spawn_raptor(&mut self, guid: ObjectGuid) {
        let empty = self
            .mandokir_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.raptor_guid)
            .is_empty();
        if !empty {
            return;
        }
        let summoned = self.summon_creature(
            MANDOKIR_NPC_OHGAN,
            Position::new(0.0, 0.0, 0.0, 0.0),
            guid,
            MANDOKIR_TEMPSUMMON_TIMED_OOC_DESPAWN,
            35_000,
        );
        if let (Some(summoned), Some(s)) = (summoned, self.mandokir_state_mut(guid)) {
            s.raptor_guid = summoned;
        }
    }

    /// `mandokir_just_summoned`.
    pub(super) fn mandokir_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let Some(victim) = self.unit_victim(guid) else {
            return;
        };
        if self.creatures.get(&created).map(|c| c.info.entry) == Some(MANDOKIR_NPC_OHGAN) {
            self.attack_start(created, victim);
        }
    }

    /// `mandokir_move_in_line_of_sight` (routed via
    /// `creature_script_move_in_line_of_sight`).
    pub(super) fn mandokir_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // Implemented (S19c, `boss_mandokir.cpp:363-364`): the
        // `ToPlayer` + `!IsGameMaster` gate rides `is_player` +
        // `player_is_game_master` (the unit grunts below only aggro
        // real players).
        if !who.is_player() || self.player_is_game_master(who) {
            return;
        }
        let dead = self
            .mandokir_state_mut(guid)
            .is_some_and(|s| s.vilebranch_dead);
        if !dead {
            return;
        }
        let close = self
            .unit_position(guid)
            .zip(self.unit_position(who))
            .is_some_and(|(a, b)| {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                dx * dx + dy * dy < 40.0 * 40.0
            });
        if close {
            self.attack_start(guid, who);
        }
    }

    /// `mandokir_spell_hit_target` (WATCH landing; routed via
    /// `creature_script_spell_hit_target`).
    pub(super) fn mandokir_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != MANDOKIR_SPELL_WATCH {
            return;
        }
        let pos = self.unit_position(target).unwrap_or_default();
        let threat = self.threat_on(guid, target);
        if let Some(s) = self.mandokir_state_mut(guid) {
            s.watch_target = target;
            s.target_x = pos.x;
            s.target_y = pos.y;
            s.target_moved = false;
            s.target_acted = false;
            s.target_threat = threat;
        }
    }

    /// `mandokir_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn mandokir_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self
            .mandokir_state_mut(guid)
            .is_some_and(|s| s.vilebranch_dead)
        {
            self.mandokir_check_vilebranch_state(guid, false);
        }
        let vilebranch_dead = self
            .mandokir_state_mut(guid)
            .is_some_and(|s| s.vilebranch_dead);
        if !vilebranch_dead {
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        self.mandokir_check_raptor(guid);
        self.mandokir_check_watched_player(guid);
        // Rez the last killed player via the nearest ready spirit.
        let to_rez = self
            .mandokir_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_to_rez);
        // `GetMap()->GetPlayer(m_uiPlayerToRez)` (`boss_mandokir.cpp:396`):
        // the kind gate rides `lookup_player`. (`GetDeathState == CORPSE`
        // + `!IsRessurectRequested` have no `Map` readers; the ready-spirit
        // filter below is the implemented half.)
        if self.lookup_player(to_rez).is_some() {
            let ready_spirit = self
                .mandokir_state_mut(guid)
                .map(|s| s.spirits.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|g| {
                    // `get_data(0)`: ready (returns 1) while the spirit
                    // has no rez target yet.
                    self.ai.get(g).is_some_and(|ai| {
                        matches!(&ai.script, Some(CreatureScriptAi::ChainedSpirit(s)) if s.target_rez_guid.is_empty())
                    })
                })
                .filter_map(|g| {
                    self.object_position(g)
                        .zip(self.object_position(to_rez))
                        .map(|(a, b)| {
                            let dx = a.x - b.x;
                            let dy = a.y - b.y;
                            let dz = a.z - b.z;
                            (g, dx * dx + dy * dy + dz * dz)
                        })
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(spirit) = ready_spirit {
                // Spirit-send : whisper
                // the killed player, then the spirit-AI hit hook
                // stays (no cross-AI `SpellHitTarget` caller on `Map`).
                self.monster_say_text(
                    spirit,
                    MonsterSayKind::Whisper,
                    "I am released through you! Avenge me!",
                    Some(to_rez),
                );
            }
            if let Some(s) = self.mandokir_state_mut(guid) {
                s.player_to_rez = ObjectGuid::EMPTY;
            }
        }
        // Global cooldown machine (sets 1 while casting).
        let casting = self.bot_casting_spell(guid).is_some();
        if let Some(s) = self.mandokir_state_mut(guid) {
            let cd = s.global_cooldown_ms;
            if cd > diff_ms {
                s.global_cooldown_ms -= diff_ms;
            } else if casting {
                s.global_cooldown_ms = 1;
            } else {
                s.global_cooldown_ms = 0;
            }
        }
        // WATCH on a random player.
        let due = {
            let Some(s) = self.mandokir_state_mut(guid) else {
                return;
            };
            if s.watch_timer_ms < diff_ms {
                true
            } else {
                s.watch_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let (cd, watch) = self
                .mandokir_state_mut(guid)
                .map_or((1, ObjectGuid::EMPTY), |s| {
                    (s.global_cooldown_ms, s.watch_target)
                });
            if cd == 0 && watch.is_empty() {
                // `SelectAttackingTarget(RANDOM, 1, nullptr,
                // SELECT_FLAG_PLAYER)` ; the charmer/owner
                // resolution stays on the helper.
                if let Some(target) = self.select_attacking_target(guid, 0, 1, 0x002) {
                    if self.do_cast_spell_if_can(
                        guid,
                        MANDOKIR_SPELL_WATCH,
                        CastTarget::Unit(target),
                    ) {
                        self.do_script_text(MANDOKIR_SAY_WATCH, guid, Some(target), -1);
                        self.do_script_text(MANDOKIR_SAY_WATCH_WHISPER, guid, Some(target), -1);
                        if let Some(s) = self.mandokir_state_mut(guid) {
                            s.watch_timer_ms = 20_000;
                            s.global_cooldown_ms = 1;
                            if s.charge_timer_ms < 9000 {
                                s.charge_timer_ms = 9000;
                            }
                        }
                    }
                }
            }
        }
        // DECAPITATE the watched misbehaver.
        let to_kill = self
            .mandokir_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.target_to_kill);
        if !to_kill.is_empty() {
            let cd = self
                .mandokir_state_mut(guid)
                .map_or(1, |s| s.global_cooldown_ms);
            if cd == 0 {
                // `GetMap()->GetUnit(m_uiTargetToKill)`
                // (`boss_mandokir.cpp:471`): the kind gate rides
                // `lookup_unit`.
                if self
                    .lookup_unit(to_kill)
                    .is_some_and(|u| self.unit_is_alive(u))
                {
                    let mut killed = false;
                    let top_aggro = self.threat_on(guid, victim);
                    if top_aggro > 0.0 {
                        self.modify_threat_percent_of(guid, to_kill, -100);
                        self.add_threat(guid, to_kill, top_aggro + 2000.0);
                    }
                    // Implemented (S19c, `boss_mandokir.cpp:483-488`):
                    // the `SelectHostileTarget` refresh pick rides
                    // `get_hostile_target`, and the decapitate cast
                    // is gated on the 0-40 position check (3D range
                    // implemented; LOS rides the cast pipeline as a bonus).
                    let _ = self.get_hostile_target(guid);
                    let in_range = self
                        .unit_position(guid)
                        .zip(self.unit_position(to_kill))
                        .is_some_and(|(a, b)| {
                            let dx = a.x - b.x;
                            let dy = a.y - b.y;
                            let dz = a.z - b.z;
                            dx * dx + dy * dy + dz * dz <= 40.0 * 40.0
                        });
                    if in_range
                        && self.do_cast_spell_if_can(
                            guid,
                            MANDOKIR_SPELL_DECAPITATE,
                            CastTarget::Unit(to_kill),
                        )
                    {
                        killed = true;
                    }
                    if !killed {
                        self.kill_unit(to_kill, Some(guid));
                    }
                    if self.unit_is_alive(to_kill) {
                        self.kill_unit(to_kill, Some(guid));
                    }
                    if let Some(s) = self.mandokir_state_mut(guid) {
                        s.global_cooldown_ms = 1000;
                        s.target_to_kill = ObjectGuid::EMPTY;
                    }
                }
            }
        }
        // CHARGE the farthest victim in 8-40yd.
        let due = {
            let Some(s) = self.mandokir_state_mut(guid) else {
                return;
            };
            if s.charge_timer_ms < diff_ms {
                true
            } else {
                s.charge_timer_ms -= diff_ms;
                if s.charge_casted {
                    // Quirk : nested countdown without a guard.
                    s.charge_casted_timer_ms = s.charge_casted_timer_ms.saturating_sub(diff_ms);
                    if s.charge_casted_timer_ms < diff_ms {
                        s.charge_casted = false;
                        let v = self.unit_victim(guid);
                        if let Some(v) = v {
                            self.creature_move_chase(guid, v, 0.0, 0.0);
                        }
                    }
                }
                false
            }
        };
        if due {
            let roll_7 = self.rng.urand(5000, 10_000);
            let (cd, watch, to_kill) = self
                .mandokir_state_mut(guid)
                .map_or((1, ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                    (s.global_cooldown_ms, s.watch_target, s.target_to_kill)
                });
            if cd == 0 && watch.is_empty() && to_kill.is_empty() {
                // Charge target (`boss_mandokir.cpp:508`): farthest
                // threat entry in 8..40, resolved to its player
                // (charmer/owner chain rides the pet map, as in
                // `unit_owner`); the cast lands on the player.
                // Known narrowing: `pet_owner` covers pets only,
                // while the oracle also resolves charmers.
                if let Some(target) = self.farthest_victim_in_range(guid, 8.0, 40.0) {
                    let player = if target.is_player() {
                        Some(target)
                    } else {
                        self.pet_owner(target).filter(|o| o.is_player())
                    };
                    if let Some(player) = player {
                        if self.do_cast_spell_if_can(
                            guid,
                            MANDOKIR_SPELL_CHARGE,
                            CastTarget::Unit(player),
                        ) {
                            let next = self.rng.urand(30_000, 35_000);
                            if let Some(s) = self.mandokir_state_mut(guid) {
                                s.charge_timer_ms = next;
                                s.global_cooldown_ms = 1;
                                s.fear_timer_ms = 100;
                                s.fear_after_charge = true;
                                s.charge_casted = true;
                                s.charge_casted_timer_ms = 2000;
                                s.charged_player_guid = player;
                            }
                        }
                    }
                } else if let Some(s) = self.mandokir_state_mut(guid) {
                    let next = roll_7;
                    s.charge_timer_ms = next;
                }
            }
        }
        // FEAR right after the charge lands.
        let due = {
            let Some(s) = self.mandokir_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms < diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let (after, charged) = self
                .mandokir_state_mut(guid)
                .map_or((false, ObjectGuid::EMPTY), |s| {
                    (s.fear_after_charge, s.charged_player_guid)
                });
            if after && !charged.is_empty() {
                // `GetMap()->GetPlayer(m_uiChargedPlayerGUID)`
                // (`boss_mandokir.cpp:551`): the kind gate rides
                // `lookup_player` (4yd charge-landed check unmodeled).
                if self
                    .lookup_player(charged)
                    .is_some_and(|u| self.unit_is_alive(u))
                {
                    if self.do_cast_spell_if_can(
                        guid,
                        MANDOKIR_SPELL_FEAR,
                        CastTarget::Unit(charged),
                    ) {
                        if let Some(s) = self.mandokir_state_mut(guid) {
                            s.fear_timer_ms = 24_000;
                            s.global_cooldown_ms = 500;
                            s.fear_after_charge = false;
                            s.charged_player_guid = ObjectGuid::EMPTY;
                        }
                    }
                } else if let Some(s) = self.mandokir_state_mut(guid) {
                    s.fear_timer_ms = 24_000;
                    s.global_cooldown_ms = 500;
                    s.fear_after_charge = false;
                    s.charged_player_guid = ObjectGuid::EMPTY;
                }
            }
        }
        // WHIRLWIND.
        let due = {
            let Some(s) = self.mandokir_state_mut(guid) else {
                return;
            };
            if s.whirlwind_timer_ms < diff_ms {
                true
            } else {
                s.whirlwind_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let (cd, watch, to_kill) = self
                .mandokir_state_mut(guid)
                .map_or((1, ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                    (s.global_cooldown_ms, s.watch_target, s.target_to_kill)
                });
            if cd == 0
                && watch.is_empty()
                && to_kill.is_empty()
                && self.do_cast_spell_if_can(guid, MANDOKIR_SPELL_WHIRLWIND, CastTarget::SelfCast)
            {
                if let Some(s) = self.mandokir_state_mut(guid) {
                    s.whirlwind_timer_ms = 18_000;
                    s.global_cooldown_ms = 3000;
                }
            }
        }
        // MORTAL STRIKE below 50% victim health.
        let due = {
            let Some(s) = self.mandokir_state_mut(guid) else {
                return;
            };
            if s.mortal_strike_timer_ms < diff_ms {
                true
            } else {
                s.mortal_strike_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let cd = self
                .mandokir_state_mut(guid)
                .map_or(1, |s| s.global_cooldown_ms);
            if cd == 0
                && self.creature_health_percent(victim) < 50.0
                && self.do_cast_spell_if_can(
                    guid,
                    MANDOKIR_SPELL_MORTAL_STRIKE,
                    CastTarget::Unit(victim),
                )
            {
                if let Some(s) = self.mandokir_state_mut(guid) {
                    s.mortal_strike_timer_ms = 15_000;
                    s.global_cooldown_ms = 500;
                }
            }
        }
    }

    fn ohgan_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut OhganAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Ohgan(s)) => Some(s),
            _ => None,
        }
    }

    /// `ohgan_reset` (RNG roll belongs here, herod pattern).
    pub(super) fn ohgan_reset(&mut self, guid: ObjectGuid) {
        let thrash = self.rng.urand(5000, 9000);
        if let Some(s) = self.ohgan_state_mut(guid) {
            s.sunder_armor_timer_ms = 5000;
            s.thrash_timer_ms = thrash;
            s.execute_timer_ms = 1000;
        }
    }

    /// `ohgan_just_died`.
    pub(super) fn ohgan_just_died(&mut self, _guid: ObjectGuid) {
        self.instance_set_data(ZG_TYPE_OHGAN, DONE);
    }

    /// `ohgan_killed_unit` (forwards player kills to Mandokir).
    pub(super) fn ohgan_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // `pVictim->GetTypeId == TYPEID_PLAYER` gate.
        if !victim.is_player() {
            return;
        }
        if !self.ai_in_combat(guid) {
            return;
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let mandokir = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == MANDOKIR_NPC_MANDOKIR)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 100.0 * 100.0)
            .map(|(g, _)| g);
        if let Some(mandokir) = mandokir {
            self.mandokir_killed_unit(mandokir, victim);
        }
    }

    /// `ohgan_update`.
    pub(super) fn ohgan_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Sunder Armor (uses `<=` and non-checking `DoCast`).
        let due = {
            let Some(s) = self.ohgan_state_mut(guid) else {
                return;
            };
            if s.sunder_armor_timer_ms <= diff_ms {
                true
            } else {
                s.sunder_armor_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `do_cast` (non-checking); options mirror
            // `do_cast_spell_if_can` minus the outcome check.
            let _ = self.cast_spell(
                guid,
                MANDOKIR_SPELL_SUNDERARMOR,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            let next = 10_000 + self.rng.urand(0, 4999);
            if let Some(s) = self.ohgan_state_mut(guid) {
                s.sunder_armor_timer_ms = next;
            }
        }
        // Thrash (uses `<=`).
        let due = {
            let Some(s) = self.ohgan_state_mut(guid) else {
                return;
            };
            if s.thrash_timer_ms <= diff_ms {
                true
            } else {
                s.thrash_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let _ = self.cast_spell(
                guid,
                MANDOKIR_SPELL_THRASH,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            let next = self.rng.urand(5000, 9000);
            if let Some(s) = self.ohgan_state_mut(guid) {
                s.thrash_timer_ms = next;
            }
        }
        // Execute below 20% victim health.
        let max = self.unit_value_u32(victim, offsets::UNIT_FIELD_MAXHEALTH);
        let cur = self.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH);
        if max > 0 && cur * 5 <= max {
            let due = {
                let Some(s) = self.ohgan_state_mut(guid) else {
                    return;
                };
                if s.execute_timer_ms <= diff_ms {
                    true
                } else {
                    s.execute_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                let _ = self.cast_spell(
                    guid,
                    MANDOKIR_SPELL_EXECUTE,
                    CastTarget::Unit(victim),
                    CastOptions {
                        triggered: false,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                if let Some(s) = self.ohgan_state_mut(guid) {
                    s.execute_timer_ms = 10_000;
                }
            }
        } else if let Some(s) = self.ohgan_state_mut(guid) {
            s.execute_timer_ms = s.execute_timer_ms.saturating_sub(diff_ms);
        }
    }

    fn chained_spirit_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ChainedSpiritAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::ChainedSpirit(s)) => Some(s),
            _ => None,
        }
    }

    /// `chained_spirit_reset`.
    pub(super) fn chained_spirit_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.chained_spirit_state_mut(guid) {
            s.rez_timer_ms = 0;
        }
    }

    /// `chained_spirit_spell_hit_target` (spirit-send from Mandokir uses
    /// a null spell; the revive landing despawns; routed via
    /// `creature_script_spell_hit_target`).
    pub(super) fn chained_spirit_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: Option<u32>,
    ) {
        match spell_id {
            None => {
                if let Some(s) = self.chained_spirit_state_mut(guid) {
                    s.target_rez_guid = target;
                }
                // `MovePoint(1, target pos, PATHFINDING | WALK)` +
                // `SetHomePosition(target pos, 0.0)`.
                if let Some(pos) = self.object_position(target) {
                    self.creature_move_point(
                        guid,
                        1,
                        pos,
                        crate::motion::MOVE_PATHFINDING | crate::motion::MOVE_WALK_MODE,
                        0.0,
                        0.0,
                    );
                    self.creature_set_home_position(guid, Position::new(pos.x, pos.y, pos.z, 0.0));
                }
            }
            Some(MANDOKIR_SPELL_REVIVE) => {
                self.despawn_creature_now(guid, 0);
            }
            Some(_) => {}
        }
    }

    /// `chained_spirit_movement_inform` (point 1 starts the rez cast).
    pub(super) fn chained_spirit_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `POINT_MOTION_TYPE`; the dispatcher hands only point
        // motion.
        if point_id != 1 {
            return;
        }
        // `GetMap()->GetPlayer(m_uiTargetRezGUID)`
        // (`boss_mandokir.cpp:738`): the kind gate rides `lookup_player`.
        let target = self
            .chained_spirit_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.target_rez_guid);
        if self
            .lookup_player(target)
            .is_some_and(|u| self.unit_is_alive(u))
        {
            if let Some(s) = self.chained_spirit_state_mut(guid) {
                s.rez_timer_ms = 2500;
            }
        }
    }

    /// `chained_spirit_update` (uses `<=`).
    pub(super) fn chained_spirit_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let rez = self
            .chained_spirit_state_mut(guid)
            .map_or(0, |s| s.rez_timer_ms);
        if rez == 0 {
            return;
        }
        if rez <= diff_ms {
            let target = self
                .chained_spirit_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.target_rez_guid);
            // `GetMap()->GetPlayer(m_uiTargetRezGUID)`
            // (`boss_mandokir.cpp:748`): the kind gate rides
            // `lookup_player` (`GetDeathState == CORPSE` +
            // `!IsRessurectRequested` have no `Map` readers).
            if self
                .lookup_player(target)
                .is_some_and(|u| self.unit_is_alive(u))
            {
                let _ = self.cast_spell(
                    guid,
                    MANDOKIR_SPELL_REVIVE,
                    CastTarget::Unit(target),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            } else {
                self.despawn_creature_now(guid, 0);
            }
            if let Some(s) = self.chained_spirit_state_mut(guid) {
                s.rez_timer_ms = 0;
            }
        } else if let Some(s) = self.chained_spirit_state_mut(guid) {
            s.rez_timer_ms -= diff_ms;
        }
    }

    fn marli_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MarliAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Marli(s)) => Some(s),
            _ => None,
        }
    }

    /// `marli_select_next_egg` (nearest READY egg in grid).
    fn marli_select_next_egg(&mut self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let me = self.unit_position(guid).unwrap_or_default();
        let mut eggs: Vec<(ObjectGuid, f32)> = self
            .gameobjects
            .iter()
            .filter(|(_, g)| g.info.id == MARLI_GO_EGG)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .collect();
        eggs.sort_by(|a, b| a.1.total_cmp(&b.1));
        eggs.into_iter()
            .find(|(g, _)| self.go_state(*g) == GO_STATE_READY)
            .map(|(g, _)| g)
    }

    /// `marli_reset`.
    pub(super) fn marli_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.marli_state_mut(guid) {
            s.poison_volley_timer_ms = 15_000;
            s.spawn_spider_timer_ms = 20_000;
            s.aspect_timer_ms = 12_000;
            s.transform_back_timer_ms = 35_000;
            s.drain_life_timer_ms = 30_000;
            s.corrosive_poison_timer_ms = 1000;
            s.webs_timer_ms = 5000;
            s.trash_timer_ms = 5000;
            s.aggrandir_timer_ms = 0;
            s.first_spiders_spawned = false;
            s.phase_two = false;
            s.has_webbed = false;
        }
        if self.instance_get_data(ZG_TYPE_MARLI) != Some(DONE) {
            self.instance_set_data(ZG_TYPE_MARLI, ZG_NOT_STARTED);
        }
        // Eggs back to READY (logs when none are found).
        let eggs: Vec<ObjectGuid> = self
            .gameobjects
            .iter()
            .filter(|(_, g)| g.info.id == MARLI_GO_EGG)
            .filter(|(g, _)| self.go_state(**g) == GO_STATE_ACTIVE)
            .map(|(g, _)| *g)
            .collect();
        for egg in eggs {
            // Implemented (S19c, `boss_marli.cpp:104-107`): the
            // egg READY flip rides one state write (S12 `go_ai`
            // precedent).
            let _ =
                self.object_set_field(egg, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
        }
        // Implemented (S19c, `boss_marli.cpp:116-123`): the
        // temporary-spider wipe sweeps the spawn entry in grid —
        // every live spawn of Marli is her temporary summon, so no
        // `IsTemporarySummon` read is needed — and rides
        // `despawn_creature_now`.
        // Recorded deviation: `ResetStats` (`boss_marli.cpp:126`)
        // has no stats writer; the supported behavior keeps the
        // timers/instance/egg/spider arms above at the spawn stats.
        let me = self.unit_position(guid).unwrap_or_default();
        let spiders: Vec<ObjectGuid> = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == MARLI_NPC_SPAWN_OF_MARLI)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .filter(|(_, d)| {
                *d <= self.config.visibility_distance * self.config.visibility_distance
            })
            .map(|(g, _)| g)
            .collect();
        for spider in spiders {
            self.despawn_creature_now(spider, 0);
        }
    }

    /// `marli_aggro`.
    pub(super) fn marli_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        if self.instance_get_data(ZG_TYPE_MARLI) != Some(IN_PROGRESS) {
            self.instance_set_data(ZG_TYPE_MARLI, IN_PROGRESS);
        }
        let first = self
            .marli_state_mut(guid)
            .is_some_and(|s| s.first_spiders_spawned);
        if !first {
            self.do_script_text(MARLI_SAY_SPIDER_SPAWN, guid, None, -1);
            self.do_cast_spell_if_can(guid, MARLI_SPELL_HATCH, CastTarget::SelfCast);
            for _ in 0..4 {
                if let Some(egg) = self.marli_select_next_egg(guid) {
                    // Implemented (S19c, `boss_marli.cpp` hatch
                    // arms): the egg ACTIVE flip rides one state
                    // write before the spawn below.
                    let _ = self.object_set_field(
                        egg,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                    let pos = self.object_position(egg).unwrap_or_default();
                    self.summon_creature(
                        MARLI_NPC_SPAWN_OF_MARLI,
                        Position::new(pos.x, pos.y, pos.z, 0.0),
                        guid,
                        MARLI_TEMPSUMMON_TIMED_OOC_DESPAWN,
                        15_000,
                    );
                }
            }
            if let Some(s) = self.marli_state_mut(guid) {
                s.first_spiders_spawned = true;
            }
        }
    }

    /// `marli_just_summoned`.
    pub(super) fn marli_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if self.creatures.get(&created).map(|c| c.info.entry) != Some(MARLI_NPC_SPAWN_OF_MARLI) {
            return;
        }
        // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
        if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
            self.attack_start(created, target);
        }
    }

    /// `marli_just_died`.
    pub(super) fn marli_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(MARLI_SAY_DEATH, guid, None, -1);
        self.instance_set_data(ZG_TYPE_MARLI, DONE);
        let _ = self.cast_spell(
            guid,
            MARLI_SPELL_HAKKAR_POWER_DOWN,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `marli_spell_hit_target` (webbed threat wipe; routed via
    /// `creature_script_spell_hit_target`).
    pub(super) fn marli_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != MARLI_SPELL_ENVELOPINGWEBS {
            return;
        }
        // `pCaster->GetTypeId != TYPEID_PLAYER` gate.
        if !target.is_player() {
            return;
        }
        self.modify_threat_percent_of(guid, target, -100);
    }

    /// `marli_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn marli_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let phase_two = self.marli_state_mut(guid).is_some_and(|s| s.phase_two);
        if phase_two {
            // Spider form (`else` ticks the webs timer even while
            // webbed).
            let webs_due = self.marli_state_mut(guid).is_some_and(|s| {
                if !s.has_webbed && s.webs_timer_ms < diff_ms {
                    true
                } else {
                    s.webs_timer_ms = s.webs_timer_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if webs_due {
                self.do_cast_spell_if_can(
                    guid,
                    MARLI_SPELL_ENVELOPINGWEBS,
                    CastTarget::Unit(victim),
                );
                let next = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.webs_timer_ms = next;
                    s.charge_timer_ms = 1000;
                    s.has_webbed = true;
                }
            }
            // `else` ticks the charge timer even while unwebbed
            //.
            let charge_due = self.marli_state_mut(guid).is_some_and(|s| {
                if s.has_webbed && s.charge_timer_ms < diff_ms {
                    true
                } else {
                    s.charge_timer_ms = s.charge_timer_ms.saturating_sub(diff_ms);
                    false
                }
            });
            let has_webbed = self.marli_state_mut(guid).is_some_and(|s| s.has_webbed);
            if has_webbed && charge_due {
                // Charges top aggro (comment: not the webbed player,
                // but no mana-user search is implemented).
                if let Some(target) = self.threat_targets_sorted(guid).first().copied() {
                    self.do_cast_spell_if_can(guid, MARLI_SPELL_CHARGE, CastTarget::Unit(target));
                    self.do_reset_threat(guid);
                    self.attack_start(guid, target);
                    if let Some(s) = self.marli_state_mut(guid) {
                        s.has_webbed = false;
                    }
                }
                let next = self.rng.urand(10_000, 20_000);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.webs_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.marli_state_mut(guid) else {
                    return;
                };
                if s.corrosive_poison_timer_ms < diff_ms {
                    true
                } else {
                    s.corrosive_poison_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_cast_spell_if_can(
                    guid,
                    MARLI_SPELL_CORROSIVE_POISON,
                    CastTarget::Unit(victim),
                );
                let next = self.rng.urand(25_000, 35_000);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.corrosive_poison_timer_ms = next;
                }
            }
        } else {
            // Troll form.
            let due = {
                let Some(s) = self.marli_state_mut(guid) else {
                    return;
                };
                if s.poison_volley_timer_ms < diff_ms {
                    true
                } else {
                    s.poison_volley_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_cast_spell_if_can(guid, MARLI_SPELL_POISONVOLLEY, CastTarget::Unit(victim));
                let next = self.rng.urand(10_000, 20_000);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.poison_volley_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.marli_state_mut(guid) else {
                    return;
                };
                if s.drain_life_timer_ms < diff_ms {
                    true
                } else {
                    s.drain_life_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_cast_spell_if_can(guid, MARLI_SPELL_DRAIN_LIFE, CastTarget::Unit(victim));
                let next = self.rng.urand(20_000, 50_000);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.drain_life_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.marli_state_mut(guid) else {
                    return;
                };
                if s.spawn_spider_timer_ms < diff_ms {
                    true
                } else {
                    s.spawn_spider_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                let count = self.rng.urand(1, 4);
                for _ in 0..count {
                    if let Some(egg) = self.marli_select_next_egg(guid) {
                        // Implemented (S19c, `boss_marli.cpp` spawn
                        // arm): same ACTIVE write as the aggro
                        // hatch above.
                        let _ = self.object_set_field(
                            egg,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_ACTIVE,
                        );
                        let pos = self.object_position(egg).unwrap_or_default();
                        self.summon_creature(
                            MARLI_NPC_SPAWN_OF_MARLI,
                            Position::new(pos.x, pos.y, pos.z, 0.0),
                            guid,
                            MARLI_TEMPSUMMON_TIMED_OOC_DESPAWN,
                            15_000,
                        );
                    }
                }
                let next = self.rng.urand(20_000, 30_000);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.spawn_spider_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.marli_state_mut(guid) else {
                    return;
                };
                if s.aggrandir_timer_ms < diff_ms {
                    true
                } else {
                    s.aggrandir_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                if !self.bot_has_aura(guid, MARLI_SPELL_AGGRANDIR) {
                    self.do_cast_spell_if_can(guid, MARLI_SPELL_AGGRANDIR, CastTarget::SelfCast);
                }
                let next = self.rng.urand(10_000, 20_000);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.aggrandir_timer_ms = next;
                }
            }
        }
        // Form swap every 35s.
        let due = {
            let Some(s) = self.marli_state_mut(guid) else {
                return;
            };
            if s.transform_back_timer_ms < diff_ms {
                true
            } else {
                s.transform_back_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `InterruptNonMeleeSpells(false)` (/329).
            self.interrupt_non_melee_spells(guid, false, 0);
            let phase_two = self.marli_state_mut(guid).is_some_and(|s| s.phase_two);
            if phase_two {
                self.do_cast_spell_if_can(guid, MARLI_SPELL_TRANSFORM_BACK, CastTarget::SelfCast);
                // `set_display_id(m_uiDefaultModel)`: the ctor-time display, which is the native display
                // (the spider form rides the aura; native is untouched).
                // Damage restore (+1%) stays: no
                // base-damage writer on `Map`.
                let model = self.object_get_field(guid, offsets::UNIT_FIELD_NATIVEDISPLAYID);
                let _ = self.unit_set_display_id(guid, model);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.phase_two = false;
                }
            } else {
                self.do_script_text(MARLI_SAY_TRANSFORM, guid, None, -1);
                self.do_cast_spell_if_can(guid, MARLI_SPELL_SPIDER_FORM, CastTarget::SelfCast);
                // Recorded deviation (S19c, `boss_marli.cpp` spider
                // form): the +35% `SetBaseWeaponDamage` bump has no
                // base-damage writer; the supported behavior keeps
                // the form cast + threat reset at base damage.
                self.do_reset_threat(guid);
                if let Some(s) = self.marli_state_mut(guid) {
                    s.phase_two = true;
                }
            }
            if let Some(s) = self.marli_state_mut(guid) {
                s.transform_back_timer_ms = 35_000;
            }
        }
        // Trash on the victim.
        let due = {
            let Some(s) = self.marli_state_mut(guid) else {
                return;
            };
            if s.trash_timer_ms < diff_ms {
                true
            } else {
                s.trash_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.do_cast_spell_if_can(guid, MARLI_SPELL_TRASH, CastTarget::Unit(victim));
            let next = self.rng.urand(10_000, 20_000);
            if let Some(s) = self.marli_state_mut(guid) {
                s.trash_timer_ms = next;
            }
        }
    }

    fn renataki_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RenatakiAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Renataki(s)) => Some(s),
            _ => None,
        }
    }

    /// `renataki_reset` (RNG rolls belong here, herod pattern; the
    /// Ctor sets `Light = false` after `Reset`).
    pub(super) fn renataki_reset(&mut self, guid: ObjectGuid) {
        let invisible = self.rng.urand(28_000, 32_000);
        let suriner = self.rng.urand(9000, 11_000);
        let aggro = self.rng.urand(15_000, 25_000);
        let thousand = self.rng.urand(4000, 8000);
        if let Some(s) = self.renataki_state_mut(guid) {
            s.tick_timer_ms = 1000;
            s.invisible_timer_ms = invisible;
            s.suriner_timer_ms = suriner;
            s.visible_timer_ms = 20_000;
            s.aggro_timer_ms = aggro;
            s.thousand_blades_timer_ms = thousand;
            s.invisible = false;
            s.light = false;
        }
        self.object_set_field(
            guid,
            u32::from(offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY),
            31_818,
        );
        self.object_set_field(
            guid,
            u32::from(offsets::UNIT_VIRTUAL_ITEM_INFO),
            218_171_138,
        );
        self.object_set_field(guid, u32::from(offsets::UNIT_VIRTUAL_ITEM_INFO) + 1, 3);
    }

    /// `renataki_just_died`.
    #[allow(clippy::unused_self)]
    pub(super) fn renataki_just_died(&mut self, _guid: ObjectGuid) {
        // Recorded deviation (S19c, `boss_renataki.cpp:68`):
        // `LeaveVanish` on death restores visibility, but the corpse
        // shows regardless — with no vanish-state helper the
        // supported behavior is an empty death arm.
    }

    /// `renataki_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn renataki_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Red-lightning intro (OOC work before the drive, trainee pattern).
        if !self.renataki_state_mut(guid).is_some_and(|s| s.light) {
            let _ = self.cast_spell(
                guid,
                RENATAKI_SPELL_RED_LIGHTNING,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.renataki_state_mut(guid) {
                s.light = true;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Enrage below 30% (`CF_AURA_NOT_PRESENT` unmodeled: re-cast lands on
        // the per-tick retry).
        if self.creature_health_percent(guid) < 30.0 {
            self.do_cast_spell_if_can(guid, RENATAKI_SPELL_ENRAGE, CastTarget::SelfCast);
        }
        if self.renataki_state_mut(guid).is_some_and(|s| s.invisible) {
            let due = {
                let Some(s) = self.renataki_state_mut(guid) else {
                    return;
                };
                if s.visible_timer_ms < diff_ms {
                    true
                } else {
                    s.visible_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) — (`ASSERT` non-null).
                let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) else {
                    return;
                };
                // Implemented (S19c, `boss_renataki.cpp:89-91`):
                // the `Ambush` opener rides the 24337 cast on the
                // selected target. Recorded deviation: `LeaveVanish`
                // has no vanish-state helper — the flag flip below
                // is the supported behavior.
                let _ = self.do_cast_spell_if_can(
                    guid,
                    RENATAKI_SPELL_AMBUSH,
                    CastTarget::Unit(target),
                );
                if let Some(s) = self.renataki_state_mut(guid) {
                    s.invisible = false;
                    s.visible_timer_ms = 20_000;
                }
            }
            return;
        }
        let due = {
            let Some(s) = self.renataki_state_mut(guid) else {
                return;
            };
            if s.suriner_timer_ms < diff_ms {
                true
            } else {
                s.suriner_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, RENATAKI_SPELL_SURINER_ZONE, CastTarget::SelfCast)
        {
            let next = self.rng.urand(9000, 11_000);
            if let Some(s) = self.renataki_state_mut(guid) {
                s.suriner_timer_ms = next;
            }
        }
        let due = {
            let Some(s) = self.renataki_state_mut(guid) else {
                return;
            };
            if s.invisible_timer_ms < diff_ms {
                true
            } else {
                s.invisible_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Recorded deviation (S19c, `boss_renataki.cpp:112`):
            // `EnterVanish` (visual + untargetability) has no vanish
            // helper; the supported behavior keeps the `invisible`
            // flag machine which drives the ambush arm above.
            let next = self.rng.urand(30_000, 42_000);
            if let Some(s) = self.renataki_state_mut(guid) {
                s.invisible = true;
                s.invisible_timer_ms = next;
            }
        }
        // Aggro juggle (second-random target, -50% victim threat).
        let due = {
            let Some(s) = self.renataki_state_mut(guid) else {
                return;
            };
            if s.aggro_timer_ms < diff_ms {
                true
            } else {
                s.aggro_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // SelectAttackingTarget(RANDOM, 1), default flags (NO_TOTEM) —.
            let target = self.select_attacking_target(guid, 0, 1, 0x100);
            if self.threat_on(guid, victim) > 0.0 {
                self.modify_threat_percent_of(guid, victim, -50);
            }
            if let Some(target) = target {
                self.attack_start(guid, target);
            }
            let next = self.rng.urand(7000, 20_000);
            if let Some(s) = self.renataki_state_mut(guid) {
                s.aggro_timer_ms = next;
            }
        }
        let due = {
            let Some(s) = self.renataki_state_mut(guid) else {
                return;
            };
            if s.thousand_blades_timer_ms < diff_ms {
                true
            } else {
                s.thousand_blades_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            self.do_cast_spell_if_can(
                guid,
                RENATAKI_SPELL_THOUSANDBLADES,
                CastTarget::Unit(victim),
            );
            let next = self.rng.urand(7000, 12_000);
            if let Some(s) = self.renataki_state_mut(guid) {
                s.thousand_blades_timer_ms = next;
            }
        }
        // Recorded deviation (S19c, `boss_renataki.cpp:145`): the
        // `IsAttackReady` swing gate has no swing-timer reader; the
        // supported behavior keeps the 1-in-3 roll with the triggered
        // self-cast, at the same average rate as the gated oracle
        // arm.
        if self.rng.urand(0, 2) == 0 {
            let _ = self.cast_spell(
                guid,
                RENATAKI_SPELL_TRASH,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    fn venoxis_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut VenoxisAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Venoxis(s)) => Some(s),
            _ => None,
        }
    }

    /// `venoxis_reset` (`m_fDefaultSize` from the ctor has no getter;
    /// starts 0.0 until the integrator wires display scale).
    pub(super) fn venoxis_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.venoxis_state_mut(guid) {
            s.holy_fire_timer_ms = 10_000;
            s.holy_wrath_timer_ms = 30_000;
            s.venom_spit_timer_ms = 5500;
            s.renew_timer_ms = 30_500;
            s.poison_cloud_timer_ms = 2000;
            s.dispell_timer_ms = 35_000;
            s.parasitic_timer_ms = 10_000;
            s.trash_timer_ms = 5000;
            s.holy_nova_timer_ms = 7500;
            s.frenzy = false;
            s.phase_two = false;
        }
        // Reset : spawn-scale restore
        // plus `ResetStats` (damage recompute unmodeled; aura wipe
        // below is the portable half).
        self.unit_reset_scale(guid);
        self.remove_all_auras(guid);
        let adds = self
            .venoxis_state_mut(guid)
            .map(|s| std::mem::take(&mut s.adds_guids))
            .unwrap_or_default();
        for g in adds {
            if self.creatures.contains_key(&g) {
                self.despawn_creature_now(g, 0);
            }
        }
    }

    /// `venoxis_aggro`.
    pub(super) fn venoxis_aggro(&mut self, _guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(ZG_TYPE_VENOXIS, IN_PROGRESS);
    }

    /// `venoxis_enter_evade` (pre-base ONLY: despawn the cobras;
    /// the dispatcher runs base evade + `venoxis_reset` after).
    pub(super) fn venoxis_enter_evade(&mut self, guid: ObjectGuid) {
        let me = self.unit_position(guid).unwrap_or_default();
        let cobras: Vec<ObjectGuid> = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == VENOXIS_NPC_RAZZASHI_COBRA)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .filter(|(_, d)| *d <= 300.0 * 300.0)
            .map(|(g, _)| g)
            .collect();
        // Uses `DEFAULT_VISIBILITY_INSTANCE` radius; 300yd approximates
        // the grid window.
        for cobra in cobras {
            self.despawn_creature_now(cobra, 0);
        }
    }

    /// `venoxis_just_reached_home` (routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn venoxis_just_reached_home(&mut self, guid: ObjectGuid) {
        // Dead-cobra `Respawn` sweep : same 300yd grid
        // window as the despawn sweep above.
        let me = self.unit_position(guid).unwrap_or_default();
        for cobra in self.creatures_with_entry_in_radius(VENOXIS_NPC_RAZZASHI_COBRA, me, 300.0) {
            if !self.unit_is_alive(cobra) {
                self.respawn_creature(cobra);
            }
        }
        self.instance_set_data(ZG_TYPE_VENOXIS, ZG_NOT_STARTED);
    }

    /// `venoxis_just_died`.
    pub(super) fn venoxis_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(VENOXIS_SAY_DEATH, guid, None, -1);
        let _ = self.cast_spell(
            guid,
            VENOXIS_SPELL_POISON_CLOUD,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        // Death : spawn-scale restore.
        self.unit_reset_scale(guid);
        self.instance_set_data(ZG_TYPE_VENOXIS, DONE);
        let _ = self.cast_spell(
            guid,
            VENOXIS_SPELL_HAKKAR_POWER_DOWN,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `venoxis_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn venoxis_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if self.bot_casting_spell(guid).is_some() {
            return;
        }
        // Exploit guard : z outside [27, 43] evades.
        let z = self.unit_position(guid).map_or(35.0, |p| p.z);
        if z > 43.0 || z < 27.0 {
            self.enter_evade_mode(guid);
            return;
        }
        if !self.venoxis_state_mut(guid).is_some_and(|s| s.phase_two)
            && self.creature_health_percent(guid) < 50.0
        {
            self.do_script_text(VENOXIS_SAY_TRANSFORM, guid, None, -1);
            // `InterruptNonMeleeSpells(false)`.
            self.interrupt_non_melee_spells(guid, false, 0);
            let _ = self.cast_spell(
                guid,
                VENOXIS_SPELL_SNAKE_FORM,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            // Snake form : spawn scale x2.
            let scale = self.creatures.get(&guid).map_or(1.0, |c| c.spawn_scale);
            let _ = self.object_set_float_value(
                guid,
                u32::from(offsets::OBJECT_FIELD_SCALE_X),
                scale * 2.0,
            );
            self.do_reset_threat(guid);
            if let Some(s) = self.venoxis_state_mut(guid) {
                s.phase_two = true;
            }
        }
        let phase_two = self.venoxis_state_mut(guid).is_some_and(|s| s.phase_two);
        if phase_two {
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.poison_cloud_timer_ms < diff_ms {
                    true
                } else {
                    s.poison_cloud_timer_ms -= diff_ms;
                    false
                }
            };
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    VENOXIS_SPELL_POISON_CLOUD,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(7000, 10_000);
                if let Some(s) = self.venoxis_state_mut(guid) {
                    s.poison_cloud_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.trash_timer_ms < diff_ms {
                    true
                } else {
                    s.trash_timer_ms -= diff_ms;
                    false
                }
            };
            if due && self.do_cast_spell_if_can(guid, VENOXIS_SPELL_TRASH, CastTarget::Unit(victim))
            {
                let next = self.rng.urand(10_000, 20_000);
                if let Some(s) = self.venoxis_state_mut(guid) {
                    s.trash_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.venom_spit_timer_ms < diff_ms {
                    true
                } else {
                    s.venom_spit_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                    if self.do_cast_spell_if_can(
                        guid,
                        VENOXIS_SPELL_VENOMSPIT,
                        CastTarget::Unit(target),
                    ) {
                        let next = self.rng.urand(15_000, 20_000);
                        if let Some(s) = self.venoxis_state_mut(guid) {
                            s.venom_spit_timer_ms = next;
                        }
                    }
                }
            }
            // Parasitic (`else` retries in 1s when targetless).
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.parasitic_timer_ms < diff_ms {
                    true
                } else {
                    s.parasitic_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // SelectAttackingTarget(RANDOM, 0), default flags (NO_TOTEM) —.
                if let Some(target) = self.select_attacking_target(guid, 0, 0, 0x100) {
                    if self.do_cast_spell_if_can(
                        guid,
                        VENOXIS_SPELL_PARASITIC,
                        CastTarget::Unit(target),
                    ) {
                        // `summon_creature_and_attack(14884, pTarget)`.
                        let summoned = self.summon_creature(
                            VENOXIS_NPC_PARASITIC_SERPENT,
                            self.unit_position(target).unwrap_or_default(),
                            guid,
                            VENOXIS_TEMPSUMMON_CORPSE_TIMED_DESPAWN,
                            0,
                        );
                        if let (Some(summoned), Some(s)) = (summoned, self.venoxis_state_mut(guid))
                        {
                            s.adds_guids.push(summoned);
                            self.attack_start(summoned, target);
                        }
                        if let Some(s) = self.venoxis_state_mut(guid) {
                            s.parasitic_timer_ms = 10_000;
                        }
                    }
                } else if let Some(s) = self.venoxis_state_mut(guid) {
                    s.parasitic_timer_ms = 1000;
                }
            }
        } else {
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.holy_nova_timer_ms < diff_ms {
                    true
                } else {
                    s.holy_nova_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_cast_spell_if_can(guid, VENOXIS_SPELL_HOLY_NOVA, CastTarget::SelfCast);
                let next = self.rng.urand(14_000, 16_000);
                if let Some(s) = self.venoxis_state_mut(guid) {
                    s.holy_nova_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.dispell_timer_ms < diff_ms {
                    true
                } else {
                    s.dispell_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_cast_spell_if_can(guid, VENOXIS_SPELL_DISPELL, CastTarget::SelfCast);
                let next = self.rng.urand(16_000, 18_000);
                if let Some(s) = self.venoxis_state_mut(guid) {
                    s.dispell_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.holy_fire_timer_ms < diff_ms {
                    true
                } else {
                    s.holy_fire_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_cast_spell_if_can(guid, VENOXIS_SPELL_HOLY_FIRE, CastTarget::Unit(victim));
                let next = self.rng.urand(8000, 12_000);
                if let Some(s) = self.venoxis_state_mut(guid) {
                    s.holy_fire_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.renew_timer_ms < diff_ms {
                    true
                } else {
                    s.renew_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_cast_spell_if_can(guid, VENOXIS_SPELL_RENEW, CastTarget::SelfCast);
                let next = self.rng.urand(20_000, 22_000);
                if let Some(s) = self.venoxis_state_mut(guid) {
                    s.renew_timer_ms = next;
                }
            }
            let due = {
                let Some(s) = self.venoxis_state_mut(guid) else {
                    return;
                };
                if s.holy_wrath_timer_ms < diff_ms {
                    true
                } else {
                    s.holy_wrath_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                self.do_cast_spell_if_can(guid, VENOXIS_SPELL_HOLY_WRATH, CastTarget::Unit(victim));
                let next = self.rng.urand(15_000, 25_000);
                if let Some(s) = self.venoxis_state_mut(guid) {
                    s.holy_wrath_timer_ms = next;
                }
            }
        }
        if !self
            .venoxis_state_mut(guid)
            .is_some_and(|s| s.frenzy)
            && self.creature_health_percent(guid) < 20.0
            // `CF_AURA_NOT_PRESENT` unmodeled: re-cast lands on the per-tick
            // retry.
            && self.do_cast_spell_if_can(guid, VENOXIS_SPELL_FRENZY, CastTarget::SelfCast)
        {
            if let Some(s) = self.venoxis_state_mut(guid) {
                s.frenzy = true;
            }
        }
    }

    fn axe_thrower_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GurubashiAxeThrowerAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::GurubashiAxeThrower(s)) => Some(s),
            _ => None,
        }
    }

    /// `axe_thrower_reset`.
    pub(super) fn axe_thrower_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.axe_thrower_state_mut(guid) {
            s.axe_flurry_timer_ms = 10_000;
            s.throw_timer_ms = 5000;
            s.enrage = false;
        }
    }

    /// `axe_thrower_aggro`.
    pub(super) fn axe_thrower_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `axe_thrower_update`.
    pub(super) fn axe_thrower_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.axe_thrower_state_mut(guid) else {
                return;
            };
            if s.axe_flurry_timer_ms < diff_ms {
                true
            } else {
                s.axe_flurry_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Implemented (S19c, `zulgurub_trash.cpp:42-43`): the
            // disarmed gate rides the `UNIT_FIELD_FLAGS` word
            // (bit confirmed at `UnitDefines.h:562`).
            let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
            let disarmed = flags & AXETHROWER_UNIT_FLAG_DISARMED != 0;
            if !disarmed
                && self.do_cast_spell_if_can(
                    guid,
                    AXETHROWER_SPELL_AXE_FLURRY,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(14_000, 19_000);
                if let Some(s) = self.axe_thrower_state_mut(guid) {
                    s.axe_flurry_timer_ms = next;
                }
            }
        }
        let due = {
            let Some(s) = self.axe_thrower_state_mut(guid) else {
                return;
            };
            if s.throw_timer_ms < diff_ms {
                true
            } else {
                s.throw_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, AXETHROWER_SPELL_THROW, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(4000, 7000);
            if let Some(s) = self.axe_thrower_state_mut(guid) {
                s.throw_timer_ms = next;
            }
        }
        if !self.axe_thrower_state_mut(guid).is_some_and(|s| s.enrage)
            && self.creature_health_percent(guid) < 50.0
        {
            let _ = self.cast_spell(
                guid,
                AXETHROWER_SPELL_FRENZY,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.axe_thrower_state_mut(guid) {
                s.enrage = true;
            }
        }
    }

    fn berserker_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GurubashiBerserkerAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::GurubashiBerserker(s)) => Some(s),
            _ => None,
        }
    }

    /// `berserker_reset`.
    pub(super) fn berserker_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.berserker_state_mut(guid) {
            s.knockback_timer_ms = 10_000;
            s.thunderclap_timer_ms = 5000;
            s.fear_timer_ms = 15_000;
            s.enrage = false;
        }
    }

    /// `berserker_aggro`.
    pub(super) fn berserker_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `berserker_update`.
    pub(super) fn berserker_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.berserker_state_mut(guid) else {
                return;
            };
            if s.knockback_timer_ms < diff_ms {
                true
            } else {
                s.knockback_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(guid, BERSERKER_SPELL_KNOCKBACK, CastTarget::Unit(victim))
        {
            self.do_reset_threat(guid);
            if let Some(s) = self.berserker_state_mut(guid) {
                s.knockback_timer_ms = 10_000;
            }
        }
        let due = {
            let Some(s) = self.berserker_state_mut(guid) else {
                return;
            };
            if s.thunderclap_timer_ms < diff_ms {
                true
            } else {
                s.thunderclap_timer_ms -= diff_ms;
                false
            }
        };
        if due
            && self.do_cast_spell_if_can(
                guid,
                BERSERKER_SPELL_THUNDERCLAP,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(14_000, 16_000);
            if let Some(s) = self.berserker_state_mut(guid) {
                s.thunderclap_timer_ms = next;
            }
        }
        let due = {
            let Some(s) = self.berserker_state_mut(guid) else {
                return;
            };
            if s.fear_timer_ms < diff_ms {
                true
            } else {
                s.fear_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.do_cast_spell_if_can(guid, BERSERKER_SPELL_FEAR, CastTarget::Unit(victim)) {
            self.do_reset_threat(guid);
            let next = self.rng.urand(25_000, 30_000);
            if let Some(s) = self.berserker_state_mut(guid) {
                s.fear_timer_ms = next;
            }
        }
        if !self.berserker_state_mut(guid).is_some_and(|s| s.enrage)
            && self.creature_health_percent(guid) < 50.0
        {
            let _ = self.cast_spell(
                guid,
                BERSERKER_SPELL_ENRAGE,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.berserker_state_mut(guid) {
                s.enrage = true;
            }
        }
    }

    fn hakkari_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HakkariDoctorAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::HakkariDoctor(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_hakkari_doctor::Reset`.
    pub(super) fn hakkari_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.hakkari_state_mut(guid) {
            s.malefice_timer_ms = 5000;
            s.crapauds_timer_ms = 15_000;
            s.crapauds_liberation_timer_ms = 15_000;
            s.ombre_timer_ms = 4000;
        }
    }

    /// `npc_hakkari_doctor::JustDied` (`zulgurub_trash.cpp:242`:
    /// `SummonCreatureAndAttack` on the killer; the current victim
    /// stands in only when the killer is unknown).
    pub(super) fn hakkari_just_died(&mut self, guid: ObjectGuid, killer: Option<ObjectGuid>) {
        let Some(target) = killer.or_else(|| self.unit_victim(guid)) else {
            return;
        };
        let summoned = self.summon_creature(
            HAKKARI_NPC_ESPRIT_VAUDOU,
            self.unit_position(target).unwrap_or_default(),
            guid,
            HAKKARI_TEMPSUMMON_CORPSE_TIMED_DESPAWN,
            0,
        );
        if let Some(summoned) = summoned {
            self.attack_start(summoned, target);
        }
    }

    /// `npc_hakkari_doctor::UpdateAI`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn hakkari_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.hakkari_state_mut(guid) else {
                return;
            };
            if s.malefice_timer_ms < diff_ms {
                true
            } else {
                s.malefice_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Malefice target (`zulgurub_trash.cpp:195`): farthest
            // threat entry in 10..20.
            if let Some(target) = self.farthest_victim_in_range(guid, 10.0, 20.0) {
                self.do_cast_spell_if_can(guid, HAKKARI_SPELL_MALEFICE, CastTarget::Unit(target));
                let next = self.rng.urand(20_000, 40_000);
                if let Some(s) = self.hakkari_state_mut(guid) {
                    s.malefice_timer_ms = next;
                }
            }
        }
        let due = {
            let Some(s) = self.hakkari_state_mut(guid) else {
                return;
            };
            if s.crapauds_timer_ms < diff_ms {
                true
            } else {
                s.crapauds_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Crapauds target (`zulgurub_trash.cpp:206`): farthest
            // threat entry in 10..20.
            if let Some(target) = self.farthest_victim_in_range(guid, 10.0, 20.0) {
                for _ in 0..4 {
                    // `summon_creature_and_attack(15010, pTarget)` (kind +
                    // duration default to `TEMPSUMMON_CORPSE_TIMED_DESPAWN`/0;
                    // Default unconfirmed).
                    let summoned = self.summon_creature(
                        HAKKARI_NPC_CRAPAUD,
                        self.unit_position(target).unwrap_or_default(),
                        guid,
                        HAKKARI_TEMPSUMMON_CORPSE_TIMED_DESPAWN,
                        0,
                    );
                    if let Some(summoned) = summoned {
                        self.attack_start(summoned, target);
                    }
                }
                let next = self.rng.urand(10, 40) * 1000;
                if let Some(s) = self.hakkari_state_mut(guid) {
                    s.crapauds_timer_ms = next;
                }
            }
        }
        let due = {
            let Some(s) = self.hakkari_state_mut(guid) else {
                return;
            };
            if s.crapauds_liberation_timer_ms < diff_ms {
                true
            } else {
                s.crapauds_liberation_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `FindNearestCreature(15010, 40.0f)`
            // (`zulgurub_trash.cpp:218`) via the S6 nearest-by-entry
            // helper (3D `GetDistance` shape; no alive gate, as in the
            // oracle).
            let me = self.unit_position(guid).unwrap_or_default();
            let toad = self.nearest_creature_by_entry(HAKKARI_NPC_CRAPAUD, me, 40.0);
            if let Some(toad) = toad {
                let _ = self.cast_spell(
                    toad,
                    HAKKARI_SPELL_CRAPAUD_LIBERATION,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                self.despawn_creature_now(toad, 0);
            }
            if let Some(s) = self.hakkari_state_mut(guid) {
                s.crapauds_liberation_timer_ms = 1000;
            }
        }
        let due = {
            let Some(s) = self.hakkari_state_mut(guid) else {
                return;
            };
            if s.ombre_timer_ms < diff_ms {
                true
            } else {
                s.ombre_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // Ombre target (`zulgurub_trash.cpp:230`): farthest threat
            // entry in 10..20.
            if let Some(target) = self.farthest_victim_in_range(guid, 10.0, 20.0) {
                // `cast_spell(pTarget, 17289, true)` (triggered).
                let _ = self.cast_spell(
                    guid,
                    HAKKARI_SPELL_OMBRE,
                    CastTarget::Unit(target),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                let next = self.rng.urand(5000, 20_000);
                if let Some(s) = self.hakkari_state_mut(guid) {
                    s.ombre_timer_ms = next;
                }
            }
        }
    }

    /// `npc_esprit_vaudou::Reset` (stateless; the ctor flag write repeats here).
    pub(super) fn vaudou_reset(&mut self, guid: ObjectGuid) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | VAUDOU_UNIT_FLAG_SPAWNING | VAUDOU_UNIT_FLAG_NOT_SELECTABLE,
        );
    }

    /// `npc_esprit_vaudou::UpdateAI` (victim-touch detonation; no hostile
    /// head).
    pub(super) fn vaudou_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        let Some(victim) = self.unit_victim(guid) else {
            return;
        };
        let close = self
            .unit_position(guid)
            .zip(self.unit_position(victim))
            .is_some_and(|(a, b)| {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                let dz = a.z - b.z;
                dx * dx + dy * dy + dz * dz < 5.0 * 5.0
            });
        if close {
            let _ = self.cast_spell(
                victim,
                VAUDOU_SPELL_EXPLOSION,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            self.despawn_creature_now(guid, 0);
        }
    }

    fn fils_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FilsHakkarAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::FilsHakkar(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_fils_hakkar::Reset`.
    pub(super) fn fils_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.fils_state_mut(guid) {
            s.knockdown_timer_ms = 10_000;
            s.trash_timer_ms = 5000;
        }
    }

    /// `npc_fils_hakkar::JustDied`.
    pub(super) fn fils_just_died(&mut self, guid: ObjectGuid) {
        let _ = self.cast_spell(
            guid,
            FILS_SPELL_DEATH,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `npc_fils_hakkar::UpdateAI`.
    pub(super) fn fils_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.fils_state_mut(guid) else {
                return;
            };
            if s.trash_timer_ms < diff_ms {
                true
            } else {
                s.trash_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `cast_spell(m_creature, 3391, true)` (triggered self cast).
            let _ = self.cast_spell(
                guid,
                FILS_SPELL_TRASH,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            let next = self.rng.urand(20_000, 40_000);
            if let Some(s) = self.fils_state_mut(guid) {
                s.trash_timer_ms = next;
            }
        }
        let due = {
            let Some(s) = self.fils_state_mut(guid) else {
                return;
            };
            if s.knockdown_timer_ms < diff_ms {
                true
            } else {
                s.knockdown_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            let _ = self.cast_spell(
                guid,
                FILS_SPELL_KNOCKDOWN,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            let next = self.rng.urand(5000, 10_000);
            if let Some(s) = self.fils_state_mut(guid) {
                s.knockdown_timer_ms = next;
            }
        }
    }

    fn voodoo_pile_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut JinxedVoodooPileAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::JinxedVoodooPile(s)) => Some(s),
            _ => None,
        }
    }

    /// `voodoo_pile_reset`.
    pub(super) fn voodoo_pile_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.voodoo_pile_state_mut(guid) {
            s.casted_mind_control = false;
        }
    }

    /// `voodoo_pile_update` (charm-gated; no hostile head).
    pub(super) fn voodoo_pile_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        // Recorded deviation (S19c, `zulgurub_trash.cpp:336`): the
        // `GetCharmGuid` gate has no charm reader — the supported
        // behavior treats the pile as uncharmed (mind-control
        // sources for this NPC are unmodeled), so the arms below
        // always run.
        let mind_controlled = self
            .voodoo_pile_state_mut(guid)
            .is_some_and(|s| s.casted_mind_control);
        if mind_controlled {
            self.kill_unit(guid, None);
            return;
        }
        // Implemented (S19c, `zulgurub_trash.cpp:344-350`): the
        // nearest-player-in-5 + `SPELL_CAST_OK` gate + zone-combat
        // rides `unit_position` over `players`, `do_cast_spell_if_can`
        // (bool), and `set_in_combat_with_zone`.
        let me = self.unit_position(guid).unwrap_or_default();
        let mut near: Vec<(f32, ObjectGuid)> = self
            .players
            .keys()
            .copied()
            .filter(|p| self.unit_is_alive(*p))
            .filter_map(|p| {
                self.unit_position(p).map(|pos| {
                    let dx = pos.x - me.x;
                    let dy = pos.y - me.y;
                    (dx * dx + dy * dy, p)
                })
            })
            .filter(|(d, _)| *d <= 5.0 * 5.0)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, player)) = near.into_iter().next() {
            if self.do_cast_spell_if_can(
                guid,
                VOODOO_PILE_SPELL_WILL_OF_HAKKAR,
                CastTarget::Unit(player),
            ) {
                if let Some(s) = self.voodoo_pile_state_mut(guid) {
                    s.casted_mind_control = true;
                }
                self.set_in_combat_with_zone(guid);
            }
        }
    }

    /// `vilebranche_update` (stateless; `reset`/`JustDied` are
    /// empty, so no reset/just-died hooks are emitted).
    pub(super) fn vilebranche_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }
}
