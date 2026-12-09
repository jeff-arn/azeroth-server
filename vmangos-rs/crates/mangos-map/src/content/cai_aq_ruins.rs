//! Ruins of Ahn'Qiraj creature scripts.
//!
//! Lane `cai_aq_ruins`: per-script consts + state (19 `*Ai` structs) and the
//! `Map` bodies for the AQ20 creature scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*` arms)
//! stays in the parent `content` module and routes here.
//!
//! Covers the AQ20 bosses — Ayamiss, Buru, Kurinnaxx, Moam, Ossirian — plus
//! the Anubisath, tornado, flesh-hunter and random-move scripts (census
//! below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_aq_ruins (consts + state) =====
// AQ20 creature AI bodies, one per script: per-script state struct + `new`,
// `impl Map` hook methods, `script_combat_drive` head,
// `do_cast_spell_if_can` casts. Senior reviewer integrates and verifies;
// fragments follow the `boss_herod` / `mob_scarlet_trainee` shapes in
// `content.rs` and `ai.rs`.
//
// Per-script census { script_name, suggested variant, state struct, hooks }:
// - boss_ayamiss -> Ayamiss, AyamissAi,
//   reset/aggro/just_died/spell_hit_target/just_summoned/update
//
// - mob_zara_larva -> ZaraLarva, ZaraLarvaAi, reset/update
// - boss_buru -> Buru, BuruAi, reset/aggro(EnterCombat)/just_died/
// attack_start/update
// - mob_buru_egg -> BuruEgg, STATELESS, damage_taken/just_died/update
// (empty Reset/UpdateAI)
// - boss_kurinnaxx -> Kurinnaxx, KurinnaxxAi,
// reset/just_respawned/aggro/just_died/update
// - boss_moam -> Moam, MoamAi, reset/aggro/just_died/just_summoned/update
//
// - boss_ossirian -> Ossirian, OssirianAi,
//   reset/spell_hit_target/spell_hit/aggro/just_died/killed_unit/update
//
// - generic_random_move -> GenericRandomMove, GenericRandomMoveAi,
// reset/update (283-329; AddSC registration commented out,
// still implemented)
// - npc_sandstalker -> Sandstalker, SandstalkerAi,
//   reset/aggro/just_died/just_reached_home/update
// - mob_anubisath_guardian -> AnubisathGuardian, AnubisathGuardianAi,
//   reset/aggro/just_died/just_summoned/summoned_creature_despawn/
// damage_taken/update
// - mob_tornado_ossirian -> OssirianTornado, STATELESS,
//   reset/aggro/update
// - mob_flesh_hunter -> FleshHunter, FleshHunterAi,
//   reset/aggro/killed_unit/update
// - mob_obsidian_destroyer -> ObsidianDestroyer, ObsidianDestroyerAi,
//   reset/aggro/just_died/update
// - mob_hive_zara_soldier -> HiveZaraSoldier, HiveZaraSoldierAi,
//   reset/aggro/update
// - mob_silicate_feeder -> SilicateFeeder, SilicateFeederAi,
//   reset/just_died/update
// - mob_qiraji_swarmguard -> QirajiSwarmguard, QirajiSwarmguardAi,
//   reset/aggro/update
// - mob_qiraji_gladiator -> QirajiGladiator, QirajiGladiatorAi,
//   reset/aggro/just_died/update
// - mob_hive_zara_stinger -> HiveZaraStinger, HiveZaraStingerAi,
//   reset/update
// - boss_tuubid -> Tuubid, TuubidAi, reset/update
// - mob_qiraji_warrior -> QirajiWarrior, QirajiWarriorAi,
//   reset/aggro/damage_taken/update
// - mob_swarmguard_needler -> SwarmguardNeedler, SwarmguardNeedlerAi,
//   reset/aggro/update
// Other kinds in the assigned files (not implemented): `ossirian_crystal`
// (GameObjectAI), `spell_aq20_drain_mana` +
// `spell_rajaxx_thundercrash` (SpellScript),
// `instance_ruins_of_ahnqiraj` (instance; already implemented).
//
// Reused from content.rs (NOT redefined): IN_PROGRESS, DONE,
// AQ20_NOT_STARTED, AQ20_FAIL, AQ20_TYPE_KURINNAXX/GENERAL_ANDOROV/RAJAXX/
// BURU/MOAM/AYAMISS/OSSIRIAN/QIRAJI_GLADIATOR, AQ20_DATA_BURU,
// AQ20_NPC_CAPTAIN_TUUBID (warrior/needler Tuubid scan),
// AQ20_RESPAWN_FOUR_DAYS (345600; cited in summon-gameobject NEEDS notes).

// ---- ----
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

// ---- mob_zara_larva ----
const ZARA_LARVA_SPELL_PARALYZE: u32 = 25_725;
const ZARA_LARVA_SPELL_FEED: u32 = 25_721;
const ZARA_LARVA_THREAT_LOCK: f32 = 5_000_000_000.0;

// ---- ----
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

// ---- mob_buru_egg ----
const BURU_EGG_SPELL_EXPLODE: u32 = 19_593;
const BURU_EGG_NPC_HATCHLING: u32 = 15_521;
const BURU_EGG_TEMPSUMMON_TIMED_OOC_DESPAWN: u32 = 4;

// ---- ----
const KURINNAXX_EMOTE_FRENZY: i32 = 10_645;
const KURINNAXX_SPELL_MORTALWOUND: u32 = 25_646;
const KURINNAXX_SPELL_ENRAGE: u32 = 26_527;
const KURINNAXX_SPELL_WIDE_SLASH: u32 = 25_814;
const KURINNAXX_SPELL_TRASH: u32 = 3391;
/// `GO_TRAP`: sand-trap summon.
const KURINNAXX_GO_TRAP: u32 = 180_647;

// ---- ----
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

// ---- ----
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

// ---- generic_random_move ----
const GENERIC_RANDOM_MOVE_VISIBILITY_RANGE: f32 = 533.333_3;

// ---- ----

// ---- mob_anubisath_guardian ----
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

// ---- mob_tornado_ossirian ----
const TORNADO_SPELL_SANDSTORM: u32 = 25_160;
const TORNADO_SPELL_AURA: u32 = 10_092;

