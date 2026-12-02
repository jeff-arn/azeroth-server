//! Ruins of Ahn'Qiraj creature scripts.
//!
//! Lane `cai_aq_ruins`: per-script consts + state (19 `*Ai` structs) and the
//! `Map` bodies for the AQ20 creature scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*` arms)
//! stays in the parent `content` module and routes here.
//!
//! Fork: `vmangos/src/scripts/kalimdor/silithus/ruins_of_ahnqiraj/`
//! (`boss_ayamiss.cpp`, `boss_buru.cpp`, `boss_kurinnaxx.cpp`,
//! `boss_moam.cpp`, `boss_ossirian.cpp`, `ruins_of_ahnqiraj.cpp`; per-script
//! files cited in the moved census header below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_aq_ruins (consts + state) =====
// Mechanical transcription of VMaNGOS Ruins of Ahn'Qiraj CreatureAI scripts
// (ScriptedAI classes registered via GetAI) for the vmangos-rs migration
// (Tier 3). Senior reviewer integrates and verifies; fragments mirror the
// `boss_herod` / `mob_scarlet_trainee` shapes in
// `vmangos-rs/crates/mangos-map/src/content.rs` and `ai.rs`.
//
// Per-script census { script_name, suggested variant, state struct, hooks }:
// - boss_ayamiss -> Ayamiss, AyamissAi,
//   reset/aggro/just_died/spell_hit_target/just_summoned/update
//   (boss_ayamiss.cpp 60-300)
// - mob_zara_larva -> ZaraLarva, ZaraLarvaAi, reset/update (302-364)
// - boss_buru -> Buru, BuruAi, reset/aggro(EnterCombat)/just_died/
//   attack_start/update (boss_buru.cpp 54-312)
// - mob_buru_egg -> BuruEgg, STATELESS, damage_taken/just_died/update
//   (315-353; Reset/UpdateAI empty in the fork)
// - boss_kurinnaxx -> Kurinnaxx, KurinnaxxAi,
//   reset/just_respawned/aggro/just_died/update (boss_kurinnaxx.cpp 42-163)
// - boss_moam -> Moam, MoamAi, reset/aggro/just_died/just_summoned/update
//   (boss_moam.cpp 43-204)
// - boss_ossirian -> Ossirian, OssirianAi,
//   reset/spell_hit_target/spell_hit/aggro/just_died/killed_unit/update
//   (boss_ossirian.cpp 61-279)
// - generic_random_move -> GenericRandomMove, GenericRandomMoveAi,
//   reset/update (283-329; AddSC registration commented out in the fork,
//   still transcribed)
// - npc_sandstalker -> Sandstalker, SandstalkerAi,
//   reset/aggro/just_died/just_reached_home/update (npc_sandstalker.cpp)
// - mob_anubisath_guardian -> AnubisathGuardian, AnubisathGuardianAi,
//   reset/aggro/just_died/just_summoned/summoned_creature_despawn/
//   damage_taken/update (ruins_of_ahnqiraj.cpp 54-181)
// - mob_tornado_ossirian -> OssirianTornado, STATELESS,
//   reset/aggro/update (183-207)
// - mob_flesh_hunter -> FleshHunter, FleshHunterAi,
//   reset/aggro/killed_unit/update (222-353)
// - mob_obsidian_destroyer -> ObsidianDestroyer, ObsidianDestroyerAi,
//   reset/aggro/just_died/update (362-412)
// - mob_hive_zara_soldier -> HiveZaraSoldier, HiveZaraSoldierAi,
//   reset/aggro/update (421-464)
// - mob_silicate_feeder -> SilicateFeeder, SilicateFeederAi,
//   reset/just_died/update (472-501)
// - mob_qiraji_swarmguard -> QirajiSwarmguard, QirajiSwarmguardAi,
//   reset/aggro/update (509-537)
// - mob_qiraji_gladiator -> QirajiGladiator, QirajiGladiatorAi,
//   reset/aggro/just_died/update (548-612)
// - mob_hive_zara_stinger -> HiveZaraStinger, HiveZaraStingerAi,
//   reset/update (620-667)
// - boss_tuubid -> Tuubid, TuubidAi, reset/update (678-745)
// - mob_qiraji_warrior -> QirajiWarrior, QirajiWarriorAi,
//   reset/aggro/damage_taken/update (755-852)
// - mob_swarmguard_needler -> SwarmguardNeedler, SwarmguardNeedlerAi,
//   reset/aggro/update (859-931)
// Other kinds in the assigned files (not transcribed): `ossirian_crystal`
// (GameObjectAI, boss_ossirian.cpp 331-371), `spell_aq20_drain_mana` +
// `spell_rajaxx_thundercrash` (SpellScript, ruins_of_ahnqiraj.cpp 962-999),
// `instance_ruins_of_ahnqiraj` (instance; already ported).
//
// Reused from content.rs (NOT redefined): IN_PROGRESS, DONE,
// AQ20_NOT_STARTED, AQ20_FAIL, AQ20_TYPE_KURINNAXX/GENERAL_ANDOROV/RAJAXX/
// BURU/MOAM/AYAMISS/OSSIRIAN/QIRAJI_GLADIATOR, AQ20_DATA_BURU,
// AQ20_NPC_CAPTAIN_TUUBID (warrior/needler Tuubid scan),
// AQ20_RESPAWN_FOUR_DAYS (345600; cited in summon-gameobject NEEDS notes).

// ---- boss_ayamiss.cpp ----
const AYAMISS_SPELL_STINGERSPRAY: u32 = 25_749;
const AYAMISS_SPELL_POISONSTINGER: u32 = 25_748;
const AYAMISS_SPELL_PARALYZE: u32 = 25_725;
const AYAMISS_SPELL_TRASH: u32 = 3391;
const AYAMISS_SPELL_FRENZY: u32 = 8269;
const AYAMISS_SPELL_LASH: u32 = 25_852;
const AYAMISS_EMOTE_FRENZY: i32 = 10_645;
const AYAMISS_NPC_LARVA: u32 = 15_555;
const AYAMISS_NPC_HORNET: u32 = 15_934;
const AYAMISS_NPC_SWARMER: u32 = 15_546;
const AYAMISS_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
const AYAMISS_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;
const AYAMISS_LARVA_SPAWN: [[f32; 3]; 2] = [
    [-9_700.2, 1_567.98, 23.901_4],
    [-9_659.25, 1_530.87, 22.336_9],
];
const AYAMISS_SWARMER_SPAWN: [f32; 3] = [-9_650.0, 1_577.0, 47.0];
const AYAMISS_LARVA_MOVE: [[f32; 3]; 4] = [
    [-9_696.98, 1_537.28, 21.444_1],
    [-9_703.67, 1_530.6, 21.444_4],
    [-9_711.22, 1_523.76, 27.463_7],
    [-9_715.25, 1_519.57, 27.468_2],
];

// ---- mob_zara_larva (boss_ayamiss.cpp) ----
const ZARA_LARVA_SPELL_PARALYZE: u32 = 25_725;
const ZARA_LARVA_SPELL_FEED: u32 = 25_721;
const ZARA_LARVA_THREAT_LOCK: f32 = 5_000_000_000.0;

// ---- boss_buru.cpp ----
const BURU_EMOTE_TARGET: i32 = 11_074;
const BURU_SPELL_CREEPING_PLAGUE: u32 = 20_512;
const BURU_SPELL_DISMEMBER: u32 = 96;
const BURU_SPELL_GAIN_SPEED: u32 = 1834;
const BURU_SPELL_FULL_SPEED: u32 = 1557;
const BURU_SPELL_THORNS: u32 = 25_640;
const BURU_SPELL_TRANSFORM: u32 = 24_721;
const BURU_NPC_EGG: u32 = 15_514;
const BURU_NPC_HATCHLING: u32 = 15_521;
const BURU_EGG_RESPAWN_MS: u32 = 120_000;
const BURU_TEMPSUMMON_DEFAULT_DEAD_DESPAWN: u32 = 7;
const BURU_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;
const BURU_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
const BURU_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const BURU_EGG_SPAWN: [[f32; 3]; 6] = [
    [-9_312.73, 1_281.51, -63.56],
    [-9_300.03, 1_304.52, -63.25],
    [-9_263.38, 1_293.48, -63.84],
    [-9_245.11, 1_280.3, -63.33],
    [-9_234.96, 1_244.95, -63.05],
    [-9_267.78, 1_249.26, -63.58],
];
const BURU_ADD_SPAWN: [[f32; 3]; 3] = [
    [-9_312.0, 1_281.0, -62.0],
    [-9_268.0, 1_249.0, -62.0],
    [-9_263.0, 1_292.0, -63.0],
];

// ---- mob_buru_egg (boss_buru.cpp) ----
const BURU_EGG_SPELL_EXPLODE: u32 = 19_593;
const BURU_EGG_NPC_HATCHLING: u32 = 15_521;
const BURU_EGG_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;

// ---- boss_kurinnaxx.cpp ----
const KURINNAXX_EMOTE_FRENZY: i32 = 10_645;
const KURINNAXX_SPELL_MORTALWOUND: u32 = 25_646;
const KURINNAXX_SPELL_ENRAGE: u32 = 26_527;
const KURINNAXX_SPELL_WIDE_SLASH: u32 = 25_814;
const KURINNAXX_SPELL_TRASH: u32 = 3391;
/// `GO_TRAP` (`boss_kurinnaxx.cpp:31`): sand-trap summon (cpp 134).
const KURINNAXX_GO_TRAP: u32 = 180_647;

// ---- boss_moam.cpp ----
const MOAM_EMOTE_AGGRO: i32 = -1_509_000;
const MOAM_EMOTE_MANA_FULL: i32 = -1_509_001;
const MOAM_EMOTE_DRAIN: i32 = -1_509_028;
const MOAM_SPELL_TRAMPLE: u32 = 15_550;
const MOAM_SPELL_ARCANEERUPTION: u32 = 25_672;
const MOAM_SPELL_SUMMON_MANA_FIEND: u32 = 25_681;
const MOAM_SPELL_ENERGIZE: u32 = 25_685;
const MOAM_SPELL_DRAINMANA: u32 = 25_676;
const MOAM_NPC_MANA_FIEND: u32 = 15_527;
const MOAM_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;

// ---- boss_ossirian.cpp ----
const OSSIRIAN_SAY_AGGRO: i32 = 11_449;
const OSSIRIAN_SAY_SLAY: i32 = 11_450;
const OSSIRIAN_SAY_DEATH: i32 = 11_451;
const OSSIRIAN_SPELL_CURSE_OF_TONGUES: u32 = 25_195;
const OSSIRIAN_SPELL_STRENGTH: u32 = 25_176;
const OSSIRIAN_NPC_TORNADO: u32 = 15_428;
const OSSIRIAN_SPELL_ENVELOPING_WINDS: u32 = 25_189;
const OSSIRIAN_SPELL_SANDSTORM: u32 = 25_160;
const OSSIRIAN_SPELL_WAR_STOMP: u32 = 25_188;
const OSSIRIAN_SPELL_WEAKNESS: [u32; 5] = [25_177, 25_178, 25_180, 25_183, 25_181];
const OSSIRIAN_TORNADO_SPAWN: [[f32; 3]; 2] =
    [[-9_444.0, 1_857.0, 85.55], [-9_352.0, 2_012.0, 85.55]];
const OSSIRIAN_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
const OSSIRIAN_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;

// ---- generic_random_move (boss_ossirian.cpp) ----
const GENERIC_RANDOM_MOVE_VISIBILITY_RANGE: f32 = 533.333_3;

// ---- npc_sandstalker.cpp ----

// ---- ruins_of_ahnqiraj.cpp: mob_anubisath_guardian ----
const ANUBISATH_SPELL_METEOR: u32 = 24_340;
const ANUBISATH_SPELL_PLAGUE: u32 = 22_997;
const ANUBISATH_SPELL_SHADOW_STORM: u32 = 26_546;
const ANUBISATH_SPELL_THUNDER_CLAP: u32 = 26_554;
const ANUBISATH_SPELL_REFLECT_ARFR: u32 = 13_022;
const ANUBISATH_SPELL_REFLECT_FSSH: u32 = 19_595;
const ANUBISATH_SPELL_ENRAGE: u32 = 8269;
const ANUBISATH_SPELL_EXPLODE: u32 = 25_699;
const ANUBISATH_SPELL_INIT_EXPLODE: u32 = 25_698;
const ANUBISATH_EMOTE_FRENZY: i32 = 10_677;
const ANUBISATH_NPC_WARRIOR: u32 = 15_537;
const ANUBISATH_NPC_SWARM: u32 = 15_538;
const ANUBISATH_SPELL_SUMMON_VISUAL: u32 = 25_681;
const ANUBISATH_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;

// ---- mob_tornado_ossirian (ruins_of_ahnqiraj.cpp) ----
const TORNADO_SPELL_SANDSTORM: u32 = 25_160;
const TORNADO_SPELL_AURA: u32 = 10_092;

// ---- mob_flesh_hunter (ruins_of_ahnqiraj.cpp) ----
const FLESH_HUNTER_SPELL_TRASH: u32 = 3391;
const FLESH_HUNTER_SPELL_CONSUME: u32 = 25_371;
const FLESH_HUNTER_SPELL_CONSUME_HEAL: u32 = 25_378;
const FLESH_HUNTER_SPELL_POISON_BOLT: u32 = 25_424;
const FLESH_HUNTER_SPELL_CONSUME_DMG: u32 = 25_373;
const FLESH_HUNTER_SPELL_SPLIT: u32 = 25_383;

// ---- ObsidianDestroyer (ruins_of_ahnqiraj.cpp) ----
const OBSIDIAN_SPELL_PURGE: u32 = 25_756;
const OBSIDIAN_SPELL_DRAINMANA: u32 = 25_754;

// ---- HiveZaraSoldier (ruins_of_ahnqiraj.cpp) ----
const SOLDIER_SPELL_VENOM_SPIT: u32 = 25_497;
const SOLDIER_SPELL_RETALIATION: u32 = 22_857;

// ---- SilicateFeeder (ruins_of_ahnqiraj.cpp) ----
const SILICATE_SPELL_CLOUD_OF_DISEASE: u32 = 17_742;

// ---- QirajiSwarmguard (ruins_of_ahnqiraj.cpp) ----
const SWARMGUARD_SPELL_SUNDERING_CLEAVE: u32 = 25_174;

// ---- QirajiGladiator (ruins_of_ahnqiraj.cpp) ----
const GLADIATOR_SPELL_TRAMPLE: u32 = 5568;
const GLADIATOR_SPELL_UPPERCUT: u32 = 10_966;
const GLADIATOR_SPELL_VENGEANCE: u32 = 25_164;

// ---- HiveZaraStinger (ruins_of_ahnqiraj.cpp) ----
const STINGER_SPELL_CHARGE: u32 = 25_190;

// ---- Tuubid (ruins_of_ahnqiraj.cpp) ----
const TUUBID_SAY_KILL: i32 = -1_900_117;
const TUUBID_SPELL_ATTACK_ORDER: u32 = 25_471;
const TUUBID_SPELL_CLEAVE: u32 = 26_350;
const TUUBID_SPELL_SUNDER_ARMOR: u32 = 24_317;

// ---- QirajiWarrior (ruins_of_ahnqiraj.cpp) ----
const WARRIOR_SPELL_ENRAGE: u32 = 8599;
const WARRIOR_SPELL_THUNDERCLAP: u32 = 15_588;
const WARRIOR_SPELL_UPPERCUT: u32 = 10_966;

// ---- SwarmguardNeedler (ruins_of_ahnqiraj.cpp) ----
const NEEDLER_SPELL_CLEAVE: u32 = 20_684;

