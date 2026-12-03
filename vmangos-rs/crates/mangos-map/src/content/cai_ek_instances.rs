//! Gnomeregan + Uldaman (+ Stormwind / Dun Morogh / Sunken Temple) creature scripts.
//!
//! Lane `cai_ek_instances`: per-script consts + state (13 `*Ai` structs) and the
//! `Map` bodies for the EK-instances creature scripts. Shared content-script
//! dispatch (`CreatureScriptAi` variants, `for_script` arms,
//! `creature_script_*` arms) stays in the parent `content` module and routes here.
//!
//! Fork: `vmangos/src/scripts/eastern_kingdoms/` (gnomeregan
//! `boss_thermaplugg.cpp`, uldaman `uldaman.cpp` / `boss_archaedas.cpp` /
//! `boss_ironaya.cpp`, stormwind `stormwind_city.cpp` /
//! `quest_stormwind_rendezvous.cpp`, dun morogh `dun_morogh.cpp`, sunken temple
//! `sunken_temple.cpp`; per-script files cited in the moved census header below).

#[allow(clippy::wildcard_imports)]
use super::*;

// ===== lane cai_ek_instances (consts + state) =====
#[allow(dead_code)] // used by undispatched hooks (step-3 remainder)
const WINDSOR_NPC_STORMWIND_CITY_PATROL: u32 = 1976;
// Scratch transcription (Tier 3, EK instances CreatureAI): mechanical C++
// `ScriptedAI` -> Rust `Map` methods, mirroring the `boss_herod` /
// `mob_scarlet_trainee` shapes in `content.rs` (`CreatureScriptAi` enum +
// `for_script`, `<script>_reset` RNG-roll pattern, `script_combat_drive`
// head, fork `< diff` timer semantics — due branch does NOT decrement,
// `do_cast_spell_if_can` / `creature_health_percent` / `do_script_text` /
// `summon_creature`, room checks via `unit_position` distance math).
//
// Per script: {script_name, suggested CreatureScriptAi variant,
// state struct, hooks implemented}.
// - `npc_narm_faulk` -> `NarmFaulk` (`NarmFaulkAi`): reset, update,
//   spell_hit, move_in_line_of_sight (empty).
// - `boss_thermaplugg` -> `Thermaplugg` (`ThermapluggAi`): reset, aggro,
//   update, just_died, killed_unit, just_summoned,
//   summoned_movement_inform, summoned_despawn, just_reached_home.
// - `npc_reginald_windsor` -> `ReginaldWindsor` (`WindsorAi`): reset
//   (empty), reset_creature (helper), just_died, move_in_line_of_sight,
//   spell_hit, update, update_corpse* (helper).
// - `npc_squire_rowe` -> `SquireRowe` (`RoweAi`): reset (empty),
//   reset_creature (helper), movement_inform, update.
// - `npc_bartleby` -> `Bartleby` (`BartlebyAi`): reset, attacked_by,
//   damage_taken.
// - `npc_dashel_stonefist` -> `DashelStonefist` (`DashelAi`): reset,
//   attacked_by, damage_taken, update, just_reached_home (helper),
//   just_died, summoned_just_died*, summoned_despawn (helper).
// - `npc_malfurion_stormrage` -> `Malfurion` (`MalfurionAi`): reset, update.
// - `boss_archaedas` -> `Archaedas` (`ArchaedasAi`): reset, spell_hit,
//   killed_unit, just_reached_home (helper), enter_evade (pre-base only),
//   just_died, update.
// - `mob_archaedas_minions` -> `ArchaedasMinion` (`ArchaedasMinionAi`):
//   reset, enter_evade (pre-base only), join_combat (helper), spell_hit,
//   move_in_line_of_sight, update.
// - `boss_ironaya` -> `Ironaya` (`IronayaAi`): reset, aggro, update.
// - `mob_stone_keeper` -> `StoneKeeper` (`StoneKeeperAi`): reset,
//   enter_evade (pre-base only), just_died, update.
// - `mob_jadespine_basilisk` -> `JadespineBasilisk` (`JadespineAi`):
//   reset, update.
// - `mob_annora` -> `Annora` (`AnnoraAi`): reset, aggro (empty), update.
// (`*` = NO-DISPATCHER-YET: no `creature_script_*` dispatcher exists yet
// for the starred hook (`windsor_update_corpse`,
// `dashel_summoned_creature_just_died`); the rest route via the
// dispatchers named below. `npc_escortAI` / `FollowerAI` classes are
// NOT transcribed: see ESCORT-FRAMEWORK entries in unresolved.)
//
// Reused from `content.rs` (NOT redefined here): `DONE`, `IN_PROGRESS`,
// `GO_STATE_ACTIVE`, `GO_STATE_READY`, `GNO_TYPE_THERMAPLUGG`, `GNO_FAIL`,
// `GNO_MAX_GNOME_FACES`, `ULD_ULDAMAN_ENCOUNTER_*`, `ULD_DATA_*`,
// `ULD_GO_*`, `ULD_NPC_*`, `ULD_SPELL_STONED`,
// `ULD_SPELL_AWAKEN_EARTHEN_DWARF`, `ULD_SPELL_ARCHAEDAS_AWAKEN`,
// `ULD_NOT_STARTED`, `ULD_FAIL`, `STAND_STATE_STAND`, `STAND_STATE_KNEEL`,
// `SHEATH_UNARMED`, `SHEATH_MELEE`, `CastTarget`, `offsets::*`,
// `instance_get_data` / `instance_set_data` / `instance_get_data64` /
// `instance_set_data64`, `select_attacking_target` (RANDOM 0, TOPAGGRO 1),
// `modify_threat_percent_of`, `set_in_combat_with_zone`, `set_walk`,
// `handle_emote_command`, `nearest_creature_with_entry`,
// `nearest_gameobject_with_entry`, `despawn_creature_now`,
// `do_cast_spell_if_can`, `creature_health_percent`, `script_combat_drive`,
// `do_script_text`, `summon_creature`, `remove_auras_due_to_spell`,
// `object_get_field` / `object_set_field`, `unit_set_byte`,
// `unit_value_u32`, `set_virtual_item_by_id`, `set_speed_rate`,
// `creature_move_point` / `creature_move_chase`, `stop_moving`,
// `attack_start` / `attack_stop`, `enter_combat`, `use_door`, `go_state`,
// `unit_is_alive`, `unit_victim`, `threat_targets_sorted`.
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors + `creature_script_*` dispatcher arms all
// present (parent routes here).

// ---- `npc_narm_faulk` (`dun_morogh.cpp:13-54`) ----
const NARM_SAY_HEAL: i32 = 2281;
const NARM_SPELL_AWAKEN: u32 = 8593;
// `UNIT_STAND_STATE_DEAD` (`UnitDefines.h:109`); `STAND_STATE_STAND` and
// `STAND_STATE_KNEEL` already exist in `content.rs`.
const NARM_UNIT_STAND_STATE_DEAD: u8 = 7;
// `UNIT_DYNFLAG_DEAD` (`SharedDefines.h:1171`); read-modify-write through
// `UNIT_DYNAMIC_FLAGS` (no flag helper on `Map`).
const NARM_UNIT_DYNFLAG_DEAD: u32 = 0x20;

/// `npc_narm_faulkAI` state (fork member order).
pub(crate) struct NarmFaulkAi {
    life_timer_ms: u32,
    spell_hit: bool,
}

impl NarmFaulkAi {
    pub(super) fn new() -> Self {
        Self {
            life_timer_ms: 120_000,
            spell_hit: false,
        }
    }
}

// ---- `boss_thermaplugg` (`boss_thermaplugg.cpp:45-220`) ----
const THERM_SAY_AGGRO: i32 = 6173;
const THERM_SAY_PHASE: i32 = 6174;
const THERM_SAY_BOMB: i32 = 6176;
const THERM_SAY_SLAY: i32 = 6175;
const THERM_SPELL_ACTIVATE_BOMB_A: u32 = 11_511;
const THERM_SPELL_ACTIVATE_BOMB_B: u32 = 11_795;
const THERM_SPELL_KNOCK_AWAY: u32 = 10_101;
const THERM_SPELL_KNOCK_AWAY_AOE: u32 = 11_130;
const THERM_NPC_WALKING_BOMB: u32 = 7915;
// `SPELL_WALKING_BOMB_EFFECT` (11504) is never cast from this file's AI
// (bomb-side spell); dropped here.
const THERM_BOMB_SPAWN_Z: f32 = -316.2625;
// `TEMPSUMMON_CORPSE_DESPAWN` (`ObjectDefines.h`).
const THERM_TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;

/// `boss_thermapluggAI` state (fork member order; the instance-side bomb
/// faces stay in `GnomereganState` — `GNO_MAX_GNOME_FACES` reused).
pub(crate) struct ThermapluggAi {
    phase_two: bool,
    knock_away_timer_ms: u32,
    activate_bomb_timer_ms: u32,
    spawn_x: f32,
    spawn_y: f32,
    #[allow(dead_code)] // fork field; reader unmodeled (see lane unresolved)
    spawn_z: f32,
    summoned_bombs: Vec<ObjectGuid>,
    landed_bombs: Vec<ObjectGuid>,
}

impl ThermapluggAi {
    pub(super) fn new() -> Self {
        Self {
            phase_two: false,
            knock_away_timer_ms: 0,    // rolled by `thermaplugg_reset`
            activate_bomb_timer_ms: 0, // rolled by `thermaplugg_reset`
            spawn_x: 0.0,
            spawn_y: 0.0,
            spawn_z: 0.0,
            summoned_bombs: Vec::new(),
            landed_bombs: Vec::new(),
        }
    }
}

// ---- `npc_reginald_windsor` / `npc_squire_rowe`
// (`quest_stormwind_rendezvous.cpp`, ids from
// `quest_stormwind_rendezvous.h`) ----
const WINDSOR_SAY_WINDSOR1: i32 = 8091;
const WINDSOR_SAY_WINDSOR2: i32 = 8090;
const WINDSOR_SAY_WINDSOR3: i32 = 8107;
const WINDSOR_SAY_WINDSOR4: i32 = 8109;
const WINDSOR_SAY_ONYXIA1: i32 = 8119;
const WINDSOR_SAY_MARCUS1: i32 = 8121;
const WINDSOR_SAY_WINDSOR5: i32 = 8123;
const WINDSOR_SAY_WINDSOR6: i32 = 8133;
const WINDSOR_SAY_MARCUS2: i32 = 8124;
const WINDSOR_SAY_MARCUS3: i32 = 8125;
const WINDSOR_SAY_MARCUS4: i32 = 8132;
const WINDSOR_SAY_WINDSOR7: i32 = 8126;
const WINDSOR_SAY_WINDSOR8: i32 = 8134;
const WINDSOR_SAY_MARCUS5: i32 = 8127;
const WINDSOR_SAY_MARCUS6: i32 = 8128;
const WINDSOR_SAY_MARCUS7: i32 = 8129;
const WINDSOR_SAY_MARCUS8: i32 = 8130;
const WINDSOR_SAY_WINDSOR9: i32 = 8205;
const WINDSOR_SAY_WINDSOR10: i32 = 8206;
const WINDSOR_SAY_WINDSOR11: i32 = 8207;
// `SAY_WINDSOR12` (8208) is only read by the `GossipSelect` handler (other
// kind); dropped here.
const WINDSOR_SAY_WINDSOR13: i32 = 8210;
const WINDSOR_SAY_BOLVAR1: i32 = 8212;
const WINDSOR_SAY_WINDSOR14: i32 = 8211;
const WINDSOR_SAY_ONYXIA2: i32 = 8214;
const WINDSOR_SAY_ONYXIA3: i32 = 8215;
const WINDSOR_SAY_ONYXIA4: i32 = 8216;
const WINDSOR_SAY_WINDSOR15: i32 = 8218;
const WINDSOR_SAY_WINDSOR16: i32 = 8226;
const WINDSOR_SAY_WINDSOR17: i32 = 8227;
const WINDSOR_SAY_WINDSOR18: i32 = 8219;
const WINDSOR_SAY_WINDSOR19: i32 = 8228;
const WINDSOR_SAY_BOLVAR2: i32 = 8236;
const WINDSOR_SAY_ONYXIA5: i32 = 8235;
const WINDSOR_SAY_BOLVAR3: i32 = 8237;
const WINDSOR_SAY_ONYXIA6: i32 = 8238;
const WINDSOR_SAY_ONYXIA7: i32 = 8239;
const WINDSOR_SAY_WINDSOR20: i32 = 8247;
const WINDSOR_SAY_ONYXIA8: i32 = 8246;
const WINDSOR_SAY_ONYXIA9: i32 = 8248;
const WINDSOR_SAY_BOLVAR4: i32 = 8266;
const WINDSOR_SAY_BOLVAR5: i32 = 8249;
const WINDSOR_SAY_WINDSOR21: i32 = 8250;
const WINDSOR_SAY_WINDSOR22: i32 = 8251;
const WINDSOR_SAY_HISS: i32 = 8245;
const WINDSOR_NPC_REGINALD_WINDSOR: u32 = 12_580;
const WINDSOR_NPC_ANDUIN_WRYNN: u32 = 1747;
/// `NPC_ONYXIA_ELITE_GUARD` for the case-68 guard morph (S-41F).
const WINDSOR_NPC_ONYXIA_ELITE_GUARD: u32 = 12739;
const WINDSOR_NPC_BOLVAR_FORDRAGON: u32 = 1748;
const WINDSOR_NPC_KATRANA_PRESTOR: u32 = 1749;
const WINDSOR_NPC_STORMWIND_CITY_GUARD: u32 = 68;
const WINDSOR_NPC_MERCUTIO: u32 = 12_581;
pub(crate) const WINDSOR_NPC_MARCUS_JONATHAN: u32 = 466;
const WINDSOR_NPC_STORMWIND_ROYAL_GUARD: u32 = 1756;
const WINDSOR_NPC_ROWE: u32 = 17_804;
const WINDSOR_NPC_LADY_ONYXIA: u32 = 12_756;
// `FACTION_BOLVAR_COMBAT` (11) is only read by `SetFactionTemporary`
// (case 71, NEEDS-MAP-HELPER); dropped here.
const WINDSOR_SPELL_GREATER_INVISIBILITY: u32 = 16_380;
const WINDSOR_SPELL_INVISIBILITY: u32 = 23_452;
const WINDSOR_SPELL_WINDSOR_DEATH: u32 = 20_465;
const WINDSOR_SPELL_WINDSOR_READ_TABLETS: u32 = 20_358;
const WINDSOR_SPELL_PRESTOR_DESPAWNS: u32 = 20_466;
const WINDSOR_SPELL_WINDSOR_DISMISS_HORSE: u32 = 20_000;
/// `MOUNT_WINDSOR` (2410) for the squire-mount arm (S-41F).
const WINDSOR_MOUNT_WINDSOR: u32 = 2410;
// `TEMPSUMMON_TIMED_DESPAWN` / `TEMPSUMMON_MANUAL_DESPAWN`
// (`ObjectDefines.h`).
const WINDSOR_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
const WINDSOR_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
// `UNIT_NPC_FLAG_GOSSIP` / `UNIT_NPC_FLAG_QUESTGIVER` (`UnitDefines.h`);
// read-modify-write through `UNIT_NPC_FLAGS`.
const WINDSOR_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
const WINDSOR_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
// `UNIT_FLAG_SPAWNING` / `UNIT_FLAG_IMMUNE_TO_NPC` /
// `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h`); read-modify-write
// through `UNIT_FIELD_FLAGS`.
const WINDSOR_UNIT_FLAG_SPAWNING: u32 = 0x02;
const WINDSOR_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
const WINDSOR_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
// `SharedDefines.h` emotes used by the rendezvous scene (`EMOTE_ONESHOT_*`
// 4/25 and `EMOTE_STATE_KNEEL` 68 appear only in the escort scripts, not
// here; dropped).
const WINDSOR_EMOTE_ONESHOT_SALUTE: u32 = 66;
const WINDSOR_EMOTE_ONESHOT_KNEEL: u32 = 16;
const WINDSOR_EMOTE_STATE_STAND: u32 = 26;
const WINDSOR_EMOTE_STATE_READYUNARMED: u32 = 27;

/// `GO_FLARE_OF_JUSTICE` (`quest_stormwind_rendezvous.cpp:895`).
const ROWE_GO_FLARE_OF_JUSTICE: u32 = 181_987;

/// `RoweWaypoints` (`quest_stormwind_rendezvous.h:14`); coords truncated
/// to f32-exact digits (clippy `excessive_precision`).
const WINDSOR_ROWE_WAYPOINTS: [(f32, f32, f32, f32); 2] = [
    (-9058.07, 441.32, 93.06, 3.84),
    (-9084.88, 419.23, 92.42, 3.83),
];