// ---- mob_flesh_hunter ----
const FLESH_HUNTER_SPELL_TRASH: u32 = 3391;
const FLESH_HUNTER_SPELL_CONSUME: u32 = 25_371;
const FLESH_HUNTER_SPELL_CONSUME_HEAL: u32 = 25_378;
const FLESH_HUNTER_SPELL_POISON_BOLT: u32 = 25_424;
const FLESH_HUNTER_SPELL_CONSUME_DMG: u32 = 25_373;
const FLESH_HUNTER_SPELL_SPLIT: u32 = 25_383;

// ---- ObsidianDestroyer ----
const OBSIDIAN_SPELL_PURGE: u32 = 25_756;
const OBSIDIAN_SPELL_DRAINMANA: u32 = 25_754;

// ---- HiveZaraSoldier ----
const SOLDIER_SPELL_VENOM_SPIT: u32 = 25_497;
const SOLDIER_SPELL_RETALIATION: u32 = 22_857;

// ---- SilicateFeeder ----
const SILICATE_SPELL_CLOUD_OF_DISEASE: u32 = 17_742;

// ---- QirajiSwarmguard ----
const SWARMGUARD_SPELL_SUNDERING_CLEAVE: u32 = 25_174;

// ---- npc_sandstalker ----
/// `SPELL_BURROW` (`npc_sandstalker.cpp:8`): the `Ambush` payload.
const SANDSTALKER_SPELL_BURROW: u32 = 26_381;

// ---- QirajiGladiator ----
const GLADIATOR_SPELL_TRAMPLE: u32 = 5568;
const GLADIATOR_SPELL_UPPERCUT: u32 = 10_966;
const GLADIATOR_SPELL_VENGEANCE: u32 = 25_164;

// ---- HiveZaraStinger ----
const STINGER_SPELL_CHARGE: u32 = 25_190;

// ---- Tuubid ----
const TUUBID_SAY_KILL: i32 = -1_900_117;
const TUUBID_SPELL_ATTACK_ORDER: u32 = 25_471;
const TUUBID_SPELL_CLEAVE: u32 = 26_350;
const TUUBID_SPELL_SUNDER_ARMOR: u32 = 24_317;

// ---- QirajiWarrior ----
const WARRIOR_SPELL_ENRAGE: u32 = 8599;
const WARRIOR_SPELL_THUNDERCLAP: u32 = 15_588;
const WARRIOR_SPELL_UPPERCUT: u32 = 10_966;

// ---- SwarmguardNeedler ----
const NEEDLER_SPELL_CLEAVE: u32 = 20_684;

/// `AyamissAi` state.
#[allow(clippy::struct_excessive_bools)] // member-for-member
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

/// `ZaraLarvaAi` state.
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

/// `BuruAi` state.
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

/// `KurinnaxxAi` state.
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

/// `MoamAi` state.
pub(crate) struct MoamAi {
    trample_ms: u32,
    summon_fiend_ms: u32,
    turn_back_ms: u32,
    drain_ms: u32,
    victim_guid: ObjectGuid,
    in_combat: bool,
    armor_before_energize: i32,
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
            armor_before_energize: 0,
        }
    }
}

/// Raw armor read (no aura fold): the `GetDefaultArmor` equivalent for the
/// Moam snapshot below (S19b).
fn creature_armor_raw(map: &Map, guid: ObjectGuid) -> i32 {
    i32::from_ne_bytes(
        map.unit_value_u32(guid, offsets::UNIT_FIELD_RESISTANCES)
            .to_ne_bytes(),
    )
}

/// `OssirianAi` state.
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

/// `GenericRandomMoveAi` state.
pub(crate) struct GenericRandomMoveAi {
    timer_ms: u32,
}

impl GenericRandomMoveAi {
    pub(super) fn new() -> Self {
        Self { timer_ms: 0 }
    }
}

/// `SandstalkerAi` state.
pub(crate) struct SandstalkerAi {
    burrow_ms: u32,
}

impl SandstalkerAi {
    pub(super) fn new() -> Self {
        Self { burrow_ms: 0 }
    }
}

/// `AnubisathGuardianAi` state.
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

/// `FleshHunterAi` state.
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

/// `ObsidianDestroyerAi` state.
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

/// `HiveZaraSoldierAi` state.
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

/// `SilicateFeederAi` state.
pub(crate) struct SilicateFeederAi {
    attacked: bool,
}

impl SilicateFeederAi {
    pub(super) fn new() -> Self {
        Self { attacked: false }
    }
}

/// `QirajiSwarmguardAi` state.
pub(crate) struct QirajiSwarmguardAi {
    sunder_ms: u32,
}

impl QirajiSwarmguardAi {
    pub(super) fn new() -> Self {
        Self { sunder_ms: 0 }
    }
}

/// `QirajiGladiatorAi` state.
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

/// `HiveZaraStingerAi` state.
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

/// `TuubidAi` state.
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

/// `QirajiWarriorAi` state.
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

/// `SwarmguardNeedlerAi` state.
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