/// `boss_ayamissAI` state (`boss_ayamiss.cpp` 60-106).
#[allow(clippy::struct_excessive_bools)] // fork member-for-member
pub(crate) struct AyamissAi {
    stinger_spray_ms: u32,
    poison_stinger_ms: u32,
    summon_swarmer_ms: u32,
    summon_player_ms: u32,
    trash_ms: u32,
    relocate_ms: u32,
    lash_ms: u32,
    sacrifice_ms: u32,
    phase_two: bool,
    enraged: bool,
    relocated: bool,
    phase_two_before_teleport: bool,
    sacrifice_guid: ObjectGuid,
    sacrifice_threat: f32,
}

impl AyamissAi {
    pub(super) fn new() -> Self {
        Self {
            stinger_spray_ms: 0,
            poison_stinger_ms: 0,
            summon_swarmer_ms: 0,
            summon_player_ms: 0,
            trash_ms: 0,
            relocate_ms: 0,
            lash_ms: 0,
            sacrifice_ms: 0,
            phase_two: false,
            enraged: false,
            relocated: false,
            phase_two_before_teleport: false,
            sacrifice_guid: ObjectGuid::EMPTY,
            sacrifice_threat: 0.0,
        }
    }
}

/// `mob_zara_larvaAI` state (`boss_ayamiss.cpp` 302-316).
pub(crate) struct ZaraLarvaAi {
    active_ms: u32,
    waypoint: u8,
    victim: ObjectGuid,
}

impl ZaraLarvaAi {
    pub(super) fn new() -> Self {
        Self {
            active_ms: 0,
            waypoint: 0,
            victim: ObjectGuid::EMPTY,
        }
    }
}

/// `boss_buruAI` state (`boss_buru.cpp` 54-74).
pub(crate) struct BuruAi {
    enraged: bool,
    hatch_pop: bool,
    dismember_ms: u32,
    speed_ms: u32,
    plague_ms: u32,
    transform_ms: u32,
    transition_step: u8,
    egg_respawn_ms: [u32; 6],
    egg_guids: [ObjectGuid; 6],
}

impl BuruAi {
    pub(super) fn new() -> Self {
        Self {
            enraged: false,
            hatch_pop: false,
            dismember_ms: 0,
            speed_ms: 0,
            plague_ms: 0,
            transform_ms: 0,
            transition_step: 0,
            egg_respawn_ms: [0; 6],
            egg_guids: [ObjectGuid::EMPTY; 6],
        }
    }
}

/// `boss_kurinnaxxAI` state (`boss_kurinnaxx.cpp` 42-67).
pub(crate) struct KurinnaxxAi {
    mortal_ms: u32,
    sandtrap_ms: u32,
    clean_trap_ms: u32,
    trash_ms: u32,
    wideslash_ms: u32,
    enraged: bool,
}

impl KurinnaxxAi {
    pub(super) fn new() -> Self {
        Self {
            mortal_ms: 0,
            sandtrap_ms: 0,
            clean_trap_ms: 0,
            trash_ms: 0,
            wideslash_ms: 0,
            enraged: false,
        }
    }
}

/// `boss_moamAI` state (`boss_moam.cpp` 43-60).
pub(crate) struct MoamAi {
    trample_ms: u32,
    summon_fiend_ms: u32,
    turn_back_ms: u32,
    drain_ms: u32,
    victim_guid: ObjectGuid,
    in_combat: bool,
}

impl MoamAi {
    pub(super) fn new() -> Self {
        Self {
            trample_ms: 0,
            summon_fiend_ms: 0,
            turn_back_ms: 0,
            drain_ms: 0,
            victim_guid: ObjectGuid::EMPTY,
            in_combat: false,
        }
    }
}

/// `boss_ossirianAI` state (`boss_ossirian.cpp` 61-90).
pub(crate) struct OssirianAi {
    speed_ms: u32,
    curse_ms: u32,
    strength_ms: u32,
    stomp_ms: u32,
    winds_ms: u32,
    tmp_threat: Vec<ObjectGuid>,
    tmp_threat_val: Vec<f32>,
    tornado_guids: Vec<ObjectGuid>,
    enraged: bool,
    aggro_done: bool,
}

impl OssirianAi {
    pub(super) fn new() -> Self {
        Self {
            speed_ms: 0,
            curse_ms: 0,
            strength_ms: 0,
            stomp_ms: 0,
            winds_ms: 0,
            tmp_threat: Vec::new(),
            tmp_threat_val: Vec::new(),
            tornado_guids: Vec::new(),
            enraged: false,
            aggro_done: false,
        }
    }
}

/// `generic_random_moveAI` state (`boss_ossirian.cpp` 283-293).
pub(crate) struct GenericRandomMoveAi {
    timer_ms: u32,
}

impl GenericRandomMoveAi {
    pub(super) fn new() -> Self {
        Self { timer_ms: 0 }
    }
}

/// `npc_sandstalkerAI` state (`npc_sandstalker.cpp` 11-23).
pub(crate) struct SandstalkerAi {
    burrow_ms: u32,
}

impl SandstalkerAi {
    pub(super) fn new() -> Self {
        Self { burrow_ms: 0 }
    }
}

/// `mob_anubisath_guardianAI` state (`ruins_of_ahnqiraj.cpp` 54-72).
pub(crate) struct AnubisathGuardianAi {
    spell1_id: u32,
    spell2_id: u32,
    spell3_id: u32,
    spell4_id: u32,
    summon_entry: u32,
    spell1_ms: u32,
    spell2_ms: u32,
    summon_ms: u32,
    explode_ms: u32,
    summon_count: u8,
    enraged: bool,
    exploding: bool,
}

impl AnubisathGuardianAi {
    pub(super) fn new() -> Self {
        Self {
            spell1_id: 0,
            spell2_id: 0,
            spell3_id: 0,
            spell4_id: 0,
            summon_entry: 0,
            spell1_ms: 0,
            spell2_ms: 0,
            summon_ms: 0,
            explode_ms: 0,
            summon_count: 0,
            enraged: false,
            exploding: false,
        }
    }
}

/// `mob_flesh_hunterAI` state (`ruins_of_ahnqiraj.cpp` 222-246).
pub(crate) struct FleshHunterAi {
    consume_victim: ObjectGuid,
    poison_ms: u32,
    trash_ms: u32,
    consume_ms: u32,
    consume_dmg_ms: u32,
    consumed_charged: bool,
}

impl FleshHunterAi {
    pub(super) fn new() -> Self {
        Self {
            consume_victim: ObjectGuid::EMPTY,
            poison_ms: 0,
            trash_ms: 0,
            consume_ms: 0,
            consume_dmg_ms: 0,
            consumed_charged: false,
        }
    }
}

/// `ObsidianDestroyerAI` state (`ruins_of_ahnqiraj.cpp` 362-375).
pub(crate) struct ObsidianDestroyerAi {
    drain_ms: u32,
    in_combat: bool,
}

impl ObsidianDestroyerAi {
    pub(super) fn new() -> Self {
        Self {
            drain_ms: 0,
            in_combat: false,
        }
    }
}

/// `HiveZaraSoldierAI` state (`ruins_of_ahnqiraj.cpp` 421-432).
pub(crate) struct HiveZaraSoldierAi {
    venom_ms: u32,
    retaliation: bool,
}

impl HiveZaraSoldierAi {
    pub(super) fn new() -> Self {
        Self {
            venom_ms: 0,
            retaliation: false,
        }
    }
}

/// `SilicateFeederAI` state (`ruins_of_ahnqiraj.cpp` 472-483).
pub(crate) struct SilicateFeederAi {
    attacked: bool,
}

impl SilicateFeederAi {
    pub(super) fn new() -> Self {
        Self { attacked: false }
    }
}

/// `QirajiSwarmguardAI` state (`ruins_of_ahnqiraj.cpp` 509-515).
pub(crate) struct QirajiSwarmguardAi {
    sunder_ms: u32,
}

impl QirajiSwarmguardAi {
    pub(super) fn new() -> Self {
        Self { sunder_ms: 0 }
    }
}

/// `QirajiGladiatorAI` state (`ruins_of_ahnqiraj.cpp` 548-559).
pub(crate) struct QirajiGladiatorAi {
    trample_ms: u32,
    uppercut_ms: u32,
    enraged: bool,
}

impl QirajiGladiatorAi {
    pub(super) fn new() -> Self {
        Self {
            trample_ms: 0,
            uppercut_ms: 0,
            enraged: false,
        }
    }
}

/// `HiveZaraStingerAI` state (`ruins_of_ahnqiraj.cpp` 620-632).
pub(crate) struct HiveZaraStingerAi {
    charge_ms: u32,
    charged_ms: u32,
    charged: bool,
}

impl HiveZaraStingerAi {
    pub(super) fn new() -> Self {
        Self {
            charge_ms: 0,
            charged_ms: 0,
            charged: false,
        }
    }
}

/// `TuubidAI` state (`ruins_of_ahnqiraj.cpp` 678-693).
pub(crate) struct TuubidAi {
    order_ms: u32,
    cleave_ms: u32,
    sunder_ms: u32,
    marked_guid: ObjectGuid,
}