/// `WindsorWaypoints` (header:16); coords truncated to f32-exact digits.
const WINDSOR_WAYPOINTS: [(f32, f32, f32, f32); 24] = [
    (-9050.406, 443.9748, 93.056_46, 0.659_825),
    (-8_968.009, 509.7718, 96.35075, 0.67946),
    (-8954.639, 519.9204, 96.355_45, 0.680_187),
    (-8933.738, 500.6835, 93.842_25, 5.941_573),
    (-8923.248, 496.4643, 93.858_48, 0.688_045),
    (-8907.83, 509.0356, 93.842_53, 2.163_023),
    (-8927.303, 542.1735, 94.2917, 0.606_364),
    (-8825.773, 623.5659, 93.838_07, 5.484_471),
    (-8795.21, 590.4003, 97.495_56, 0.644_063),
    (-8769.718, 608.1933, 97.130_69, 5.507_248),
    (-8736.326, 574.9558, 97.385_05, 3.886_185),
    (-8749.044, 560.5253, 97.400_31, 5.502_535),
    (-8_730.701, 540.4664, 101.10537, 5.43185),
    (-8713.183, 519.7654, 97.1854, 0.707_678),
    (-8673.321, 554.136, 97.267_71, 6.174_048),
    (-8651.263, 551.696, 97.002_98, 5.525_308),
    (-8618.139, 518.5734, 103.123_64, 5.497_819),
    (-8566.014, 465.5368, 104.597_16, 5.481_625),
    (-8548.403, 466.6807, 104.533_55, 5.387_382),
    (-8529.295, 443.3765, 104.917_05, 5.399_162),
    (-8507.088, 415.8473, 108.385_86, 5.371_674),
    (-8486.496, 389.7504, 108.590_25, 5.391_308),
    (-8455.6875, 351.0543, 120.885_91, 5.391_308),
    (-8446.393, 339.6028, 121.329_51, 5.359_892),
];

/// `WindsorEventMove` (header:19); coords truncated to f32-exact digits.
pub(crate) const WINDSOR_EVENT_MOVE: [(f32, f32, f32, f32); 16] = [
    (-8964.974, 512.1945, 96.355_25, 3.835_189),
    (-8963.196, 510.0565, 96.355_24, 3.835_189),
    (-8961.235, 507.6968, 96.595_34, 3.835_189),
    (-8959.597, 505.7254, 96.595_49, 3.835_189),
    (-8967.41, 515.1235, 96.354_88, 3.835_189),
    (-8968.841, 516.8445, 96.595_25, 3.835_189),
    (-8970.6875, 519.0658, 96.595_25, 3.835_189),
    (-8958.586, 506.908, 96.595_63, 2.294_317),
    (-8960.827, 505.0794, 96.593_97, 2.255_047),
    (-8962.866, 503.415, 96.591_33, 2.255_047),
    (-8969.5625, 520.0146, 96.59567, 5.38879),
    (-8_971.773, 518.2399, 96.5942, 5.38879),
    (-8973.924, 516.5136, 96.5909, 5.475_183),
    (-8_976.55, 514.4057, 96.59006, 5.38879),
    (-8506.341, 338.3644, 120.885_84, 6.219_385),
    (-8449.007, 337.6935, 121.329_55, 5.826_686),
];

/// `WindsorSummon` (header:21).
const WINDSOR_SUMMON: (f32, f32, f32, f32) = (-9148.40, 371.32, 91.0, 0.70);

/// `npc_reginald_windsorAI` state (header member order).
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct WindsorAi {
    pub(super) timer_ms: u32,
    pub(super) tick: u32,
    guard_guids: Vec<ObjectGuid>,
    drag_guids: Vec<ObjectGuid>,
    player_guid: Option<ObjectGuid>,
    begin: bool,
    summon_horse: bool,
    shoo_horse: bool,
    begin_quest: bool,
    need_check: bool,
    guard_need: [bool; 6],
    phase_finale: bool,
    the_end: bool,
    combat_just_ended: bool,
    greet_player: bool,
    quest_accepted: bool,
    rowe_knows: bool,
    final_timer_ms: u32,
    guard_timer_ms: [u32; 6],
    despawn_timer_ms: u32,
    squire_rowe_guid: ObjectGuid,
}

impl WindsorAi {
    pub(super) fn new() -> Self {
        Self {
            timer_ms: 3000,
            tick: 0,
            guard_guids: vec![ObjectGuid::EMPTY; 30],
            drag_guids: vec![ObjectGuid::EMPTY; 10],
            player_guid: None,
            begin: true,
            summon_horse: false,
            shoo_horse: false,
            begin_quest: false,
            need_check: false,
            guard_need: [false; 6],
            phase_finale: false,
            the_end: false,
            combat_just_ended: false,
            greet_player: false,
            quest_accepted: false,
            rowe_knows: false,
            // Fork leaves `FinalTimer` uninitialized until `EndScene`;
            // 0 = never armed.
            final_timer_ms: 0,
            guard_timer_ms: [0; 6],
            despawn_timer_ms: 300_000,
            squire_rowe_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `npc_squire_roweAI` state (header member order).
pub(crate) struct RoweAi {
    timer_ms: u32,
    step: u32,
    event_processed: bool,
    windsor_up: bool,
    player_guid: ObjectGuid,
}

impl RoweAi {
    pub(super) fn new() -> Self {
        Self {
            timer_ms: 0, // set by `rowe_reset_creature`
            step: 0,
            event_processed: false,
            windsor_up: false,
            player_guid: ObjectGuid::EMPTY,
        }
    }
}

// ---- `npc_bartleby` (`stormwind_city.cpp:42-81`) ----
// `FACTION_ENEMY` (168) is only read by `SetFactionTemplateId`
// (NEEDS-MAP-HELPER) and the `QuestAccept` handler (other kind); dropped.
// `QUEST_BEAT` (1640) is only read by the `QuestAccept` handler (other
// kind); dropped here.

// ---- `npc_dashel_stonefist` (`stormwind_city.cpp:137-417`) ----
// `SAY_PROGRESS_1` (1961) is only read by the `QuestAccept` handler (other
// kind); dropped here.
const DASH_SAY_PROGRESS_2: i32 = 1712;
const DASH_SAY_PROGRESS_3: i32 = 1713;
const DASH_SAY_PROGRESS_4: i32 = 1716;
const DASH_SAY_PROGRESS_5: i32 = 1715;
// `NPC_OLD_TOWN_THUG` (4969) + `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (1) are
// only read by the thug summons in the `QuestAccept` handler (other kind);
// dropped here.
// `QUEST_MISSING_DIPLO_PT8` (1447) is only read by quest-credit calls
// (NEEDS-MAP-HELPER); dropped here.
// `FACTION_NEUTRAL` (189) / `FACTION_IRONFORGE` (122) /
// `FACTION_FRIENDLY_TO_ALL` (35) are only read by `SetFactionTemplateId`
// (NEEDS-MAP-HELPER) and the `QuestAccept` handler (other kind); dropped.
// `MDQP_*` phase ids (fork values kept: SAY3 = 4, no phase 3).
const DASH_MDQP_NONE: u32 = 0;
const DASH_MDQP_SAY1: u32 = 1;
const DASH_MDQP_SAY2: u32 = 2;
const DASH_MDQP_SAY3: u32 = 4;
const DASH_MDQP_THUG_WALK_AWAY_1: u32 = 5;
const DASH_MDQP_THUG_WALK_AWAY_2: u32 = 6;
const DASH_MDQP_QUEST_COMPLETE: u32 = 7;
// `UNIT_NPC_FLAG_QUESTGIVER` (`UnitDefines.h`); read-modify-write through
// `UNIT_NPC_FLAGS`.
const DASH_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
// (`UNIT_FLAG_IMMUNE_TO_NPC` 0x200: only the `QuestAccept` thug setup reads
// it; dropped here.)
/// Thug reset positions (`aThugResetPosition`).
const DASH_THUG_RESET_POS: [(f32, f32, f32); 2] = [
    (-8_669.339, 448.363, 99.74001),
    (-8_686.397, 447.5957, 99.99441),
];

/// `npc_bartlebyAI` state.
pub(crate) struct BartlebyAi {
    // Fork ctor snapshots `GetFactionTemplateId()`; 0 = unset (the
    // integrator seeds it from the creature template at bind).
    normal_faction: u32,
}

impl BartlebyAi {
    pub(super) fn new() -> Self {
        Self { normal_faction: 0 }
    }
}

/// `npc_dashel_stonefistAI` state (fork member order).
pub(crate) struct DashelAi {
    thugs: Vec<ObjectGuid>,
    event_phase: u32,
    dialog_started: bool,
    player_guid: ObjectGuid,
    next_phase_delay_ms: u32,
    thugs_alive: bool,
    quest_fight_started: bool,
}

impl DashelAi {
    pub(super) fn new() -> Self {
        Self {
            thugs: vec![ObjectGuid::EMPTY; 2],
            event_phase: DASH_MDQP_NONE,
            dialog_started: false,
            player_guid: ObjectGuid::EMPTY,
            next_phase_delay_ms: 3000,
            thugs_alive: false,
            // Fork ctor sets `m_questFightStarted = false` before `Reset`.
            quest_fight_started: false,
        }
    }
}

// ---- `npc_malfurion_stormrage` (`sunken_temple.cpp:57-138`) ----
const MALF_EMOTE_MALFURION1: i32 = 11_191;
const MALF_SAY_MALFURION1: i32 = 11_193;
const MALF_SAY_MALFURION2: i32 = 11_194;
const MALF_SAY_MALFURION3: i32 = 11_195;
const MALF_SAY_MALFURION4: i32 = 11_196;
const MALF_MAX_TEMPLE_SPEECHES: u32 = 7;
const MALF_SPELL_RESURRECT_VISUAL: u32 = 20_761;
// `VISIBILITY_OFF` 0 / `VISIBILITY_ON` 1 (`UnitDefines.h:529-530`):
// `UnitVisibility` (`mangos_entities::unit`) owns the values now.
// `UNIT_NPC_FLAG_QUESTGIVER` / `UNIT_NPC_FLAG_GOSSIP` (`UnitDefines.h`);
// read-modify-write through `UNIT_NPC_FLAGS`.
const MALF_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
const MALF_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
// `SharedDefines.h` emotes used by the temple speech.
const MALF_EMOTE_ONESHOT_ROAR: u32 = 15;
const MALF_EMOTE_ONESHOT_BOW: u32 = 2;

/// `npc_malfurionAI` state (fork member order).
pub(crate) struct MalfurionAi {
    say_timer_ms: u32,
    speech: u32,
    in_dungeon: bool,
}

impl MalfurionAi {
    pub(super) fn new() -> Self {
        Self {
            say_timer_ms: 3000,
            speech: 0,
            // Fork ctor snapshots `GetMap()->IsDungeon()`; false until the
            // integrator seeds it at spawn (see `malfurion_reset`).
            in_dungeon: false,
        }
    }
}

// ---- `boss_archaedas` (`boss_archaedas.cpp:60-243`) ----
const ARCH_SAY_AGGRO: i32 = 3400;
const ARCH_SAY_SUMMON: i32 = 6536;
const ARCH_SAY_SUMMON_2: i32 = 6537;
const ARCH_SAY_SLAY: i32 = 6215;
const ARCH_SPELL_GROUND_TREMOR: u32 = 6524;
const ARCH_SPELL_STONE_DWARF_AWAKEN: u32 = 10_254;
const ARCH_SPELL_AWAKEN_EARTHEN_GUARDIAN: u32 = 10_252;
const ARCH_SPELL_AWAKEN_VAULT_WARDER: u32 = 10_258;
// `SetFactionTemporary(415, ...)` (cpp 194/200) has no faction helper on
// `Map` (NEEDS-MAP-HELPER); no faction const emitted.
// `UNIT_FLAG_IMMUNE_TO_PLAYER` / `UNIT_FLAG_IMMUNE_TO_NPC` /
// `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h`); read-modify-write
// through `UNIT_FIELD_FLAGS`. (`ULD_UNIT_FLAG_FROZEN` already covers the
// combined mask; the single bits are re-declared for the flag-clear
// sites, which must not clear the combined alias.)
const ARCH_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const ARCH_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
const ARCH_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;

/// `boss_archaedasAI` state (fork member order).
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct ArchaedasAi {
    tremor_timer_ms: u32,
    awaken_timer_ms: i32,
    wall_minion_timer_ms: u32,
    room_check_ms: u32,
    waking_up: bool,
    guardians_awake: bool,
    vault_warders_awake: bool,
    just_created: bool,
    spawn_x: f32,
    spawn_y: f32,
    #[allow(dead_code)] // fork field; reader unmodeled (see lane unresolved)
    spawn_z: f32,
}

impl ArchaedasAi {
    pub(super) fn new() -> Self {
        Self {
            tremor_timer_ms: 60_000,
            awaken_timer_ms: 0,
            wall_minion_timer_ms: 10_000,
            room_check_ms: 500,
            waking_up: false,
            guardians_awake: false,
            vault_warders_awake: false,
            // Fork ctor sets `bJustCreated = true` after `Reset()`.
            just_created: true,
            // Fork ctor snapshots the respawn coords; 0.0 until the
            // integrator seeds them at spawn (see `archaedas_reset`).
            spawn_x: 0.0,
            spawn_y: 0.0,
            spawn_z: 0.0,
        }
    }
}

// ---- `mob_archaedas_minions` (`boss_archaedas.cpp:254-399`) ----
const ARCHMIN_SPELL_RECONSTRUCT: u32 = 10_260;
const ARCHMIN_SPELL_TRAMPLE: u32 = 5568;

/// `mob_archaedas_minionsAI` state (fork member order).
/// `uiArcing_Timer` (cpp 262/273) is never read by the fork `UpdateAI`;
/// dropped (unused field = error).
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct ArchaedasMinionAi {
    trample_timer_ms: u32,
    reconstruct_timer_ms: u32,
    awaken_timer_ms: u32,
    wake_spell_hit: bool,
    woken_up: bool,
    waking_up: bool,
    awake: bool,
}

impl ArchaedasMinionAi {
    pub(super) fn new() -> Self {
        Self {
            trample_timer_ms: 0,     // rolled by `archaedas_minion_reset`
            reconstruct_timer_ms: 0, // rolled by `archaedas_minion_reset`
            awaken_timer_ms: 4000,
            wake_spell_hit: false,
            woken_up: false,
            waking_up: false,
            awake: false,
        }
    }
}

// ---- `boss_ironaya` (`boss_ironaya.cpp:32-113`) ----
const IRON_SAY_AGGRO: i32 = 3261;
const IRON_SPELL_ARCINGSMASH: u32 = 8374;
const IRON_SPELL_KNOCKAWAY: u32 = 10_101;
const IRON_SPELL_WSTOMP: u32 = 11_876;
// `UNIT_FLAG_IMMUNE_TO_PLAYER` / `UNIT_FLAG_IMMUNE_TO_NPC`
// (`UnitDefines.h`); read-modify-write through `UNIT_FIELD_FLAGS`.
const IRON_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const IRON_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;

/// `boss_ironayaAI` state (fork member order).
pub(crate) struct IronayaAi {
    // Fork never initializes `Arcing_Timer` (ctor only clears the bools);
    // 0 + explicit note so the first update tick casts immediately, same
    // as an uninitialized-timer fork build in practice would eventually do
    // only by accident — integrator decision (see unresolved).
    arcing_timer_ms: u32,
    casted_wstomp: bool,
    casted_knockaway: bool,
    moved: bool,
}

impl IronayaAi {
    pub(super) fn new() -> Self {
        Self {
            // Fork never initializes `Arcing_Timer` (UB); 0 casts on the
            // first update tick — integrator decision (see unresolved).
            arcing_timer_ms: 0,
            casted_wstomp: false,
            casted_knockaway: false,
            moved: false,
        }
    }
}

// ---- `mob_stone_keeper` (`uldaman.cpp:69-119`) ----
const KEEPER_SPELL_TRAMPLE: u32 = 5568;

/// `mob_stone_keeperAI` state.
pub(crate) struct StoneKeeperAi {
    trample_timer_ms: u32,
}

impl StoneKeeperAi {
    pub(super) fn new() -> Self {
        Self {
            trample_timer_ms: 0, // rolled by `stone_keeper_reset`
        }
    }
}

// ---- `mob_jadespine_basilisk` (`uldaman.cpp:128-167`) ----
const JADE_SPELL_CRYSTALLINE_SLUMBER: u32 = 3636;

/// `mob_jadespine_basiliskAI` state.
pub(crate) struct JadespineAi {
    slumber_timer_ms: u32,
}

impl JadespineAi {
    pub(super) fn new() -> Self {
        Self {
            slumber_timer_ms: 2000,
        }
    }
}

// ---- `mob_annora` (`uldaman.cpp:171-221`, script `mob_annora`) ----
const ANNO_NPC_SCORPION: u32 = 7078;
const ANNO_MOVE_X: f32 = -164.3657;
const ANNO_MOVE_Y: f32 = 210.7687;
const ANNO_MOVE_Z: f32 = -49.572;
// `UNIT_FLAG_IMMUNE_TO_PLAYER` / `UNIT_FLAG_IMMUNE_TO_NPC`
// (`UnitDefines.h`); read-modify-write through `UNIT_FIELD_FLAGS`.
const ANNO_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const ANNO_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
// `VISIBILITY_OFF` 0 / `VISIBILITY_ON` 1 (`UnitDefines.h:529-530`):
// `UnitVisibility` (`mangos_entities::unit`) owns the values now.

/// `AnnoraAI` state (fork member order).
pub(crate) struct AnnoraAi {
    scorpion_count: u32,
    spawned: bool,
}

impl AnnoraAi {
    pub(super) fn new() -> Self {
        Self {
            // Fork ctor zeroes `m_uiNbScorpion` / `isSpawned` before
            // `Reset()` (which is empty); counts refresh in `update`.
            scorpion_count: 0,
            spawned: false,
        }
    }
}

// ---------------------------------------------------------------------------
// `Map` hook bodies. Needs `ai.rs`: `NarmFaulk` / `Thermaplugg` /
// `ReginaldWindsor` / `SquireRowe` / `Bartleby` / `DashelStonefist` /
// `Malfurion` / `Archaedas` / `ArchaedasMinion` / `Ironaya` / `StoneKeeper`
// / `JadespineBasilisk` / `Annora` `CreatureScriptAi` variants,
// `for_script` arms, `CreatureAi::<snake>()` / `<snake>_mut()` accessors
// (mirroring `herod_mut` / `trainee_mut`), and `creature_script_*`
// dispatch arms (unresolved).
// ---------------------------------------------------------------------------

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn narm_faulk_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NarmFaulkAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::NarmFaulk(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_narm_faulkAI::Reset` (`dun_morogh.cpp:20-26`).
    pub(super) fn narm_faulk_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.narm_faulk_state_mut(guid) {
            s.life_timer_ms = 120_000;
            s.spell_hit = false;
        }
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_DYNAMIC_FLAGS),
            NARM_UNIT_DYNFLAG_DEAD,
        );
        self.unit_set_byte(
            guid,
            offsets::UNIT_FIELD_BYTES_1,
            0,
            NARM_UNIT_STAND_STATE_DEAD,
        );
    }

    /// `npc_narm_faulkAI::MoveInLineOfSight` (cpp 28: explicit no-op).
    /// Routed via `creature_script_move_in_line_of_sight`.
    #[allow(clippy::unused_self)]
    pub(super) fn narm_faulk_move_in_line_of_sight(&mut self, _guid: ObjectGuid) {}

    /// `npc_narm_faulkAI::UpdateAI` (cpp 30-39).
    pub(super) fn narm_faulk_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // `IsStandingUp()`: stand state is anything but dead.
        let standing = (self.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_1) & 0xFF)
            != u32::from(NARM_UNIT_STAND_STATE_DEAD);
        if !standing {
            return;
        }
        let expired = match self.narm_faulk_state_mut(guid) {
            Some(s) => {
                if s.life_timer_ms < diff_ms {
                    true
                } else {
                    s.life_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if expired {
            self.enter_evade_mode(guid);
        }
    }

    /// `npc_narm_faulkAI::SpellHit` (cpp 41-51; routed via `creature_script_spell_hit`).
    pub(super) fn narm_faulk_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        let hit = self
            .narm_faulk_state_mut(guid)
            .is_some_and(|s| !s.spell_hit);
        if spell_id != NARM_SPELL_AWAKEN || !hit {
            return;
        }
        // `m_creature->SetStandState(UNIT_STAND_STATE_STAND)`.
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_DYNAMIC_FLAGS), 0);
        // `RemoveAllAuras` is commented out in the fork (cpp 47); omitted.
        self.do_script_text(NARM_SAY_HEAL, guid, Some(caster), -1);
        if let Some(s) = self.narm_faulk_state_mut(guid) {
            s.spell_hit = true;
        }
    }

    fn thermaplugg_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ThermapluggAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Thermaplugg(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_thermapluggAI::Reset` (cpp 65-74).
    pub(super) fn thermaplugg_reset(&mut self, guid: ObjectGuid) {
        let knock_away = self.rng.urand(17_000, 20_000);
        let activate = self.rng.urand(10_000, 15_000);
        if let Some(s) = self.thermaplugg_state_mut(guid) {
            s.knock_away_timer_ms = knock_away;
            s.activate_bomb_timer_ms = activate;
            s.phase_two = false;
            s.spawn_x = 0.0;
            s.spawn_y = 0.0;
            s.spawn_z = 0.0;
            s.landed_bombs.clear();
        }
    }

    /// `boss_thermapluggAI::Aggro` (cpp 86-99).
    pub(super) fn thermaplugg_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(THERM_SAY_AGGRO, guid, None, -1);
        self.instance_set_data(GNO_TYPE_THERMAPLUGG, IN_PROGRESS);
        if let Some(p) = self.unit_position(guid) {
            if let Some(s) = self.thermaplugg_state_mut(guid) {
                s.spawn_x = p.x;
                s.spawn_y = p.y;
                s.spawn_z = p.z;
            }
        }
        // `m_asBombFaces` (cpp 93) is instance state (`GnomereganState`);
        // the bomb-face loop in `thermaplugg_update` reads it there.
    }

    /// `boss_thermapluggAI::JustDied` (cpp 78-84).
    pub(super) fn thermaplugg_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(GNO_TYPE_THERMAPLUGG, DONE);
        if let Some(s) = self.thermaplugg_state_mut(guid) {
            s.summoned_bombs.clear();
        }
    }

    /// `boss_thermapluggAI::KilledUnit` (cpp 76).
    pub(super) fn thermaplugg_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        self.do_script_text(THERM_SAY_SLAY, guid, None, -1);
    }