// S19b disposition index (JEF-280/JEF-282; every hook above has a live
// dispatcher, so no NO-DISPATCHER-YET entries):
// - `SetArmor` reads/writes: IMPLEMENTED (S19b) — `set_armor` on the unit
//   base: buru aggro 20000 (`boss_buru.cpp:109`), buru enrage 0 (`:211`),
//   Moam energize 18000 + reset snapshot restore (`boss_moam.cpp:69,146,
//   166`; Blizzlike-status TODO carried on the energize line).
// - `SetFactionTemplateId` (silicate_feeder / 494): IMPLEMENTED —
//   faction-template field writes in `silicate_feeder_reset` (7) and the
//   OOC flip arm (14).
// - `SetFacingToObject` (buru_update): IMPLEMENTED — enrage arm calls
//   `set_facing_to_object`.
// - `SetWeather` (ossirian_reset/aggro, `boss_ossirian.cpp:126,185`):
//   recorded deviation — no weather setter on `Map`; encounter state
//   still transitions.
// - `SummonGameObject` + `SetRespawnTime(AQ20_RESPAWN_FOUR_DAYS)`
//   (anubisath/obsidian/moam JustDied): IMPLEMENTED — `summon_gameobject`
//   with the four-day respawn.
// - Sand-trap GO removal (kurinnaxx_update): IMPLEMENTED — nearest-trap
//   sweep via `nearest_gameobject_with_entry` + `despawn_gameobject_now`
//   (the despawn anim has no GO helper; remainder noted at the site).
// - `SetOwnerGuid` on the trap summon: IMPLEMENTED — `go_set_owner_guid`.
// - Creature `Respawn` for Buru eggs: IMPLEMENTED — `respawn_creature` on
//   the 120 s egg timers.
// - `EnterVanish` / `LeaveVanish` / `Ambush` (sandstalker,
//   `npc_sandstalker.cpp:17-44`): IMPLEMENTED (S19b) — visibility pair +
//   triggered `SPELL_BURROW` (26381) cast; death/home arms recorded at
//   their sites.
// - `AttackerStateUpdate` (ayamiss_update, `boss_ayamiss.cpp:181`): proven
//   equivalent — melee ticks globally, no call needed.
// - Motion `Initialize` (flesh_hunter_update,
//   `ruins_of_ahnqiraj.cpp:312`): IMPLEMENTED — `motion_clear` in the
//   consume-damage arm.
// - Wander setup for the tornado (`ruins_of_ahnqiraj.cpp:189-192`):
//   recorded deviation — the tornado lane is stateless with no wander
//   starter; summon + sandstorm + reset/death sweep are the supported
//   behavior.
// - `IsWalking` gate (qiraji_swarmguard_update): IMPLEMENTED — walk-mode
//   flag check + `set_walk(false)`.
// - `GetCharmerOrOwnerPlayerOrPlayerItself` (tuubid_update): IMPLEMENTED
//   for the player/pet halves via `pet_owner`; charmed-unit resolution
//   stays a recorded deviation at the site.
// - Map-wide speaker say (kurinnaxx_just_died, `boss_kurinnaxx.cpp:87`):
//   recorded deviation — `SAY_BREACHED` speaks as the not-yet-spawned
//   Ossirian; the instance-data write is the supported behavior.
// - `SpawnNewCrystals` (ossirian_aggro,
//   `instance_ruins_of_ahnqiraj.cpp:654-656`): recorded deviation — needs
//   the instance crystal index surface.
// - Raw `MonsterMove` (ayamiss relocate, larva waypoints,
//   generic_random_move): IMPLEMENTED as point moves.
// - sLog error line (tuubid_update, `ruins_of_ahnqiraj.cpp:718`): recorded
//   deviation — log-only, no behavior.
// - Typed `GetPlayer` / `GetUnit`: IMPLEMENTED via `unit_is_alive` /
//   `add_threat` / `attack_start`.
// - Dropped members with no read site (style gate): Ayamiss
// attack-start flag (write-only), FleshHunter player-consumed flag
// (write-only), Ossirian pylon-index history (never read), Moam armor
// snapshot (S19b: read by the eruption restore, implemented),
// QirajiWarrior / SwarmguardNeedler Tuubid-down record (the gate derives it
// live from the group leader), `MODEL_INVISIBLE` 11686,
// `NPC_BURU_EGG_TRIGGER` 15964,
//   `SPELL_SUMMON_PLAYER` 20477, `SPELL_SELF_FREEZE` 29826 (enum-only,
//   never cast), `SPELL_SUMMON_SANDTRAP` 26524 (TODO comment only; the
//   trap arrives via `SummonGameObject`), say 11720 + display 15654 +
//   armor 20000 literals (NEEDS-comment-only use), `LINK_GROUP_TUUBID`
//   115, gameobject entries 181068 / 181069 / 180647 (NEEDS-comment-only
//   use).
// - Fidelity notes: buru `EnterCombat` implemented as `buru_aggro` (the
//   aggro dispatcher is the interim host); buru `AttackStart` guard skips
//   only the chase re-sync (base already switched the victim before the
// hook runs); ossirian speed ramp freezes once below `diff` (exact);
// anubisath explode timer ticks while not exploding (exact);
//   qiraji_warrior thunderclap self-distance check is always-true in the
// And implemented unconditionally; generic_random_move timer tail
// (`= 2000`) implemented exactly; silicate_feeder faction flip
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

    /// `ayamiss_reset`.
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
        // Phase-two skywalk.
        self.unit_set_fly(guid, true);
        self.set_walk(guid, false);
        if self.ai.get(&guid).is_some_and(|ai| ai.combat_movement) {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = false;
            }
        }
        // Force-despawn live Hive'Zara hornets + swarmers within 300yd
        //.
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

    /// `ayamiss_aggro`.
    pub(super) fn ayamiss_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(AQ20_TYPE_AYAMISS, IN_PROGRESS);
    }

    /// `ayamiss_just_died`.
    pub(super) fn ayamiss_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(AQ20_TYPE_AYAMISS, DONE);
    }

    /// `ayamiss_spell_hit_target`.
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

    /// `ayamiss_just_summoned`.
    pub(super) fn ayamiss_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let _ = guid;
        self.set_in_combat_with_zone(created);
    }

    /// `ayamiss_update`.
    #[allow(clippy::too_many_lines)] // long update body
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn ayamiss_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Lift-off relocate (; `<`).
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
            // `MonsterMove` raw push after the `MovePoint`
            // (`boss_ayamiss.cpp:166-170` issues both).
            self.monster_move(guid, me.x, me.y, me.z + 20.0);
            if let Some(s) = self.ayamiss_state_mut(guid) {
                s.relocated = true;
            }
        }
        // Phase-two transition at 70%.
        let phase_two = self.ayamiss_state_mut(guid).is_none_or(|s| s.phase_two);
        if !phase_two && self.creature_health_percent(guid) <= 70.0 {
            if let Some(ai) = self.ai.get_mut(&guid) {
                ai.combat_movement = true;
            }
            if let Some(v) = self.unit_victim(guid) {
                self.creature_move_chase(guid, v, 0.0, 0.0);
            }
            // Proven equivalent (S19b, `boss_ayamiss.cpp:181`):
            // `AttackerStateUpdate(victim)` forces one melee swing; melee
            // ticks globally in Rust, so no call is needed.
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_IGNORE_PATHFINDING);
            }
            if let Some(s) = self.ayamiss_state_mut(guid) {
                s.phase_two = true;
            }
            // Aggro-list wipe, players only.
            let holders: Vec<ObjectGuid> = self
                .threat_targets_sorted(guid)
                .into_iter()
                .filter(|t| t.is_player())
                .collect();
            for t in holders {
                self.modify_threat_percent_of(guid, t, -100);
            }
        }
        // Frenzy at 20%.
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
        // Swarmer waves x20 (; `<`).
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
            // Fresh swarmers ignore pathfinding.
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
        // Sacrifice snatch (; `<`).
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
                        // Larva groundwalk.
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
        // Sacrifice threat restore (; `<`).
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
            // Stinger Spray, phase two (; `<`).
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
            // Lash (; `<` + `10000 + rand % 10000`).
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
            // Trash (; `<` + `10000 + rand % 10000`).
            // Phase-two-only melee-attack-if-ready is not implemented
            // (swings tick globally).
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
            // Poison Stinger, phase one only (; `<`).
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
            // Stinger Spray, phase one (; `<`).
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

    /// `zara_larva_reset`.
    pub(super) fn zara_larva_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.zara_larva_state_mut(guid) {
            s.victim = ObjectGuid::EMPTY;
            s.waypoint = 0;
            s.active_ms = 2000;
        }
        // `SetCombatMovement(false)`.
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `zara_larva_update` ( no hostile
    /// head: the larva scans players for the paralyzed
    /// sacrifice). Float waypoint equality mirrors the spline-endpoint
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
                // Raw `MonsterMove` (`boss_ayamiss.cpp:331` issues no
                // `MovePoint` here, so no point generator runs).
                self.monster_move(guid, next[0], next[1], next[2]);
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
                // Raw `MonsterMove` (`boss_ayamiss.cpp:336`).
                self.monster_move(guid, next[0], next[1], next[2]);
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
                // Raw `MonsterMove` (`boss_ayamiss.cpp:341`).
                self.monster_move(guid, next[0], next[1], next[2]);
                if let Some(s) = self.zara_larva_state_mut(guid) {
                    s.waypoint += 1;
                }
            } else if paralyzed && waypoint == 0 {
                let next = AYAMISS_LARVA_MOVE[0];
                // Raw `MonsterMove` (`boss_ayamiss.cpp:346`).
                self.monster_move(guid, next[0], next[1], next[2]);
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
                // Spell that summons a hornet from Hive'Zara.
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

    /// `buru_reset`.
    #[allow(clippy::needless_range_loop)] // parallel egg arrays
    pub(super) fn buru_reset(&mut self, guid: ObjectGuid) {
        // `set_display_id(15654)`.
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

    /// `buru_aggro`. The
    /// overrides `EnterCombat`, not `Aggro`; the aggro dispatcher is the
    /// interim host.
    pub(super) fn buru_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        // `SetArmor(20000)` (`boss_buru.cpp:109`, S19b).
        if let Some(u) = self.unit_base_mut(guid) {
            u.set_armor(20_000);
        }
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

    /// `buru_just_died`.
    pub(super) fn buru_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // The debuff fades when dead or the raid gets decimated.
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            self.remove_auras_due_to_spell(player, BURU_SPELL_CREEPING_PLAGUE);
        }
        self.instance_set_data(AQ20_TYPE_BURU, DONE);
    }

    /// `buru_attack_start` guard. Presence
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

    /// `buru_update`.
    #[allow(clippy::too_many_lines)] // long update body
    #[allow(clippy::needless_range_loop)] // parallel egg arrays
    pub(super) fn buru_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Egg upkeep runs before the hostile head.
        let enraged = self.buru_state_mut(guid).is_some_and(|s| s.enraged);
        if !enraged {
            for i in 0..6 {
                let egg = self
                    .buru_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.egg_guids[i]);
                if egg.is_empty() || !self.creatures.contains_key(&egg) {
                    // Missing egg.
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
                    // Dead-egg respawn (; `<`).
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
                        // `egg->Respawn`.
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
        // Phase transition visuals (; `<=`).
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
        //.
        let enraged = self.buru_state_mut(guid).is_none_or(|s| s.enraged);
        if !enraged {
            if self.creature_health_percent(guid) < 20.0 {
                if let Some(s) = self.buru_state_mut(guid) {
                    s.enraged = true;
                    s.transform_ms = 200;
                    s.transition_step = 0;
                }
                // `SetArmor(0)` (`boss_buru.cpp:211`, S19b).
                if let Some(u) = self.unit_base_mut(guid) {
                    u.set_armor(0);
                }
                // `DeleteThreatList`.
                self.delete_threat_list(guid);
                self.remove_auras_due_to_spell(guid, BURU_SPELL_GAIN_SPEED);
                self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 1.0);
                // `set_facing_to_object(victim)`.
                self.set_facing_to_object(guid, victim);
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.melee_enabled = false;
                    ai.combat_movement = false;
                }
                self.attack_stop(guid);
                // Despawn eggs when enraged.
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
                    // Lock the target with overwhelming threat.
                    self.add_threat(guid, target, f32::MAX);
                    self.remove_auras_due_to_spell(guid, BURU_SPELL_GAIN_SPEED);
                    self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 0.5);
                    if let Some(s) = self.buru_state_mut(guid) {
                        s.speed_ms = 30_000;
                    }
                }
            }
        }
        // Dismember, phase one only (; `<`).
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
        // Creeping plague + hatchling pop, enraged only.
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
        // Gain speed upkeep (; `<`).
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

    /// `buru_egg_damage_taken`.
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

    /// `buru_egg_just_died`.
    pub(super) fn buru_egg_just_died(&mut self, guid: ObjectGuid) {
        let me = self.unit_position(guid).unwrap_or_default();
        // `CastSpell(self, EXPLODE, false)` : direct, non-triggered.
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

    /// `buru_egg_update` ( empty).
    #[allow(clippy::unused_self)]
    pub(super) fn buru_egg_update(&mut self, _guid: ObjectGuid, _diff_ms: u32) {}

    fn kurinnaxx_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KurinnaxxAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Kurinnaxx(s)) => Some(s),
            _ => None,
        }
    }

    /// `kurinnaxx_reset`.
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

    /// `kurinnaxx_just_respawned`.
    pub(super) fn kurinnaxx_just_respawned(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(AQ20_TYPE_KURINNAXX, AQ20_NOT_STARTED);
    }

    /// `kurinnaxx_aggro`.
    pub(super) fn kurinnaxx_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        self.instance_set_data(AQ20_TYPE_KURINNAXX, IN_PROGRESS);
    }

    /// `kurinnaxx_just_died`.
    pub(super) fn kurinnaxx_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // Recorded deviation (S19b, `boss_kurinnaxx.cpp:87`):
        // `DoOrSimulateScriptTextForMap(SAY_BREACHED 11720, NPC_OSSIRIAN)`
        // speaks as Ossirian, who is not spawned this early; the supported
        // behavior is the instance-data write below.
        self.instance_set_data(AQ20_TYPE_KURINNAXX, DONE);
    }

    /// `kurinnaxx_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn kurinnaxx_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Stale-trap sweep runs before the hostile head (;
        // `<` and the timer is left armed).
        let clean_due = self.kurinnaxx_state_mut(guid).is_some_and(|s| {
            if s.clean_trap_ms < diff_ms {
                true
            } else {
                s.clean_trap_ms = s.clean_trap_ms.saturating_sub(diff_ms);
                false
            }
        });
        if clean_due {
            // Closest `GO_TRAP`: within visibility + `Delete`
            // ; the despawn anim has no GO helper (remainder).
            let dist = self.config.visibility_distance;
            if let Some(trap) = self.nearest_gameobject_with_entry(guid, KURINNAXX_GO_TRAP, dist) {
                self.despawn_gameobject_now(trap);
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Enrage at 30%.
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
        // Mortal Wound (; `<`).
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
        // Sand trap on a random target (; `<`).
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
                // ...)` + `SetOwnerGuid(me)`.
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
        // Wide Slash (; `<` + `10000 + rand % 10000`).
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
        // Trash (; `<` + `10000 + rand % 10000`).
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

    /// `moam_reset`.
    pub(super) fn moam_reset(&mut self, guid: ObjectGuid) {
        // `m_uiArmorValue = GetDefaultArmor()` (`boss_moam.cpp:69`, S19b):
        // snapshot the spawn armor for the eruption restore.
        let snapshot = creature_armor_raw(self, guid);
        if let Some(s) = self.moam_state_mut(guid) {
            s.trample_ms = 6000;
            s.summon_fiend_ms = 90_000;
            s.turn_back_ms = 90_000;
            s.drain_ms = 5000;
            s.in_combat = false;
            s.victim_guid = ObjectGuid::EMPTY;
            s.armor_before_energize = snapshot;
        }
        let _ = guid;
        self.instance_set_data(AQ20_TYPE_MOAM, AQ20_NOT_STARTED);
    }

    /// `moam_aggro`.
    pub(super) fn moam_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
        self.do_script_text(MOAM_EMOTE_AGGRO, guid, None, -1);
        let in_combat = self.moam_state_mut(guid).is_none_or(|s| s.in_combat);
        if !in_combat {
            // `SetPower(POWER_MANA, 0)`.
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_POWER1), 0);
            if let Some(s) = self.moam_state_mut(guid) {
                s.in_combat = true;
            }
        }
        self.instance_set_data(AQ20_TYPE_MOAM, IN_PROGRESS);
    }

    /// `moam_just_died`.
    pub(super) fn moam_just_died(&mut self, guid: ObjectGuid) {
        // `SummonGameObject(181069, own pos, ...)` + `SetRespawnTime(4d)`: the `-1` then overwrite nets to 345600s.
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

    /// `moam_just_summoned`.
    pub(super) fn moam_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        if let Some(target) = self.select_attacking_target(guid, 1, 0, 0) {
            if self.unit_is_alive(target) {
                self.attack_start(created, target);
                let entry = self.creatures.get(&created).map_or(0, |c| c.info.entry);
                if entry == MOAM_NPC_MANA_FIEND {
                    // Teleportation-spell visual.
                    self.send_spell_go_simple(created, MOAM_SPELL_SUMMON_MANA_FIEND, created);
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

    /// `moam_update`. Mana reads/writes
    /// go through the unit power fields (no power helper on `Map`).
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn moam_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Stone form runs victimless: Energize ends with `AttackStop`,
        // so the expiry check below cannot gate on a live victim
        // (`boss_moam.cpp:130-149` runs on the aura alone; the
        // eruption fizzles without a re-acquired target).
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
                // `DoCast(victim, ARCANEERUPTION, true)`; victimless
                // after `AttackStop` with no re-acquire, the cast
                // is skipped while the strip + restore still run.
                if let Some(victim) = self.unit_victim(guid) {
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
                }
                self.do_script_text(MOAM_EMOTE_MANA_FULL, guid, None, -1);
                // `SetArmor(m_uiArmorValue)` restore (`boss_moam.cpp:146`,
                // S19b): the snapshot taken at Energize.
                let restore = self
                    .moam_state_mut(guid)
                    .map_or(0, |s| s.armor_before_energize);
                if let Some(u) = self.unit_base_mut(guid) {
                    u.set_armor(restore);
                }
            }
            return;
        }
        // Head (`boss_moam.cpp:126`): targetless ticks stop here
        // outside stone form.
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Eruption at full mana outside stone form.
        let mana = self.unit_value_u32(guid, offsets::UNIT_FIELD_POWER1);
        let mana_max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXPOWER1);
        if mana == mana_max {
            // `DoCast(victim, ARCANEERUPTION)`.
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
        // Energize + fiend wave (; `<`).
        let due = self.moam_state_mut(guid).is_some_and(|s| {
            if s.summon_fiend_ms < diff_ms {
                true
            } else {
                s.summon_fiend_ms = s.summon_fiend_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due && self.do_cast_spell_if_can(guid, MOAM_SPELL_ENERGIZE, CastTarget::Unit(guid)) {
            // `SetArmor(18000)` (`boss_moam.cpp:166`, S19b; the oracle
            // carries a Blizzlike-status TODO on this line).
            if let Some(u) = self.unit_base_mut(guid) {
                u.set_armor(18_000);
            }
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
        // Trample (; `<`).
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
        // Drain Mana (; `<`).
        let due = self.moam_state_mut(guid).is_some_and(|s| {
            if s.drain_ms < diff_ms {
                true
            } else {
                s.drain_ms = s.drain_ms.saturating_sub(diff_ms);
                false
            }
        });
        if due {
            // `DoCast(self, DRAINMANA)`.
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

    /// `ossirian_reset`.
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
        // `DoCast(self, STRENGTH_OF_OSSIRIAN)` : direct,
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
        // Tornado sweep.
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
        // Recorded deviation (S19b, `boss_ossirian.cpp:126`):
        // `SetWeather(zone, WEATHER_TYPE_FINE)` has no weather setter on
        // `Map`; the supported behavior is the instance-data write below.
        self.instance_set_data(AQ20_TYPE_OSSIRIAN, AQ20_FAIL);
    }

    /// `ossirian_spell_hit_target`.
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

    /// `ossirian_spell_hit`.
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

    /// `ossirian_aggro`.
    pub(super) fn ossirian_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(OSSIRIAN_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
        // `DoCast(self, STRENGTH_OF_OSSIRIAN)`.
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
                // `CastSpell(self, SANDSTORM, true)`.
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
            // Recorded deviation (S19b,
            // `instance_ruins_of_ahnqiraj.cpp:654-656`): `SpawnNewCrystals`
            // needs the instance crystal index surface; the weakness/spell
            // arms above still run without spawned crystals.
        }
        // Recorded deviation (S19b, `boss_ossirian.cpp:185`):
        // `SetWeather(zone, WEATHER_TYPE_STORM)` has no weather setter on
        // `Map`; the supported behavior is the instance-data write below.
        self.instance_set_data(AQ20_TYPE_OSSIRIAN, IN_PROGRESS);
    }

    /// `ossirian_just_died`.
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

    /// `ossirian_killed_unit`.
    pub(super) fn ossirian_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if victim.is_player() {
            self.do_script_text(OSSIRIAN_SAY_SLAY, guid, None, -1);
        }
    }

    /// `ossirian_update`.
    #[allow(clippy::too_many_lines)] // long update body
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn ossirian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Curse of Tongues (; `<` + `10000 + rand%10000`).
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
        // Run-speed ramp (; `>=` with no else arm: once the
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
        // Strength of Ossirian re-cast (; `<` with the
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
            // Decrements whenever the cast arm is skipped, enraged or
            // not.
            s.strength_ms = s.strength_ms.saturating_sub(diff_ms);
        }
        // War Stomp (; `<` + `25000 + rand%10000`).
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
        // Enveloping Winds (; `<`).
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
        // Parked-threat restore.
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
                // `continue` keeps aura'd entries parked.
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

    /// `generic_random_move_reset`.
    pub(super) fn generic_random_move_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.generic_random_move_state_mut(guid) {
            s.timer_ms = 5000;
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `generic_random_move_aggro`.
    pub(super) fn generic_random_move_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `generic_random_move_update`.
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
                    // Raw `MonsterMove` (`boss_ossirian.cpp:311`
                    // issues no `MovePoint` here).
                    self.monster_move(guid, dest.x, dest.y, dest.z);
                }
                let next = self.rng.urand(5000, 20_000);
                if let Some(s) = self.generic_random_move_state_mut(guid) {
                    s.timer_ms = next;
                }
            }
        } else if self.rng.urand(0, 3) != 0 {
            if let Some(here) = self.unit_position(guid) {
                if let Some(dest) = self.random_point(here, 50.0) {
                    // Raw `MonsterMove` (`boss_ossirian.cpp:321`
                    // issues no `MovePoint` here).
                    self.monster_move(guid, dest.x, dest.y, dest.z);
                }
            }
            let next = self.rng.urand(3000, 10_000);
            if let Some(s) = self.generic_random_move_state_mut(guid) {
                s.timer_ms = next;
            }
        }
        // Unconditional tail.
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

    /// Vanish pair (`npc_sandstalker.cpp:17-44`, S19b): `EnterVanish` /
    /// `LeaveVanish` ride visibility (no stealth seam); `Ambush` rides a
    /// triggered burrow cast on the picked target.
    fn sandstalker_enter_vanish(&mut self, guid: ObjectGuid) {
        self.set_visibility(guid, UnitVisibility::Off);
    }

    fn sandstalker_leave_vanish_ambush(&mut self, guid: ObjectGuid, target: Option<ObjectGuid>) {
        self.set_visibility(guid, UnitVisibility::On);
        if let Some(t) = target
            && self.unit_is_alive(t)
        {
            let _ = self.cast_spell(
                guid,
                SANDSTALKER_SPELL_BURROW,
                CastTarget::Unit(t),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `sandstalker_reset`.
    pub(super) fn sandstalker_reset(&mut self, guid: ObjectGuid) {
        self.sandstalker_enter_vanish(guid);
        if let Some(s) = self.sandstalker_state_mut(guid) {
            s.burrow_ms = 5000;
        }
    }

    /// `sandstalker_aggro`.
    pub(super) fn sandstalker_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let vanish_target = self.select_random_hostile(guid);
        self.sandstalker_leave_vanish_ambush(guid, vanish_target);
    }

    /// `sandstalker_just_died`.
    #[allow(clippy::unused_self)]
    pub(super) fn sandstalker_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // `LeaveVanish` on death: the corpse must be visible; with no
        // stealth seam there is nothing to undo (S19b,
        // `npc_sandstalker.cpp:32`).
    }

    /// `sandstalker_just_reached_home`.
    #[allow(clippy::unused_self)]
    pub(super) fn sandstalker_just_reached_home(&mut self, guid: ObjectGuid) {
        // `EnterVanish` on home (`npc_sandstalker.cpp:17`, S19b) rides the
        // reset arm below, which the home arrival runs.
        let _ = guid;
    }

    /// `sandstalker_update` (; no hostile head: the
    /// out-of-combat vanish upkeep runs targetless).
    pub(super) fn sandstalker_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.ai_in_combat(guid) {
            self.sandstalker_enter_vanish(guid);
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
        self.sandstalker_enter_vanish(guid);
        let vanish_target = self.select_random_hostile(guid);
        self.sandstalker_leave_vanish_ambush(guid, vanish_target);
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

    /// `anubisath_guardian_reset` (74-91;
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

    /// `anubisath_guardian_just_died`.
    pub(super) fn anubisath_guardian_just_died(&mut self, guid: ObjectGuid) {
        // Same small-chunk shape as Moam above.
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

    /// `anubisath_guardian_aggro`.
    pub(super) fn anubisath_guardian_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let spell3 = self
            .anubisath_guardian_state_mut(guid)
            .map_or(0, |s| s.spell3_id);
        // `DoCast(self, spell3)` : direct, non-triggered.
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

    /// `anubisath_guardian_just_summoned`.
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

    /// `anubisath_guardian_summoned_creature_despawn`.
    pub(super) fn anubisath_guardian_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        _despawned: ObjectGuid,
    ) {
        if let Some(s) = self.anubisath_guardian_state_mut(guid) {
            s.summon_count = s.summon_count.saturating_sub(1);
        }
    }

    /// `anubisath_guardian_damage_taken`.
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
            // `DoCast(victim, ENRAGE)`.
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
            // `CastSpell(self, INIT_EXPLODE, false)`.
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

    /// `anubisath_guardian_update`.
    pub(super) fn anubisath_guardian_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Explode upkeep (; decrements the timer even while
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
        // Random-target spell1 with send-spell-go visual.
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
                // Creature-to-visual `SendSpellGo`.
                self.send_spell_go_simple(guid, spell1, guid);
                if self.do_cast_spell_if_can(guid, spell1, CastTarget::Unit(unit)) {
                    if let Some(s) = self.anubisath_guardian_state_mut(guid) {
                        s.spell1_ms = 15_000;
                    }
                }
            }
        }
        // Spell2 on the victim (; `<`).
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
        // Summon upkeep, at most 4 live (; `<`, reset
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
                // Teleportation-spell visual.
                self.send_spell_go_simple(guid, ANUBISATH_SPELL_SUMMON_VISUAL, guid);
            }
            if let Some(s) = self.anubisath_guardian_state_mut(guid) {
                s.summon_ms = 15_000;
            }
        }
    }

    /// `ossirian_tornado_reset` (183-196; the ctor
    /// aura/wander setup runs here too since reset re-fires on evade).
    pub(super) fn ossirian_tornado_reset(&mut self, guid: ObjectGuid) {
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
        // `CastSpell(self, 25160, false)` + `CastSpell(self, 10092, false)`: direct, non-triggered.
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
        // motion `Initialize`.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.default_movement_type = crate::motion::RANDOM_MOTION_TYPE;
            c.wander_distance = 55.0;
        }
        self.motion_clear(guid);
    }

    /// `ossirian_tornado_aggro`.
    pub(super) fn ossirian_tornado_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `ossirian_tornado_update` (; stateless).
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

    /// `flesh_hunter_reset`.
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

    /// `flesh_hunter_aggro`.
    pub(super) fn flesh_hunter_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `flesh_hunter_killed_unit`.
    pub(super) fn flesh_hunter_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let consumed = self
            .flesh_hunter_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.consume_victim);
        if victim == consumed {
            // `DoCast(self, CONSUME_HEAL)`.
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

    /// `flesh_hunter_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn flesh_hunter_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Poison Bolt on a random target (; `<`).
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
        // Consume the top-aggro target (; `<`).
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
        // Consume-victim drain.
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
                    // `GetMotionMaster->Initialize` : re-init
                    // the motion stack (reset bottom generator).
                    self.motion_clear(guid);
                    self.modify_threat_percent_of(guid, consume_victim, -100);
                    if let Some(s) = self.flesh_hunter_state_mut(guid) {
                        s.consume_dmg_ms = 1000;
                        s.consumed_charged = true;
                    }
                    // `SetHealth(GetHealth - GetMaxHealth / 10)`.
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
                    // `SetHealth(GetMaxHealth)`.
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
        // Trash (; `<` + `5000 + rand % 2000`).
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

    /// `obsidian_destroyer_reset`.
    pub(super) fn obsidian_destroyer_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.obsidian_destroyer_state_mut(guid) {
            s.drain_ms = 7000;
            s.in_combat = false;
        }
        // `SetPower(POWER_MANA, 0)`.
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_POWER1), 0);
    }

    /// `obsidian_destroyer_aggro`.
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

    /// `obsidian_destroyer_just_died`.
    pub(super) fn obsidian_destroyer_just_died(&mut self, guid: ObjectGuid) {
        // Same small-chunk shape as Moam above.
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

    /// `obsidian_destroyer_update`.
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
            // `DoCast(self, PURGE, true)`.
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
            // `DoCast(self, DRAINMANA)`.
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

    /// `hive_zara_soldier_reset`.
    pub(super) fn hive_zara_soldier_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.hive_zara_soldier_state_mut(guid) {
            s.venom_ms = 5000;
            s.retaliation = false;
        }
        let _ = guid;
    }

    /// `hive_zara_soldier_aggro`.
    pub(super) fn hive_zara_soldier_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `hive_zara_soldier_update`.
    pub(super) fn hive_zara_soldier_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Venom Spit on a random target (; `<`).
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
        // Retaliation below 20% (; the repeats the block
        // verbatim, implemented once).
        let retaliated = self
            .hive_zara_soldier_state_mut(guid)
            .is_none_or(|s| s.retaliation);
        if !retaliated && self.creature_health_percent(guid) < 20.0 {
            // `CastSpell(self, RETALIATION, false)` : direct,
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

    /// `silicate_feeder_reset`.
    pub(super) fn silicate_feeder_reset(&mut self, guid: ObjectGuid) {
        // `set_faction_template_id(7)`.
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 7);
        if let Some(s) = self.silicate_feeder_state_mut(guid) {
            s.attacked = false;
        }
        let _ = guid;
    }

    /// `silicate_feeder_just_died`.
    pub(super) fn silicate_feeder_just_died(&mut self, guid: ObjectGuid) {
        let _ =
            self.do_cast_spell_if_can(guid, SILICATE_SPELL_CLOUD_OF_DISEASE, CastTarget::SelfCast);
    }

    /// `silicate_feeder_update`.
    pub(super) fn silicate_feeder_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let _ = diff_ms;
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let attacked = self
            .silicate_feeder_state_mut(guid)
            .is_none_or(|s| s.attacked);
        if !attacked {
            // `set_faction_template_id(14)`.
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

    /// `qiraji_swarmguard_reset`.
    pub(super) fn qiraji_swarmguard_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.qiraji_swarmguard_state_mut(guid) {
            s.sunder_ms = 2000;
        }
        let _ = guid;
    }

    /// `qiraji_swarmguard_aggro`.
    pub(super) fn qiraji_swarmguard_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `qiraji_swarmguard_update`.
    pub(super) fn qiraji_swarmguard_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Walk gate.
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

    /// `qiraji_gladiator_reset`.
    pub(super) fn qiraji_gladiator_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.qiraji_gladiator_state_mut(guid) {
            s.trample_ms = 4000;
            s.uppercut_ms = 9000;
            s.enraged = false;
        }
        self.instance_set_data(AQ20_TYPE_QIRAJI_GLADIATOR, 0);
        let _ = guid;
    }

    /// `qiraji_gladiator_aggro`.
    pub(super) fn qiraji_gladiator_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.instance_set_data(AQ20_TYPE_QIRAJI_GLADIATOR, 0);
        self.set_in_combat_with_zone(guid);
    }

    /// `qiraji_gladiator_just_died`.
    pub(super) fn qiraji_gladiator_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(AQ20_TYPE_QIRAJI_GLADIATOR, 1);
        let _ = guid;
    }

    /// `qiraji_gladiator_update`.
    pub(super) fn qiraji_gladiator_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // A fallen gladiator enrages its mate.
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
        // Trample (; `<`).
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
        // Uppercut (; `<`).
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

    /// `hive_zara_stinger_reset`.
    pub(super) fn hive_zara_stinger_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.hive_zara_stinger_state_mut(guid) {
            s.charge_ms = 3000;
            s.charged_ms = 0;
            s.charged = false;
        }
        let _ = guid;
    }

    /// `hive_zara_stinger_update` (; no aggro hook).
    pub(super) fn hive_zara_stinger_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Charge, then a delayed chase re-sync (; `<` and
        // the post-decrement compare below are implemented exactly).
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

    /// `tuubid_reset`.
    pub(super) fn tuubid_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.tuubid_state_mut(guid) {
            s.marked_guid = ObjectGuid::EMPTY;
            s.order_ms = 5000;
            s.cleave_ms = 8000;
            s.sunder_ms = 6000;
        }
        let _ = guid;
    }

    /// `tuubid_update`.
    pub(super) fn tuubid_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Attack Order mark (; `<`).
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
                // `get_charmer_or_owner_player_or_player_itself` player
                // resolution : players mark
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
        // Cleave (; `<`).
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
        // Sunder Armor, self-cast (; `<`).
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

    /// `qiraji_warrior_reset` (778-786; the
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

    /// `qiraji_warrior_aggro`.
    pub(super) fn qiraji_warrior_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `qiraji_warrior_damage_taken`.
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
        // Also gates on `!IsNonMeleeSpellCasted(false)` ; the
        // reduced active-cast check is `bot_casting_spell`.
        if !enraged
            && self.creature_health_percent(guid) <= 20.0
            && self.bot_casting_spell(guid).is_none()
        {
            // `DoCast(victim, ENRAGE)`.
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

    /// `qiraji_warrior_update`.
    pub(super) fn qiraji_warrior_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Formation gate (`CreatureGroup`, S17;
        // `ruins_of_ahnqiraj.cpp:802-804`): no group -> return;
        // non-Tuubid-led or Tuubid-dead -> threat calc (combat
        // drive); Tuubid-led -> mark sync only, the current victim
        // stands and the drive's re-select is skipped.
        if self.creature_group_leader_low(guid).is_none() {
            return;
        }
        let (tuubid, tuubid_entry) = self
            .creature_group_leader_entry(guid)
            .unwrap_or((ObjectGuid::EMPTY, 0));
        let tuubid_led = !tuubid.is_empty() && tuubid_entry == AQ20_NPC_CAPTAIN_TUUBID;
        let Some(victim) = (if tuubid_led {
            self.unit_victim(guid)
        } else {
            self.script_combat_drive(guid, true)
        }) else {
            return;
        };
        // Mark-system target sync (Tuubid-led: the leader IS
        // `GetTuubidAI`'s Tuubid; otherwise the cached nearest
        // scan below stands in for it).
        let target_due = self.qiraji_warrior_state_mut(guid).is_some_and(|s| {
            if s.update_target_ms < diff_ms {
                true
            } else {
                s.update_target_ms = s.update_target_ms.saturating_sub(diff_ms);
                false
            }
        });
        if target_due {
            let cached = if tuubid_led {
                tuubid
            } else {
                self.qiraji_warrior_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.tuubid_guid)
            };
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
            // Tuubid-down needs no record: the gate derives it live
            // from the group leader each tick.
            if let Some(s) = self.qiraji_warrior_state_mut(guid) {
                s.update_target_ms = 1400;
            }
        }
        // Thunderclap: the check compares the creature's distance to
        // itself, always < 5.0, so the check is implemented
        // unconditionally.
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
        // Uppercut (; `<`).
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

    /// `swarmguard_needler_reset` (880-886; the
    /// cleave `urand` roll lives here, herod pattern).
    pub(super) fn swarmguard_needler_reset(&mut self, guid: ObjectGuid) {
        let cleave = self.rng.urand(6000, 12_000);
        if let Some(s) = self.swarmguard_needler_state_mut(guid) {
            s.update_target_ms = 2000;
            s.tuubid_guid = ObjectGuid::EMPTY;
            s.cleave_ms = cleave;
        }
    }

    /// `swarmguard_needler_aggro`.
    pub(super) fn swarmguard_needler_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `swarmguard_needler_update`.
    pub(super) fn swarmguard_needler_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Formation gate (`CreatureGroup`, S17;
        // `ruins_of_ahnqiraj.cpp:893-895`): no group -> return;
        // non-Tuubid-led or Tuubid-dead -> threat calc (combat
        // drive); Tuubid-led -> mark sync only, the current victim
        // stands and the drive's re-select is skipped.
        if self.creature_group_leader_low(guid).is_none() {
            return;
        }
        let (tuubid, tuubid_entry) = self
            .creature_group_leader_entry(guid)
            .unwrap_or((ObjectGuid::EMPTY, 0));
        let tuubid_led = !tuubid.is_empty() && tuubid_entry == AQ20_NPC_CAPTAIN_TUUBID;
        let Some(victim) = (if tuubid_led {
            self.unit_victim(guid)
        } else {
            self.script_combat_drive(guid, true)
        }) else {
            return;
        };
        // Mark-system target sync (Tuubid-led: the leader IS
        // `GetTuubidAI`'s Tuubid; otherwise the cached nearest
        // scan below stands in for it).
        let target_due = self.swarmguard_needler_state_mut(guid).is_some_and(|s| {
            if s.update_target_ms < diff_ms {
                true
            } else {
                s.update_target_ms = s.update_target_ms.saturating_sub(diff_ms);
                false
            }
        });
        if target_due {
            let cached = if tuubid_led {
                tuubid
            } else {
                self.swarmguard_needler_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.tuubid_guid)
            };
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
            // Tuubid-down needs no record: the gate derives it live
            // from the group leader each tick.
            if let Some(s) = self.swarmguard_needler_state_mut(guid) {
                s.update_target_ms = 1400;
            }
        }
        // Cleave (; `<`).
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