impl TuubidAi {
    pub(super) fn new() -> Self {
        Self {
            order_ms: 0,
            cleave_ms: 0,
            sunder_ms: 0,
            marked_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `QirajiWarriorAI` state (`ruins_of_ahnqiraj.cpp` 755-765).
pub(crate) struct QirajiWarriorAi {
    thunder_ms: u32,
    uppercut_ms: u32,
    update_target_ms: u32,
    tuubid_guid: ObjectGuid,
    enraged: bool,
}

impl QirajiWarriorAi {
    pub(super) fn new() -> Self {
        Self {
            thunder_ms: 0,
            uppercut_ms: 0,
            update_target_ms: 0,
            tuubid_guid: ObjectGuid::EMPTY,
            enraged: false,
        }
    }
}

/// `SwarmguardNeedlerAI` state (`ruins_of_ahnqiraj.cpp` 859-866).
pub(crate) struct SwarmguardNeedlerAi {
    cleave_ms: u32,
    update_target_ms: u32,
    tuubid_guid: ObjectGuid,
}

impl SwarmguardNeedlerAi {
    pub(super) fn new() -> Self {
        Self {
            cleave_ms: 0,
            update_target_ms: 0,
            tuubid_guid: ObjectGuid::EMPTY,
        }
    }
}

// Unresolved index (reviewer/integrator follow-ups; every hook used above
// has a live dispatcher, so no NO-DISPATCHER-YET entries):
// - NEEDS-MAP-HELPER: `SetArmor` reads
//   and writes (moam_reset cpp 69 `GetDefaultArmor`, moam_update cpp 146 /
//   166, buru_aggro cpp 109, buru_update cpp 211),
//   `SetFactionTemplateId` (silicate_feeder cpp 481 / 494),
//   `SetFacingToObject` (buru_update cpp 217), `SetWeather`
//   (ossirian_reset/aggro cpp 126 / 185), `SummonGameObject` +
//   `SetRespawnTime(AQ20_RESPAWN_FOUR_DAYS)` (anubisath JustDied cpp 95-96,
//   obsidian JustDied cpp 389-390, moam JustDied cpp 93-94),
//   gameobject-removal for the sand trap (kurinnaxx_update cpp 97-101) and
//   `SetOwnerGuid` on its summon (cpp 134-135), creature `Respawn` for Buru
//   eggs (buru_update cpp 154), `EnterVanish` / `LeaveVanish` / `Ambush`
//   (sandstalker cpp 17 / 21 / 28-29 / 32 / 38 / 41-44),
//   `AttackerStateUpdate` (ayamiss_update cpp 181), motion
//   `Initialize` (flesh_hunter_update cpp 312), wander setup for the
//   tornado (boss_ossirian.cpp 190-192), `GetCreatureGroup` leader gate
//   (qiraji_warrior/needler cpp 802-809 / 894-901), `IsWalking` gate
//   (qiraji_swarmguard_update cpp 521), `GetCharmerOrOwnerPlayerOrPlayerItself`
//   charm-owner resolution (tuubid_update cpp 707),
//   map-wide speaker say (kurinnaxx_just_died
//   cpp 87), `SpawnNewCrystals` instance script (ossirian_aggro cpp 181),
//   raw `MonsterMove` (transcribed as point moves: ayamiss relocate cpp 170,
//   larva waypoints cpp 331-360, generic_random_move cpp 311 / 321), the
//   sLog error line (tuubid_update cpp 718), typed `GetPlayer` / `GetUnit`
//   (transcribed via `unit_is_alive` / `add_threat` / `attack_start`).
// - Dropped fork members with no read site (style gate): Ayamiss
//   `m_bStartBattle` (write-only, cpp 82 / 102), FleshHunter
//   `m_bPlayerConsumed` (write-only, cpp 245 / 295), Ossirian
//   `pylonIndexHistory` (never read), Moam `m_uiArmorValue` (its only read
//   is the untranscribed `SetArmor` restore), QirajiWarrior /
//   SwarmguardNeedler `m_bisTuubidAlive` (only read by the untranscribed
//   group gate), `MODEL_INVISIBLE` 11686, `NPC_BURU_EGG_TRIGGER` 15964,
//   `SPELL_SUMMON_PLAYER` 20477, `SPELL_SELF_FREEZE` 29826 (enum-only,
//   never cast), `SPELL_SUMMON_SANDTRAP` 26524 (TODO comment only; the
//   trap arrives via `SummonGameObject`), say 11720 + display 15654 +
//   armor 20000 literals (NEEDS-comment-only use), `LINK_GROUP_TUUBID`
//   115, gameobject entries 181068 / 181069 / 180647 (NEEDS-comment-only
//   use).
// - Fidelity notes: buru `EnterCombat` transcribed as `buru_aggro` (the
//   aggro dispatcher is the interim host); buru `AttackStart` guard skips
//   only the chase re-sync (base already switched the victim before the
//   hook runs); ossirian speed ramp freezes once below `diff` (fork exact);
//   anubisath explode timer ticks while not exploding (fork exact);
//   qiraji_warrior thunderclap self-distance check is always-true in the
//   fork and transcribed unconditionally; generic_random_move timer tail
//   (`= 2000`, cpp 324) transcribed exactly; silicate_feeder faction flip
//   is the only OOC arm and runs after the drive head.
// - ESCORT-FRAMEWORK: none (no npc_escortAI derivatives in these files).

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn ayamiss_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AyamissAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Ayamiss(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_ayamissAI::Reset` (`boss_ayamiss.cpp` 88-131).
    pub(super) fn ayamiss_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ayamiss_state_mut(guid) {
            s.stinger_spray_ms = 10_000;
            s.poison_stinger_ms = 5000;
            s.summon_swarmer_ms = 60_000;
            s.summon_player_ms = 10_000;
            s.trash_ms = 10_000;
            s.relocate_ms = 5000;
            s.lash_ms = 15_000;
            s.sacrifice_ms = 0;
            s.phase_two = false;
            s.enraged = false;
            s.relocated = false;
            s.phase_two_before_teleport = false;
            s.sacrifice_guid = ObjectGuid::EMPTY;
            s.sacrifice_threat = 0.0;
        }
        // Fork phase-two skywalk (cpp 109-110).
        self.unit_set_fly(guid, true);
        self.set_walk(guid, false);
        if self.ai.get(&guid).is_some_and(|ai| ai.combat_movement) {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = false;
            }
        }
        // Force-despawn live Hive'Zara hornets + swarmers within 300yd
        // (cpp 115-127).
        let me = self.unit_position(guid).unwrap_or_default();
        let stale: Vec<ObjectGuid> = self
            .creatures
            .iter()
            .filter(|(_, c)| {
                c.info.entry == AYAMISS_NPC_HORNET || c.info.entry == AYAMISS_NPC_SWARMER
            })
            .filter_map(|(g, _)| self.object_position(*g).map(|p| (*g, p)))
            .filter(|(g, p)| {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                dx * dx + dy * dy <= 300.0 * 300.0 && self.unit_is_alive(*g)
            })
            .map(|(g, _)| g)
            .collect();
        for g in stale {
            self.despawn_creature_now(g, 0);
        }
        self.instance_set_data(AQ20_TYPE_AYAMISS, AQ20_NOT_STARTED);
    }

    /// `boss_ayamissAI::Aggro` (cpp 133-137).
    pub(super) fn ayamiss_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(AQ20_TYPE_AYAMISS, IN_PROGRESS);
    }

    /// `boss_ayamissAI::JustDied` (cpp 139-143).
    pub(super) fn ayamiss_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(AQ20_TYPE_AYAMISS, DONE);
    }

    /// `boss_ayamissAI::SpellHitTarget` (cpp 145-158).
    pub(super) fn ayamiss_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != AYAMISS_SPELL_PARALYZE || !target.is_player() {
            return;
        }
        let threat = self.threat_on(guid, target);
        if let Some(s) = self.ayamiss_state_mut(guid) {
            s.sacrifice_guid = target;
            s.sacrifice_threat = threat;
            s.phase_two_before_teleport = s.phase_two;
        }
        self.modify_threat_percent_of(guid, target, -100);
    }

    /// `boss_ayamissAI::JustSummoned` (cpp 160).
    pub(super) fn ayamiss_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let _ = guid;
        self.set_in_combat_with_zone(created);
    }

    /// `boss_ayamissAI::UpdateAI` (cpp 162-299).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn ayamiss_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Lift-off relocate (cpp 166-175; fork `<`).
        let relocate_due = self.ayamiss_state_mut(guid).is_some_and(|s| {
            if !s.relocated && s.relocate_ms < diff_ms && !s.phase_two {
                true
            } else {
                s.relocate_ms = s.relocate_ms.saturating_sub(diff_ms);
                false
            }
        });
        if relocate_due {
            let me = self.unit_position(guid).unwrap_or_default();
            self.creature_move_point(
                guid,
                0,
                Position::new(me.x, me.y, me.z + 20.0, me.o),
                0,
                0.0,
                0.0,
            );
            // NEEDS-MAP-HELPER: fork also pushes a raw `MonsterMove` to the
            // same point (cpp 170); no raw-spline helper on `Map`.
            if let Some(s) = self.ayamiss_state_mut(guid) {
                s.relocated = true;
            }
        }
        // Phase-two transition at 70% (cpp 177-192).
        let phase_two = self.ayamiss_state_mut(guid).is_none_or(|s| s.phase_two);
        if !phase_two && self.creature_health_percent(guid) <= 70.0 {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = true;
            }
            if let Some(v) = self.unit_victim(guid) {
                self.creature_move_chase(guid, v, 0.0, 0.0);
            }
            // NEEDS-MAP-HELPER: `AttackerStateUpdate(victim)` (cpp 181);
            // melee ticks globally in Rust.
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_IGNORE_PATHFINDING);
            }
            if let Some(s) = self.ayamiss_state_mut(guid) {
                s.phase_two = true;
            }
            // Aggro-list wipe, players only (cpp 186-191).
            let holders: Vec<ObjectGuid> = self
                .threat_targets_sorted(guid)
                .into_iter()
                .filter(|t| t.is_player())
                .collect();
            for t in holders {
                self.modify_threat_percent_of(guid, t, -100);
            }
        }
        // Frenzy at 20% (cpp 194-201).
        let enraged = self.ayamiss_state_mut(guid).is_none_or(|s| s.enraged);
        if !enraged
            && self.creature_health_percent(guid) <= 20.0
            && self.do_cast_spell_if_can(guid, AYAMISS_SPELL_FRENZY, CastTarget::SelfCast)
        {
            self.do_script_text(AYAMISS_EMOTE_FRENZY, guid, None, -1);
            if let Some(s) = self.ayamiss_state_mut(guid) {
                s.enraged = true;
            }
        }
        // Swarmer waves x20 (cpp 203-217; fork `<`).
        let swarmer_due = self.ayamiss_state_mut(guid).is_some_and(|s| {
            if s.summon_swarmer_ms < diff_ms {
                true
            } else {
                s.summon_swarmer_ms = s.summon_swarmer_ms.saturating_sub(diff_ms);
                false
            }
        });
        if swarmer_due {
            for _ in 0..20 {
                let jx = self.rng.urand(0, 9) as f32;
                let jy = self.rng.urand(0, 9) as f32;
                let jz = self.rng.urand(0, 9) as f32;
                self.summon_creature(
                    AYAMISS_NPC_SWARMER,
                    Position::new(
                        AYAMISS_SWARMER_SPAWN[0] + jx,
                        AYAMISS_SWARMER_SPAWN[1] + jy,
                        AYAMISS_SWARMER_SPAWN[2] + jz,
                        0.0,
                    ),
                    guid,
                    AYAMISS_TEMPSUMMON_TIMED_OOC_DESPAWN,
                    15_000,
                );
            }
            // Fresh swarmers ignore pathfinding (cpp 210-212).
            let me = self.unit_position(guid).unwrap_or_default();
            let swarm: Vec<ObjectGuid> = self
                .creatures
                .iter()
                .filter(|(_, c)| c.info.entry == AYAMISS_NPC_SWARMER)
                .filter_map(|(g, _)| self.object_position(*g).map(|p| (*g, p)))
                .filter(|(_g, p)| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    dx * dx + dy * dy <= 300.0 * 300.0
                })
                .map(|(g, _)| g)
                .collect();
            for sw in swarm {
                if let Some(u) = self.unit_base_mut(sw) {
                    u.add_unit_state(mangos_entities::unit::UNIT_STATE_IGNORE_PATHFINDING);
                }
            }
            if let Some(s) = self.ayamiss_state_mut(guid) {
                s.summon_swarmer_ms = 60_000;
            }
        }
        // Sacrifice snatch (cpp 219-238; fork `<`).
        let player_due = self.ayamiss_state_mut(guid).is_some_and(|s| {
            if s.summon_player_ms < diff_ms {
                true
            } else {
                s.summon_player_ms = s.summon_player_ms.saturating_sub(diff_ms);
                false
            }
        });
        if player_due {
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(guid, AYAMISS_SPELL_PARALYZE, CastTarget::Unit(target))
                {
                    let pick = self.rng.urand(0, 1) as usize;
                    let spawn = AYAMISS_LARVA_SPAWN[pick];
                    if let Some(larva) = self.summon_creature(
                        AYAMISS_NPC_LARVA,
                        Position::new(spawn[0], spawn[1], spawn[2], 0.0),
                        guid,
                        AYAMISS_TEMPSUMMON_TIMED_DESPAWN,
                        15_000,
                    ) {
                        // Fork larva groundwalk (cpp 228).
                        self.unit_set_fly(larva, false);
                        self.set_walk(larva, true);
                    }
                    if let Some(s) = self.ayamiss_state_mut(guid) {
                        s.summon_player_ms = 15_000;
                        s.sacrifice_ms = 10_000;
                    }
                }
            }
        }
        // Sacrifice threat restore (cpp 240-250; fork `<`).
        let (sac_guid, sac_threat, phase_before, sac_due) =
            self.ayamiss_state_mut(guid)
                .map_or((ObjectGuid::EMPTY, 0.0, false, false), |s| {
                    if s.sacrifice_ms < diff_ms {
                        (
                            s.sacrifice_guid,
                            s.sacrifice_threat,
                            s.phase_two_before_teleport,
                            true,
                        )
                    } else {
                        s.sacrifice_ms = s.sacrifice_ms.saturating_sub(diff_ms);
                        (ObjectGuid::EMPTY, 0.0, false, false)
                    }
                });
        if sac_due && !sac_guid.is_empty() {
            if !phase_before && self.unit_is_alive(sac_guid) {
                self.add_threat(guid, sac_guid, sac_threat);
            }
            if let Some(s) = self.ayamiss_state_mut(guid) {
                s.sacrifice_guid = ObjectGuid::EMPTY;
                s.sacrifice_threat = 0.0;
            }
        }
        let phase_two = self.ayamiss_state_mut(guid).is_some_and(|s| s.phase_two);
        if phase_two {
            // Stinger Spray, phase two (cpp 273-279; fork `<`).
            let due = self.ayamiss_state_mut(guid).is_some_and(|s| {
                if s.stinger_spray_ms < diff_ms {
                    true
                } else {
                    s.stinger_spray_ms = s.stinger_spray_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    AYAMISS_SPELL_STINGERSPRAY,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.ayamiss_state_mut(guid) {
                    s.stinger_spray_ms = next;
                }
            }
            // Lash (cpp 281-287; fork `<` + `10000 + rand() % 10000`).
            let due = self.ayamiss_state_mut(guid).is_some_and(|s| {
                if s.lash_ms < diff_ms {
                    true
                } else {
                    s.lash_ms = s.lash_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if due && self.do_cast_spell_if_can(guid, AYAMISS_SPELL_LASH, CastTarget::Unit(victim))
            {
                let next = 10_000 + self.rng.urand(0, 9_999);
                if let Some(s) = self.ayamiss_state_mut(guid) {
                    s.lash_ms = next;
                }
            }
            // Trash (cpp 289-295; fork `<` + `10000 + rand() % 10000`).
            // Fork `DoMeleeAttackIfReady` only in phase two transcribes to
            // nothing (swings tick globally).
            let due = self.ayamiss_state_mut(guid).is_some_and(|s| {
                if s.trash_ms < diff_ms {
                    true
                } else {
                    s.trash_ms = s.trash_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if due && self.do_cast_spell_if_can(guid, AYAMISS_SPELL_TRASH, CastTarget::Unit(victim))
            {
                let next = 10_000 + self.rng.urand(0, 9_999);
                if let Some(s) = self.ayamiss_state_mut(guid) {
                    s.trash_ms = next;
                }
            }
        } else {
            // Poison Stinger, phase one only (cpp 255-261; fork `<`).
            let due = self.ayamiss_state_mut(guid).is_some_and(|s| {
                if s.poison_stinger_ms < diff_ms {
                    true
                } else {
                    s.poison_stinger_ms = s.poison_stinger_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    AYAMISS_SPELL_POISONSTINGER,
                    CastTarget::Unit(victim),
                )
            {
                if let Some(s) = self.ayamiss_state_mut(guid) {
                    s.poison_stinger_ms = 3000;
                }
            }
            // Stinger Spray, phase one (cpp 263-269; fork `<`).
            let due = self.ayamiss_state_mut(guid).is_some_and(|s| {
                if s.stinger_spray_ms < diff_ms {
                    true
                } else {
                    s.stinger_spray_ms = s.stinger_spray_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if due
                && self.do_cast_spell_if_can(
                    guid,
                    AYAMISS_SPELL_STINGERSPRAY,
                    CastTarget::Unit(victim),
                )
            {
                let next = self.rng.urand(10_000, 15_000);
                if let Some(s) = self.ayamiss_state_mut(guid) {
                    s.stinger_spray_ms = next;
                }
            }
        }
    }

    fn zara_larva_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ZaraLarvaAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::ZaraLarva(s)) => Some(s),
            _ => None,
        }
    }

    /// `mob_zara_larvaAI::Reset` (`boss_ayamiss.cpp` 310-316).
    pub(super) fn zara_larva_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.zara_larva_state_mut(guid) {
            s.victim = ObjectGuid::EMPTY;
            s.waypoint = 0;
            s.active_ms = 2000;
        }
        // `SetCombatMovement(false)` (cpp 315).
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `mob_zara_larvaAI::UpdateAI` (`boss_ayamiss.cpp` 318-363; no hostile
    /// head in the fork: the larva scans players for the paralyzed
    /// sacrifice). Float waypoint equality mirrors the fork spline-endpoint
    /// checks.
    #[allow(clippy::float_cmp)]
    #[allow(clippy::too_many_lines)]
    pub(super) fn zara_larva_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        {
            let Some(s) = self.zara_larva_state_mut(guid) else {
                return;
            };
            if s.active_ms > diff_ms {
                s.active_ms -= diff_ms;
                return;
            }
        }
        let me = self.unit_position(guid).unwrap_or_default();
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            let paralyzed = self.unit_has_aura(player, ZARA_LARVA_SPELL_PARALYZE);
            let (waypoint, victim) = self
                .zara_larva_state_mut(guid)
                .map_or((0, ObjectGuid::EMPTY), |s| (s.waypoint, s.victim));
            if paralyzed
                && me.x == AYAMISS_LARVA_MOVE[0][0]
                && me.y == AYAMISS_LARVA_MOVE[0][1]
                && me.z == AYAMISS_LARVA_MOVE[0][2]
                && waypoint == 1
            {
                let next = AYAMISS_LARVA_MOVE[1];
                self.creature_move_point(
                    guid,
                    2,
                    Position::new(next[0], next[1], next[2], 0.0),
                    0,
                    0.0,
                    0.0,
                );
                // NEEDS-MAP-HELPER: fork pushes a raw `MonsterMove` here
                // (cpp 331); transcribed as a point move.
                if let Some(s) = self.zara_larva_state_mut(guid) {
                    s.waypoint += 1;
                }
            } else if paralyzed
                && me.x == AYAMISS_LARVA_MOVE[1][0]
                && me.y == AYAMISS_LARVA_MOVE[1][1]
                && me.z == AYAMISS_LARVA_MOVE[1][2]
                && waypoint == 2
            {
                let next = AYAMISS_LARVA_MOVE[2];
                self.creature_move_point(
                    guid,
                    3,
                    Position::new(next[0], next[1], next[2], 0.0),
                    0,
                    0.0,
                    0.0,
                );
                if let Some(s) = self.zara_larva_state_mut(guid) {
                    s.waypoint += 1;
                }
            } else if paralyzed
                && me.x == AYAMISS_LARVA_MOVE[2][0]
                && me.y == AYAMISS_LARVA_MOVE[2][1]
                && me.z == AYAMISS_LARVA_MOVE[2][2]
                && waypoint == 3
            {
                let next = AYAMISS_LARVA_MOVE[3];
                self.creature_move_point(
                    guid,
                    4,
                    Position::new(next[0], next[1], next[2], 0.0),
                    0,
                    0.0,
                    0.0,
                );
                if let Some(s) = self.zara_larva_state_mut(guid) {
                    s.waypoint += 1;
                }
            } else if paralyzed && waypoint == 0 {
                let next = AYAMISS_LARVA_MOVE[0];
                self.creature_move_point(
                    guid,
                    1,
                    Position::new(next[0], next[1], next[2], 0.0),
                    0,
                    0.0,
                    0.0,
                );
                if let Some(s) = self.zara_larva_state_mut(guid) {
                    s.waypoint += 1;
                    s.victim = player;
                }
                self.attack_start(guid, player);
                self.add_threat(guid, player, ZARA_LARVA_THREAT_LOCK);
            } else if !victim.is_empty()
                && paralyzed
                && me.x == AYAMISS_LARVA_MOVE[3][0]
                && me.y == AYAMISS_LARVA_MOVE[3][1]
                && me.z == AYAMISS_LARVA_MOVE[3][2]
                && waypoint == 4
                && self.unit_is_alive(victim)
            {
                // Spell that summons a hornet from Hive'Zara (cpp 359).
                let _ = self.cast_spell(
                    guid,
                    ZARA_LARVA_SPELL_FEED,
                    CastTarget::Unit(victim),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        }
    }

    fn buru_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BuruAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Buru(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_buruAI::Reset` (`boss_buru.cpp` 76-104).
    #[allow(clippy::needless_range_loop)] // parallel egg arrays
    pub(super) fn buru_reset(&mut self, guid: ObjectGuid) {
        // Fork `SetDisplayId(15654)` (boss_buru.cpp:78).
        let _ = self.unit_set_display_id(guid, 15654);
        self.remove_all_auras(guid);
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 0.5);
        if let Some(s) = self.buru_state_mut(guid) {
            s.enraged = false;
            s.hatch_pop = false;
            s.dismember_ms = 1000;
            s.speed_ms = 30_000;
            s.plague_ms = 6000;
            s.transform_ms = 0;
            s.transition_step = 0;
            s.egg_respawn_ms.fill(BURU_EGG_RESPAWN_MS);
        }
        for i in 0..6 {
            let old = self
                .buru_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.egg_guids[i]);
            if !old.is_empty() && self.creatures.contains_key(&old) {
                self.despawn_creature_now(old, 0);
            }
            let spawn = BURU_EGG_SPAWN[i];
            if let Some(egg) = self.summon_creature(
                BURU_NPC_EGG,
                Position::new(spawn[0], spawn[1], spawn[2], 0.0),
                guid,
                BURU_TEMPSUMMON_DEFAULT_DEAD_DESPAWN,
                0,
            ) {
                if let Some(s) = self.buru_state_mut(guid) {
                    s.egg_guids[i] = egg;
                }
            }
        }
        self.instance_set_data(AQ20_TYPE_BURU, AQ20_NOT_STARTED);
    }

    /// `boss_buruAI::EnterCombat` (`boss_buru.cpp` 106-117). The fork
    /// overrides `EnterCombat`, not `Aggro`; the aggro dispatcher is the
    /// interim host.
    pub(super) fn buru_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        // NEEDS-MAP-HELPER: `SetArmor(20000)` (cpp 109); no armor writer.
        let _ = self.cast_spell(
            guid,
            BURU_SPELL_THORNS,
            CastTarget::SelfCast,
            CastOptions {
                triggered: false,
                skip_known: true,
                ..Default::default()
            },
        );
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.melee_enabled = true;
            ai.combat_movement = true;
        }
        self.instance_set_data(AQ20_TYPE_BURU, IN_PROGRESS);
    }

    /// `boss_buruAI::JustDied` (`boss_buru.cpp` 119-128).
    pub(super) fn buru_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // The debuff fades when dead or the raid gets decimated (cpp 121).
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            self.remove_auras_due_to_spell(player, BURU_SPELL_CREEPING_PLAGUE);
        }
        self.instance_set_data(AQ20_TYPE_BURU, DONE);
    }

    /// `boss_buruAI::AttackStart` guard (`boss_buru.cpp` 130-136). Presence
    /// replaces the drive chase sync, so the allowed arm re-syncs it.
    pub(super) fn buru_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let transforming = self
            .buru_state_mut(guid)
            .is_some_and(|s| s.enraged && s.transform_ms > 0);
        if transforming {
            return;
        }
        self.creature_move_chase(guid, victim, 0.0, 0.0);
    }

    /// `boss_buruAI::UpdateAI` (`boss_buru.cpp` 138-311).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    #[allow(clippy::needless_range_loop)] // parallel egg arrays
    pub(super) fn buru_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Egg upkeep runs before the hostile head (cpp 140-159).
        let enraged = self.buru_state_mut(guid).is_some_and(|s| s.enraged);
        if !enraged {
            for i in 0..6 {
                let egg = self
                    .buru_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.egg_guids[i]);
                if egg.is_empty() || !self.creatures.contains_key(&egg) {
                    // Missing egg (cpp 143-148).
                    let spawn = BURU_EGG_SPAWN[i];
                    if let Some(fresh) = self.summon_creature(
                        BURU_NPC_EGG,
                        Position::new(spawn[0], spawn[1], spawn[2], 0.0),
                        guid,
                        BURU_TEMPSUMMON_DEFAULT_DEAD_DESPAWN,
                        0,
                    ) {
                        if let Some(s) = self.buru_state_mut(guid) {
                            s.egg_guids[i] = fresh;
                        }
                    }
                } else if !self.unit_is_alive(egg) {
                    // Dead-egg respawn (cpp 149-158; fork `<`).
                    let due = self.buru_state_mut(guid).is_some_and(|s| {
                        if s.egg_respawn_ms[i] < diff_ms {
                            true
                        } else {
                            s.egg_respawn_ms[i] = s.egg_respawn_ms[i].saturating_sub(diff_ms);
                            false
                        }
                    });
                    if due {
                        if let Some(s) = self.buru_state_mut(guid) {
                            s.egg_respawn_ms[i] = BURU_EGG_RESPAWN_MS;
                        }
                        // `egg->Respawn()` (cpp 154).
                        let egg = self
                            .buru_state_mut(guid)
                            .map_or(ObjectGuid::EMPTY, |s| s.egg_guids[i]);
                        if !egg.is_empty() {
                            self.respawn_creature(egg);
                        }
                    }
                }
            }
        }
        // Phase transition visuals (cpp 161-192; fork `<=`).
        let transforming = self
            .buru_state_mut(guid)
            .is_some_and(|s| s.enraged && s.transform_ms > 0);
        if transforming {
            let due = self.buru_state_mut(guid).is_some_and(|s| {
                if s.transform_ms <= diff_ms {
                    true
                } else {
                    s.transform_ms = s.transform_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if due {
                let step = self.buru_state_mut(guid).map_or(2, |s| s.transition_step);
                match step {
                    0 => {
                        self.remove_all_auras(guid);
                        if self.do_cast_spell_if_can(
                            guid,
                            BURU_SPELL_TRANSFORM,
                            CastTarget::SelfCast,
                        ) {
                            if let Some(s) = self.buru_state_mut(guid) {
                                s.transition_step = 1;
                                s.transform_ms = 5000;
                            }
                        }
                    }
                    _ => {
                        if self.cast_spell(
                            guid,
                            BURU_SPELL_FULL_SPEED,
                            CastTarget::SelfCast,
                            CastOptions {
                                triggered: true,
                                skip_known: true,
                                ..Default::default()
                            },
                        ) == CastOutcome::Started
                        {
                            if let Some(ai) = self.ai.get_mut(&guid) {
                                ai.melee_enabled = true;
                                ai.combat_movement = true;
                            }
                            self.set_in_combat_with_zone(guid);
                            if let Some(s) = self.buru_state_mut(guid) {
                                s.transition_step = 2;
                                s.transform_ms = 0;
                            }
                        }
                    }
                }
            }
            return;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !(BURU_UNIT_FLAG_NOT_SELECTABLE | BURU_UNIT_FLAG_SPAWNING),
        );
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Enrage at 20%, else target-lock whoever holds no threat yet
        // (cpp 200-267).
        let enraged = self.buru_state_mut(guid).is_none_or(|s| s.enraged);
        if !enraged {
            if self.creature_health_percent(guid) < 20.0 {
                if let Some(s) = self.buru_state_mut(guid) {
                    s.enraged = true;
                    s.transform_ms = 200;
                    s.transition_step = 0;
                }
                // NEEDS-MAP-HELPER: `SetArmor(0)` (cpp 211); no armor writer.
                // `DeleteThreatList` (cpp 212).
                self.delete_threat_list(guid);
                self.remove_auras_due_to_spell(guid, BURU_SPELL_GAIN_SPEED);
                self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 1.0);
                // Fork `SetFacingToObject(victim)` (cpp 217).
                self.set_facing_to_object(guid, victim);
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.melee_enabled = false;
                    ai.combat_movement = false;
                }
                self.attack_stop(guid);
                // Despawn eggs when enraged (cpp 223-233).
                let eggs: [ObjectGuid; 6] = self
                    .buru_state_mut(guid)
                    .map_or([ObjectGuid::EMPTY; 6], |s| s.egg_guids);
                for egg in eggs {
                    if !egg.is_empty() {
                        self.despawn_creature_now(egg, 0);
                    }
                }
                if let Some(s) = self.buru_state_mut(guid) {
                    s.egg_guids = [ObjectGuid::EMPTY; 6];
                }
            } else if self.threat_on(guid, victim) < (f32::MAX / 1000.0) {
                let pool: Vec<ObjectGuid> = self
                    .threat_targets_sorted(guid)
                    .into_iter()
                    .filter(|t| t.is_player() && self.unit_is_alive(*t))
                    .collect();
                if !pool.is_empty() {
                    let hi = u32::try_from(pool.len() - 1).unwrap_or(0);
                    let idx = usize::try_from(self.rng.urand(0, hi)).unwrap_or(0);
                    let target = pool[idx];
                    self.do_script_text(BURU_EMOTE_TARGET, guid, Some(target), -1);
                    // Lock the target with overwhelming threat (cpp 260).
                    self.add_threat(guid, target, f32::MAX);
                    self.remove_auras_due_to_spell(guid, BURU_SPELL_GAIN_SPEED);
                    self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 0.5);
                    if let Some(s) = self.buru_state_mut(guid) {
                        s.speed_ms = 30_000;
                    }
                }
            }
        }
        // Dismember, phase one only (cpp 269-277; fork `<`).
        let enraged = self.buru_state_mut(guid).is_some_and(|s| s.enraged);
        if !enraged {
            let due = self.buru_state_mut(guid).is_some_and(|s| {
                if s.dismember_ms < diff_ms {
                    true
                } else {
                    s.dismember_ms = s.dismember_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if due
                && self.do_cast_spell_if_can(guid, BURU_SPELL_DISMEMBER, CastTarget::Unit(victim))
            {
                if let Some(s) = self.buru_state_mut(guid) {
                    s.dismember_ms = 6000;
                }
            }
        }
        // Creeping plague + hatchling pop, enraged only (cpp 279-299).
        if enraged {
            let due = self.buru_state_mut(guid).is_some_and(|s| {
                if s.plague_ms < diff_ms {
                    true
                } else {
                    s.plague_ms = s.plague_ms.saturating_sub(diff_ms);
                    false
                }
            });
            if due
                && self.do_cast_spell_if_can(guid, BURU_SPELL_CREEPING_PLAGUE, CastTarget::SelfCast)
            {
                if let Some(s) = self.buru_state_mut(guid) {
                    s.plague_ms = 6000;
                }
            }
            let pop = self.buru_state_mut(guid).is_none_or(|s| s.hatch_pop);
            if !pop {
                for spawn in BURU_ADD_SPAWN {
                    if let Some(summoned) = self.summon_creature(
                        BURU_NPC_HATCHLING,
                        Position::new(spawn[0], spawn[1], spawn[2], 0.0),
                        guid,
                        BURU_TEMPSUMMON_TIMED_OOC_DESPAWN,
                        30_000,
                    ) {
                        self.set_in_combat_with_zone(summoned);
                    }
                }
                if let Some(s) = self.buru_state_mut(guid) {
                    s.hatch_pop = true;
                }
            }
        }
        // Gain speed upkeep (cpp 301-308; fork `<`).
        let due = self.buru_state_mut(guid).is_some_and(|s| {
            if s.speed_ms < diff_ms {
                true
            } else {
                s.speed_ms = s.speed_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            let _ = self.cast_spell(
                guid,
                BURU_SPELL_GAIN_SPEED,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.buru_state_mut(guid) {
                s.speed_ms = 30_000;
            }
        }
    }

    /// `mob_buru_eggAI::DamageTaken` (`boss_buru.cpp` 328-336).
    pub(super) fn buru_egg_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let _ = guid;
        let _ = damage;
        // Aggro Buru on taking damage.
        if let Some(buru) = self.instance_get_data64(AQ20_DATA_BURU) {
            if !buru.is_empty() && !self.ai_in_combat(buru) {
                self.set_in_combat_with_zone(buru);
            }
        }
    }

    /// `mob_buru_eggAI::JustDied` (`boss_buru.cpp` 338-350).
    pub(super) fn buru_egg_just_died(&mut self, guid: ObjectGuid) {
        let me = self.unit_position(guid).unwrap_or_default();
        // `CastSpell(self, EXPLODE, false)` (cpp 344): direct, non-triggered.
        let _ = self.cast_spell(
            guid,
            BURU_EGG_SPELL_EXPLODE,
            CastTarget::SelfCast,
            CastOptions {
                triggered: false,
                skip_known: true,
                ..Default::default()
            },
        );
        if let Some(add) = self.summon_creature(
            BURU_EGG_NPC_HATCHLING,
            Position::new(me.x, me.y, me.z, me.o),
            guid,
            BURU_EGG_TEMPSUMMON_TIMED_OOC_DESPAWN,
            30_000,
        ) {
            self.set_in_combat_with_zone(add);
        }
    }

    /// `mob_buru_eggAI::UpdateAI` (`boss_buru.cpp` 352; empty in the fork).
    #[allow(clippy::unused_self)]
    pub(super) fn buru_egg_update(&mut self, _guid: ObjectGuid, _diff_ms: u32) {}

    fn kurinnaxx_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KurinnaxxAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Kurinnaxx(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_kurinnaxxAI::Reset` (`boss_kurinnaxx.cpp` 59-67).
    pub(super) fn kurinnaxx_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.kurinnaxx_state_mut(guid) {
            s.mortal_ms = 7000;
            s.sandtrap_ms = 7000;
            s.clean_trap_ms = 0;
            s.trash_ms = 10_000;
            s.wideslash_ms = 15_000;
            s.enraged = false;
        }
        let _ = guid;
    }

    /// `boss_kurinnaxxAI::JustRespawned` (cpp 69-73).
    pub(super) fn kurinnaxx_just_respawned(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(AQ20_TYPE_KURINNAXX, AQ20_NOT_STARTED);
    }

    /// `boss_kurinnaxxAI::Aggro` (cpp 75-80).
    pub(super) fn kurinnaxx_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        self.instance_set_data(AQ20_TYPE_KURINNAXX, IN_PROGRESS);
    }

    /// `boss_kurinnaxxAI::JustDied` (cpp 82-90).
    pub(super) fn kurinnaxx_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // NEEDS-MAP-HELPER: map-wide Ossirian breach reply
        // (ruins_of_ahnqiraj.cpp:87, speaker-override say);
        // no map-wide speaker override on `Map` (S-42B AQ20 lane).
        self.instance_set_data(AQ20_TYPE_KURINNAXX, DONE);
    }

    /// `boss_kurinnaxxAI::UpdateAI` (cpp 92-162).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn kurinnaxx_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Stale-trap sweep runs before the hostile head (cpp 94-104;
        // fork `<` and the timer is left armed).
        let clean_due = self.kurinnaxx_state_mut(guid).is_some_and(|s| {
            if s.clean_trap_ms < diff_ms {
                true
            } else {
                s.clean_trap_ms = s.clean_trap_ms.saturating_sub(diff_ms);
                false
            }
        });
        if clean_due {
            // Closest `GO_TRAP` (180647) within visibility + `Delete`
            // (cpp 97-101); the despawn anim has no GO helper (remainder).
            let dist = self.config.visibility_distance;
            if let Some(trap) = self.nearest_gameobject_with_entry(guid, KURINNAXX_GO_TRAP, dist) {
                self.despawn_gameobject_now(trap);
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Enrage at 30% (cpp 109-117).
        let enraged = self.kurinnaxx_state_mut(guid).is_none_or(|s| s.enraged);
        if !enraged
            && self.creature_health_percent(guid) <= 30.0
            && self.do_cast_spell_if_can(guid, KURINNAXX_SPELL_ENRAGE, CastTarget::SelfCast)
        {
            self.do_script_text(KURINNAXX_EMOTE_FRENZY, guid, None, -1);
            if let Some(s) = self.kurinnaxx_state_mut(guid) {
                s.enraged = true;
            }
        }
        // Mortal Wound (cpp 119-126; fork `<`).
        let due = self.kurinnaxx_state_mut(guid).is_some_and(|s| {
            if s.mortal_ms < diff_ms {
                true
            } else {
                s.mortal_ms = s.mortal_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due
            && self.do_cast_spell_if_can(
                guid,
                KURINNAXX_SPELL_MORTALWOUND,
                CastTarget::Unit(victim),
            )
        {
            if let Some(s) = self.kurinnaxx_state_mut(guid) {
                s.mortal_ms = 9000;
            }
        }
        // Sand trap on a random target (cpp 128-141; fork `<`).
        let due = self.kurinnaxx_state_mut(guid).is_some_and(|s| {
            if s.sandtrap_ms < diff_ms {
                true
            } else {
                s.sandtrap_ms = s.sandtrap_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            if let Some(target) = self.select_random_hostile(guid) {
                // `SummonGameObject(GO_TRAP, target.x, target.y, target.z,
                // ...)` + `SetOwnerGuid(me)` (cpp 134-135).
                if let Some(tpos) = self.unit_position(target) {
                    if let Some(trap) = self.summon_gameobject(
                        guid,
                        KURINNAXX_GO_TRAP,
                        Position::new(tpos.x, tpos.y, tpos.z, 0.0),
                        [0.0; 4],
                        0,
                        false,
                    ) {
                        self.go_set_owner_guid(trap, guid);
                    }
                }
                let next = self.rng.urand(5100, 7000);
                if let Some(s) = self.kurinnaxx_state_mut(guid) {
                    s.sandtrap_ms = next;
                    s.clean_trap_ms = 5000;
                }
            }
        }
        // Wide Slash (cpp 143-150; fork `<` + `10000 + rand() % 10000`).
        let due = self.kurinnaxx_state_mut(guid).is_some_and(|s| {
            if s.wideslash_ms < diff_ms {
                true
            } else {
                s.wideslash_ms = s.wideslash_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due
            && self.do_cast_spell_if_can(guid, KURINNAXX_SPELL_WIDE_SLASH, CastTarget::Unit(victim))
        {
            let next = 10_000 + self.rng.urand(0, 9_999);
            if let Some(s) = self.kurinnaxx_state_mut(guid) {
                s.wideslash_ms = next;
            }
        }
        // Trash (cpp 152-159; fork `<` + `10000 + rand() % 10000`).
        let due = self.kurinnaxx_state_mut(guid).is_some_and(|s| {
            if s.trash_ms < diff_ms {
                true
            } else {
                s.trash_ms = s.trash_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, KURINNAXX_SPELL_TRASH, CastTarget::Unit(victim)) {
            let next = 10_000 + self.rng.urand(0, 9_999);
            if let Some(s) = self.kurinnaxx_state_mut(guid) {
                s.trash_ms = next;
            }
        }
    }

    fn moam_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MoamAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Moam(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_moamAI::Reset` (`boss_moam.cpp` 61-75).
    pub(super) fn moam_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.moam_state_mut(guid) {
            s.trample_ms = 6000;
            s.summon_fiend_ms = 90_000;
            s.turn_back_ms = 90_000;
            s.drain_ms = 5000;
            s.in_combat = false;
            s.victim_guid = ObjectGuid::EMPTY;
        }
        let _ = guid;
        self.instance_set_data(AQ20_TYPE_MOAM, AQ20_NOT_STARTED);
    }

    /// `boss_moamAI::Aggro` (`boss_moam.cpp` 77-89).
    pub(super) fn moam_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        self.do_script_text(MOAM_EMOTE_AGGRO, guid, None, -1);
        let in_combat = self.moam_state_mut(guid).is_none_or(|s| s.in_combat);
        if !in_combat {
            // `SetPower(POWER_MANA, 0)` (cpp 83).
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_POWER1), 0);
            if let Some(s) = self.moam_state_mut(guid) {
                s.in_combat = true;
            }
        }
        self.instance_set_data(AQ20_TYPE_MOAM, IN_PROGRESS);
    }

    /// `boss_moamAI::JustDied` (`boss_moam.cpp` 91-98).
    pub(super) fn moam_just_died(&mut self, guid: ObjectGuid) {
        // `SummonGameObject(181069, own pos, ...)` + `SetRespawnTime(4d)`
        // (cpp 93-94): the fork's `-1` then overwrite nets to 345600s.
        if let Some(pos) = self.unit_position(guid) {
            self.summon_gameobject(
                guid,
                AQ20_GO_LARGE_OBSIDIAN_CHUNK,
                Position::new(pos.x, pos.y, pos.z, 0.0),
                [0.0; 4],
                AQ20_RESPAWN_FOUR_DAYS,
                false,
            );
        }
        self.instance_set_data(AQ20_TYPE_MOAM, DONE);
    }

    /// `boss_moamAI::JustSummoned` (`boss_moam.cpp` 100-122).
    pub(super) fn moam_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if let Some(target) = self.select_attacking_target(guid, 1, 0, 0) {
            if self.unit_is_alive(target) {
                self.attack_start(created, target);
                let entry = self.creatures.get(&created).map_or(0, |c| c.info.entry);
                if entry == MOAM_NPC_MANA_FIEND {
                    // Teleportation-spell visual (cpp 110).
                    self.send_spell_go_simple(created, MOAM_SPELL_SUMMON_MANA_FIEND, created, 0);
                    return;
                }
            }
        }
        if self.get_hostile_target(guid).is_none() || self.unit_victim(guid).is_none() {
            self.despawn_creature_now(created, 0);
            return;
        }
        self.despawn_creature_now(created, 0);
    }

    /// `boss_moamAI::UpdateAI` (`boss_moam.cpp` 124-203). Mana reads/writes
    /// go through the unit power fields (no power helper on `Map`).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn moam_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork head (cpp 126): targetless ticks pass only in stone form.
        let victim = if self.unit_has_aura(guid, MOAM_SPELL_ENERGIZE) {
            self.unit_victim(guid)
        } else {
            let Some(v) = self.script_combat_drive(guid, true) else {
                return;
            };
            Some(v)
        };
        let Some(victim) = victim else {
            return;
        };
        // Stone-form expiry (cpp 130-148).
        if self.unit_has_aura(guid, MOAM_SPELL_ENERGIZE) {
            if let Some(s) = self.moam_state_mut(guid) {
                s.turn_back_ms = s.turn_back_ms.saturating_sub(diff_ms);
            }
            let mana = self.unit_value_u32(guid, offsets::UNIT_FIELD_POWER1);
            let mana_max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXPOWER1);
            let expired = self
                .moam_state_mut(guid)
                .is_some_and(|s| s.turn_back_ms == 0);
            if mana >= mana_max || expired {
                let memorized = self
                    .moam_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.victim_guid);
                if !memorized.is_empty() && self.unit_is_alive(memorized) {
                    self.attack_start(guid, memorized);
                } else if let Some(random) = self.select_random_hostile(guid) {
                    self.attack_start(guid, random);
                }
                self.remove_auras_due_to_spell(guid, MOAM_SPELL_ENERGIZE);
                // `DoCast(victim, ARCANEERUPTION, true)` (cpp 144).
                let _ = self.cast_spell(
                    guid,
                    MOAM_SPELL_ARCANEERUPTION,
                    CastTarget::Unit(victim),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                self.do_script_text(MOAM_EMOTE_MANA_FULL, guid, None, -1);
                // NEEDS-MAP-HELPER: `SetArmor` restore of the fork default
                // armor (cpp 69 / 146); no armor reader/writer on `Map`.
            }
        }
        if self.unit_has_aura(guid, MOAM_SPELL_ENERGIZE) {
            return;
        }
        // Eruption at full mana outside stone form (cpp 154-158).
        let mana = self.unit_value_u32(guid, offsets::UNIT_FIELD_POWER1);
        let mana_max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXPOWER1);
        if mana == mana_max {
            // `DoCast(victim, ARCANEERUPTION)` (cpp 156).
            let _ = self.cast_spell(
                guid,
                MOAM_SPELL_ARCANEERUPTION,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            self.do_script_text(MOAM_EMOTE_MANA_FULL, guid, None, -1);
        }
        // Energize + fiend wave (cpp 160-182; fork `<`).
        let due = self.moam_state_mut(guid).is_some_and(|s| {
            if s.summon_fiend_ms < diff_ms {
                true
            } else {
                s.summon_fiend_ms = s.summon_fiend_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, MOAM_SPELL_ENERGIZE, CastTarget::SelfCast) {
            // NEEDS-MAP-HELPER: `SetArmor(18000)` (cpp 166); no armor writer.
            let me = self.unit_position(guid).unwrap_or_default();
            for _ in 0..3 {
                self.summon_creature(
                    MOAM_NPC_MANA_FIEND,
                    Position::new(me.x + 2.0, me.y, me.z, me.o),
                    guid,
                    MOAM_TEMPSUMMON_TIMED_OOC_DESPAWN,
                    10_000,
                );
            }
            let hoist87 = self.unit_victim(guid).unwrap_or(ObjectGuid::EMPTY);
            if let Some(s) = self.moam_state_mut(guid) {
                s.summon_fiend_ms = 90_000;
                s.turn_back_ms = 90_000;
                s.victim_guid = hoist87;
            }
            self.attack_stop(guid);
            self.do_script_text(MOAM_EMOTE_DRAIN, guid, None, -1);
        }
        // Trample (cpp 184-191; fork `<`).
        let due = self.moam_state_mut(guid).is_some_and(|s| {
            if s.trample_ms < diff_ms {
                true
            } else {
                s.trample_ms = s.trample_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, MOAM_SPELL_TRAMPLE, CastTarget::Unit(victim)) {
            if let Some(s) = self.moam_state_mut(guid) {
                s.trample_ms = 15_000;
            }
        }
        // Drain Mana (cpp 193-200; fork `<`).
        let due = self.moam_state_mut(guid).is_some_and(|s| {
            if s.drain_ms < diff_ms {
                true
            } else {
                s.drain_ms = s.drain_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            // `DoCast(self, DRAINMANA)` (cpp 196).
            let _ = self.cast_spell(
                guid,
                MOAM_SPELL_DRAINMANA,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.moam_state_mut(guid) {
                s.drain_ms = 7000;
            }
        }
    }

    fn ossirian_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut OssirianAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Ossirian(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_ossirianAI::Reset` (`boss_ossirian.cpp` 91-129).
    pub(super) fn ossirian_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ossirian_state_mut(guid) {
            s.aggro_done = false;
            s.curse_ms = 30_000;
            s.strength_ms = 25_000;
            s.stomp_ms = 25_000;
            s.winds_ms = 20_000;
            s.speed_ms = 10_000;
            s.tmp_threat.clear();
            s.tmp_threat_val.clear();
            s.enraged = true;
        }
        // `DoCast(self, STRENGTH_OF_OSSIRIAN)` (cpp 95): direct,
        // non-triggered.
        let _ = self.cast_spell(
            guid,
            OSSIRIAN_SPELL_STRENGTH,
            CastTarget::SelfCast,
            CastOptions {
                triggered: false,
                skip_known: true,
                ..Default::default()
            },
        );
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 1.0);
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_WALK, 1.0);
        // Tornado sweep (cpp 111-121).
        let tornados: Vec<ObjectGuid> = self
            .ossirian_state_mut(guid)
            .map(|s| s.tornado_guids.clone())
            .unwrap_or_default();
        if let Some(s) = self.ossirian_state_mut(guid) {
            s.tornado_guids.clear();
        }
        for t in tornados {
            if self.creatures.contains_key(&t) {
                self.despawn_creature_now(t, 0);
            }
        }
        // NEEDS-MAP-HELPER: `SetWeather(zone, WEATHER_TYPE_FINE, 0, false)`
        // (cpp 126); no weather setter on `Map`.
        self.instance_set_data(AQ20_TYPE_OSSIRIAN, AQ20_FAIL);
    }

    /// `boss_ossirianAI::SpellHitTarget` (cpp 131-139).
    pub(super) fn ossirian_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != OSSIRIAN_SPELL_ENVELOPING_WINDS {
            return;
        }
        let threat = self.threat_on(guid, target);
        if let Some(s) = self.ossirian_state_mut(guid) {
            s.tmp_threat_val.push(threat);
            s.tmp_threat.push(target);
        }
        self.modify_threat_percent_of(guid, target, -100);
    }

    /// `boss_ossirianAI::SpellHit` (cpp 141-158).
    pub(super) fn ossirian_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        let _ = caster;
        for weakness in OSSIRIAN_SPELL_WEAKNESS {
            if spell_id != weakness {
                continue;
            }
            if let Some(s) = self.ossirian_state_mut(guid) {
                s.strength_ms = 45_000;
            }
            let enraged = self.ossirian_state_mut(guid).is_some_and(|s| s.enraged);
            if enraged || self.unit_has_aura(guid, OSSIRIAN_SPELL_STRENGTH) {
                self.remove_auras_due_to_spell(guid, OSSIRIAN_SPELL_STRENGTH);
                if let Some(s) = self.ossirian_state_mut(guid) {
                    s.enraged = false;
                }
            }
            break;
        }
    }

    /// `boss_ossirianAI::Aggro` (cpp 160-188).
    pub(super) fn ossirian_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(OSSIRIAN_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
        // `DoCast(self, STRENGTH_OF_OSSIRIAN)` (cpp 164).
        let _ = self.cast_spell(
            guid,
            OSSIRIAN_SPELL_STRENGTH,
            CastTarget::SelfCast,
            CastOptions {
                triggered: false,
                skip_known: true,
                ..Default::default()
            },
        );
        for spawn in OSSIRIAN_TORNADO_SPAWN {
            if let Some(tornado) = self.summon_creature(
                OSSIRIAN_NPC_TORNADO,
                Position::new(spawn[0], spawn[1], spawn[2], 0.0),
                guid,
                OSSIRIAN_TEMPSUMMON_MANUAL_DESPAWN,
                0,
            ) {
                // `CastSpell(self, SANDSTORM, true)` (cpp 170).
                let _ = self.cast_spell(
                    tornado,
                    OSSIRIAN_SPELL_SANDSTORM,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                let flags = self.object_get_field(tornado, offsets::UNIT_FIELD_FLAGS);
                self.object_set_field(
                    tornado,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags | OSSIRIAN_UNIT_FLAG_NOT_SELECTABLE,
                );
                if let Some(v) = self.unit_victim(guid) {
                    self.attack_start(tornado, v);
                }
                if let Some(s) = self.ossirian_state_mut(guid) {
                    s.tornado_guids.push(tornado);
                }
            }
        }
        let first = self.ossirian_state_mut(guid).is_none_or(|s| s.aggro_done);
        if !first {
            if let Some(s) = self.ossirian_state_mut(guid) {
                s.aggro_done = true;
                s.speed_ms = 10_000;
            }
            // NEEDS-MAP-HELPER: `SpawnNewCrystals(ObjectGuid())` instance
            // script (cpp 181); no crystal surface on `Map`.
        }
        // NEEDS-MAP-HELPER: `SetWeather(zone, WEATHER_TYPE_STORM, 1, false)`
        // (cpp 185); no weather setter on `Map`.
        self.instance_set_data(AQ20_TYPE_OSSIRIAN, IN_PROGRESS);
    }

    /// `boss_ossirianAI::JustDied` (cpp 190-205).
    pub(super) fn ossirian_just_died(&mut self, guid: ObjectGuid) {
        self.do_script_text(OSSIRIAN_SAY_DEATH, guid, None, -1);
        let tornados: Vec<ObjectGuid> = self
            .ossirian_state_mut(guid)
            .map(|s| s.tornado_guids.clone())
            .unwrap_or_default();
        if let Some(s) = self.ossirian_state_mut(guid) {
            s.tornado_guids.clear();
        }
        for t in tornados {
            if self.creatures.contains_key(&t) {
                self.despawn_creature_now(t, 0);
            }
        }
        self.instance_set_data(AQ20_TYPE_OSSIRIAN, DONE);
    }

    /// `boss_ossirianAI::KilledUnit` (cpp 207-211).
    pub(super) fn ossirian_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if victim.is_player() {
            self.do_script_text(OSSIRIAN_SAY_SLAY, guid, None, -1);
        }
    }

    /// `boss_ossirianAI::UpdateAI` (cpp 213-278).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn ossirian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Curse of Tongues (cpp 218-224; fork `<` + `10000 + rand()%10000`).
        let due = self.ossirian_state_mut(guid).is_some_and(|s| {
            if s.curse_ms < diff_ms {
                true
            } else {
                s.curse_ms = s.curse_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due
            && self.do_cast_spell_if_can(
                guid,
                OSSIRIAN_SPELL_CURSE_OF_TONGUES,
                CastTarget::Unit(victim),
            )
        {
            let next = 10_000 + self.rng.urand(0, 9_999);
            if let Some(s) = self.ossirian_state_mut(guid) {
                s.curse_ms = next;
            }
        }
        // Run-speed ramp (cpp 226-230; fork `>=` with no else arm: once the
        // timer drops below `diff` it freezes with the last rate).
        let rate = self.ossirian_state_mut(guid).and_then(|s| {
            if s.speed_ms >= diff_ms {
                s.speed_ms -= diff_ms;
                Some(2.0 - (s.speed_ms as f32) / 10_000.0)
            } else {
                None
            }
        });
        if let Some(rate) = rate {
            self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, rate);
        }
        // Strength of Ossirian re-cast (cpp 232-240; fork `<` with the
        // decrement in the else arm, so the timer also ticks while enraged).
        let strength_due = self
            .ossirian_state_mut(guid)
            .is_some_and(|s| !s.enraged && s.strength_ms < diff_ms);
        if strength_due {
            if self.do_cast_spell_if_can(guid, OSSIRIAN_SPELL_STRENGTH, CastTarget::SelfCast) {
                if let Some(s) = self.ossirian_state_mut(guid) {
                    s.enraged = true;
                }
            }
        } else if let Some(s) = self.ossirian_state_mut(guid) {
            // Fork decrements whenever the cast arm is skipped, enraged or
            // not (cpp 239).
            s.strength_ms = s.strength_ms.saturating_sub(diff_ms);
        }
        // War Stomp (cpp 242-248; fork `<` + `25000 + rand()%10000`).
        let due = self.ossirian_state_mut(guid).is_some_and(|s| {
            if s.stomp_ms < diff_ms {
                true
            } else {
                s.stomp_ms = s.stomp_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, OSSIRIAN_SPELL_WAR_STOMP, CastTarget::SelfCast) {
            let next = 25_000 + self.rng.urand(0, 9_999);
            if let Some(s) = self.ossirian_state_mut(guid) {
                s.stomp_ms = next;
            }
        }
        // Enveloping Winds (cpp 250-256; fork `<`).
        let due = self.ossirian_state_mut(guid).is_some_and(|s| {
            if s.winds_ms < diff_ms {
                true
            } else {
                s.winds_ms = s.winds_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due
            && self.do_cast_spell_if_can(
                guid,
                OSSIRIAN_SPELL_ENVELOPING_WINDS,
                CastTarget::Unit(victim),
            )
        {
            if let Some(s) = self.ossirian_state_mut(guid) {
                s.winds_ms = 15_000;
            }
        }
        // Parked-threat restore (cpp 258-275).
        let pending: Vec<(ObjectGuid, f32)> = self
            .ossirian_state_mut(guid)
            .map(|s| {
                s.tmp_threat
                    .clone()
                    .into_iter()
                    .zip(s.tmp_threat_val.clone())
                    .collect()
            })
            .unwrap_or_default();
        if let Some(s) = self.ossirian_state_mut(guid) {
            s.tmp_threat.clear();
            s.tmp_threat_val.clear();
        }
        for (unit, value) in pending {
            if !self.unit_is_alive(unit) {
                continue;
            }
            if self.unit_has_aura(unit, OSSIRIAN_SPELL_ENVELOPING_WINDS) {
                // Fork `continue` keeps aura'd entries parked (cpp 268).
                if let Some(s) = self.ossirian_state_mut(guid) {
                    s.tmp_threat.push(unit);
                    s.tmp_threat_val.push(value);
                }
                continue;
            }
            self.add_threat(guid, unit, value);
        }
    }

    fn generic_random_move_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut GenericRandomMoveAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::GenericRandomMove(s)) => Some(s),
            _ => None,
        }
    }

    /// `generic_random_moveAI::Reset` (`boss_ossirian.cpp` 289-293).
    pub(super) fn generic_random_move_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.generic_random_move_state_mut(guid) {
            s.timer_ms = 5000;
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `generic_random_moveAI::Aggro` (cpp 198).
    pub(super) fn generic_random_move_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `generic_random_moveAI::UpdateAI` (cpp 200-206, 295-328).
    pub(super) fn generic_random_move_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = self.generic_random_move_state_mut(guid).is_some_and(|s| {
            if s.timer_ms < diff_ms {
                true
            } else {
                s.timer_ms = s.timer_ms.saturating_sub(diff_ms);
                false
            }
        });
        if !due {
            return;
        }
        if self.rng.urand(0, 2) == 0 {
            let me = self.unit_position(guid).unwrap_or_default();
            let pool: Vec<ObjectGuid> = self
                .players
                .keys()
                .copied()
                .filter(|p| {
                    let Some(pos) = self.unit_position(*p) else {
                        return false;
                    };
                    let dx = pos.x - me.x;
                    let dy = pos.y - me.y;
                    dx * dx + dy * dy
                        <= GENERIC_RANDOM_MOVE_VISIBILITY_RANGE
                            * GENERIC_RANDOM_MOVE_VISIBILITY_RANGE
                        && self.unit_is_alive(*p)
                })
                .collect();
            if !pool.is_empty() {
                let hi = u32::try_from(pool.len() - 1).unwrap_or(0);
                let idx = usize::try_from(self.rng.urand(0, hi)).unwrap_or(0);
                if let Some(dest) = self.unit_position(pool[idx]) {
                    // NEEDS-MAP-HELPER: fork pushes a raw `MonsterMove`
                    // (cpp 311); transcribed as a point move.
                    self.creature_move_point(guid, 0, dest, 0, 0.0, 0.0);
                }
                let next = self.rng.urand(5000, 20_000);
                if let Some(s) = self.generic_random_move_state_mut(guid) {
                    s.timer_ms = next;
                }
            }
        } else if self.rng.urand(0, 3) != 0 {
            if let Some(here) = self.unit_position(guid) {
                if let Some(dest) = self.random_point(here, 50.0) {
                    // NEEDS-MAP-HELPER: fork pushes a raw `MonsterMove`
                    // (cpp 321); transcribed as a point move.
                    self.creature_move_point(guid, 0, dest, 0, 0.0, 0.0);
                }
            }
            let next = self.rng.urand(3000, 10_000);
            if let Some(s) = self.generic_random_move_state_mut(guid) {
                s.timer_ms = next;
            }
        }
        // Fork unconditional tail (cpp 324).
        if let Some(s) = self.generic_random_move_state_mut(guid) {
            s.timer_ms = 2000;
        }
    }

    fn sandstalker_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SandstalkerAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Sandstalker(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_sandstalkerAI::Reset` (`npc_sandstalker.cpp` 19-23).
    pub(super) fn sandstalker_reset(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `EnterVanish` (cpp 21); no stealth helper.
        if let Some(s) = self.sandstalker_state_mut(guid) {
            s.burrow_ms = 5000;
        }
    }

    /// `npc_sandstalkerAI::Aggro` (cpp 25-30).
    pub(super) fn sandstalker_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let vanish_target = self.select_random_hostile(guid);
        // NEEDS-MAP-HELPER: `LeaveVanish` + `Ambush(target, SPELL_BURROW)`
        // (cpp 28-29); no stealth/ambush helpers on `Map`.
        let _ = vanish_target;
    }

    /// `npc_sandstalkerAI::JustDied` (cpp 32).
    #[allow(clippy::unused_self)]
    pub(super) fn sandstalker_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // NEEDS-MAP-HELPER: `LeaveVanish` (cpp 32); no stealth helper.
    }

    /// `npc_sandstalkerAI::JustReachedHome` (cpp 17).
    #[allow(clippy::unused_self)]
    pub(super) fn sandstalker_just_reached_home(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // NEEDS-MAP-HELPER: `EnterVanish` (cpp 17); no stealth helper.
    }

    /// `npc_sandstalkerAI::UpdateAI` (cpp 34-51; no hostile head: the
    /// out-of-combat vanish upkeep runs targetless).
    pub(super) fn sandstalker_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.ai_in_combat(guid) {
            // NEEDS-MAP-HELPER: `EnterVanish` (cpp 38); no stealth helper.
        }
        let due = self.sandstalker_state_mut(guid).is_some_and(|s| {
            if s.burrow_ms < diff_ms {
                true
            } else {
                s.burrow_ms = s.burrow_ms.saturating_sub(diff_ms);
                false
            }
        });
        if !due {
            return;
        }
        // NEEDS-MAP-HELPER: `EnterVanish` (cpp 41); no stealth helper.
        let vanish_target = self.select_random_hostile(guid);
        // NEEDS-MAP-HELPER: `LeaveVanish` + `Ambush(target, SPELL_BURROW)`
        // (cpp 42-44); no stealth/ambush helpers on `Map`.
        let _ = vanish_target;
        let next = self.rng.urand(5000, 10_000);
        if let Some(s) = self.sandstalker_state_mut(guid) {
            s.burrow_ms = next;
        }
    }

    fn anubisath_guardian_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut AnubisathGuardianAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::AnubisathGuardian(s)) => Some(s),
            _ => None,
        }
    }

    /// `mob_anubisath_guardianAI::Reset` (`ruins_of_ahnqiraj.cpp` 74-91;
    /// the `urand` option rolls live here, herod pattern).
    pub(super) fn anubisath_guardian_reset(&mut self, guid: ObjectGuid) {
        let roll1 = self.rng.urand(0, 1);
        let roll2 = self.rng.urand(0, 1);
        let roll3 = self.rng.urand(0, 1);
        let roll4 = self.rng.urand(0, 1);
        let roll5 = self.rng.urand(0, 1);
        if let Some(s) = self.anubisath_guardian_state_mut(guid) {
            s.spell1_id = if roll1 == 0 {
                ANUBISATH_SPELL_METEOR
            } else {
                ANUBISATH_SPELL_PLAGUE
            };
            s.spell2_id = if roll2 == 0 {
                ANUBISATH_SPELL_SHADOW_STORM
            } else {
                ANUBISATH_SPELL_THUNDER_CLAP
            };
            s.spell3_id = if roll3 == 0 {
                ANUBISATH_SPELL_REFLECT_ARFR
            } else {
                ANUBISATH_SPELL_REFLECT_FSSH
            };
            s.spell4_id = if roll4 == 0 {
                ANUBISATH_SPELL_ENRAGE
            } else {
                ANUBISATH_SPELL_INIT_EXPLODE
            };
            s.summon_entry = if roll5 == 0 {
                ANUBISATH_NPC_WARRIOR
            } else {
                ANUBISATH_NPC_SWARM
            };
            s.spell1_ms = 10_000;
            s.spell2_ms = 20_000;
            s.summon_ms = 10_000;
            s.enraged = false;
            s.exploding = false;
            s.summon_count = 0;
            s.explode_ms = 6000;
        }
        self.remove_all_auras(guid);
    }

    /// `mob_anubisath_guardianAI::JustDied` (cpp 93-97).
    pub(super) fn anubisath_guardian_just_died(&mut self, guid: ObjectGuid) {
        // Same small-chunk shape as Moam above (cpp 95-96).
        if let Some(pos) = self.unit_position(guid) {
            self.summon_gameobject(
                guid,
                AQ20_GO_SMALL_OBSIDIAN_CHUNK,
                Position::new(pos.x, pos.y, pos.z, 0.0),
                [0.0; 4],
                AQ20_RESPAWN_FOUR_DAYS,
                false,
            );
        }
    }

    /// `mob_anubisath_guardianAI::Aggro` (cpp 99).
    pub(super) fn anubisath_guardian_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let spell3 = self
            .anubisath_guardian_state_mut(guid)
            .map_or(0, |s| s.spell3_id);
        // `DoCast(self, spell3)` (cpp 99): direct, non-triggered.
        let _ = self.cast_spell(
            guid,
            spell3,
            CastTarget::SelfCast,
            CastOptions {
                triggered: false,
                skip_known: true,
                ..Default::default()
            },
        );
    }

    /// `mob_anubisath_guardianAI::JustSummoned` (cpp 101-105).
    pub(super) fn anubisath_guardian_just_summoned(
        &mut self,
        guid: ObjectGuid,
        created: ObjectGuid,
    ) {
        if let Some(victim) = self.unit_victim(guid) {
            self.attack_start(created, victim);
        }
        if let Some(s) = self.anubisath_guardian_state_mut(guid) {
            s.summon_count = s.summon_count.saturating_add(1);
        }
    }

    /// `mob_anubisath_guardianAI::SummonedCreatureDespawn` (cpp 107).
    pub(super) fn anubisath_guardian_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        _despawned: ObjectGuid,
    ) {
        if let Some(s) = self.anubisath_guardian_state_mut(guid) {
            s.summon_count = s.summon_count.saturating_sub(1);
        }
    }

    /// `mob_anubisath_guardianAI::DamageTaken` (cpp 109-126).
    pub(super) fn anubisath_guardian_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let _ = damage;
        let enraged = self
            .anubisath_guardian_state_mut(guid)
            .is_none_or(|s| s.enraged);
        if enraged || self.creature_health_percent(guid) >= 10.0 {
            return;
        }
        let spell4 = self
            .anubisath_guardian_state_mut(guid)
            .map_or(0, |s| s.spell4_id);
        if spell4 == ANUBISATH_SPELL_ENRAGE {
            // `DoCast(victim, ENRAGE)` (cpp 115).
            if let Some(victim) = self.unit_victim(guid) {
                let _ = self.cast_spell(
                    guid,
                    spell4,
                    CastTarget::Unit(victim),
                    CastOptions {
                        triggered: false,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
            self.do_script_text(ANUBISATH_EMOTE_FRENZY, guid, None, -1);
            if let Some(s) = self.anubisath_guardian_state_mut(guid) {
                s.enraged = true;
            }
        } else {
            // `CastSpell(self, INIT_EXPLODE, false)` (cpp 121).
            let _ = self.cast_spell(
                guid,
                spell4,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.anubisath_guardian_state_mut(guid) {
                s.exploding = true;
                s.explode_ms = 6000;
            }
        }
    }

    /// `mob_anubisath_guardianAI::UpdateAI` (cpp 128-180).
    pub(super) fn anubisath_guardian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Explode upkeep (cpp 133-139; fork decrements the timer even while
        // not exploding, and the `<` arm requires the flag too).
        let (exploding, explode_due) = self
            .anubisath_guardian_state_mut(guid)
            .map_or((false, false), |s| (s.exploding, s.explode_ms < diff_ms));
        if explode_due && exploding {
            if self.do_cast_spell_if_can(guid, ANUBISATH_SPELL_EXPLODE, CastTarget::SelfCast) {
                if let Some(s) = self.anubisath_guardian_state_mut(guid) {
                    s.explode_ms = 15_000;
                }
            }
        } else if let Some(s) = self.anubisath_guardian_state_mut(guid) {
            s.explode_ms = s.explode_ms.saturating_sub(diff_ms);
        }
        // Random-target spell1 with send-spell-go visual (cpp 142-156).
        let spell1 = self
            .anubisath_guardian_state_mut(guid)
            .map_or(0, |s| s.spell1_id);
        let spell1_due = self.anubisath_guardian_state_mut(guid).is_some_and(|s| {
            if s.spell1_ms < diff_ms {
                true
            } else {
                s.spell1_ms = s.spell1_ms.saturating_sub(diff_ms);
                false
            }
        });
        if spell1_due {
            if let Some(unit) = self.select_random_hostile(guid) {
                // Creature-to-visual `SendSpellGo` (cpp 148).
                self.send_spell_go_simple(guid, spell1, guid, 0);
                if self.do_cast_spell_if_can(guid, spell1, CastTarget::Unit(unit)) {
                    if let Some(s) = self.anubisath_guardian_state_mut(guid) {
                        s.spell1_ms = 15_000;
                    }
                }
            }
        }
        // Spell2 on the victim (cpp 158-164; fork `<`).
        let spell2 = self
            .anubisath_guardian_state_mut(guid)
            .map_or(0, |s| s.spell2_id);
        let spell2_due = self.anubisath_guardian_state_mut(guid).is_some_and(|s| {
            if s.spell2_ms < diff_ms {
                true
            } else {
                s.spell2_ms = s.spell2_ms.saturating_sub(diff_ms);
                false
            }
        });
        if spell2_due && self.do_cast_spell_if_can(guid, spell2, CastTarget::Unit(victim)) {
            if let Some(s) = self.anubisath_guardian_state_mut(guid) {
                s.spell2_ms = 15_000;
            }
        }
        // Summon upkeep, at most 4 live (cpp 166-177; fork `<`, reset
        // unconditionally after the check).
        let summon_entry = self
            .anubisath_guardian_state_mut(guid)
            .map_or(0, |s| s.summon_entry);
        let (summon_count, summon_due) =
            self.anubisath_guardian_state_mut(guid)
                .map_or((4, false), |s| {
                    (
                        s.summon_count,
                        if s.summon_ms < diff_ms {
                            true
                        } else {
                            s.summon_ms = s.summon_ms.saturating_sub(diff_ms);
                            false
                        },
                    )
                });
        if summon_due {
            if summon_count < 4 {
                let me = self.unit_position(guid).unwrap_or_default();
                self.summon_creature(
                    summon_entry,
                    Position::new(me.x, me.y, me.z, me.o),
                    guid,
                    ANUBISATH_TEMPSUMMON_TIMED_DESPAWN,
                    60_000,
                );
                // Teleportation-spell visual (cpp 172).
                self.send_spell_go_simple(guid, ANUBISATH_SPELL_SUMMON_VISUAL, guid, 0);
            }
            if let Some(s) = self.anubisath_guardian_state_mut(guid) {
                s.summon_ms = 15_000;
            }
        }
    }

    /// `OssirianTornadoAI::Reset` (`ruins_of_ahnqiraj.cpp` 183-196; the ctor
    /// aura/wander setup runs here too since reset re-fires on evade).
    pub(super) fn ossirian_tornado_reset(&mut self, guid: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
        // `CastSpell(self, 25160, false)` + `CastSpell(self, 10092, false)`
        // (cpp 188-189): direct, non-triggered.
        for spell in [TORNADO_SPELL_SANDSTORM, TORNADO_SPELL_AURA] {
            let _ = self.cast_spell(
                guid,
                spell,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        // `SetDefaultMovementType(RANDOM)` + `SetWanderDistance(55.0)` +
        // motion `Initialize` (cpp 190-192).
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.default_movement_type = crate::motion::RANDOM_MOTION_TYPE;
            c.wander_distance = 55.0;
        }
        self.motion_clear(guid);
    }

    /// `OssirianTornadoAI::Aggro` (cpp 198).
    pub(super) fn ossirian_tornado_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `OssirianTornadoAI::UpdateAI` (cpp 200-206; stateless).
    pub(super) fn ossirian_tornado_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let _ = diff_ms;
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    fn flesh_hunter_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut FleshHunterAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::FleshHunter(s)) => Some(s),
            _ => None,
        }
    }

    /// `mob_flesh_hunterAI::Reset` (`ruins_of_ahnqiraj.cpp` 236-246).
    pub(super) fn flesh_hunter_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.flesh_hunter_state_mut(guid) {
            s.poison_ms = 3000;
            s.trash_ms = 5000;
            s.consume_ms = 3000;
            s.consume_dmg_ms = 1000;
            s.consume_victim = ObjectGuid::EMPTY;
            s.consumed_charged = false;
        }
        let _ = guid;
    }

    /// `mob_flesh_hunterAI::Aggro` (cpp 248).
    pub(super) fn flesh_hunter_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `mob_flesh_hunterAI::KilledUnit` (cpp 266-270).
    pub(super) fn flesh_hunter_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let consumed = self
            .flesh_hunter_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.consume_victim);
        if victim == consumed {
            // `DoCast(self, CONSUME_HEAL)` (cpp 269).
            let _ = self.cast_spell(
                guid,
                FLESH_HUNTER_SPELL_CONSUME_HEAL,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `mob_flesh_hunterAI::UpdateAI` (cpp 272-352).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn flesh_hunter_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Poison Bolt on a random target (cpp 277-287; fork `<`).
        let due = self.flesh_hunter_state_mut(guid).is_some_and(|s| {
            if s.poison_ms < diff_ms {
                true
            } else {
                s.poison_ms = s.poison_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    FLESH_HUNTER_SPELL_POISON_BOLT,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.flesh_hunter_state_mut(guid) {
                        s.poison_ms = 3000;
                    }
                }
            }
        }
        // Consume the top-aggro target (cpp 288-301; fork `<`).
        let due = self.flesh_hunter_state_mut(guid).is_some_and(|s| {
            if s.consume_ms < diff_ms {
                true
            } else {
                s.consume_ms = s.consume_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            if let Some(target) = self.select_attacking_target(guid, 1, 0, 0) {
                if self.do_cast_spell_if_can(
                    guid,
                    FLESH_HUNTER_SPELL_CONSUME,
                    CastTarget::Unit(target),
                ) {
                    if let Some(s) = self.flesh_hunter_state_mut(guid) {
                        s.consume_victim = target;
                        s.consume_ms = 30_000;
                    }
                }
            }
        }
        // Consume-victim drain (cpp 303-341).
        let (consume_victim, charged) = self
            .flesh_hunter_state_mut(guid)
            .map_or((ObjectGuid::EMPTY, false), |s| {
                (s.consume_victim, s.consumed_charged)
            });
        if !consume_victim.is_empty() {
            if self.unit_has_aura(consume_victim, FLESH_HUNTER_SPELL_CONSUME) {
                let due = self.flesh_hunter_state_mut(guid).is_some_and(|s| {
                    if s.consume_dmg_ms < diff_ms {
                        true
                    } else {
                        s.consume_dmg_ms = s.consume_dmg_ms.saturating_sub(diff_ms);
                        false
                    }
                });
                if due
                    && self.do_cast_spell_if_can(
                        guid,
                        FLESH_HUNTER_SPELL_CONSUME_DMG,
                        CastTarget::Unit(consume_victim),
                    )
                {
                    // `GetMotionMaster()->Initialize()` (cpp 312): re-init
                    // the motion stack (reset bottom generator).
                    self.motion_clear(guid);
                    self.modify_threat_percent_of(guid, consume_victim, -100);
                    if let Some(s) = self.flesh_hunter_state_mut(guid) {
                        s.consume_dmg_ms = 1000;
                        s.consumed_charged = true;
                    }
                    // `SetHealth(GetHealth - GetMaxHealth / 10)` (cpp 317).
                    let cur = self.unit_value_u32(consume_victim, offsets::UNIT_FIELD_HEALTH);
                    let max = self.unit_value_u32(consume_victim, offsets::UNIT_FIELD_MAXHEALTH);
                    let less = cur.saturating_sub(max / 10);
                    let _ = self.object_set_field(
                        consume_victim,
                        u32::from(offsets::UNIT_FIELD_HEALTH),
                        less,
                    );
                }
                if !self.unit_is_alive(consume_victim) {
                    if let Some(target) = self.select_random_hostile(guid) {
                        self.creature_move_chase(guid, target, 0.0, 0.0);
                    }
                    // `SetHealth(GetMaxHealth())` (cpp 327).
                    let maxh = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
                    let _ =
                        self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), maxh);
                }
            } else if self.unit_is_alive(consume_victim)
                && charged
                && self.do_cast_spell_if_can(
                    guid,
                    FLESH_HUNTER_SPELL_SPLIT,
                    CastTarget::Unit(consume_victim),
                )
            {
                if let Some(s) = self.flesh_hunter_state_mut(guid) {
                    s.consumed_charged = false;
                }
                if let Some(v) = self.unit_victim(guid) {
                    self.creature_move_chase(guid, v, 0.0, 0.0);
                }
            }
        }
        // Trash (cpp 343-349; fork `<` + `5000 + rand() % 2000`).
        let due = self.flesh_hunter_state_mut(guid).is_some_and(|s| {
            if s.trash_ms < diff_ms {
                true
            } else {
                s.trash_ms = s.trash_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due
            && self.do_cast_spell_if_can(guid, FLESH_HUNTER_SPELL_TRASH, CastTarget::Unit(victim))
        {
            let next = 5000 + self.rng.urand(0, 1999);
            if let Some(s) = self.flesh_hunter_state_mut(guid) {
                s.trash_ms = next;
            }
        }
    }

    fn obsidian_destroyer_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut ObsidianDestroyerAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::ObsidianDestroyer(s)) => Some(s),
            _ => None,
        }
    }

    /// `ObsidianDestroyerAI::Reset` (`ruins_of_ahnqiraj.cpp` 369-375).
    pub(super) fn obsidian_destroyer_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.obsidian_destroyer_state_mut(guid) {
            s.drain_ms = 7000;
            s.in_combat = false;
        }
        // `SetPower(POWER_MANA, 0)` (cpp 372).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_POWER1), 0);
    }

    /// `ObsidianDestroyerAI::Aggro` (cpp 377-385).
    pub(super) fn obsidian_destroyer_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        let in_combat = self
            .obsidian_destroyer_state_mut(guid)
            .is_none_or(|s| s.in_combat);
        if !in_combat {
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_POWER1), 0);
            if let Some(s) = self.obsidian_destroyer_state_mut(guid) {
                s.in_combat = true;
            }
        }
    }

    /// `ObsidianDestroyerAI::JustDied` (cpp 387-391).
    pub(super) fn obsidian_destroyer_just_died(&mut self, guid: ObjectGuid) {
        // Same small-chunk shape as Moam above (cpp 389-390).
        if let Some(pos) = self.unit_position(guid) {
            self.summon_gameobject(
                guid,
                AQ20_GO_SMALL_OBSIDIAN_CHUNK,
                Position::new(pos.x, pos.y, pos.z, 0.0),
                [0.0; 4],
                AQ20_RESPAWN_FOUR_DAYS,
                false,
            );
        }
    }

    /// `ObsidianDestroyerAI::UpdateAI` (cpp 393-411).
    pub(super) fn obsidian_destroyer_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let in_combat = self
            .obsidian_destroyer_state_mut(guid)
            .is_some_and(|s| s.in_combat);
        let mana = self.unit_value_u32(guid, offsets::UNIT_FIELD_POWER1);
        let mana_max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXPOWER1);
        if mana >= mana_max && in_combat {
            // `DoCast(self, PURGE, true)` (cpp 399).
            let _ = self.cast_spell(
                guid,
                OBSIDIAN_SPELL_PURGE,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        let due = self.obsidian_destroyer_state_mut(guid).is_some_and(|s| {
            if s.drain_ms < diff_ms {
                true
            } else {
                s.drain_ms = s.drain_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            // `DoCast(self, DRAINMANA)` (cpp 405).
            let _ = self.cast_spell(
                guid,
                OBSIDIAN_SPELL_DRAINMANA,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.obsidian_destroyer_state_mut(guid) {
                s.drain_ms = 7000;
            }
        }
    }

    fn hive_zara_soldier_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HiveZaraSoldierAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::HiveZaraSoldier(s)) => Some(s),
            _ => None,
        }
    }

    /// `HiveZaraSoldierAI::Reset` (`ruins_of_ahnqiraj.cpp` 428-432).
    pub(super) fn hive_zara_soldier_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.hive_zara_soldier_state_mut(guid) {
            s.venom_ms = 5000;
            s.retaliation = false;
        }
        let _ = guid;
    }

    /// `HiveZaraSoldierAI::Aggro` (cpp 434).
    pub(super) fn hive_zara_soldier_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `HiveZaraSoldierAI::UpdateAI` (cpp 436-463).
    pub(super) fn hive_zara_soldier_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Venom Spit on a random target (cpp 441-448; fork `<`).
        let due = self.hive_zara_soldier_state_mut(guid).is_some_and(|s| {
            if s.venom_ms < diff_ms {
                true
            } else {
                s.venom_ms = s.venom_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(
                    guid,
                    SOLDIER_SPELL_VENOM_SPIT,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(5000, 10_000);
                    if let Some(s) = self.hive_zara_soldier_state_mut(guid) {
                        s.venom_ms = next;
                    }
                }
            }
        }
        // Retaliation below 20% (cpp 450-460; the fork repeats the block
        // verbatim, transcribed once).
        let retaliated = self
            .hive_zara_soldier_state_mut(guid)
            .is_none_or(|s| s.retaliation);
        if !retaliated && self.creature_health_percent(guid) < 20.0 {
            // `CastSpell(self, RETALIATION, false)` (cpp 453): direct,
            // non-triggered.
            let _ = self.cast_spell(
                guid,
                SOLDIER_SPELL_RETALIATION,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
            if let Some(s) = self.hive_zara_soldier_state_mut(guid) {
                s.retaliation = true;
            }
        }
    }

    fn silicate_feeder_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SilicateFeederAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::SilicateFeeder(s)) => Some(s),
            _ => None,
        }
    }

    /// `SilicateFeederAI::Reset` (`ruins_of_ahnqiraj.cpp` 479-483).
    pub(super) fn silicate_feeder_reset(&mut self, guid: ObjectGuid) {
        // Fork `SetFactionTemplateId(7)` (cpp 481).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 7);
        if let Some(s) = self.silicate_feeder_state_mut(guid) {
            s.attacked = false;
        }
        let _ = guid;
    }

    /// `SilicateFeederAI::JustDied` (cpp 485).
    pub(super) fn silicate_feeder_just_died(&mut self, guid: ObjectGuid) {
        let _ =
            self.do_cast_spell_if_can(guid, SILICATE_SPELL_CLOUD_OF_DISEASE, CastTarget::SelfCast);
    }

    /// `SilicateFeederAI::UpdateAI` (cpp 487-500).
    pub(super) fn silicate_feeder_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let _ = diff_ms;
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let attacked = self
            .silicate_feeder_state_mut(guid)
            .is_none_or(|s| s.attacked);
        if !attacked {
            // Fork `SetFactionTemplateId(14)` (cpp 494).
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 14);
            self.set_in_combat_with_zone(guid);
            if let Some(s) = self.silicate_feeder_state_mut(guid) {
                s.attacked = true;
            }
        }
    }

    fn qiraji_swarmguard_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut QirajiSwarmguardAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::QirajiSwarmguard(s)) => Some(s),
            _ => None,
        }
    }

    /// `QirajiSwarmguardAI::Reset` (`ruins_of_ahnqiraj.cpp` 515).
    pub(super) fn qiraji_swarmguard_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.qiraji_swarmguard_state_mut(guid) {
            s.sunder_ms = 2000;
        }
        let _ = guid;
    }

    /// `QirajiSwarmguardAI::Aggro` (cpp 517).
    pub(super) fn qiraji_swarmguard_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `QirajiSwarmguardAI::UpdateAI` (cpp 519-537).
    pub(super) fn qiraji_swarmguard_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Fork walk gate (ruins_of_ahnqiraj.cpp:521).
        let walking = self
            .unit_base(guid)
            .is_some_and(|u| u.world.movement_info.flags.has(MovementFlags::WALK_MODE));
        if walking {
            self.set_walk(guid, false);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = self.qiraji_swarmguard_state_mut(guid).is_some_and(|s| {
            if s.sunder_ms < diff_ms {
                true
            } else {
                s.sunder_ms = s.sunder_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due
            && self.do_cast_spell_if_can(
                guid,
                SWARMGUARD_SPELL_SUNDERING_CLEAVE,
                CastTarget::Unit(victim),
            )
        {
            let next = self.rng.urand(8000, 12_000);
            if let Some(s) = self.qiraji_swarmguard_state_mut(guid) {
                s.sunder_ms = next;
            }
        }
    }

    fn qiraji_gladiator_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut QirajiGladiatorAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::QirajiGladiator(s)) => Some(s),
            _ => None,
        }
    }

    /// `QirajiGladiatorAI::Reset` (`ruins_of_ahnqiraj.cpp` 561-568).
    pub(super) fn qiraji_gladiator_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.qiraji_gladiator_state_mut(guid) {
            s.trample_ms = 4000;
            s.uppercut_ms = 9000;
            s.enraged = false;
        }
        self.instance_set_data(AQ20_TYPE_QIRAJI_GLADIATOR, 0);
        let _ = guid;
    }

    /// `QirajiGladiatorAI::Aggro` (cpp 570-575).
    pub(super) fn qiraji_gladiator_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(AQ20_TYPE_QIRAJI_GLADIATOR, 0);
        self.set_in_combat_with_zone(guid);
    }

    /// `QirajiGladiatorAI::JustDied` (cpp 577-581).
    pub(super) fn qiraji_gladiator_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(AQ20_TYPE_QIRAJI_GLADIATOR, 1);
        let _ = guid;
    }

    /// `QirajiGladiatorAI::UpdateAI` (cpp 583-611).
    pub(super) fn qiraji_gladiator_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // A fallen gladiator enrages its mate (cpp 588-592).
        let enraged = self
            .qiraji_gladiator_state_mut(guid)
            .is_none_or(|s| s.enraged);
        if self
            .instance_get_data(AQ20_TYPE_QIRAJI_GLADIATOR)
            .unwrap_or(0)
            > 0
            && !enraged
            && self.do_cast_spell_if_can(guid, GLADIATOR_SPELL_VENGEANCE, CastTarget::SelfCast)
        {
            if let Some(s) = self.qiraji_gladiator_state_mut(guid) {
                s.enraged = true;
            }
        }
        // Trample (cpp 594-600; fork `<`).
        let due = self.qiraji_gladiator_state_mut(guid).is_some_and(|s| {
            if s.trample_ms < diff_ms {
                true
            } else {
                s.trample_ms = s.trample_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, GLADIATOR_SPELL_TRAMPLE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(4000, 6000);
            if let Some(s) = self.qiraji_gladiator_state_mut(guid) {
                s.trample_ms = next;
            }
        }
        // Uppercut (cpp 602-608; fork `<`).
        let due = self.qiraji_gladiator_state_mut(guid).is_some_and(|s| {
            if s.uppercut_ms < diff_ms {
                true
            } else {
                s.uppercut_ms = s.uppercut_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due
            && self.do_cast_spell_if_can(guid, GLADIATOR_SPELL_UPPERCUT, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(10_000, 15_000);
            if let Some(s) = self.qiraji_gladiator_state_mut(guid) {
                s.uppercut_ms = next;
            }
        }
    }

    fn hive_zara_stinger_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HiveZaraStingerAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::HiveZaraStinger(s)) => Some(s),
            _ => None,
        }
    }

    /// `HiveZaraStingerAI::Reset` (`ruins_of_ahnqiraj.cpp` 628-633).
    pub(super) fn hive_zara_stinger_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.hive_zara_stinger_state_mut(guid) {
            s.charge_ms = 3000;
            s.charged_ms = 0;
            s.charged = false;
        }
        let _ = guid;
    }

    /// `HiveZaraStingerAI::UpdateAI` (cpp 635-666; no aggro hook).
    pub(super) fn hive_zara_stinger_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Charge, then a delayed chase re-sync (cpp 640-662; fork `<` and
        // the post-decrement compare below are transcribed exactly).
        let due = self
            .hive_zara_stinger_state_mut(guid)
            .is_some_and(|s| s.charge_ms < diff_ms);
        if due {
            if let Some(target) = self.select_random_hostile(guid) {
                if self.do_cast_spell_if_can(guid, STINGER_SPELL_CHARGE, CastTarget::Unit(target)) {
                    if let Some(s) = self.hive_zara_stinger_state_mut(guid) {
                        s.charge_ms = 5000;
                        s.charged = true;
                        s.charged_ms = 500;
                    }
                }
            }
        } else {
            if let Some(s) = self.hive_zara_stinger_state_mut(guid) {
                s.charge_ms = s.charge_ms.saturating_sub(diff_ms);
            }
            let charged = self
                .hive_zara_stinger_state_mut(guid)
                .is_some_and(|s| s.charged);
            if charged {
                if let Some(s) = self.hive_zara_stinger_state_mut(guid) {
                    s.charged_ms = s.charged_ms.saturating_sub(diff_ms);
                }
                let expired = self
                    .hive_zara_stinger_state_mut(guid)
                    .is_some_and(|s| s.charged_ms < diff_ms);
                if expired {
                    if let Some(s) = self.hive_zara_stinger_state_mut(guid) {
                        s.charged = false;
                    }
                    self.creature_move_chase(guid, victim, 0.0, 0.0);
                }
            }
        }
    }

    fn tuubid_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TuubidAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Tuubid(s)) => Some(s),
            _ => None,
        }
    }

    /// `TuubidAI::Reset` (`ruins_of_ahnqiraj.cpp` 687-693).
    pub(super) fn tuubid_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tuubid_state_mut(guid) {
            s.marked_guid = ObjectGuid::EMPTY;
            s.order_ms = 5000;
            s.cleave_ms = 8000;
            s.sunder_ms = 6000;
        }
        let _ = guid;
    }

    /// `TuubidAI::UpdateAI` (cpp 695-744).
    pub(super) fn tuubid_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Attack Order mark (cpp 700-724; fork `<`).
        let due = self.tuubid_state_mut(guid).is_some_and(|s| {
            if s.order_ms < diff_ms {
                true
            } else {
                s.order_ms = s.order_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            if let Some(target) = self.select_random_hostile(guid) {
                let old = self
                    .tuubid_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.marked_guid);
                if !old.is_empty() {
                    self.remove_auras_due_to_spell(old, TUUBID_SPELL_ATTACK_ORDER);
                }
                // Fork `GetCharmerOrOwnerPlayerOrPlayerItself` player
                // resolution (ruins_of_ahnqiraj.cpp:707): players mark
                // themselves, pets mark their owner (charmed-unit
                // resolution unmodeled).
                let mark_target = if target.is_player() {
                    Some(target)
                } else {
                    self.pet_owner(target)
                };
                if let Some(mark_target) = mark_target {
                    let _ = self.do_cast_spell_if_can(
                        guid,
                        TUUBID_SPELL_ATTACK_ORDER,
                        CastTarget::Unit(mark_target),
                    );
                    if let Some(s) = self.tuubid_state_mut(guid) {
                        s.marked_guid = mark_target;
                    }
                    self.do_script_text(TUUBID_SAY_KILL, guid, Some(mark_target), -1);
                } else if let Some(s) = self.tuubid_state_mut(guid) {
                    s.marked_guid = ObjectGuid::EMPTY;
                }
            }
            if let Some(s) = self.tuubid_state_mut(guid) {
                s.order_ms = 9000;
            }
        }
        // Cleave (cpp 726-732; fork `<`).
        let due = self.tuubid_state_mut(guid).is_some_and(|s| {
            if s.cleave_ms < diff_ms {
                true
            } else {
                s.cleave_ms = s.cleave_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, TUUBID_SPELL_CLEAVE, CastTarget::Unit(victim)) {
            if let Some(s) = self.tuubid_state_mut(guid) {
                s.cleave_ms = 10_000;
            }
        }
        // Sunder Armor, self-cast (cpp 734-740; fork `<`).
        let due = self.tuubid_state_mut(guid).is_some_and(|s| {
            if s.sunder_ms < diff_ms {
                true
            } else {
                s.sunder_ms = s.sunder_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, TUUBID_SPELL_SUNDER_ARMOR, CastTarget::SelfCast) {
            if let Some(s) = self.tuubid_state_mut(guid) {
                s.sunder_ms = 15_000;
            }
        }
    }

    fn qiraji_warrior_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut QirajiWarriorAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::QirajiWarrior(s)) => Some(s),
            _ => None,
        }
    }

    /// `QirajiWarriorAI::Reset` (`ruins_of_ahnqiraj.cpp` 778-786; the
    /// `urand` rolls live here, herod pattern).
    pub(super) fn qiraji_warrior_reset(&mut self, guid: ObjectGuid) {
        let thunder = self.rng.urand(6000, 12_000);
        let uppercut = self.rng.urand(10_000, 15_000);
        if let Some(s) = self.qiraji_warrior_state_mut(guid) {
            s.thunder_ms = thunder;
            s.uppercut_ms = uppercut;
            s.tuubid_guid = ObjectGuid::EMPTY;
            s.update_target_ms = 2000;
            s.enraged = false;
        }
    }

    /// `QirajiWarriorAI::Aggro` (cpp 788).
    pub(super) fn qiraji_warrior_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `QirajiWarriorAI::DamageTaken` (cpp 790-797).
    pub(super) fn qiraji_warrior_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let _ = damage;
        let enraged = self
            .qiraji_warrior_state_mut(guid)
            .is_none_or(|s| s.enraged);
        // Fork also gates on `!IsNonMeleeSpellCasted(false)` (cpp 792); the
        // reduced active-cast check is `bot_casting_spell`.
        if !enraged
            && self.creature_health_percent(guid) <= 20.0
            && self.bot_casting_spell(guid).is_none()
        {
            // `DoCast(victim, ENRAGE)` (cpp 794).
            if let Some(victim) = self.unit_victim(guid) {
                let _ = self.cast_spell(
                    guid,
                    WARRIOR_SPELL_ENRAGE,
                    CastTarget::Unit(victim),
                    CastOptions {
                        triggered: false,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
            if let Some(s) = self.qiraji_warrior_state_mut(guid) {
                s.enraged = true;
            }
        }
    }

    /// `QirajiWarriorAI::UpdateAI` (cpp 799-851).
    pub(super) fn qiraji_warrior_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // NEEDS-MAP-HELPER: `GetCreatureGroup` original-leader-entry gate
        // (cpp 802-809); interim keeps the mandated drive head.
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Mark-system target sync (cpp 813-828; `GetTuubidAI` cpp 766-776).
        let target_due = self.qiraji_warrior_state_mut(guid).is_some_and(|s| {
            if s.update_target_ms < diff_ms {
                true
            } else {
                s.update_target_ms = s.update_target_ms.saturating_sub(diff_ms);
                false
            }
        });
        if target_due {
            let cached = self
                .qiraji_warrior_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.tuubid_guid);
            let tuubid = if cached.is_empty() {
                let me = self.unit_position(guid).unwrap_or_default();
                let found: Vec<ObjectGuid> = self
                    .creatures
                    .iter()
                    .filter(|(_, c)| c.info.entry == AQ20_NPC_CAPTAIN_TUUBID)
                    .filter_map(|(g, _)| self.object_position(*g).map(|p| (*g, p)))
                    .filter(|(g, p)| {
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        dx * dx + dy * dy <= 100.0 * 100.0 && self.unit_is_alive(*g)
                    })
                    .map(|(g, _)| g)
                    .collect();
                let found = found.into_iter().next().unwrap_or(ObjectGuid::EMPTY);
                if let Some(s) = self.qiraji_warrior_state_mut(guid) {
                    s.tuubid_guid = found;
                }
                found
            } else {
                cached
            };
            if !tuubid.is_empty() && self.unit_is_alive(tuubid) {
                let marked = self
                    .tuubid_state_mut(tuubid)
                    .map_or(ObjectGuid::EMPTY, |s| s.marked_guid);
                if !marked.is_empty() && self.unit_is_alive(marked) {
                    self.attack_start(guid, marked);
                }
            }
            // Fork records Tuubid-down in `m_bisTuubidAlive` here; the flag
            // is dropped (never read outside the untranscribed group gate).
            if let Some(s) = self.qiraji_warrior_state_mut(guid) {
                s.update_target_ms = 1400;
            }
        }
        // Thunderclap (cpp 831-840; fork `<`; the fork compares the
        // creature's distance to itself, always < 5.0, so the check is
        // transcribed unconditionally).
        let due = self.qiraji_warrior_state_mut(guid).is_some_and(|s| {
            if s.thunder_ms < diff_ms {
                true
            } else {
                s.thunder_ms = s.thunder_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due
            && self.do_cast_spell_if_can(guid, WARRIOR_SPELL_THUNDERCLAP, CastTarget::Unit(victim))
        {
            if let Some(s) = self.qiraji_warrior_state_mut(guid) {
                s.thunder_ms = 6000;
            }
        }
        // Uppercut (cpp 842-848; fork `<`).
        let due = self.qiraji_warrior_state_mut(guid).is_some_and(|s| {
            if s.uppercut_ms < diff_ms {
                true
            } else {
                s.uppercut_ms = s.uppercut_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, WARRIOR_SPELL_UPPERCUT, CastTarget::Unit(victim))
        {
            if let Some(s) = self.qiraji_warrior_state_mut(guid) {
                s.uppercut_ms = 10_000;
            }
        }
    }

    fn swarmguard_needler_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut SwarmguardNeedlerAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::SwarmguardNeedler(s)) => Some(s),
            _ => None,
        }
    }

    /// `SwarmguardNeedlerAI::Reset` (`ruins_of_ahnqiraj.cpp` 880-886; the
    /// cleave `urand` roll lives here, herod pattern).
    pub(super) fn swarmguard_needler_reset(&mut self, guid: ObjectGuid) {
        let cleave = self.rng.urand(6000, 12_000);
        if let Some(s) = self.swarmguard_needler_state_mut(guid) {
            s.update_target_ms = 2000;
            s.tuubid_guid = ObjectGuid::EMPTY;
            s.cleave_ms = cleave;
        }
    }

    /// `SwarmguardNeedlerAI::Aggro` (cpp 888).
    pub(super) fn swarmguard_needler_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `SwarmguardNeedlerAI::UpdateAI` (cpp 890-930).
    pub(super) fn swarmguard_needler_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // NEEDS-MAP-HELPER: `GetCreatureGroup` original-leader-entry gate
        // (cpp 894-901); interim keeps the mandated drive head.
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Mark-system target sync (cpp 903-919).
        let target_due = self.swarmguard_needler_state_mut(guid).is_some_and(|s| {
            if s.update_target_ms < diff_ms {
                true
            } else {
                s.update_target_ms = s.update_target_ms.saturating_sub(diff_ms);
                false
            }
        });
        if target_due {
            let cached = self
                .swarmguard_needler_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.tuubid_guid);
            let tuubid = if cached.is_empty() {
                let me = self.unit_position(guid).unwrap_or_default();
                let found: Vec<ObjectGuid> = self
                    .creatures
                    .iter()
                    .filter(|(_, c)| c.info.entry == AQ20_NPC_CAPTAIN_TUUBID)
                    .filter_map(|(g, _)| self.object_position(*g).map(|p| (*g, p)))
                    .filter(|(g, p)| {
                        let dx = p.x - me.x;
                        let dy = p.y - me.y;
                        dx * dx + dy * dy <= 100.0 * 100.0 && self.unit_is_alive(*g)
                    })
                    .map(|(g, _)| g)
                    .collect();
                let found = found.into_iter().next().unwrap_or(ObjectGuid::EMPTY);
                if let Some(s) = self.swarmguard_needler_state_mut(guid) {
                    s.tuubid_guid = found;
                }
                found
            } else {
                cached
            };
            if !tuubid.is_empty() && self.unit_is_alive(tuubid) {
                let marked = self
                    .tuubid_state_mut(tuubid)
                    .map_or(ObjectGuid::EMPTY, |s| s.marked_guid);
                if !marked.is_empty() && self.unit_is_alive(marked) {
                    self.attack_start(guid, marked);
                }
            }
            // Fork records Tuubid-down in `m_bisTuubidAlive` here; the flag
            // is dropped (never read outside the untranscribed group gate).
            if let Some(s) = self.swarmguard_needler_state_mut(guid) {
                s.update_target_ms = 1400;
            }
        }
        // Cleave (cpp 921-927; fork `<`).
        let due = self.swarmguard_needler_state_mut(guid).is_some_and(|s| {
            if s.cleave_ms < diff_ms {
                true
            } else {
                s.cleave_ms = s.cleave_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, NEEDLER_SPELL_CLEAVE, CastTarget::Unit(victim)) {
            if let Some(s) = self.swarmguard_needler_state_mut(guid) {
                s.cleave_ms = 8000;
            }
        }
    }
}