    /// `boss_thermapluggAI::JustReachedHome` (cpp 101-113; routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn thermaplugg_just_reached_home(&mut self, guid: ObjectGuid) {
        self.instance_set_data(GNO_TYPE_THERMAPLUGG, GNO_FAIL);
        let bombs = self
            .thermaplugg_state_mut(guid)
            .map(|s| s.summoned_bombs.clone())
            .unwrap_or_default();
        for bomb in bombs {
            if self.creatures.contains_key(&bomb) {
                self.despawn_creature_now(bomb, 0);
            }
        }
        if let Some(s) = self.thermaplugg_state_mut(guid) {
            s.summoned_bombs.clear();
        }
    }

    /// `boss_thermapluggAI::JustSummoned` (cpp 115-129).
    pub(super) fn thermaplugg_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        let is_bomb = self
            .creatures
            .get(&created)
            .is_some_and(|c| c.info.entry == THERM_NPC_WALKING_BOMB);
        if !is_bomb {
            return;
        }
        if let Some(s) = self.thermaplugg_state_mut(guid) {
            s.summoned_bombs.push(created);
        }
        let Some((sx, sy, sz)) = self
            .thermaplugg_state_mut(guid)
            .map(|s| (s.spawn_x, s.spawn_y, s.spawn_z))
        else {
            return;
        };
        let Some(p) = self.unit_position(created) else {
            return;
        };
        let (px, py) = (p.x, p.y);
        let fx = 0.2 * sx + 0.8 * px;
        let fy = 0.2 * sy + 0.8 * py;
        let fz = sz - 2.0;
        // `UpdateGroundPositionZ(fX, fY, fZ)` (cpp 125): ground the destination.
        let gz = self.ground_z(fx, fy, fz);
        self.creature_move_point(created, 1, Position::new(fx, fy, gz, 0.0), 0, 0.0, 0.0);
    }

    /// `boss_thermapluggAI::SummonedMovementInform` (cpp 130-134; routed via
    /// `creature_script_summoned_movement_inform`).
    pub(super) fn thermaplugg_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
        point_id: u32,
    ) {
        let is_bomb = self
            .creatures
            .get(&summoned)
            .is_some_and(|c| c.info.entry == THERM_NPC_WALKING_BOMB);
        if !is_bomb || point_id != 1 {
            return;
        }
        if let Some(s) = self.thermaplugg_state_mut(guid) {
            s.landed_bombs.push(summoned);
        }
    }

    /// `boss_thermapluggAI::SummonedCreatureDespawn` (cpp 136; routed via
    /// `creature_script_summoned_creature_despawn`).
    pub(super) fn thermaplugg_summoned_despawn(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        if let Some(s) = self.thermaplugg_state_mut(guid) {
            s.summoned_bombs.retain(|g| *g != summoned);
        }
    }

    /// `boss_thermapluggAI::UpdateAI` (cpp 138-219).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn thermaplugg_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // OOC work the fork does BEFORE the `SelectHostileTarget` check
        // (cpp 143-152): landed bombs follow Thermaplugg.
        let landed = self
            .thermaplugg_state_mut(guid)
            .map(|s| s.landed_bombs.clone())
            .unwrap_or_default();
        if !landed.is_empty() {
            for bomb in &landed {
                // `MoveFollow(m_creature, 0.0, 0.0)` (cpp 148).
                self.creature_move_follow(*bomb, guid, 0.0, 0.0);
            }
            if let Some(s) = self.thermaplugg_state_mut(guid) {
                s.landed_bombs.clear();
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if !self
            .thermaplugg_state_mut(guid)
            .is_some_and(|s| s.phase_two)
            && self.creature_health_percent(guid) < 50.0
        {
            self.do_script_text(THERM_SAY_PHASE, guid, None, -1);
            if let Some(s) = self.thermaplugg_state_mut(guid) {
                s.phase_two = true;
            }
        }
        let phase_two = self
            .thermaplugg_state_mut(guid)
            .is_some_and(|s| s.phase_two);
        // Knock Away.
        let knock_due = match self.thermaplugg_state_mut(guid) {
            Some(s) => {
                if s.knock_away_timer_ms < diff_ms {
                    true
                } else {
                    s.knock_away_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if knock_due {
            if phase_two {
                if self.do_cast_spell_if_can(guid, THERM_SPELL_KNOCK_AWAY_AOE, CastTarget::SelfCast)
                {
                    if let Some(s) = self.thermaplugg_state_mut(guid) {
                        s.knock_away_timer_ms = 12_000;
                    }
                }
            } else if self.do_cast_spell_if_can(
                guid,
                THERM_SPELL_KNOCK_AWAY,
                CastTarget::Unit(victim),
            ) {
                let next = self.rng.urand(17_000, 20_000);
                if let Some(s) = self.thermaplugg_state_mut(guid) {
                    s.knock_away_timer_ms = next;
                }
            }
        }
        // Activate Bomb.
        let bomb_due = match self.thermaplugg_state_mut(guid) {
            Some(s) => {
                if s.activate_bomb_timer_ms < diff_ms {
                    true
                } else {
                    s.activate_bomb_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if bomb_due {
            let spell = if phase_two {
                THERM_SPELL_ACTIVATE_BOMB_B
            } else {
                THERM_SPELL_ACTIVATE_BOMB_A
            };
            if self.do_cast_spell_if_can(guid, spell, CastTarget::SelfCast) {
                let secs = if phase_two {
                    self.rng.urand(6, 12)
                } else {
                    self.rng.urand(12, 17)
                };
                if let Some(s) = self.thermaplugg_state_mut(guid) {
                    s.activate_bomb_timer_ms = secs * 1_000;
                }
                // `!urand(0, 5)`: say on roll 0 (cpp 181).
                if self.rng.urand(0, 5) == 0 {
                    self.do_script_text(THERM_SAY_BOMB, guid, None, -1);
                }
            }
        }
        // Spawn bombs from activated faces (cpp 188-216). Face state lives
        // in `GnomereganState`; collect first so the summon borrows end.
        let faces: Vec<(usize, f32, f32)> = self
            .gnomeregan()
            .map(|gno| {
                gno.bomb_faces
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.activated)
                    .map(|(i, f)| (i, f.face))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(i, face_guid)| self.object_position(face_guid).map(|p| (i, p.x, p.y)))
            .collect();
        let (sx, sy) = match self.thermaplugg_state_mut(guid) {
            Some(s) => (s.spawn_x, s.spawn_y),
            None => return,
        };
        for (i, fx, fy) in faces {
            // The per-face bomb timer (`m_uiBombTimer`, cpp 210) mutates
            // instance state; each arm re-borrows so summons can run.
            let tick = match self.gnomeregan_mut() {
                Some(gno) => {
                    let face = &mut gno.bomb_faces[i];
                    if face.bomb_timer_ms < diff_ms {
                        face.bomb_timer_ms = 0;
                        true
                    } else {
                        face.bomb_timer_ms -= diff_ms;
                        false
                    }
                }
                None => false,
            };
            if !tick {
                continue;
            }
            let bomb_count = self
                .creatures
                .values()
                .filter(|c| {
                    c.info.entry == THERM_NPC_WALKING_BOMB
                        && self
                            .object_position(c.unit.guid())
                            .and_then(|bp| self.unit_position(guid).map(|mp| (bp, mp)))
                            .is_some_and(|(bp, mp)| {
                                let dx = bp.x - mp.x;
                                let dy = bp.y - mp.y;
                                dx * dx + dy * dy <= 250.0 * 250.0
                            })
                })
                .count();
            if bomb_count < GNO_MAX_GNOME_FACES {
                let fx = 0.35 * sx + 0.65 * fx;
                let fy = 0.35 * sy + 0.65 * fy;
                self.summon_creature(
                    THERM_NPC_WALKING_BOMB,
                    Position::new(fx, fy, THERM_BOMB_SPAWN_Z, 0.0),
                    guid,
                    THERM_TEMPSUMMON_CORPSE_DESPAWN,
                    0,
                );
            }
            let next = self.rng.urand(10_000, 25_000);
            if let Some(gno) = self.gnomeregan_mut() {
                gno.bomb_faces[i].bomb_timer_ms = next;
            }
        }
    }

    pub(super) fn windsor_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WindsorAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::ReginaldWindsor(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_reginald_windsorAI::Reset` (header: fork `Reset()` is empty).
    #[allow(clippy::unused_self)]
    pub(super) fn windsor_reset(&mut self, _guid: ObjectGuid) {}

    /// `npc_reginald_windsorAI::ResetCreature` (cpp 23-53).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn windsor_reset_creature(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.windsor_state_mut(guid) {
            s.rowe_knows = false;
            s.squire_rowe_guid = ObjectGuid::EMPTY;
            s.despawn_timer_ms = 300_000;
            s.timer_ms = 3000;
            s.tick = 0;
            s.player_guid = None;
            s.greet_player = false;
            s.quest_accepted = false;
            s.begin_quest = false;
            s.begin = true;
            s.need_check = false;
            s.phase_finale = false;
            s.the_end = false;
            s.combat_just_ended = false;
            s.guard_timer_ms.fill(0);
            s.guard_need.fill(false);
            s.guard_guids.fill(ObjectGuid::EMPTY);
            s.drag_guids.fill(ObjectGuid::EMPTY);
        }
        // NEEDS-MAP-HELPER: `EnableMoveInLosEvent` (cpp 52); no move-in-LOS
        // event flag helper on `Map`.
    }

    /// `npc_reginald_windsorAI::PokeRowe` (cpp 61-75).
    fn windsor_poke_rowe(&mut self, guid: ObjectGuid) {
        let done = self.windsor_state_mut(guid).is_some_and(|s| s.rowe_knows);
        if done {
            return;
        }
        let rowe = self
            .windsor_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.squire_rowe_guid);
        if self.creatures.contains_key(&rowe) {
            self.rowe_reset_creature(rowe);
            if let Some(s) = self.windsor_state_mut(guid) {
                s.rowe_knows = true;
            }
        }
    }

    /// `npc_reginald_windsorAI::CompleteQuest` (cpp 77-95).
    /// NEEDS-MAP-HELPER: group quest credit (`CompleteQuest`,
    /// `QUEST_THE_GREAT_MASQUERADE` 6403).
    #[allow(clippy::unused_self)]
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn windsor_complete_quest(&mut self, _guid: ObjectGuid) {}

    /// `npc_reginald_windsorAI::EndScene` (cpp 97-129).
    fn windsor_end_scene(&mut self, guid: ObjectGuid) {
        // `SetStandState(STAND)` + home `MovePoint(0, MOVE_NONE, o)` per
        // found royal (cpp 99-121); Onyxia aura/cast below as before.
        // The walk-speed ETA (`GetSpeed(MOVE_WALK)`, cpp 120) has no
        // getter (see the escort note); `phase_finale` still latches.
        if let Some(bolvar) =
            self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
        {
            self.unit_set_byte(bolvar, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
            if let Some(home) = self.creatures.get(&bolvar).map(|c| c.home_position) {
                self.creature_move_point(bolvar, 0, home, 0, 0.0, home.o);
            }
        }
        if let Some(anduin) =
            self.nearest_creature_with_entry(guid, WINDSOR_NPC_ANDUIN_WRYNN, 150.0)
        {
            if let Some(s) = self.windsor_state_mut(guid) {
                s.phase_finale = true;
            }
            if let Some(home) = self.creatures.get(&anduin).map(|c| c.home_position) {
                self.creature_move_point(anduin, 0, home, 0, 0.0, home.o);
            }
        }
        if let Some(onyxia) = self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
        {
            self.remove_auras_due_to_spell(onyxia, WINDSOR_SPELL_GREATER_INVISIBILITY);
            self.cast_spell(
                onyxia,
                WINDSOR_SPELL_INVISIBILITY,
                CastTarget::SelfCast,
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

    /// `npc_reginald_windsorAI::JustDied` (cpp 55-59).
    pub(super) fn windsor_just_died(&mut self, guid: ObjectGuid) {
        self.windsor_poke_rowe(guid);
        // Delayed `DespawnOrUnsummon(7 * MINUTE)` (cpp 58): the corpse
        // persists for `windsor_update_corpse`. The kill path already
        // staged a plain respawn; it yields to the delayed flow (fork
        // re-times the corpse, recorded deviation: return lands at
        // 7min + delay, not delay).
        let delay = self.creature_respawn_delay(guid);
        self.respawns_due.remove(&guid);
        self.despawn_creature_after(guid, 7 * 60 * 1_000, delay);
    }

    /// `npc_reginald_windsorAI::MoveInLineOfSight` (cpp 197-225; routed via
    /// `creature_script_move_in_line_of_sight`).
    pub(super) fn windsor_move_in_line_of_sight(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if !self.unit_is_alive(victim) {
            return;
        }
        let entry = self.creatures.get(&victim).map(|c| c.info.entry);
        if !matches!(
            entry,
            Some(
                WINDSOR_NPC_STORMWIND_CITY_GUARD
                    | WINDSOR_NPC_STORMWIND_ROYAL_GUARD
                    | WINDSOR_NPC_STORMWIND_CITY_PATROL
            )
        ) {
            return;
        }
        let (dist2d, need_check, me_y) =
            match (self.unit_position(guid), self.unit_position(victim)) {
                (Some(m), Some(v)) => {
                    let dx = m.x - v.x;
                    let dy = m.y - v.y;
                    (
                        dx * dx + dy * dy,
                        self.windsor_state_mut(guid).is_some_and(|s| s.need_check),
                        m.y,
                    )
                }
                _ => return,
            };
        if dist2d >= 8.0 * 8.0 || !need_check {
            return;
        }
        let known = self
            .windsor_state_mut(guid)
            .map(|s| s.guard_guids.clone())
            .unwrap_or_default();
        if known.contains(&victim) || me_y < 360.0 {
            return;
        }
        // Fork `SetFacingToObject(m_creature)` on the guard (cpp 213).
        self.set_facing_to_object(victim, guid);
        self.handle_emote_command(victim, WINDSOR_EMOTE_ONESHOT_SALUTE);
        let text = match self.rng.urand(0, 7) {
            0 => 8167,
            1 => 8170,
            2 => 8172,
            3 => 8175,
            4 => 8177,
            5 => 8180,
            6 => 8183,
            _ => 8184,
        };
        self.do_script_text(text, victim, None, -1);
        if let Some(s) = self.windsor_state_mut(guid) {
            if let Some(slot) = s.guard_guids.iter_mut().find(|g| g.is_empty()) {
                *slot = victim;
            }
        }
    }

    /// `npc_reginald_windsorAI::SpellHit` (cpp 227-231; routed via
    /// `creature_script_spell_hit`).
    #[allow(clippy::unused_self)]
    pub(super) fn windsor_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == WINDSOR_SPELL_WINDSOR_DEATH {
            // NEEDS-MAP-HELPER: `SetFeignDeath(true)` (cpp 230).
            let _ = guid;
        }
    }

    /// `npc_reginald_windsorAI::GetGuard` (header).
    fn windsor_guard(&self, guid: ObjectGuid, num: usize) -> Option<ObjectGuid> {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ReginaldWindsor(s)) => s.guard_guids.get(num).copied(),
                _ => None,
            })
            .filter(|g| !g.is_empty())
    }

    /// Drag-guard slot read (`DragsGUIDs`, header).
    fn windsor_drag(&self, guid: ObjectGuid, num: usize) -> Option<ObjectGuid> {
        self.ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ReginaldWindsor(s)) => s.drag_guids.get(num).copied(),
                _ => None,
            })
            .filter(|g| !g.is_empty())
    }

    /// `npc_reginald_windsorAI::UpdateAI` (cpp 233-337, pre-tick part).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn windsor_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Idle/afk despawn (cpp 235-242).
        let despawn_expired = match self.windsor_state_mut(guid) {
            Some(s) => {
                if s.despawn_timer_ms < diff_ms {
                    true
                } else {
                    s.despawn_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if despawn_expired {
            self.windsor_poke_rowe(guid);
            self.despawn_creature_now(guid, 0);
        }
        // Guard kneel timers (cpp 244-261).
        for i in 0..6 {
            let needed = self
                .windsor_state_mut(guid)
                .is_some_and(|s| s.guard_need[i]);
            if !needed {
                continue;
            }
            let due = match self.windsor_state_mut(guid) {
                Some(s) => {
                    if s.guard_timer_ms[i] < diff_ms {
                        true
                    } else {
                        s.guard_timer_ms[i] -= diff_ms;
                        false
                    }
                }
                None => return,
            };
            if !due {
                continue;
            }
            if let Some(guard) = self.windsor_guard(guid, i) {
                // Fork `SetFacingTo(WindsorEventMove[i+7].o)` (cpp 253).
                self.set_orientation(guard, WINDSOR_EVENT_MOVE[i + 7].3);
                self.unit_set_byte(guard, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.guard_need[i] = false;
                }
            }
        }
        // `Begin` walk-out (cpp 262-281).
        let at_start = match (self.unit_position(guid), WINDSOR_WAYPOINTS.first()) {
            (Some(m), Some(w)) => {
                let dx = m.x - w.0;
                let dy = m.y - w.1;
                dx * dx + dy * dy < 2.0 * 2.0
            }
            _ => false,
        };
        if self.windsor_state_mut(guid).is_some_and(|s| s.begin) && at_start {
            let due = match self.windsor_state_mut(guid) {
                Some(s) => {
                    if s.timer_ms <= diff_ms {
                        true
                    } else {
                        s.timer_ms -= diff_ms;
                        false
                    }
                }
                None => return,
            };
            if due {
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.begin = false;
                    s.timer_ms = 2000;
                    s.summon_horse = true;
                }
                self.set_walk(guid, true);
                self.set_speed_rate(guid, mangos_entities::unit::MOVE_WALK, 1.0);
                if let Some(rowe) = self.nearest_creature_with_entry(guid, WINDSOR_NPC_ROWE, 50.0) {
                    self.handle_emote_command(rowe, WINDSOR_EMOTE_ONESHOT_SALUTE);
                }
            }
        }
        // Dismount (cpp 283-300).
        if self.windsor_state_mut(guid).is_some_and(|s| s.summon_horse) {
            let due = match self.windsor_state_mut(guid) {
                Some(s) => {
                    if s.timer_ms <= diff_ms {
                        true
                    } else {
                        s.timer_ms -= diff_ms;
                        false
                    }
                }
                None => return,
            };
            if due {
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.summon_horse = false;
                    s.shoo_horse = true;
                    s.timer_ms = 2000;
                }
                // Fork horse dismiss (cpp 288): dismount first.
                self.unit_unmount(guid);
                self.cast_spell(
                    guid,
                    WINDSOR_SPELL_WINDSOR_DISMISS_HORSE,
                    CastTarget::SelfCast,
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
                if let Some(mercutio) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MERCUTIO, 10.0)
                {
                    self.set_walk(mercutio, false);
                    // Fork `SetFacingToObject(pMercutio)` (cpp 293).
                    self.set_facing_to_object(guid, mercutio);
                }
            }
        }
        // Shoo the horse (cpp 302-317).
        if self.windsor_state_mut(guid).is_some_and(|s| s.shoo_horse) {
            let due = match self.windsor_state_mut(guid) {
                Some(s) => {
                    if s.timer_ms <= diff_ms {
                        true
                    } else {
                        s.timer_ms -= diff_ms;
                        false
                    }
                }
                None => return,
            };
            if due {
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.shoo_horse = false;
                    s.greet_player = true;
                    s.timer_ms = 5000;
                }
                if let Some(mercutio) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MERCUTIO, 10.0)
                {
                    self.do_script_text(WINDSOR_SAY_WINDSOR1, guid, None, -1);
                    self.creature_move_point(
                        mercutio,
                        0,
                        Position::new(-9148.3955, 371.3222, 90.54366, 0.0),
                        0,
                        0.0,
                        0.0,
                    );
                }
            }
        }
        // Pre-quest greet (cpp 319-337); the escort part needs `BeginQuest`.
        if !self.windsor_state_mut(guid).is_some_and(|s| s.begin_quest) {
            if self.windsor_state_mut(guid).is_some_and(|s| s.greet_player) {
                let due = match self.windsor_state_mut(guid) {
                    Some(s) => {
                        if s.timer_ms <= diff_ms {
                            true
                        } else {
                            s.timer_ms -= diff_ms;
                            false
                        }
                    }
                    None => return,
                };
                if due {
                    // `quest_accepted` is set by the `QuestAccept` handler and
                    // read by `GossipHello` (both other kinds); referenced here
                    // so the cross-handler field is not dead.
                    let _ = self
                        .windsor_state_mut(guid)
                        .is_some_and(|s| s.quest_accepted);
                    if let Some(player) = self.windsor_state_mut(guid).and_then(|s| s.player_guid) {
                        // Fork `SetFacingToObject(pPlayer)` (cpp 328).
                        self.set_facing_to_object(guid, player);
                        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                        let _ = self.object_set_field(
                            guid,
                            u32::from(offsets::UNIT_NPC_FLAGS),
                            flags | WINDSOR_UNIT_NPC_FLAG_QUESTGIVER,
                        );
                        self.do_script_text(WINDSOR_SAY_WINDSOR2, guid, Some(player), -1);
                    }
                    if let Some(s) = self.windsor_state_mut(guid) {
                        s.greet_player = false;
                    }
                }
            }
            return;
        }
        self.windsor_update_tick(guid, diff_ms);
    }

    /// `npc_reginald_windsorAI::UpdateAI` escort-tick machine, cases
    /// (cpp 340-511). Walk-speed ETAs need `GetSpeed(MOVE_WALK)` (no getter
    /// on `Map`): each site keeps the fork `1000 +` base and marks the
    /// distance term NEEDS-MAP-HELPER.
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn windsor_update_tick(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = match self.windsor_state_mut(guid) {
            Some(s) => {
                if s.timer_ms < diff_ms {
                    true
                } else {
                    s.timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if !due {
            return;
        }
        let tick = self.windsor_state_mut(guid).map_or(0, |s| s.tick);
        // Fork `float X/Y` scratch (cpp 344-345) is per-case below.
        let mut event_guard_id: Option<u32> = None;
        match tick {
            0 => {
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.despawn_timer_ms = 1_200_000;
                    s.timer_ms = 5000;
                }
                self.do_script_text(WINDSOR_SAY_WINDSOR3, guid, None, -1);
            }
            1 => {
                // Fork `SetFacingTo(0.659f)` (cpp 354).
                self.set_orientation(guid, 0.659);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
                self.do_script_text(WINDSOR_SAY_WINDSOR4, guid, None, -1);
            }
            2 => {
                for i in 0..6 {
                    let w = WINDSOR_EVENT_MOVE[i + 1];
                    if let Some(summoned) = self.summon_creature(
                        WINDSOR_NPC_STORMWIND_CITY_GUARD,
                        Position::new(w.0, w.1, w.2, w.3),
                        guid,
                        WINDSOR_TEMPSUMMON_TIMED_DESPAWN,
                        240_000,
                    ) {
                        if let Some(s) = self.windsor_state_mut(guid) {
                            if let Some(slot) = s.guard_guids.get_mut(i) {
                                *slot = summoned;
                            }
                        }
                        // `RemoveFlag(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_GOSSIP)`.
                        let flags = self.object_get_field(summoned, offsets::UNIT_NPC_FLAGS);
                        let _ = self.object_set_field(
                            summoned,
                            u32::from(offsets::UNIT_NPC_FLAGS),
                            flags & !WINDSOR_UNIT_NPC_FLAG_GOSSIP,
                        );
                    }
                }
                if let Some(onyxia) = self.summon_creature(
                    WINDSOR_NPC_KATRANA_PRESTOR,
                    Position::new(-9075.6, 466.11, 120.383, 6.27),
                    guid,
                    WINDSOR_TEMPSUMMON_TIMED_DESPAWN,
                    10_000,
                ) {
                    // Fork invisible Katrana (`SetDisplayId(11686)`,
                    // cpp 371).
                    let _ = self.unit_set_display_id(onyxia, 11686);
                    let flags = self.object_get_field(onyxia, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        onyxia,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags | WINDSOR_UNIT_FLAG_NOT_SELECTABLE,
                    );
                    self.do_script_text(WINDSOR_SAY_ONYXIA1, onyxia, None, -1);
                }
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    let w = WINDSOR_EVENT_MOVE[0];
                    self.creature_move_point(
                        general,
                        0,
                        Position::new(w.0, w.1, w.2, 0.0),
                        0,
                        0.0,
                        0.0,
                    );
                    // Fork `Unmount()` on the general (cpp 378).
                    self.unit_unmount(general);
                }
                let w = WINDSOR_WAYPOINTS[1];
                self.creature_move_point(guid, 0, Position::new(w.0, w.1, w.2, 0.0), 0, 0.0, 0.0);
                // NEEDS-MAP-HELPER: `Timer = 1000 + dist /
                // (GetSpeed(MOVE_WALK) * 0.001)` (cpp 383).
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 1000;
                }
            }
            3 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_MARCUS1, general, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            4 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR5, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            5 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR6, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            6 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_MARCUS2, general, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            7 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_MARCUS3, general, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            8 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_MARCUS4, general, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 10_000;
                }
            }
            9 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR7, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            10 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR8, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            11 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    // Fork `SetFacingToObject(pGuard[0])` (cpp 425).
                    if let Some(guard) = self.windsor_guard(guid, 0) {
                        self.set_facing_to_object(general, guard);
                    }
                    self.do_script_text(WINDSOR_SAY_MARCUS5, general, None, -1);
                }
            }
            12 => event_guard_id = Some(0),
            13 => event_guard_id = Some(1),
            14 => {
                event_guard_id = Some(2);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            15 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    // Fork `SetFacingToObject(pGuard[3])` (cpp 443).
                    if let Some(guard) = self.windsor_guard(guid, 3) {
                        self.set_facing_to_object(general, guard);
                    }
                    self.do_script_text(WINDSOR_SAY_MARCUS6, general, None, -1);
                }
            }
            16 => event_guard_id = Some(3),
            17 => event_guard_id = Some(4),
            18 => {
                event_guard_id = Some(5);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            19 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    // Fork `SetFacingToObject(m_creature)` (cpp 460).
                    self.set_facing_to_object(general, guid);
                    self.do_script_text(WINDSOR_SAY_MARCUS7, general, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            20 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    self.handle_emote_command(general, WINDSOR_EMOTE_ONESHOT_SALUTE);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            21 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_MARCUS8, general, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            22 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    let w = WINDSOR_EVENT_MOVE[13];
                    self.creature_move_point(
                        general,
                        0,
                        Position::new(w.0, w.1, w.2, 0.0),
                        0,
                        0.0,
                        0.0,
                    );
                    // NEEDS-MAP-HELPER: walk-speed ETA (cpp 481).
                    if let Some(s) = self.windsor_state_mut(guid) {
                        s.timer_ms = 1000;
                    }
                } else if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 1000;
                }
            }
            23 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    self.unit_set_byte(general, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
                    // Fork `SetFacingTo(WindsorEventMove[13].o)` (cpp 490)
                    // and `SetFacingToObject(General)` on Windsor (cpp 491).
                    self.set_orientation(general, WINDSOR_EVENT_MOVE[13].3);
                    self.set_facing_to_object(guid, general);
                    self.do_script_text(WINDSOR_SAY_WINDSOR9, guid, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 10_000;
                }
            }
            24 => {
                if let Some(guard) = self.windsor_guard(guid, 0) {
                    // Fork `SetFacingToObject(pGuard)` (cpp 498).
                    self.set_facing_to_object(guid, guard);
                }
                self.do_script_text(WINDSOR_SAY_WINDSOR10, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            // No fork cases 25-27 (waypoint movement only, below).
            28 => {
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.need_check = true;
                }
            }
            29 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    // `ForcedDespawn()` + `Respawn()` (cpp 508-509): reset
                    // in place now.
                    self.despawn_creature_now(general, u32::MAX);
                    self.respawn_creature(general);
                }
            }
            _ => {}
        }
        self.windsor_update_tick_tail(guid, tick, event_guard_id);
    }

    /// `npc_reginald_windsorAI::UpdateAI` escort-tick machine, cases 43-78
    /// plus the post-switch escort movement (cpp 512-782).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    fn windsor_update_tick_tail(
        &mut self,
        guid: ObjectGuid,
        tick: u32,
        event_guard_id: Option<u32>,
    ) {
        match tick {
            43 => {
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.despawn_timer_ms = 600_000;
                    s.begin_quest = false;
                }
                // `SetUInt32Value(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_GOSSIP)`.
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    WINDSOR_UNIT_NPC_FLAG_GOSSIP,
                );
                self.do_script_text(WINDSOR_SAY_WINDSOR11, guid, None, -1);
            }
            // No fork cases 44-49 (waypoint movement only, below).
            50 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR13, guid, None, -1);
                for entry in [WINDSOR_NPC_BOLVAR_FORDRAGON, WINDSOR_NPC_KATRANA_PRESTOR] {
                    if let Some(other) = self.nearest_creature_with_entry(guid, entry, 150.0) {
                        let flags = self.object_get_field(other, offsets::UNIT_NPC_FLAGS);
                        let _ = self.object_set_field(
                            other,
                            u32::from(offsets::UNIT_NPC_FLAGS),
                            flags
                                & !(WINDSOR_UNIT_NPC_FLAG_QUESTGIVER
                                    | WINDSOR_UNIT_NPC_FLAG_GOSSIP),
                        );
                    }
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 4000;
                }
            }
            51 => {
                if let Some(bolvar) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_BOLVAR1, bolvar, None, -1);
                }
            }
            52 => {
                if let Some(anduin) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_ANDUIN_WRYNN, 150.0)
                {
                    self.set_walk(anduin, false);
                    let w = WINDSOR_EVENT_MOVE[14];
                    self.creature_move_point(
                        anduin,
                        0,
                        Position::new(w.0, w.1, w.2, 0.0),
                        0,
                        0.0,
                        0.0,
                    );
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            53 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_KATRANA_PRESTOR, 150.0)
                {
                    // Fork `SetFacingToObject(Onyxia)` (cpp 542).
                    self.set_facing_to_object(guid, onyxia);
                    self.do_script_text(WINDSOR_SAY_WINDSOR14, guid, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            54 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_KATRANA_PRESTOR, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_ONYXIA2, onyxia, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 4000;
                }
            }
            55 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_KATRANA_PRESTOR, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_ONYXIA3, onyxia, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 10_000;
                }
            }
            56 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_KATRANA_PRESTOR, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_ONYXIA4, onyxia, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            57 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR15, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            58 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR16, guid, Some(guid), -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            59 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR17, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 4000;
                }
            }
            60 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR18, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            61 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR19, guid, Some(guid), -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 2000;
                }
            }
            62 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_KATRANA_PRESTOR, 150.0)
                {
                    self.cast_spell(
                        guid,
                        WINDSOR_SPELL_WINDSOR_READ_TABLETS,
                        CastTarget::Unit(onyxia),
                        CastOptions {
                            triggered: false,
                            triggered_by_aura: false,
                            skip_known: true,
                            cast_item: None,
                            custom_base_points: [None; 3],
                            triggered_by_aura_spell: 0,
                            triggered_by_spell: 0,
                        },
                    );
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 10_000;
                }
            }
            63 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_KATRANA_PRESTOR, 150.0)
                {
                    // Fork morph (quest_stormwind_rendezvous.cpp:589-590):
                    // entry morph plus spawning/untouchable flags.
                    self.creature_update_entry(onyxia, WINDSOR_NPC_LADY_ONYXIA);
                    let flags = self.object_get_field(onyxia, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        onyxia,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags | WINDSOR_UNIT_FLAG_SPAWNING | WINDSOR_UNIT_FLAG_IMMUNE_TO_NPC,
                    );
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 1000;
                }
            }
            64 => {
                if let Some(bolvar) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_BOLVAR2, bolvar, Some(bolvar), -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 2000;
                }
            }
            65 => {
                if let Some(bolvar) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
                {
                    self.set_walk(bolvar, false);
                    let w = WINDSOR_EVENT_MOVE[15];
                    self.creature_move_point(
                        bolvar,
                        0,
                        Position::new(w.0, w.1, w.2, w.3),
                        0,
                        0.0,
                        0.0,
                    );
                    // NEEDS-MAP-HELPER: walk-speed ETA (cpp 606).
                    if let Some(s) = self.windsor_state_mut(guid) {
                        s.timer_ms = 1000;
                    }
                }
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_ONYXIA5, onyxia, None, -1);
                } else if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 4000;
                }
            }
            66 => {
                if let Some(bolvar) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_BOLVAR3, bolvar, None, -1);
                }
            }
            67 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_ONYXIA6, onyxia, None, -1);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 2000;
                }
            }
            68 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_ONYXIA7, onyxia, None, -1);
                    // `GetCreatureListWithEntryInGrid(DragListe, Onyxia,
                    // NPC_STORMWIND_ROYAL_GUARD, 25.0f)` (cpp 627).
                    let drags: Vec<ObjectGuid> = match self.object_position(onyxia) {
                        Some(op) => self
                            .creatures
                            .values()
                            .filter(|c| c.info.entry == WINDSOR_NPC_STORMWIND_ROYAL_GUARD)
                            .filter_map(|c| {
                                self.object_position(c.unit.guid())
                                    .map(|p| (c.unit.guid(), p))
                            })
                            .filter(|(_, p)| {
                                let dx = p.x - op.x;
                                let dy = p.y - op.y;
                                dx * dx + dy * dy <= 25.0 * 25.0
                            })
                            .map(|(g, _)| g)
                            .collect(),
                        None => Vec::new(),
                    };
                    for (var, drag) in drags.into_iter().enumerate() {
                        if var >= 10 {
                            break;
                        }
                        if let Some(s) = self.windsor_state_mut(guid) {
                            if let Some(slot) = s.drag_guids.get_mut(var) {
                                *slot = drag;
                            }
                        }
                        // Fork guard morph (quest_stormwind_rendezvous.cpp:631-633):
                        // entry morph, motion/AI re-init, spawning flag.
                        self.creature_update_entry(drag, WINDSOR_NPC_ONYXIA_ELITE_GUARD);
                        self.motion_initialize(drag);
                        let flags = self.object_get_field(drag, offsets::UNIT_FIELD_FLAGS);
                        let _ = self.object_set_field(
                            drag,
                            u32::from(offsets::UNIT_FIELD_FLAGS),
                            flags | WINDSOR_UNIT_FLAG_SPAWNING,
                        );
                        if self.rng.urand(0, 2) == 0 {
                            self.do_script_text(WINDSOR_SAY_HISS, drag, None, -1);
                        }
                    }
                    // `Var` unused after the loop in the fork (cpp 637).
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 4000;
                }
            }
            69 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
                {
                    self.cast_spell(
                        onyxia,
                        WINDSOR_SPELL_WINDSOR_DEATH,
                        CastTarget::Unit(guid),
                        CastOptions {
                            triggered: false,
                            triggered_by_aura: false,
                            skip_known: true,
                            cast_item: None,
                            custom_base_points: [None; 3],
                            triggered_by_aura_spell: 0,
                            triggered_by_spell: 0,
                        },
                    );
                }
                if let Some(bolvar) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
                {
                    self.handle_emote_command(bolvar, WINDSOR_EMOTE_STATE_READYUNARMED);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 1500;
                }
            }
            70 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR20, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 1000;
                }
            }
            71 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_ONYXIA8, onyxia, None, -1);
                    if let Some(bolvar) =
                        self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
                    {
                        // NEEDS-MAP-HELPER: `SetFactionTemporary(11,
                        // TEMPFACTION_RESTORE_COMBAT_STOP)` (cpp 658); no
                        // faction helper.
                        for i in 0..10 {
                            let Some(drag) = self.windsor_drag(guid, i) else {
                                continue;
                            };
                            if !self.creatures.contains_key(&drag) {
                                continue;
                            }
                            let flags = self.object_get_field(drag, offsets::UNIT_FIELD_FLAGS);
                            let _ = self.object_set_field(
                                drag,
                                u32::from(offsets::UNIT_FIELD_FLAGS),
                                flags & !WINDSOR_UNIT_FLAG_SPAWNING,
                            );
                            self.add_threat(drag, bolvar, 5000.0);
                            // Fork `SetTargetGuid(Bolvar)` (cpp 666).
                            self.bot_set_target(drag, bolvar);
                            // Fork `AddThreat` + mutual `SetInCombatWith`
                            // (cpp 667-669).
                            self.enter_combat(drag, bolvar);
                            self.enter_combat(bolvar, drag);
                        }
                    }
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            72 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
                {
                    self.do_script_text(WINDSOR_SAY_ONYXIA9, onyxia, None, -1);
                    self.cast_spell(
                        onyxia,
                        WINDSOR_SPELL_PRESTOR_DESPAWNS,
                        CastTarget::SelfCast,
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
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 1000;
                }
            }
            73 => {
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
                {
                    // `ForcedDespawn()` + `SetRespawnDelay/Time(30 * MINUTE)`
                    // (cpp 689-690): out now, back in 30min.
                    self.set_creature_respawn_delay(onyxia, 30 * 60);
                    self.despawn_creature_now(onyxia, 30 * 60);
                    let flags = self.object_get_field(onyxia, offsets::UNIT_NPC_FLAGS);
                    let _ = self.object_set_field(
                        onyxia,
                        u32::from(offsets::UNIT_NPC_FLAGS),
                        flags | WINDSOR_UNIT_NPC_FLAG_QUESTGIVER | WINDSOR_UNIT_NPC_FLAG_GOSSIP,
                    );
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 15_000;
                }
            }
            // Fork case 74 falls through into 75 (no `break`, cpp 697-698).
            74 | 75 => {
                if tick == 74 {
                    if let Some(bolvar) =
                        self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
                    {
                        self.do_script_text(WINDSOR_SAY_BOLVAR4, bolvar, Some(bolvar), -1);
                    }
                }
                if let Some(onyxia) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
                {
                    // `ForcedDespawn()` + `SetRespawnDelay/Time(30 * MINUTE)`
                    // (cpp 701-702): same shape as case 73.
                    self.set_creature_respawn_delay(onyxia, 30 * 60);
                    self.despawn_creature_now(onyxia, 30 * 60);
                    let flags = self.object_get_field(onyxia, offsets::UNIT_NPC_FLAGS);
                    let _ = self.object_set_field(
                        onyxia,
                        u32::from(offsets::UNIT_NPC_FLAGS),
                        flags | WINDSOR_UNIT_NPC_FLAG_QUESTGIVER | WINDSOR_UNIT_NPC_FLAG_GOSSIP,
                    );
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.tick = 100;
                    s.phase_finale = true;
                }
            }
            76 => {
                if let Some(bolvar) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
                {
                    self.handle_emote_command(bolvar, WINDSOR_EMOTE_STATE_STAND);
                    self.do_script_text(WINDSOR_SAY_BOLVAR5, bolvar, None, -1);
                    self.set_walk(bolvar, true);
                    let flags = self.object_get_field(bolvar, offsets::UNIT_NPC_FLAGS);
                    let _ = self.object_set_field(
                        bolvar,
                        u32::from(offsets::UNIT_NPC_FLAGS),
                        flags | WINDSOR_UNIT_NPC_FLAG_QUESTGIVER,
                    );
                    self.unit_set_byte(bolvar, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
                }
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 1000;
                }
            }
            77 => {
                // NEEDS-MAP-HELPER: group quest credit
                // (`CompleteQuest`, cpp 722).
                self.do_script_text(WINDSOR_SAY_WINDSOR21, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 8000;
                }
            }
            78 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR22, guid, None, -1);
                // `CastSpell(m_creature, 5, true)` death visual (cpp 728).
                self.cast_spell(
                    guid,
                    5,
                    CastTarget::SelfCast,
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
                self.windsor_end_scene(guid);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.begin_quest = false;
                }
            }
            _ => {}
        }
        // Escort-guard movement (cpp 733-745).
        if let Some(id) = event_guard_id {
            if let Some(guard) = self.windsor_guard(guid, id as usize) {
                let w = WINDSOR_EVENT_MOVE[(id + 7) as usize];
                self.creature_move_point(guard, 0, Position::new(w.0, w.1, w.2, 0.0), 0, 0.0, 0.0);
                // NEEDS-MAP-HELPER: `GuardTimer = 1000 + dist /
                // (GetSpeed(MOVE_WALK) * 0.001)` (cpp 742).
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.guard_timer_ms[id as usize] = 1000;
                    s.guard_need[id as usize] = true;
                }
            }
            if let Some(s) = self.windsor_state_mut(guid) {
                s.timer_ms = 1000;
            }
        }
        // Waypoint legs (cpp 746-761). Orientation legs reuse the table `o`.
        if tick > 26 && tick < 44 {
            let w = WINDSOR_WAYPOINTS[(tick - 25) as usize];
            self.creature_move_point(guid, 0, Position::new(w.0, w.1, w.2, w.3), 0, 0.0, 0.0);
            // NEEDS-MAP-HELPER: walk-speed ETA (cpp 750).
            if let Some(s) = self.windsor_state_mut(guid) {
                s.timer_ms = 1000;
            }
        } else if tick > 44 && tick < 50 {
            let w = WINDSOR_WAYPOINTS[(tick - 26) as usize];
            self.creature_move_point(guid, 0, Position::new(w.0, w.1, w.2, w.3), 0, 0.0, 0.0);
            // NEEDS-MAP-HELPER: walk-speed ETA (cpp 759).
            if let Some(s) = self.windsor_state_mut(guid) {
                s.timer_ms = 1000;
            }
        } else if self.windsor_state_mut(guid).is_some_and(|s| s.phase_finale) {
            // Post-combat Bolvar walk-off (cpp 762-780).
            if let Some(bolvar) =
                self.nearest_creature_with_entry(guid, WINDSOR_NPC_BOLVAR_FORDRAGON, 150.0)
            {
                if !self.ai_in_combat(bolvar)
                    && !self
                        .windsor_state_mut(guid)
                        .is_some_and(|s| s.combat_just_ended)
                {
                    self.set_walk(bolvar, true);
                    self.creature_move_point(
                        bolvar,
                        0,
                        Position::new(-8447.39, 335.35, 121.747, 1.29),
                        0,
                        0.0,
                        0.0,
                    );
                    // NEEDS-MAP-HELPER: `ClearTemporaryFaction()` (cpp 772).
                    if let Some(s) = self.windsor_state_mut(guid) {
                        s.combat_just_ended = true;
                        s.timer_ms = 5000;
                        s.tick = 76;
                    }
                    return;
                }
            }
        }
        if let Some(s) = self.windsor_state_mut(guid) {
            s.tick += 1;
        }
    }

    fn rowe_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RoweAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::SquireRowe(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_squire_roweAI::Reset` (header: fork `Reset()` is empty).
    #[allow(clippy::unused_self)]
    pub(super) fn rowe_reset(&mut self, _guid: ObjectGuid) {}

    /// `npc_squire_roweAI::ResetCreature` (cpp 847-855).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn rowe_reset_creature(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.rowe_state_mut(guid) {
            s.player_guid = ObjectGuid::EMPTY;
            s.timer_ms = 2000;
            s.step = 0;
            s.event_processed = false;
            s.windsor_up = false;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags | WINDSOR_UNIT_NPC_FLAG_GOSSIP,
        );
    }

    /// `npc_squire_roweAI::MovementInform` (cpp 857-878).
    pub(super) fn rowe_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Fork gates on `POINT_MOTION_TYPE`; the dispatcher only fires for
        // point motion (smite precedent: spline filter at the call site).
        if !self.rowe_state_mut(guid).is_some_and(|s| s.event_processed) {
            return;
        }
        match point_id {
            1 => {
                let w = WINDSOR_ROWE_WAYPOINTS[1];
                self.creature_move_point(guid, 2, Position::new(w.0, w.1, w.2, 0.0), 0, 0.0, 0.0);
            }
            2 => {
                self.handle_emote_command(guid, WINDSOR_EMOTE_ONESHOT_KNEEL);
                if let Some(s) = self.rowe_state_mut(guid) {
                    s.timer_ms = 5000;
                    s.step += 1;
                }
            }
            4 => {
                let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags | WINDSOR_UNIT_NPC_FLAG_GOSSIP,
                );
                // `SAY_SIGNAL_SENT` (14389) is only read here; no gossip-id
                // const emitted for the other gossip menu ids (9063-9066,
                // other kinds) — inline like the fork's guard-text ids.
                self.do_script_text(14_389, guid, None, -1);
                if let Some(s) = self.rowe_state_mut(guid) {
                    s.event_processed = false;
                }
            }
            _ => {}
        }
    }

    /// `npc_squire_roweAI::UpdateAI` (cpp 880-935).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn rowe_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.rowe_state_mut(guid).is_some_and(|s| s.event_processed) {
            let due = match self.rowe_state_mut(guid) {
                Some(s) => {
                    if s.timer_ms < diff_ms {
                        true
                    } else {
                        s.timer_ms -= diff_ms;
                        false
                    }
                }
                None => return,
            };
            if !due {
                return;
            }
            let step = self.rowe_state_mut(guid).map_or(0, |s| s.step);
            match step {
                0 => {
                    self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, 1.1);
                    let w = WINDSOR_ROWE_WAYPOINTS[0];
                    self.creature_move_point(
                        guid,
                        1,
                        Position::new(w.0, w.1, w.2, 0.0),
                        0,
                        0.0,
                        0.0,
                    );
                    if let Some(s) = self.rowe_state_mut(guid) {
                        s.timer_ms = 1000;
                        s.step += 1;
                    }
                }
                2 => {
                    // `SummonGameObject(GO_FLARE_OF_JUSTICE 181987, ...)`
                    // (cpp 895): the fork's `10 * IN_MILLISECONDS` reads as
                    // 10_000 seconds (respawn-time units), kept fork-exact.
                    self.summon_gameobject(
                        guid,
                        ROWE_GO_FLARE_OF_JUSTICE,
                        Position::new(-9_095.84, 411.179, 92.244_5, 2.303_8),
                        [0.0, 0.0, 0.913_545, 0.406_738],
                        10_000,
                        false,
                    );
                    let w = WINDSOR_ROWE_WAYPOINTS[0];
                    self.creature_move_point(
                        guid,
                        3,
                        Position::new(w.0, w.1, w.2, 0.0),
                        0,
                        0.0,
                        0.0,
                    );
                    if let Some(s) = self.rowe_state_mut(guid) {
                        s.timer_ms = 1500;
                        s.step += 1;
                    }
                }
                3 => {
                    if let Some(windsor) = self.summon_creature(
                        WINDSOR_NPC_REGINALD_WINDSOR,
                        Position::new(
                            WINDSOR_SUMMON.0,
                            WINDSOR_SUMMON.1,
                            WINDSOR_SUMMON.2,
                            WINDSOR_SUMMON.3,
                        ),
                        guid,
                        WINDSOR_TEMPSUMMON_MANUAL_DESPAWN,
                        5_400_000,
                    ) {
                        // Fork wires the fresh Windsor AI directly
                        // (cpp 905-911); state may not be bound yet in Rust
                        // (integrator: ensure `ensure_ai` ran at
                        // materialize, else this silently no-ops).
                        let (player, rowe) = match self.rowe_state_mut(guid) {
                            Some(s) => {
                                s.windsor_up = true;
                                (s.player_guid, guid)
                            }
                            None => return,
                        };
                        if let Some(ws) = self.windsor_state_mut(windsor) {
                            if !player.is_empty() {
                                ws.player_guid = Some(player);
                            }
                            ws.squire_rowe_guid = rowe;
                        }
                        // Fork `Mount(MOUNT_WINDSOR)` (cpp 914).
                        self.unit_mount(windsor, WINDSOR_MOUNT_WINDSOR);
                        self.set_walk(windsor, false);
                        self.set_speed_rate(windsor, mangos_entities::unit::MOVE_RUN, 1.0);
                        let w = WINDSOR_WAYPOINTS[0];
                        self.creature_move_point(
                            windsor,
                            0,
                            Position::new(w.0, w.1, w.2, 0.0),
                            0,
                            0.0,
                            0.0,
                        );
                        let flags = self.object_get_field(windsor, offsets::UNIT_NPC_FLAGS);
                        let _ = self.object_set_field(
                            windsor,
                            u32::from(offsets::UNIT_NPC_FLAGS),
                            flags & !WINDSOR_UNIT_NPC_FLAG_QUESTGIVER,
                        );
                    }
                    if let Some(s) = self.rowe_state_mut(guid) {
                        s.step += 1;
                    }
                }
                4 => {
                    // `GetRespawnCoord` + `MovePoint(4, home, MOVE_NONE,
                    // 0, o)` (cpp 924): walk the spawn point, facing home.
                    if let Some(home) = self.creatures.get(&guid).map(|c| c.home_position) {
                        self.creature_move_point(guid, 4, home, 0, 0.0, home.o);
                    }
                    if let Some(s) = self.rowe_state_mut(guid) {
                        s.step += 1;
                    }
                }
                _ => {}
            }
            return;
        }
        // Fork `else ScriptedAI::UpdateAI(uiDiff)`: generic combat arm.
        let _ = self.script_combat_drive(guid, true);
    }

    fn bartleby_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BartlebyAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Bartleby(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_bartlebyAI::Reset` (cpp 52-56).
    pub(super) fn bartleby_reset(&mut self, guid: ObjectGuid) {
        // `SetFactionTemplateId(m_uiNormalFaction)`; no faction helper.
        // NEEDS-MAP-HELPER: restore `normal_faction` when it differs.
        let _ = self.bartleby_state_mut(guid).map(|s| s.normal_faction);
    }

    /// `npc_bartlebyAI::AttackedBy` (cpp 58-65; routed via
    /// `creature_script_attacked_by`).
    pub(super) fn bartleby_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // NEEDS-MAP-HELPER: `IsFriendlyTo(pAttacker)` gate (cpp 60); no
        // faction-friendliness helper on `Map`.
        self.attack_start(guid, attacker);
    }

    /// `npc_bartlebyAI::DamageTaken` (cpp 67-80; routed via
    /// `creature_script_damage_taken`).
    pub(super) fn bartleby_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let health = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        let max_health = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
        let cap = *damage > health
            || (max_health != 0 && (health - (*damage).min(health)) * 100 / max_health < 15);
        if !cap {
            return;
        }
        *damage = 0;
        // NEEDS-MAP-HELPER: `AreaExploredOrEventHappens(QUEST_BEAT 1640)`
        // on a player attacker (cpp 76-77); no quest-credit helper.
        let _ = attacker;
        self.enter_evade_mode(guid);
    }

    fn dashel_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DashelAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::DashelStonefist(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_dashel_stonefistAI::Reset` (cpp 172-205).
    pub(super) fn dashel_reset(&mut self, guid: ObjectGuid) {
        // `Reset()` during the quest fight = quest failed (cpp 174-188).
        let failed = self
            .dashel_state_mut(guid)
            .is_some_and(|s| s.quest_fight_started);
        if failed {
            // NEEDS-MAP-HELPER: `GroupEventFailHappens(1447)` on the stored
            // player (cpp 177-179); no quest-credit helper.
            let _ = self.dashel_state_mut(guid).map(|s| s.player_guid);
            let thugs = self
                .dashel_state_mut(guid)
                .map(|s| s.thugs.clone())
                .unwrap_or_default();
            for thug in thugs {
                if self.creatures.contains_key(&thug) {
                    // Fork `TemporarySummon::UnSummon()` (cpp 187).
                    self.despawn_creature_now(thug, 0);
                }
            }
        }
        if let Some(s) = self.dashel_state_mut(guid) {
            s.thugs.fill(ObjectGuid::EMPTY);
            s.quest_fight_started = false;
            s.event_phase = DASH_MDQP_NONE;
            s.dialog_started = false;
            s.next_phase_delay_ms = 3000;
            s.thugs_alive = false;
            s.player_guid = ObjectGuid::EMPTY;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags | DASH_UNIT_NPC_FLAG_QUESTGIVER,
        );
        // Fork `SetFactionTemplateId(FACTION_IRONFORGE 122)` (cpp 202).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 122);
    }

    /// `npc_dashel_stonefistAI::AttackedBy` (cpp 164-170; routed via
    /// `creature_script_attacked_by`).
    pub(super) fn dashel_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // NEEDS-MAP-HELPER: `IsFriendlyTo(pAttacker)` gate (cpp 166).
        self.attack_start(guid, attacker);
    }

    /// `npc_dashel_stonefistAI::DamageTaken` (cpp 207-252; routed via
    /// `creature_script_damage_taken`).
    pub(super) fn dashel_damage_taken(
        &mut self,
        guid: ObjectGuid,
        _attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        if !self
            .dashel_state_mut(guid)
            .is_some_and(|s| s.quest_fight_started)
        {
            return;
        }
        // Fork `uiDamage > GetHealth() || GetHealthPercent() < 20.0f`.
        let health = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        if *damage <= health && self.creature_health_percent(guid) >= 20.0 {
            return;
        }
        *damage = 0;
        self.do_script_text(DASH_SAY_PROGRESS_2, guid, None, -1);
        // `RemoveAllAuras` (cpp 218) + `SetFactionTemplateId(35)` (cpp 219)
        // + `DeleteThreatList` + `CombatStop` (cpp 220-221) +
        // `MoveTargetedHome` (cpp 223-224).
        self.remove_all_auras(guid);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
        self.delete_threat_list(guid);
        self.combat_stop(guid, false);
        self.creature_move_home(guid);
        let thugs = self
            .dashel_state_mut(guid)
            .map(|s| s.thugs.clone())
            .unwrap_or_default();
        let mut any_alive = false;
        for thug in thugs {
            if !self.creatures.contains_key(&thug) || !self.unit_is_alive(thug) {
                continue;
            }
            // Per-thug `RemoveAllAuras` (cpp 233) + `DeleteThreatList` +
            // `CombatStop` (cpp 234-235) + `SetFactionTemplateId(35)`
            // (cpp 237) + `MoveTargetedHome` (cpp 240-241).
            self.remove_all_auras(thug);
            self.delete_threat_list(thug);
            self.combat_stop(thug, false);
            let _ = self.object_set_field(thug, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            self.creature_move_home(thug);
            any_alive = true;
        }
        if let Some(s) = self.dashel_state_mut(guid) {
            s.quest_fight_started = false;
            s.dialog_started = true;
            s.event_phase = DASH_MDQP_NONE;
            s.thugs_alive = any_alive;
        }
    }

    /// `npc_dashel_stonefistAI::ResetThug` (cpp 354-367).
    fn dashel_reset_thug(&mut self, guid: ObjectGuid, thug: usize) {
        if thug >= 2 {
            return;
        }
        let target = self
            .dashel_state_mut(guid)
            .and_then(|s| s.thugs.get(thug).copied())
            .unwrap_or(ObjectGuid::EMPTY);
        if target.is_empty() || !self.unit_is_alive(target) {
            return;
        }
        let p = DASH_THUG_RESET_POS[thug];
        // Fork `MovePoint(0, reset, MOVE_WALK_MODE)` (cpp 363): point id 0
        // with walk speed; `set_walk` selects the walk generator speed.
        self.set_walk(target, true);
        self.creature_move_point(target, 0, Position::new(p.0, p.1, p.2, 0.0), 0, 0.0, 0.0);
        // Fork `DespawnOrUnsummon(3000)` (cpp 364): despawn after 3s; the
        // delay arm is unmodeled, despawn is immediate here.
        self.despawn_creature_now(target, 0);
    }

    /// `npc_dashel_stonefistAI::startQuestFight` (header inline).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn dashel_start_quest_fight(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dashel_state_mut(guid) {
            s.quest_fight_started = true;
        }
    }

    /// `npc_dashel_stonefistAI::UpdateAI` (cpp 254-352). The fork `default`
    /// arm calls `ScriptedAI::UpdateAI`; transcribed as the shared combat
    /// drive.
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn dashel_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let phase = self
            .dashel_state_mut(guid)
            .map_or(DASH_MDQP_NONE, |s| s.event_phase);
        match phase {
            DASH_MDQP_SAY1 => {
                let due = match self.dashel_state_mut(guid) {
                    Some(s) => {
                        if s.next_phase_delay_ms < diff_ms {
                            true
                        } else {
                            s.next_phase_delay_ms -= diff_ms;
                            false
                        }
                    }
                    None => return,
                };
                if due {
                    self.do_script_text(DASH_SAY_PROGRESS_3, guid, None, -1);
                    if let Some(s) = self.dashel_state_mut(guid) {
                        s.next_phase_delay_ms = 3000;
                        s.event_phase = DASH_MDQP_SAY2;
                    }
                }
            }
            DASH_MDQP_SAY2 => {
                let due = match self.dashel_state_mut(guid) {
                    Some(s) => {
                        if s.next_phase_delay_ms < diff_ms {
                            true
                        } else {
                            s.next_phase_delay_ms -= diff_ms;
                            false
                        }
                    }
                    None => return,
                };
                if due {
                    // Recheck liveness (gm kills etc., cpp 278).
                    let thug0 = self
                        .dashel_state_mut(guid)
                        .and_then(|s| s.thugs.first().copied())
                        .unwrap_or(ObjectGuid::EMPTY);
                    if self.unit_is_alive(thug0) {
                        self.do_script_text(DASH_SAY_PROGRESS_4, thug0, None, -1);
                    }
                    if let Some(s) = self.dashel_state_mut(guid) {
                        s.next_phase_delay_ms = 1500;
                        s.event_phase = DASH_MDQP_SAY3;
                    }
                }
            }
            DASH_MDQP_SAY3 => {
                let due = match self.dashel_state_mut(guid) {
                    Some(s) => {
                        if s.next_phase_delay_ms < diff_ms {
                            true
                        } else {
                            s.next_phase_delay_ms -= diff_ms;
                            false
                        }
                    }
                    None => return,
                };
                if due {
                    let thug1 = self
                        .dashel_state_mut(guid)
                        .and_then(|s| s.thugs.get(1).copied())
                        .unwrap_or(ObjectGuid::EMPTY);
                    if self.unit_is_alive(thug1) {
                        self.do_script_text(DASH_SAY_PROGRESS_5, thug1, None, -1);
                    }
                    if let Some(s) = self.dashel_state_mut(guid) {
                        s.next_phase_delay_ms = 1000;
                        s.event_phase = DASH_MDQP_THUG_WALK_AWAY_1;
                    }
                }
            }
            DASH_MDQP_THUG_WALK_AWAY_1 => {
                let due = match self.dashel_state_mut(guid) {
                    Some(s) => {
                        if s.next_phase_delay_ms < diff_ms {
                            true
                        } else {
                            s.next_phase_delay_ms -= diff_ms;
                            false
                        }
                    }
                    None => return,
                };
                if due {
                    self.dashel_reset_thug(guid, 0);
                    if let Some(s) = self.dashel_state_mut(guid) {
                        s.next_phase_delay_ms = 1500;
                        s.event_phase = DASH_MDQP_THUG_WALK_AWAY_2;
                    }
                }
            }
            DASH_MDQP_THUG_WALK_AWAY_2 => {
                let due = match self.dashel_state_mut(guid) {
                    Some(s) => {
                        if s.next_phase_delay_ms < diff_ms {
                            true
                        } else {
                            s.next_phase_delay_ms -= diff_ms;
                            false
                        }
                    }
                    None => return,
                };
                if due {
                    self.dashel_reset_thug(guid, 1);
                    if let Some(s) = self.dashel_state_mut(guid) {
                        s.next_phase_delay_ms = 1000;
                        s.event_phase = DASH_MDQP_QUEST_COMPLETE;
                    }
                }
            }
            DASH_MDQP_QUEST_COMPLETE => {
                let due = match self.dashel_state_mut(guid) {
                    Some(s) => {
                        if s.next_phase_delay_ms < diff_ms {
                            true
                        } else {
                            s.next_phase_delay_ms -= diff_ms;
                            false
                        }
                    }
                    None => return,
                };
                if due {
                    // NEEDS-MAP-HELPER: `GroupEventHappens(1447)` on the
                    // stored player (cpp 340); no quest-credit helper.
                    let _ = self.dashel_state_mut(guid).map(|s| s.player_guid);
                    self.dashel_reset(guid);
                }
            }
            _ => {
                // `MDQP_NONE`: fork `ScriptedAI::UpdateAI(uiDiff)`.
                let _ = self.script_combat_drive(guid, true);
            }
        }
    }

    /// `npc_dashel_stonefistAI::JustReachedHome` (cpp 370-380; routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn dashel_just_reached_home(&mut self, guid: ObjectGuid) {
        let (dialog_started, thugs_alive) = match self.dashel_state_mut(guid) {
            Some(s) => (s.dialog_started, s.thugs_alive),
            None => return,
        };
        if !dialog_started {
            return;
        }
        if let Some(s) = self.dashel_state_mut(guid) {
            s.event_phase = if thugs_alive {
                DASH_MDQP_SAY1
            } else {
                DASH_MDQP_QUEST_COMPLETE
            };
        }
    }

    /// `npc_dashel_stonefistAI::JustDied` (cpp 382-396).
    pub(super) fn dashel_just_died(&mut self, guid: ObjectGuid) {
        let active = self
            .dashel_state_mut(guid)
            .is_some_and(|s| s.dialog_started || s.quest_fight_started);
        if !active {
            return;
        }
        let thugs = self
            .dashel_state_mut(guid)
            .map(|s| s.thugs.clone())
            .unwrap_or_default();
        for thug in thugs {
            if self.creatures.contains_key(&thug) {
                // Fork `TemporarySummon::UnSummon()` (cpp 391).
                self.despawn_creature_now(thug, 0);
            }
        }
        if let Some(s) = self.dashel_state_mut(guid) {
            s.thugs.fill(ObjectGuid::EMPTY);
        }
    }

    /// `npc_dashel_stonefistAI::SummonedCreatureJustDied` (cpp 397-407).
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn dashel_summoned_just_died(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if let Some(s) = self.dashel_state_mut(guid) {
            for t in &mut s.thugs {
                if *t == victim {
                    *t = ObjectGuid::EMPTY;
                }
            }
        }
    }

    /// `npc_dashel_stonefistAI::SummonedCreatureDespawn` (cpp 409-416;
    /// routed via `creature_script_summoned_creature_despawn`).
    pub(super) fn dashel_summoned_despawn(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        if let Some(s) = self.dashel_state_mut(guid) {
            for t in &mut s.thugs {
                if *t == summoned {
                    *t = ObjectGuid::EMPTY;
                }
            }
        }
    }

    fn malfurion_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MalfurionAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Malfurion(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_malfurionAI` ctor + `Reset` (`sunken_temple.cpp:57-80`).
    /// Fork `Reset()` is empty; the ctor runs once at spawn (flag strip,
    /// visibility off, temple emote) while the reset dispatch also fires on
    /// evade — the integrator should gate the one-time arm at spawn.
    pub(super) fn malfurion_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.malfurion_state_mut(guid) {
            s.say_timer_ms = 3000;
            s.speech = 0;
            // NEEDS-MAP-HELPER: seed `in_dungeon` from `GetMap()->IsDungeon()`
            // (cpp 66); no map-dungeon helper.
        }
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !(MALF_UNIT_NPC_FLAG_QUESTGIVER | MALF_UNIT_NPC_FLAG_GOSSIP),
        );
        // One-time spawn arm (fork ctor, cpp 66-72): invisible +
        // emote in the dungeon. `in_dungeon` is still never
        // seeded (map-dungeon helper missing), so this stays
        // inert until then — recorded. Runs per reset here,
        // once per spawn in the fork — recorded.
        if self.malfurion_state_mut(guid).is_some_and(|s| s.in_dungeon) {
            self.set_visibility(guid, UnitVisibility::Off);
            self.do_script_text(MALF_EMOTE_MALFURION1, guid, None, -1);
        }
    }

    /// `npc_malfurionAI::UpdateAI` (cpp 82-137).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn malfurion_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.malfurion_state_mut(guid).is_some_and(|s| s.in_dungeon) {
            return;
        }
        let speech = self
            .malfurion_state_mut(guid)
            .map_or(MALF_MAX_TEMPLE_SPEECHES, |s| s.speech);
        if speech >= MALF_MAX_TEMPLE_SPEECHES {
            return;
        }
        let due = match self.malfurion_state_mut(guid) {
            Some(s) => {
                if s.say_timer_ms <= diff_ms {
                    true
                } else {
                    s.say_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if !due {
            return;
        }
        match speech {
            0 => {
                // `SetVisibility(VISIBILITY_ON)` (cpp 94).
                self.set_visibility(guid, UnitVisibility::On);
                self.handle_emote_command(guid, MALF_EMOTE_ONESHOT_ROAR);
                self.cast_spell(
                    guid,
                    MALF_SPELL_RESURRECT_VISUAL,
                    CastTarget::SelfCast,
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
                if let Some(s) = self.malfurion_state_mut(guid) {
                    s.say_timer_ms = 1500;
                }
            }
            1 => {
                self.handle_emote_command(guid, MALF_EMOTE_ONESHOT_BOW);
                if let Some(s) = self.malfurion_state_mut(guid) {
                    s.say_timer_ms = 2000;
                }
            }
            2 => {
                self.do_script_text(MALF_SAY_MALFURION1, guid, None, -1);
                if let Some(s) = self.malfurion_state_mut(guid) {
                    s.say_timer_ms = 10_000;
                }
            }
            3 => {
                self.do_script_text(MALF_SAY_MALFURION2, guid, None, -1);
                if let Some(s) = self.malfurion_state_mut(guid) {
                    s.say_timer_ms = 10_000;
                }
            }
            4 => {
                self.do_script_text(MALF_SAY_MALFURION3, guid, None, -1);
                if let Some(s) = self.malfurion_state_mut(guid) {
                    s.say_timer_ms = 8000;
                }
            }
            5 => {
                self.do_script_text(MALF_SAY_MALFURION4, guid, None, -1);
                if let Some(s) = self.malfurion_state_mut(guid) {
                    s.say_timer_ms = 5000;
                }
            }
            6 => {
                let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags | (MALF_UNIT_NPC_FLAG_QUESTGIVER | MALF_UNIT_NPC_FLAG_GOSSIP),
                );
            }
            _ => {}
        }
        if let Some(s) = self.malfurion_state_mut(guid) {
            s.speech += 1;
        }
    }

    fn archaedas_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArchaedasAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Archaedas(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_archaedasAI::Reset` (cpp 86-97). Spawn coords / `just_created`
    /// are ctor state (see `ArchaedasAi::new`); the flag arm runs here.
    pub(super) fn archaedas_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.archaedas_state_mut(guid) {
            s.tremor_timer_ms = 60_000;
            s.awaken_timer_ms = 0;
            s.wall_minion_timer_ms = 10_000;
            s.room_check_ms = 500;
            s.waking_up = false;
            s.guardians_awake = false;
            s.vault_warders_awake = false;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | ARCH_UNIT_FLAG_NOT_SELECTABLE,
        );
    }

    /// `boss_archaedasAI::SpellHit` (cpp 99-108; routed via
    /// `creature_script_spell_hit`).
    pub(super) fn archaedas_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        let waking = self.archaedas_state_mut(guid).is_some_and(|s| s.waking_up);
        if spell_id != ULD_SPELL_ARCHAEDAS_AWAKEN || waking {
            return;
        }
        self.do_script_text(ARCH_SAY_AGGRO, guid, None, -1);
        if let Some(s) = self.archaedas_state_mut(guid) {
            s.awaken_timer_ms = 4000;
            s.waking_up = true;
        }
    }

    /// `boss_archaedasAI::KilledUnit` (cpp 110).
    pub(super) fn archaedas_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        self.do_script_text(ARCH_SAY_SLAY, guid, None, -1);
    }

    /// `boss_archaedasAI::JustReachedHome` (cpp 113-117; routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn archaedas_just_reached_home(&mut self, guid: ObjectGuid) {
        self.archaedas_reset(guid);
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS, ULD_NOT_STARTED);
    }

    /// `boss_archaedasAI::EnterEvadeMode` (cpp 221-234, pre-base work only).
    /// Fork re-acquires a nearby target and skips the base entirely when the
    /// room still holds hostiles; the dispatcher runs reset after — the
    /// early-return divergence is the integrator's (unresolved).
    pub(super) fn archaedas_enter_evade(&mut self, _guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `SelectNearestHostileUnitInAggroRange(true)`
        // (cpp 223); no aggro-range helper on `Map`.
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS, ULD_FAIL);
    }

    /// `boss_archaedasAI::JustDied` (cpp 236-242).
    pub(super) fn archaedas_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS, DONE);
    }

    /// `boss_archaedasAI::UpdateAI` (cpp 119-219).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn archaedas_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Spawn-time `JustReachedHome` (cpp 121-126).
        let just_created = self
            .archaedas_state_mut(guid)
            .is_some_and(|s| s.just_created);
        if just_created {
            if let Some(s) = self.archaedas_state_mut(guid) {
                s.just_created = false;
            }
            self.archaedas_just_reached_home(guid);
        }
        // Dormant until the altar event starts the encounter (cpp 127-128).
        if self.instance_get_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS) != Some(IN_PROGRESS) {
            return;
        }
        // Awaken animation (cpp 131-144, `int32` timer).
        let waking = self.archaedas_state_mut(guid).is_some_and(|s| s.waking_up);
        if waking {
            let still_waiting = match self.archaedas_state_mut(guid) {
                Some(s) => {
                    if s.awaken_timer_ms >= 0 {
                        let step: i32 = diff_ms.try_into().unwrap_or(i32::MAX);
                        s.awaken_timer_ms = s.awaken_timer_ms.saturating_sub(step);
                        true
                    } else {
                        false
                    }
                }
                None => return,
            };
            if still_waiting {
                return;
            }
            if let Some(s) = self.archaedas_state_mut(guid) {
                s.waking_up = false;
            }
            // NEEDS-MAP-HELPER: `SelectNearestTarget(80.0f)` (cpp 139);
            // `nearest_creature_with_entry` is entry-filtered.
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Room check (cpp 153-163).
        let room_due = match self.archaedas_state_mut(guid) {
            Some(s) => {
                if s.room_check_ms <= diff_ms {
                    s.room_check_ms = 500;
                    true
                } else {
                    s.room_check_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if room_due {
            // `UnitIsOutside`: 2D distance from the spawn point > 38.
            let (sx, sy) = match self.archaedas_state_mut(guid) {
                Some(s) => (s.spawn_x, s.spawn_y),
                None => return,
            };
            let outside = match (self.unit_position(guid), self.unit_position(victim)) {
                (Some(m), Some(v)) => {
                    let dxm = m.x - sx;
                    let dym = m.y - sy;
                    let dxv = v.x - sx;
                    let dyv = v.y - sy;
                    dxm * dxm + dym * dym > 38.0 * 38.0 || dxv * dxv + dyv * dyv > 38.0 * 38.0
                }
                _ => false,
            };
            if outside {
                self.enter_evade_mode(guid);
                return;
            }
        }
        // Wake a wall minion every 10s (cpp 166-172; re-sets IN_PROGRESS).
        let wall_due = match self.archaedas_state_mut(guid) {
            Some(s) => {
                if s.wall_minion_timer_ms <= diff_ms {
                    s.wall_minion_timer_ms = 10_000;
                    true
                } else {
                    s.wall_minion_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if wall_due {
            self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS, IN_PROGRESS);
        }
        // Guardians at 66% (cpp 175-180).
        if !self
            .archaedas_state_mut(guid)
            .is_some_and(|s| s.guardians_awake)
            && self.creature_health_percent(guid) <= 66.0
        {
            self.cast_spell(
                guid,
                ARCH_SPELL_AWAKEN_EARTHEN_GUARDIAN,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
            self.do_script_text(ARCH_SAY_SUMMON, guid, None, -1);
            if let Some(s) = self.archaedas_state_mut(guid) {
                s.guardians_awake = true;
            }
        }
        // Vault warders at 33% (cpp 183-206).
        if !self
            .archaedas_state_mut(guid)
            .is_some_and(|s| s.vault_warders_awake)
            && self.creature_health_percent(guid) <= 33.0
        {
            for field in [12u32, 13u32] {
                if let Some(furniture) = self.instance_get_data64(field) {
                    self.despawn_creature_now(furniture, 0);
                }
            }
            // NEEDS-MAP-HELPER: `SetFactionTemporary(415,
            // RESTORE_RESPAWN | RESTORE_COMBAT_STOP)` (cpp 194/200).
            for field in [1u32, 2u32] {
                if let Some(warder) = self.instance_get_data64(field) {
                    let flags = self.object_get_field(warder, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        warder,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags
                            & !(ARCH_UNIT_FLAG_IMMUNE_TO_PLAYER
                                | ARCH_UNIT_FLAG_IMMUNE_TO_NPC
                                | ARCH_UNIT_FLAG_NOT_SELECTABLE),
                    );
                    self.cast_spell(
                        warder,
                        ARCH_SPELL_STONE_DWARF_AWAKEN,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: false,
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
            self.cast_spell(
                guid,
                ARCH_SPELL_AWAKEN_VAULT_WARDER,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
            self.do_script_text(ARCH_SAY_SUMMON_2, guid, None, -1);
            if let Some(s) = self.archaedas_state_mut(guid) {
                s.vault_warders_awake = true;
            }
        }
        // Ground Tremor (cpp 208-216).
        let tremor_due = match self.archaedas_state_mut(guid) {
            Some(s) => {
                if s.tremor_timer_ms <= diff_ms {
                    true
                } else {
                    s.tremor_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if tremor_due
            && self.do_cast_spell_if_can(guid, ARCH_SPELL_GROUND_TREMOR, CastTarget::Unit(victim))
        {
            if let Some(s) = self.archaedas_state_mut(guid) {
                s.tremor_timer_ms = 45_000;
            }
        }
    }

    fn archaedas_minion_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ArchaedasMinionAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::ArchaedasMinion(s)) => Some(s),
            _ => None,
        }
    }

    /// `mob_archaedas_minionsAI::Reset` (cpp 272-284).
    pub(super) fn archaedas_minion_reset(&mut self, guid: ObjectGuid) {
        let trample = self.rng.urand(4000, 10_000);
        let reconstruct = self.rng.urand(4000, 10_000);
        if let Some(s) = self.archaedas_minion_state_mut(guid) {
            s.trample_timer_ms = trample;
            s.reconstruct_timer_ms = reconstruct;
            s.awaken_timer_ms = 4000;
            s.wake_spell_hit = false;
            s.woken_up = false;
            s.waking_up = false;
            s.awake = false;
        }
        // NEEDS-MAP-HELPER: `EnableMoveInLosEvent` (cpp 283); no move-in-LOS
        // event flag helper on `Map`.
    }

    /// `mob_archaedas_minionsAI::EnterEvadeMode` (cpp 286-301, pre-base).
    /// Fork re-acquires Archaedas's victim (or any nearby hostile) and skips
    /// the base + `Reset` entirely when it finds one; the dispatcher runs
    /// reset after — the early-return divergence is the integrator's.
    pub(super) fn archaedas_minion_enter_evade(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `SelectNearestHostileUnitInAggroRange(true)`
        // (cpp 288); no aggro-range helper on `Map`.
        let archaedas_victim = self
            .instance_get_data64(11)
            .and_then(|a| self.unit_victim(a));
        if let Some(target) = archaedas_victim {
            self.attack_start(guid, target);
        }
    }

    /// `mob_archaedas_minionsAI::JoinCombat` (cpp 302-310).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn archaedas_minion_join_combat(&mut self, guid: ObjectGuid) {
        // `SetData64(1, me)` unfreezes the minion (`uld_set_data64`,
        // `ULD_UNIT_FLAG_FROZEN` handling lives in the instance port).
        self.instance_set_data64(1, guid);
        if let Some(s) = self.archaedas_minion_state_mut(guid) {
            s.awake = true;
        }
        // NEEDS-MAP-HELPER: `SelectNearestTarget(80.0f)` (cpp 306).
    }

    /// `mob_archaedas_minionsAI::SpellHit` (cpp 312-326; routed via
    /// `creature_script_spell_hit`).
    pub(super) fn archaedas_minion_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == ULD_SPELL_AWAKEN_EARTHEN_DWARF
            || spell_id == ARCH_SPELL_AWAKEN_EARTHEN_GUARDIAN
        {
            if let Some(s) = self.archaedas_minion_state_mut(guid) {
                s.wake_spell_hit = true;
                s.woken_up = true;
            }
        } else if spell_id == ARCH_SPELL_AWAKEN_VAULT_WARDER {
            if let Some(s) = self.archaedas_minion_state_mut(guid) {
                s.wake_spell_hit = true;
            }
            self.archaedas_minion_join_combat(guid);
        }
    }

    /// `mob_archaedas_minionsAI::MoveInLineOfSight` (cpp 328-334; routed via
    /// `creature_script_move_in_line_of_sight`).
    pub(super) fn archaedas_minion_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // Fork gates the base proximity-aggro on `bAwake`.
        if !self
            .archaedas_minion_state_mut(guid)
            .is_some_and(|s| s.awake)
        {
            return;
        }
        let _ = victim;
        self.try_proximity_aggro(guid);
    }

    /// `mob_archaedas_minionsAI::UpdateAI` (cpp 336-398).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn archaedas_minion_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.instance_get_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS) != Some(IN_PROGRESS) {
            if self
                .archaedas_minion_state_mut(guid)
                .is_some_and(|s| s.wake_spell_hit)
            {
                self.archaedas_minion_reset(guid);
            }
            return;
        }
        // 1st wake phase: wait for the awakening spell, then play the
        // stone-dwarf visual (cpp 345-351).
        let woken_up = self
            .archaedas_minion_state_mut(guid)
            .is_some_and(|s| s.woken_up);
        if woken_up {
            let awaken = self
                .archaedas_minion_state_mut(guid)
                .map_or(0, |s| s.awaken_timer_ms);
            if awaken <= diff_ms.saturating_add(3000) {
                self.cast_spell(
                    guid,
                    ARCH_SPELL_STONE_DWARF_AWAKEN,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: false,
                        triggered_by_aura: false,
                        skip_known: true,
                        cast_item: None,
                        custom_base_points: [None; 3],
                        triggered_by_aura_spell: 0,
                        triggered_by_spell: 0,
                    },
                );
                if let Some(s) = self.archaedas_minion_state_mut(guid) {
                    s.waking_up = true;
                    s.woken_up = false;
                    s.awaken_timer_ms = s.awaken_timer_ms.saturating_sub(diff_ms);
                }
                return;
            }
        }
        // 2nd wake phase: wait out the visual, then join if still
        // IN_PROGRESS (cpp 354-362).
        let waking_up = self
            .archaedas_minion_state_mut(guid)
            .is_some_and(|s| s.waking_up);
        if waking_up {
            let awaken = self
                .archaedas_minion_state_mut(guid)
                .map_or(0, |s| s.awaken_timer_ms);
            if awaken <= diff_ms {
                if let Some(s) = self.archaedas_minion_state_mut(guid) {
                    s.waking_up = false;
                    s.awaken_timer_ms = 4000;
                }
                if self.instance_get_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS) == Some(IN_PROGRESS) {
                    self.archaedas_minion_join_combat(guid);
                }
                return;
            }
        }
        let mid_wake = self
            .archaedas_minion_state_mut(guid)
            .is_some_and(|s| s.woken_up || s.waking_up);
        if mid_wake {
            if let Some(s) = self.archaedas_minion_state_mut(guid) {
                s.awaken_timer_ms = s.awaken_timer_ms.saturating_sub(diff_ms);
            }
            return;
        }
        // Earthen Custodian heal (cpp 369-381).
        if self
            .archaedas_minion_state_mut(guid)
            .is_some_and(|s| s.awake)
            && self
                .creatures
                .get(&guid)
                .is_some_and(|c| c.info.entry == ULD_NPC_EARTHEN_CUSTODIAN)
        {
            let due = match self.archaedas_minion_state_mut(guid) {
                Some(s) => {
                    if s.reconstruct_timer_ms <= diff_ms {
                        true
                    } else {
                        s.reconstruct_timer_ms -= diff_ms;
                        false
                    }
                }
                None => return,
            };
            if due {
                if let Some(archaedas) = self.instance_get_data64(11) {
                    if self.creature_health_percent(archaedas) < 50.0 {
                        self.do_cast_spell_if_can(
                            guid,
                            ARCHMIN_SPELL_RECONSTRUCT,
                            CastTarget::Unit(archaedas),
                        );
                    }
                }
                if let Some(s) = self.archaedas_minion_state_mut(guid) {
                    s.reconstruct_timer_ms = 10_000;
                }
            }
        } else if let Some(s) = self.archaedas_minion_state_mut(guid) {
            s.reconstruct_timer_ms = s.reconstruct_timer_ms.saturating_sub(diff_ms);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Vault Warder trample (cpp 389-395).
        if self
            .creatures
            .get(&guid)
            .is_some_and(|c| c.info.entry == ULD_NPC_VAULT_WARDER)
        {
            let due = match self.archaedas_minion_state_mut(guid) {
                Some(s) => {
                    if s.trample_timer_ms <= diff_ms {
                        true
                    } else {
                        s.trample_timer_ms -= diff_ms;
                        false
                    }
                }
                None => return,
            };
            if due
                && self.do_cast_spell_if_can(guid, ARCHMIN_SPELL_TRAMPLE, CastTarget::Unit(victim))
            {
                if let Some(s) = self.archaedas_minion_state_mut(guid) {
                    s.trample_timer_ms = 10_000;
                }
            }
        } else if let Some(s) = self.archaedas_minion_state_mut(guid) {
            s.trample_timer_ms = s.trample_timer_ms.saturating_sub(diff_ms);
        }
        // Fork `uiArcing_Timer` (cpp 262/273) is never read by the fork
        // UpdateAI either (dropped from state; see struct docs).
    }

    fn ironaya_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut IronayaAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Ironaya(s)) => Some(s),
            _ => None,
        }
    }

    /// `boss_ironayaAI::Reset` (cpp 48-52; only the bools — `Arcing_Timer`
    /// is never initialized by the fork, `hasMoved` is ctor state).
    pub(super) fn ironaya_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ironaya_state_mut(guid) {
            s.casted_knockaway = false;
            s.casted_wstomp = false;
        }
    }

    /// `boss_ironayaAI::Aggro` (cpp 54-58).
    pub(super) fn ironaya_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(IRON_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
    }

    /// `boss_ironayaAI::UpdateAI` (cpp 60-112).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(super) fn ironaya_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // First-victim engage (cpp 62-69): while still flagged immune, pull
        // the keystone opener onto the threat list once.
        if !self.ironaya_state_mut(guid).is_some_and(|s| s.moved) {
            let immune = {
                let flags = self.unit_value_u32(guid, offsets::UNIT_FIELD_FLAGS);
                flags & (IRON_UNIT_FLAG_IMMUNE_TO_PLAYER | IRON_UNIT_FLAG_IMMUNE_TO_NPC) != 0
            };
            if !immune {
                if let Some(target) = self
                    .instance_get_data64(0)
                    .filter(|t| self.creatures.contains_key(t) || self.players.contains_key(t))
                {
                    self.attack_start(guid, target);
                }
                if let Some(s) = self.ironaya_state_mut(guid) {
                    s.moved = true;
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Knockaway once at 50% (cpp 78-94).
        if !self
            .ironaya_state_mut(guid)
            .is_some_and(|s| s.casted_knockaway)
            && self.creature_health_percent(guid) < 50.0
        {
            self.cast_spell(
                guid,
                IRON_SPELL_KNOCKAWAY,
                CastTarget::Unit(victim),
                CastOptions {
                    triggered: false,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
            self.modify_threat_percent_of(guid, victim, -100);
            // Retarget off the knocked-away victim (cpp 84-88):
            // TOPAGGRO 0, else TOPAGGRO 1 when same/missing.
            let mut target = self.select_attacking_target(guid, 1, 0, 0);
            if target.is_none_or(|t| Some(t) == Some(victim)) {
                target = self.select_attacking_target(guid, 1, 1, 0);
            }
            if let Some(t) = target {
                self.attack_start(guid, t);
            }
            if let Some(s) = self.ironaya_state_mut(guid) {
                s.casted_knockaway = true;
            }
        }
        // Arcing Smash (cpp 97-103): fork reads the never-initialized timer
        // with `< diff` (see `IronayaAi`).
        let arcing_due = match self.ironaya_state_mut(guid) {
            Some(s) => {
                if s.arcing_timer_ms < diff_ms {
                    true
                } else {
                    s.arcing_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if arcing_due
            && self.do_cast_spell_if_can(guid, IRON_SPELL_ARCINGSMASH, CastTarget::SelfCast)
        {
            if let Some(s) = self.ironaya_state_mut(guid) {
                s.arcing_timer_ms = 13_000;
            }
        }
        // Stomp once at 25% (cpp 105-109).
        if !self
            .ironaya_state_mut(guid)
            .is_some_and(|s| s.casted_wstomp)
            && self.creature_health_percent(guid) < 25.0
            && self.do_cast_spell_if_can(guid, IRON_SPELL_WSTOMP, CastTarget::SelfCast)
        {
            if let Some(s) = self.ironaya_state_mut(guid) {
                s.casted_wstomp = true;
            }
        }
    }

    fn stone_keeper_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut StoneKeeperAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::StoneKeeper(s)) => Some(s),
            _ => None,
        }
    }

    /// `mob_stone_keeperAI::Reset` (cpp 81).
    pub(super) fn stone_keeper_reset(&mut self, guid: ObjectGuid) {
        let trample = self.rng.urand(4000, 9000);
        if let Some(s) = self.stone_keeper_state_mut(guid) {
            s.trample_timer_ms = trample;
        }
    }

    /// `mob_stone_keeperAI::EnterEvadeMode` (cpp 83-93, pre-base work only).
    /// Fork re-acquires a nearby hostile (skipping base + `Reset` + the
    /// FAIL write) when one exists; the dispatcher runs reset after — the
    /// early-return divergence is the integrator's (unresolved).
    pub(super) fn stone_keeper_enter_evade(&mut self, guid: ObjectGuid) {
        // NEEDS-MAP-HELPER: `SelectNearestHostileUnitInAggroRange(true)`
        // (cpp 85); no aggro-range helper on `Map`.
        self.stone_keeper_reset(guid);
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS, ULD_FAIL);
    }

    /// `mob_stone_keeperAI::JustDied` (cpp 95-99).
    pub(super) fn stone_keeper_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS, IN_PROGRESS);
    }

    /// `mob_stone_keeperAI::UpdateAI` (cpp 101-118).
    pub(super) fn stone_keeper_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = match self.stone_keeper_state_mut(guid) {
            Some(s) => {
                if s.trample_timer_ms < diff_ms {
                    true
                } else {
                    s.trample_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if due && self.do_cast_spell_if_can(guid, KEEPER_SPELL_TRAMPLE, CastTarget::Unit(victim)) {
            let next = self.rng.urand(4000, 10_000);
            if let Some(s) = self.stone_keeper_state_mut(guid) {
                s.trample_timer_ms = next;
            }
        }
    }

    fn jadespine_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut JadespineAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::JadespineBasilisk(s)) => Some(s),
            _ => None,
        }
    }

    /// `mob_jadespine_basiliskAI::Reset` (cpp 134).
    pub(super) fn jadespine_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jadespine_state_mut(guid) {
            s.slumber_timer_ms = 2000;
        }
    }

    /// `mob_jadespine_basiliskAI::UpdateAI` (cpp 136-166).
    pub(super) fn jadespine_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = match self.jadespine_state_mut(guid) {
            Some(s) => {
                if s.slumber_timer_ms < diff_ms {
                    true
                } else {
                    s.slumber_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if !due {
            return;
        }
        self.cast_spell(
            guid,
            JADE_SPELL_CRYSTALLINE_SLUMBER,
            CastTarget::Unit(victim),
            CastOptions {
                triggered: false,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
        self.modify_threat_percent_of(guid, victim, -100);
        // Sleep the current target, then pick a new one (cpp 149-160):
        // TOPAGGRO 0, else TOPAGGRO 1 when same/missing.
        if let Some(s) = self.jadespine_state_mut(guid) {
            s.slumber_timer_ms = 28_000;
        }
        let mut target = self.select_attacking_target(guid, 1, 0, 0);
        if target.is_none_or(|t| Some(t) == Some(victim)) {
            target = self.select_attacking_target(guid, 1, 1, 0);
        }
        if let Some(t) = target {
            self.attack_start(guid, t);
        }
    }

    fn annora_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut AnnoraAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Annora(s)) => Some(s),
            _ => None,
        }
    }

    /// `AnnoraAI` ctor + `Reset` (`uldaman.cpp:172-185`). Fork `Reset()` is
    /// empty and `Aggro()` is empty; spawn effects (invisible + immune) are
    /// ctor state re-applied here (reset dispatch is the spawn hook).
    pub(super) fn annora_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.annora_state_mut(guid) {
            s.scorpion_count = 0;
            s.spawned = false;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | (ANNO_UNIT_FLAG_IMMUNE_TO_PLAYER | ANNO_UNIT_FLAG_IMMUNE_TO_NPC),
        );
        // `SetVisibility(VISIBILITY_OFF)` (cpp 175).
        self.set_visibility(guid, UnitVisibility::Off);
    }

    /// `AnnoraAI::Aggro` (cpp 187: explicit no-op).
    #[allow(clippy::unused_self)]
    pub(super) fn annora_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
    }

    /// `AnnoraAI::UpdateAI` (cpp 189-221).
    pub(super) fn annora_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let _ = diff_ms;
        if self.annora_state_mut(guid).is_some_and(|s| !s.spawned) {
            // `GetCreatureListWithEntryInGrid(7078, 30.0f)` live count
            // (cpp 191-206).
            let me = self.unit_position(guid);
            let mut count = 0u32;
            if let Some(mp) = me {
                for c in self.creatures.values() {
                    if c.info.entry != ANNO_NPC_SCORPION || !c.unit.is_alive() {
                        continue;
                    }
                    if let Some(p) = self.object_position(c.unit.guid()) {
                        let dx = p.x - mp.x;
                        let dy = p.y - mp.y;
                        if dx * dx + dy * dy <= 30.0 * 30.0 {
                            count += 1;
                        }
                    }
                }
            }
            if let Some(s) = self.annora_state_mut(guid) {
                s.scorpion_count = count;
            }
            let empty = self
                .annora_state_mut(guid)
                .is_some_and(|s| s.scorpion_count == 0);
            if empty {
                // `SetVisibility(VISIBILITY_ON)` (cpp 208).
                self.set_visibility(guid, UnitVisibility::On);
                self.creature_move_point(
                    guid,
                    1,
                    Position::new(ANNO_MOVE_X, ANNO_MOVE_Y, ANNO_MOVE_Z, 0.0),
                    0,
                    0.0,
                    0.0,
                );
                if let Some(s) = self.annora_state_mut(guid) {
                    s.spawned = true;
                }
            }
        } else {
            // Already revealed; fall through to the (targetless) combat arm.
        }
        // Fork always runs the targetless combat arm (cpp 214-220).
        let _ = self.script_combat_drive(guid, true);
    }

    /// `npc_reginald_windsorAI::UpdateAI_corpse` (cpp 131-173).
    /// NO-DISPATCHER-YET (corpse update has no `creature_script_*` hook).
    #[allow(dead_code)] // NO-DISPATCHER-YET (step-3 remainder)
    fn windsor_update_corpse(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.windsor_state_mut(guid).is_some_and(|s| s.phase_finale) {
            return;
        }
        // Fork `GetRespawnCoord` + `SetFacingTo(O)` on
        // Bolvar/Anduin/Onyxia (cpp 140-159): the respawn O is the
        // spawn-home O (`home_position` mirrors the spawn row).
        for entry in [
            WINDSOR_NPC_BOLVAR_FORDRAGON,
            WINDSOR_NPC_ANDUIN_WRYNN,
            WINDSOR_NPC_KATRANA_PRESTOR,
        ] {
            if let Some(other) = self.nearest_creature_with_entry(guid, entry, 150.0) {
                let o = self
                    .creatures
                    .get(&other)
                    .map_or(0.0, |c| c.home_position.o);
                self.set_orientation(other, o);
            }
        }
        // Fork finale (quest_stormwind_rendezvous.cpp:156-159): the
        // Onyxia trigger morphs back to Katrana (`SetEntry` is
        // subsumed by `UpdateEntry`'s `InitEntry`, same entry).
        if let Some(onyxia) = self.nearest_creature_with_entry(guid, WINDSOR_NPC_LADY_ONYXIA, 150.0)
        {
            self.creature_update_entry(onyxia, WINDSOR_NPC_KATRANA_PRESTOR);
        }
        let expired = match self.windsor_state_mut(guid) {
            Some(s) => {
                if s.final_timer_ms < diff_ms {
                    true
                } else {
                    s.final_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if expired {
            if let Some(s) = self.windsor_state_mut(guid) {
                s.the_end = true;
                s.final_timer_ms = 5000;
            }
        }
        let the_end = self.windsor_state_mut(guid).is_some_and(|s| s.the_end);
        if !the_end {
            return;
        }
        let due = match self.windsor_state_mut(guid) {
            Some(s) => {
                if s.final_timer_ms < diff_ms {
                    true
                } else {
                    s.final_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if due {
            self.windsor_poke_rowe(guid);
            if let Some(s) = self.windsor_state_mut(guid) {
                s.the_end = false;
            }
        }
    }
}
