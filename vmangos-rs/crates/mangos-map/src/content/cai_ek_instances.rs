//! Gnomeregan + Uldaman (+ Stormwind / Dun Morogh / Sunken Temple) creature scripts.
//!
//! Lane `cai_ek_instances`: per-script consts + state (13 `*Ai` structs) and the
//! `Map` bodies for the EK-instances creature scripts. Shared content-script
//! dispatch (`CreatureScriptAi` variants, `for_script` arms,
//! `creature_script_*` arms) stays in the parent `content` module and routes here.
//!
//! Covers the Gnomeregan, Uldaman, Stormwind, Dun Morogh and Sunken Temple
//! scripts (census below).

#[allow(clippy::wildcard_imports)]
use super::*;
use crate::creature_groups::OPTION_ESCORT_FORMATION;
use crate::motion::MOVE_PATHFINDING;

// ===== lane cai_ek_instances (consts + state) =====
#[allow(dead_code)] // used by undispatched hooks
const WINDSOR_NPC_STORMWIND_CITY_PATROL: u32 = 1976;
// EK-instances creature AI: `Map` methods following the `boss_herod` /
// `mob_scarlet_trainee` shapes in `content.rs` (`CreatureScriptAi` enum +
// `for_script`, `<script>_reset` RNG-roll pattern, `script_combat_drive`
// head, `< diff` timer semantics — due branch does NOT decrement,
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
// (`*` = two hooks still lack a `creature_script_*` dispatcher
// (S19e disposition iv): `windsor_update_corpse` has no corpse-update
// hook, and `dashel_summoned_just_died` has no `DashelStonefist` arm in
// `creature_script_summoned_creature_just_died` (content.rs); the rest
// route via the dispatchers named below.)
// - `npc_blastmaster_emi_shortfuse` -> BlastmasterEmiShortfuse,
//   BlastmasterEmiShortfuseAi, reset/waypoint_start/waypoint_reached/
//   escort_update/just_summoned/summoned_just_died/attacked_by/
//   attack_start(gated)/just_died (+ `StartEvent` in `script_hooks`;
//   `MoveInLineOfSight` is a gate-only no-op: the generic escort
//   handling rides the framework, matching galen/willix which carry
//   no MLOS arms).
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

// ---- `npc_narm_faulk` ----
const NARM_SAY_HEAL: i32 = 2281;
const NARM_SPELL_AWAKEN: u32 = 8593;
// `UNIT_STAND_STATE_DEAD` ; `STAND_STATE_STAND` and
// `STAND_STATE_KNEEL` already exist in `content.rs`.
const NARM_UNIT_STAND_STATE_DEAD: u8 = 7;
// `UNIT_DYNFLAG_DEAD` ; read-modify-write through
// `UNIT_DYNAMIC_FLAGS` (no flag helper on `Map`).
const NARM_UNIT_DYNFLAG_DEAD: u32 = 0x20;

/// `NarmFaulkAi` state (member order).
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

// ---- `boss_thermaplugg` ----
const THERM_SAY_AGGRO: i32 = 6173;
const THERM_SAY_PHASE: i32 = 6174;
const THERM_SAY_BOMB: i32 = 6176;
const THERM_SAY_SLAY: i32 = 6175;
const THERM_SPELL_ACTIVATE_BOMB_A: u32 = 11_511;
const THERM_SPELL_ACTIVATE_BOMB_B: u32 = 11_795;
const THERM_SPELL_KNOCK_AWAY: u32 = 10_101;
const THERM_SPELL_KNOCK_AWAY_AOE: u32 = 11_130;
const THERM_NPC_WALKING_BOMB: u32 = 7915;
// `SPELL_WALKING_BOMB_EFFECT`: is never cast from this file's AI
// (bomb-side spell); dropped here.
const THERM_BOMB_SPAWN_Z: f32 = -316.2625;
// `TEMPSUMMON_CORPSE_DESPAWN`.
const THERM_TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;

/// `ThermapluggAi` state (member order; the instance-side bomb
/// faces stay in `GnomereganState` — `GNO_MAX_GNOME_FACES` reused).
pub(crate) struct ThermapluggAi {
    phase_two: bool,
    knock_away_timer_ms: u32,
    activate_bomb_timer_ms: u32,
    spawn_x: f32,
    spawn_y: f32,
    // Reader: `thermaplugg_just_summoned` targets the bomb move at
    // `spawn_z - 2.0` (cai_ek_instances.rs, S19e disposition ii).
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
// (ids from
//) ----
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
// `SAY_WINDSOR12` (`quest_stormwind_rendezvous.cpp:826`).
const WINDSOR_SAY_WINDSOR12: i32 = 8208;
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
/// `NPC_ONYXIA_ELITE_GUARD` for the case-68 guard morph.
const WINDSOR_NPC_ONYXIA_ELITE_GUARD: u32 = 12739;
const WINDSOR_NPC_BOLVAR_FORDRAGON: u32 = 1748;
const WINDSOR_NPC_KATRANA_PRESTOR: u32 = 1749;
const WINDSOR_NPC_STORMWIND_CITY_GUARD: u32 = 68;
const WINDSOR_NPC_MERCUTIO: u32 = 12_581;
pub(crate) const WINDSOR_NPC_MARCUS_JONATHAN: u32 = 466;
const WINDSOR_NPC_STORMWIND_ROYAL_GUARD: u32 = 1756;
const WINDSOR_NPC_ROWE: u32 = 17_804;
const WINDSOR_NPC_LADY_ONYXIA: u32 = 12_756;
// `FACTION_BOLVAR_COMBAT` (`quest_stormwind_rendezvous.h:48`): the
// case-71 `SetFactionTemporary` target.
const WINDSOR_FACTION_BOLVAR_COMBAT: u32 = 11;
const WINDSOR_SPELL_GREATER_INVISIBILITY: u32 = 16_380;
const WINDSOR_SPELL_INVISIBILITY: u32 = 23_452;
const WINDSOR_SPELL_WINDSOR_DEATH: u32 = 20_465;
const WINDSOR_SPELL_WINDSOR_READ_TABLETS: u32 = 20_358;
const WINDSOR_SPELL_PRESTOR_DESPAWNS: u32 = 20_466;
const WINDSOR_SPELL_WINDSOR_DISMISS_HORSE: u32 = 20_000;
/// `MOUNT_WINDSOR`: for the squire-mount arm.
const WINDSOR_MOUNT_WINDSOR: u32 = 2410;
// `TEMPSUMMON_TIMED_DESPAWN` / `TEMPSUMMON_MANUAL_DESPAWN`
//.
const WINDSOR_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
const WINDSOR_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
// `UNIT_NPC_FLAG_GOSSIP` / `UNIT_NPC_FLAG_QUESTGIVER` ;
// read-modify-write through `UNIT_NPC_FLAGS`.
const WINDSOR_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
const WINDSOR_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
// `UNIT_FLAG_SPAWNING` / `UNIT_FLAG_IMMUNE_TO_NPC` /
// `UNIT_FLAG_NOT_SELECTABLE` ; read-modify-write
// through `UNIT_FIELD_FLAGS`.
const WINDSOR_UNIT_FLAG_SPAWNING: u32 = 0x02;
const WINDSOR_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
const WINDSOR_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
// emotes used by the rendezvous scene (`EMOTE_ONESHOT_*`
// 4/25 and `EMOTE_STATE_KNEEL` 68 appear only in the escort scripts, not
// here; dropped).
const WINDSOR_EMOTE_ONESHOT_SALUTE: u32 = 66;
const WINDSOR_EMOTE_ONESHOT_KNEEL: u32 = 16;
const WINDSOR_EMOTE_STATE_STAND: u32 = 26;
const WINDSOR_EMOTE_STATE_READYUNARMED: u32 = 27;

/// `GO_FLARE_OF_JUSTICE`.
const ROWE_GO_FLARE_OF_JUSTICE: u32 = 181_987;

/// `RoweWaypoints` ; coords truncated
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

/// `WindsorAi` state (header member order).
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct WindsorAi {
    pub(super) timer_ms: u32,
    pub(super) tick: u32,
    guard_guids: Vec<ObjectGuid>,
    pub(super) drag_guids: Vec<ObjectGuid>,
    player_guid: Option<ObjectGuid>,
    begin: bool,
    summon_horse: bool,
    shoo_horse: bool,
    begin_quest: bool,
    need_check: bool,
    guard_need: [bool; 6],
    // F6 (JEF-290 S19e appendix): `pub(super)` for the corpse-update
    // loopback test (finale arming).
    pub(super) phase_finale: bool,
    the_end: bool,
    combat_just_ended: bool,
    greet_player: bool,
    quest_accepted: bool,
    rowe_knows: bool,
    // F6 (JEF-290 S19e appendix): `pub(super)` for the corpse-update
    // loopback test (finale arming).
    pub(super) final_timer_ms: u32,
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
            // Leaves `FinalTimer` uninitialized until `EndScene`;
            // 0 = never armed.
            final_timer_ms: 0,
            guard_timer_ms: [0; 6],
            despawn_timer_ms: 300_000,
            squire_rowe_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `RoweAi` state (header member order).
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

// ---- `npc_bartleby` ----
// `FACTION_ENEMY`: is only read by `SetFactionTemplateId` and the
// `QuestAccept` handler (other kind); dropped here. The seam the note
// used to miss exists: `Map::set_faction_template_id` (state.rs:204)
// (S19e disposition ii).
// `QUEST_BEAT`: is only read by the `QuestAccept` handler (other
// kind); dropped here.
/// `QUEST_BEAT` (`stormwind_city.cpp`).
const BART_QUEST_BEAT: u32 = 1640;

// ---- `npc_dashel_stonefist` ----
// `SAY_PROGRESS_1`: is only read by the `QuestAccept` handler (other
// kind); dropped here.
const DASH_SAY_PROGRESS_2: i32 = 1712;
const DASH_SAY_PROGRESS_3: i32 = 1713;
const DASH_SAY_PROGRESS_4: i32 = 1716;
const DASH_SAY_PROGRESS_5: i32 = 1715;
// `NPC_OLD_TOWN_THUG`: + `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`: are
// only read by the thug summons in the `QuestAccept` handler (other kind);
// dropped here.
// `QUEST_MISSING_DIPLO_PT8`: is only read by quest-credit calls;
// dropped here. The seam the note used to miss exists:
// `Map::area_explored_or_event_happens` (xp.rs:830) (S19e
// disposition ii).
/// `QUEST_MISSING_DIPLO_PT8` (`stormwind_city.cpp`).
const DASH_QUEST_MISSING_DIPLO_PT8: u32 = 1447;
// `FACTION_NEUTRAL`: / `FACTION_IRONFORGE`: /
// `FACTION_FRIENDLY_TO_ALL`: are only read by `SetFactionTemplateId`
// and the `QuestAccept` handler (other kind); dropped here. The seam
// the note used to miss exists: `Map::set_faction_template_id`
// (state.rs:204) (S19e disposition ii).
// `MDQP_*` phase ids (values kept: SAY3 = 4, no phase 3).
const DASH_MDQP_NONE: u32 = 0;
const DASH_MDQP_SAY1: u32 = 1;
const DASH_MDQP_SAY2: u32 = 2;
const DASH_MDQP_SAY3: u32 = 4;
const DASH_MDQP_THUG_WALK_AWAY_1: u32 = 5;
const DASH_MDQP_THUG_WALK_AWAY_2: u32 = 6;
const DASH_MDQP_QUEST_COMPLETE: u32 = 7;
// `UNIT_NPC_FLAG_QUESTGIVER` ; read-modify-write through
// `UNIT_NPC_FLAGS`.
const DASH_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
// (`UNIT_FLAG_IMMUNE_TO_NPC` 0x200: only the `QuestAccept` thug setup reads
// it; dropped here.)
/// Thug reset positions (`aThugResetPosition`).
const DASH_THUG_RESET_POS: [(f32, f32, f32); 2] = [
    (-8_669.339, 448.363, 99.74001),
    (-8_686.397, 447.5957, 99.99441),
];

/// `BartlebyAi` state.
pub(crate) struct BartlebyAi {
    // Ctor snapshots `GetFactionTemplateId`; 0 = unset (the
    // integrator seeds it from the creature template at bind).
    normal_faction: u32,
}

impl BartlebyAi {
    pub(super) fn new() -> Self {
        Self { normal_faction: 0 }
    }
}

/// `DashelAi` state (member order).
pub(crate) struct DashelAi {
    // F6 (JEF-290 S19e appendix): `pub(super)` for the summoned-died
    // loopback test (slot stage).
    pub(super) thugs: Vec<ObjectGuid>,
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
            // Ctor sets `m_questFightStarted = false` before `Reset`.
            quest_fight_started: false,
        }
    }
}

// ---- `npc_malfurion_stormrage` ----
const MALF_EMOTE_MALFURION1: i32 = 11_191;
const MALF_SAY_MALFURION1: i32 = 11_193;
const MALF_SAY_MALFURION2: i32 = 11_194;
const MALF_SAY_MALFURION3: i32 = 11_195;
const MALF_SAY_MALFURION4: i32 = 11_196;
const MALF_MAX_TEMPLE_SPEECHES: u32 = 7;
const MALF_SPELL_RESURRECT_VISUAL: u32 = 20_761;
// `VISIBILITY_OFF` 0 / `VISIBILITY_ON` 1 :
// `UnitVisibility` (`mangos_entities::unit`) owns the values now.
// `UNIT_NPC_FLAG_QUESTGIVER` / `UNIT_NPC_FLAG_GOSSIP` ;
// read-modify-write through `UNIT_NPC_FLAGS`.
const MALF_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02;
const MALF_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
// emotes used by the temple speech.
const MALF_EMOTE_ONESHOT_ROAR: u32 = 15;
const MALF_EMOTE_ONESHOT_BOW: u32 = 2;

/// `MalfurionAi` state (member order).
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
            // Ctor snapshots `GetMap->IsDungeon`; false until the
            // integrator seeds it at spawn (see `malfurion_reset`).
            in_dungeon: false,
        }
    }
}

// ---- `boss_archaedas` ----
const ARCH_SAY_AGGRO: i32 = 3400;
const ARCH_SAY_SUMMON: i32 = 6536;
const ARCH_SAY_SUMMON_2: i32 = 6537;
const ARCH_SAY_SLAY: i32 = 6215;
const ARCH_SPELL_GROUND_TREMOR: u32 = 6524;
const ARCH_SPELL_STONE_DWARF_AWAKEN: u32 = 10_254;
const ARCH_SPELL_AWAKEN_EARTHEN_GUARDIAN: u32 = 10_252;
const ARCH_SPELL_AWAKEN_VAULT_WARDER: u32 = 10_258;
// `SetFactionTemporary(415, ...)` (/200) const dropped with the
// minion-join arming site; the seam exists
// (`Map::set_faction_temporary`, state.rs:225) (S19e disposition ii).
// `UNIT_FLAG_IMMUNE_TO_PLAYER` / `UNIT_FLAG_IMMUNE_TO_NPC` /
// `UNIT_FLAG_NOT_SELECTABLE` ; read-modify-write
// through `UNIT_FIELD_FLAGS`. (`ULD_UNIT_FLAG_FROZEN` already covers the
// combined mask; the single bits are re-declared for the flag-clear
// sites, which must not clear the combined alias.)
const ARCH_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const ARCH_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
const ARCH_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;

/// `ArchaedasAi` state (member order).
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
    // Seeded from the spawn-home coord in `archaedas_reset`
    // (S19e disposition i); the oracle only ever uses `spawnX`/`spawnY`
    // (2D `UnitIsOutside`, boss_archaedas.cpp:84).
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
            // Ctor sets `bJustCreated = true` after `Reset`.
            just_created: true,
            // Ctor snapshots the respawn coords; 0.0 until the
            // integrator seeds them at spawn (see `archaedas_reset`).
            spawn_x: 0.0,
            spawn_y: 0.0,
            spawn_z: 0.0,
        }
    }
}

// ---- `mob_archaedas_minions` ----
const ARCHMIN_SPELL_RECONSTRUCT: u32 = 10_260;
const ARCHMIN_SPELL_TRAMPLE: u32 = 5568;

/// `ArchaedasMinionAi` state (member order).
/// `uiArcing_Timer` (/273) is never read by the `update_ai`;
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

// ---- `boss_ironaya` ----
const IRON_SAY_AGGRO: i32 = 3261;
const IRON_SPELL_ARCINGSMASH: u32 = 8374;
const IRON_SPELL_KNOCKAWAY: u32 = 10_101;
const IRON_SPELL_WSTOMP: u32 = 11_876;
// `UNIT_FLAG_IMMUNE_TO_PLAYER` / `UNIT_FLAG_IMMUNE_TO_NPC`
// ; read-modify-write through `UNIT_FIELD_FLAGS`.
const IRON_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const IRON_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;

/// `IronayaAi` state (member order).
pub(crate) struct IronayaAi {
    // Recorded deviation (S19e, boss_archaedas.cpp:262-274): the oracle
    // never initializes `Arcing_Timer` (UB), so the port pins it to 0
    // and casts on the first update tick — the only deterministic
    // reading of the uninitialized default.
    arcing_timer_ms: u32,
    casted_wstomp: bool,
    casted_knockaway: bool,
    moved: bool,
}

impl IronayaAi {
    pub(super) fn new() -> Self {
        Self {
            // Recorded deviation (S19e, boss_archaedas.cpp:262-274):
            // uninitialized in the oracle (UB); 0 casts on the first
            // update tick — deterministic only.
            arcing_timer_ms: 0,
            casted_wstomp: false,
            casted_knockaway: false,
            moved: false,
        }
    }
}

// ---- `mob_stone_keeper` ----
const KEEPER_SPELL_TRAMPLE: u32 = 5568;

/// `StoneKeeperAi` state.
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

// ---- `mob_jadespine_basilisk` ----
const JADE_SPELL_CRYSTALLINE_SLUMBER: u32 = 3636;

/// `JadespineAi` state.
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

// ---- `mob_annora` (script `mob_annora`) ----
const ANNO_NPC_SCORPION: u32 = 7078;
const ANNO_MOVE_X: f32 = -164.3657;
const ANNO_MOVE_Y: f32 = 210.7687;
const ANNO_MOVE_Z: f32 = -49.572;
// `UNIT_FLAG_IMMUNE_TO_PLAYER` / `UNIT_FLAG_IMMUNE_TO_NPC`
// ; read-modify-write through `UNIT_FIELD_FLAGS`.
const ANNO_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const ANNO_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
// `VISIBILITY_OFF` 0 / `VISIBILITY_ON` 1 :
// `UnitVisibility` (`mangos_entities::unit`) owns the values now.

/// `AnnoraAi` state (member order).
pub(crate) struct AnnoraAi {
    scorpion_count: u32,
    spawned: bool,
}

impl AnnoraAi {
    pub(super) fn new() -> Self {
        Self {
            // Ctor zeroes `m_uiNbScorpion` / `isSpawned` before
            // `Reset` (which is empty); counts refresh in `update`.
            scorpion_count: 0,
            spawned: false,
        }
    }
}

// ---- `npc_blastmaster_emi_shortfuse` (S7b escort-content) ----
/// Says (`gnomeregan.cpp:36-64`; `SAY_BLOW_2` reuses 4137).
pub(crate) const BLAST_SAY_START: i32 = 4050;
pub(crate) const BLAST_SAY_INTRO_1: i32 = 4051;
pub(crate) const BLAST_SAY_INTRO_2: i32 = 4052;
pub(crate) const BLAST_SAY_INTRO_3: i32 = 4129;
pub(crate) const BLAST_SAY_INTRO_4: i32 = 4130;
pub(crate) const BLAST_SAY_LOOK_1: i32 = 4131;
pub(crate) const BLAST_SAY_HEAR_1: i32 = 4132;
pub(crate) const BLAST_SAY_AGGRO_1: i32 = 5161;
pub(crate) const BLAST_SAY_CHARGE_1: i32 = 4133;
pub(crate) const BLAST_SAY_CHARGE_2: i32 = 4134;
pub(crate) const BLAST_SAY_BLOW_1_10: i32 = 4135;
pub(crate) const BLAST_SAY_BLOW_1_5: i32 = 4136;
pub(crate) const BLAST_SAY_BLOW_1: i32 = 4137;
/// `SAY_BLOW_2` reuses 4137 (`:59`).
pub(crate) const BLAST_SAY_BLOW_2: i32 = 4137;
pub(crate) const BLAST_SAY_FINISH_1: i32 = 4206;
pub(crate) const BLAST_SAY_LOOK_2: i32 = 4207;
pub(crate) const BLAST_SAY_HEAR_2: i32 = 4208;
pub(crate) const BLAST_SAY_CHARGE_3: i32 = 4209;
pub(crate) const BLAST_SAY_CHARGE_4: i32 = 4325;
pub(crate) const BLAST_SAY_BLOW_2_10: i32 = 4326;
pub(crate) const BLAST_SAY_BLOW_2_5: i32 = 4327;
pub(crate) const BLAST_SAY_BLOW_SOON: i32 = 4329;
pub(crate) const BLAST_SAY_FINISH_2: i32 = 4446;
pub(crate) const BLAST_SAY_AGGRO_2: i32 = 5164;
pub(crate) const BLAST_SAY_GRUBBIS_SPAWN: i32 = 4328;
/// Spells (`:68-70`).
pub(crate) const BLAST_SPELL_EXPLOSION_NORTH: u32 = 12_158;
pub(crate) const BLAST_SPELL_EXPLOSION_SOUTH: u32 = 12_159;
pub(crate) const BLAST_SPELL_FIREWORKS_RED: u32 = 11_542;
/// Summon entries (`:76-79`).
pub(crate) const BLAST_NPC_GRUBBIS: u32 = 7_361;
pub(crate) const BLAST_NPC_CHOMPER: u32 = 6_215;
pub(crate) const BLAST_NPC_CAVERNDEEP_BURROWER: u32 = 6_206;
pub(crate) const BLAST_NPC_CAVERNDEEP_AMBUSHER: u32 = 6_207;
/// `TEMPSUMMON_DEAD_DESPAWN` (oracle `DoSummonPack`).
pub(crate) const BLAST_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
/// Phases that prepare an explosive charge (`IsPreparingExplosiveCharge`,
/// `:207`): MLOS/attack stay suppressed on these.
pub(crate) const BLAST_PREPARING_PHASES: [u8; 4] = [11, 13, 26, 28];
/// `asSummonInfo` (`:88-126`): pack index, entry, x, y, z, o.
/// Entries stay sorted by pack (the oracle breaks past `uiIndex`).
pub(crate) const BLAST_SUMMON_INFO: [(u8, u32, f32, f32, f32, f32); 33] = [
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -566.8114,
        -111.7036,
        -151.1891,
        5.986_479,
    ),
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -568.5875,
        -113.7559,
        -151.1869,
        0.069_813_17,
    ),
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -570.2333,
        -116.8126,
        -151.2272,
        0.296_706,
    ),
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -550.6331,
        -108.7592,
        -153.965,
        0.890_117_9,
    ),
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -558.9717,
        -115.0669,
        -151.8799,
        // Oracle orientation `0.5235988` (= pi/6 to f32).
        core::f32::consts::FRAC_PI_6,
    ),
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -556.6719,
        -112.0526,
        -152.8255,
        0.488_692_2,
    ),
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -552.6419,
        -113.4385,
        -153.0727,
        0.802_851_4,
    ),
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -549.1248,
        -112.1469,
        -153.7987,
        0.750_491_6,
    ),
    (
        1,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -546.7435,
        -112.3051,
        -154.2225,
        0.925_024_5,
    ),
    (
        2,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -571.4071,
        -108.7721,
        -150.6547,
        5.480_334,
    ),
    (
        2,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -573.797,
        -106.5265,
        -150.4106,
        5.550_147,
    ),
    (
        2,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -576.3784,
        -108.0483,
        -150.4227,
        5.585_053,
    ),
    (
        2,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -576.697,
        -111.7413,
        -150.6484,
        5.759_586,
    ),
    (
        3,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -571.3161,
        -114.4412,
        -151.0931,
        6.021_386,
    ),
    (
        3,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -570.3127,
        -111.7964,
        -151.04,
        2.042_035,
    ),
    (
        4,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -474.5954,
        -104.074,
        -146.0483,
        2.338_741,
    ),
    (
        4,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -477.9396,
        -108.6563,
        -145.7394,
        1.553_343,
    ),
    (
        4,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -475.6625,
        -97.12168,
        -146.5959,
        1.291_544,
    ),
    (
        4,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -480.5234,
        -88.40702,
        -146.3772,
        3.001_966,
    ),
    (
        5,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -474.2943,
        -105.2212,
        -145.9749,
        2.251_475,
    ),
    (
        5,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -481.1831,
        -101.4225,
        -146.377,
        2.146_755,
    ),
    (
        5,
        BLAST_NPC_CAVERNDEEP_BURROWER,
        -475.0871,
        -100.016,
        -146.4382,
        2.303_835,
    ),
    (
        5,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -478.8562,
        -106.9321,
        -145.8533,
        1.658_063,
    ),
    (
        6,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -473.8762,
        -107.4022,
        -145.838,
        2.024_582,
    ),
    (
        6,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -490.5134,
        -92.72843,
        -148.0954,
        3.054_326,
    ),
    (
        6,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -491.401,
        -88.25341,
        -148.0358,
        3.560_472,
    ),
    (
        6,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -479.1431,
        -106.227,
        -145.9097,
        1.727_876,
    ),
    (
        6,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -475.3185,
        -101.4804,
        -146.2717,
        2.234_021,
    ),
    (
        6,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -485.1559,
        -89.57419,
        -146.9299,
        3.071_779,
    ),
    (
        6,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -482.2516,
        -96.80614,
        -146.659,
        2.303_835,
    ),
    (
        6,
        BLAST_NPC_CAVERNDEEP_AMBUSHER,
        -477.9874,
        -92.82047,
        -146.6944,
        3.124_139,
    ),
    (
        7,
        BLAST_NPC_GRUBBIS,
        -476.3761,
        -108.1901,
        -145.7763,
        1.919_862,
    ),
    (
        7,
        BLAST_NPC_CHOMPER,
        -473.1326,
        -103.0901,
        -146.1155,
        2.042_035,
    ),
];

/// `npc_blastmaster_emi_shortfuseAI` state (`gnomeregan.cpp:128-146`):
/// phase machine + timer, escort player, aggro-text latch, door latches,
/// summoned guids. The escort state itself lives in `Map::escorts`;
/// the commented `GO_EXPLOSIVE_CHARGE` summon and `MoveInLineOfSight`
/// random-point arm stay dropped (oracle dead/commented code).
pub(crate) struct BlastmasterEmiShortfuseAi {
    pub(super) phase: u8,
    pub(super) phase_timer_ms: u32,
    pub(super) player_guid: ObjectGuid,
    pub(super) did_aggro_text: bool,
    pub(super) southern_opened: bool,
    pub(super) northern_opened: bool,
    pub(super) summoned: Vec<ObjectGuid>,
}

impl BlastmasterEmiShortfuseAi {
    pub(super) fn new() -> Self {
        Self {
            phase: 0,
            phase_timer_ms: 0,
            player_guid: ObjectGuid::EMPTY,
            did_aggro_text: false,
            southern_opened: false,
            northern_opened: false,
            summoned: Vec::new(),
        }
    }

    pub(super) fn preparing_charge(&self) -> bool {
        BLAST_PREPARING_PHASES.contains(&self.phase)
    }
}

// ---------------------------------------------------------------------------
// `Map` hook bodies. Needs `ai.rs`: `NarmFaulk` / `Thermaplugg` /
// `ReginaldWindsor` / `SquireRowe` / `Bartleby` / `DashelStonefist` /
// `Malfurion` / `Archaedas` / `ArchaedasMinion` / `Ironaya` / `StoneKeeper`
// / `JadespineBasilisk` / `Annora` `CreatureScriptAi` variants,
// `for_script` arms, `CreatureAi::<snake>` / `<snake>_mut` accessors
// (mirroring `herod_mut` / `trainee_mut`), and `creature_script_*`
// dispatch arms (S19e disposition ii: all present in content.rs).
// ---------------------------------------------------------------------------

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn narm_faulk_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NarmFaulkAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::NarmFaulk(s)) => Some(s),
            _ => None,
        }
    }

    /// `narm_faulk_reset`.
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

    /// `narm_faulk_move_in_line_of_sight` (: explicit no-op).
    /// Routed via `creature_script_move_in_line_of_sight`.
    #[allow(clippy::unused_self)]
    pub(super) fn narm_faulk_move_in_line_of_sight(&mut self, _guid: ObjectGuid) {}

    /// `narm_faulk_update`.
    pub(super) fn narm_faulk_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // `IsStandingUp`: stand state is anything but dead.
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

    /// `narm_faulk_spell_hit` (; routed via `creature_script_spell_hit`).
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
        // `RemoveAllAuras` is commented out ; omitted.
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

    /// `thermaplugg_reset`.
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

    /// `thermaplugg_aggro`.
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
        // `m_asBombFaces` is instance state (`GnomereganState`);
        // the bomb-face loop in `thermaplugg_update` reads it there.
    }

    /// `thermaplugg_just_died`.
    pub(super) fn thermaplugg_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(GNO_TYPE_THERMAPLUGG, DONE);
        if let Some(s) = self.thermaplugg_state_mut(guid) {
            s.summoned_bombs.clear();
        }
    }

    /// `thermaplugg_killed_unit`.
    pub(super) fn thermaplugg_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        self.do_script_text(THERM_SAY_SLAY, guid, None, -1);
    }

    /// `thermaplugg_just_reached_home` (; routed via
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

    /// `thermaplugg_just_summoned`.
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
        // `UpdateGroundPositionZ(fX, fY, fZ)` : ground the destination.
        let gz = self.ground_z(fx, fy, fz);
        self.creature_move_point(created, 1, Position::new(fx, fy, gz, 0.0), 0, 0.0, 0.0);
    }

    /// `thermaplugg_summoned_movement_inform` (; routed via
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

    /// `thermaplugg_summoned_despawn` (routed via
    /// `creature_script_summoned_creature_despawn`).
    pub(super) fn thermaplugg_summoned_despawn(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        if let Some(s) = self.thermaplugg_state_mut(guid) {
            s.summoned_bombs.retain(|g| *g != summoned);
        }
    }

    /// `thermaplugg_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn thermaplugg_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // OOC work the does BEFORE the `SelectHostileTarget` check
        // landed bombs follow Thermaplugg.
        let landed = self
            .thermaplugg_state_mut(guid)
            .map(|s| s.landed_bombs.clone())
            .unwrap_or_default();
        if !landed.is_empty() {
            for bomb in &landed {
                // `MoveFollow(m_creature, 0.0, 0.0)`.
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
                // `!urand(0, 5)`: say on roll 0.
                if self.rng.urand(0, 5) == 0 {
                    self.do_script_text(THERM_SAY_BOMB, guid, None, -1);
                }
            }
        }
        // Spawn bombs from activated faces . Face state lives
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
            // The per-face bomb timer (`m_uiBombTimer`) mutates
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

    /// `windsor_greeted_player` (`quest_stormwind_rendezvous.cpp:808`):
    /// the gossip item shows only for the accepted player.
    pub(crate) fn windsor_greeted_player(&self, guid: ObjectGuid, player: ObjectGuid) -> bool {
        matches!(
            self.ai
                .get(&guid)
                .and_then(|ai| ai.script.as_ref()),
            Some(CreatureScriptAi::ReginaldWindsor(s))
                if s.player_guid == Some(player) && s.quest_accepted
        )
    }

    /// `windsor_gossip_select` (`quest_stormwind_rendezvous.cpp:818-833`):
    /// begin-quest, yell 8208, npc-flags clear.
    pub(crate) fn windsor_gossip_select(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.windsor_state_mut(guid) {
            s.begin_quest = true;
        }
        self.do_script_text(WINDSOR_SAY_WINDSOR12, guid, None, -1);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 0);
    }

    /// `windsor_quest_accept` (`quest_stormwind_rendezvous.cpp:787-801`):
    /// begin-quest/accepted, player, questgiver-flag clear. The 30-minute
    /// despawn timer has no Map timer (narrowed remainder).
    pub(crate) fn windsor_quest_accept(&mut self, player: ObjectGuid, guid: ObjectGuid) {
        if let Some(s) = self.windsor_state_mut(guid) {
            s.begin_quest = true;
            s.quest_accepted = true;
            s.greet_player = false;
            s.player_guid = Some(player);
        }
        self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            WINDSOR_UNIT_NPC_FLAG_QUESTGIVER,
        );
    }

    /// `windsor_reset` (empty) + `ResetCreature` fold
    /// (`quest_stormwind_rendezvous.cpp:9-49`, S19e, disposition i).
    pub(super) fn windsor_reset(&mut self, guid: ObjectGuid) {
        self.windsor_reset_creature(guid);
    }

    /// `windsor_reset_creature` (`quest_stormwind_rendezvous.cpp:23-49`,
    /// S19e, disposition i).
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
        // S5/D19 recorded deviation (open marker closed):
        // `EnableMoveInLosEvent` (`Creature.h:507`) only flips
        // unit states (`NO_SEARCH_FOR_OTHERS` /
        // `NO_BROADCAST_TO_OTHERS` clear, `AI_USES_MOVE_IN_LOS`
        // set; `UnitDefines.h:430-432`) — not a motion-master
        // arm. Rust models none of those states and arms MLOS
        // statically per script type; `ReginaldWindsor` is in
        // `creature_script_has_move_in_line_of_sight`, so the
        // drive already delivers it (`quest_stormwind_`
        // `rendezvous.cpp:52` arm). S7 owns any drive change.
    }

    /// `windsor_poke_rowe`.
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

    /// Test shim: run the same `windsor_complete_quest` the tick-77
    /// case calls.
    #[cfg(test)]
    pub(crate) fn windsor_debug_complete_quest(&mut self, guid: ObjectGuid) {
        self.windsor_complete_quest(guid);
    }

    /// Test shim: reads the walk-speed ETA helper directly.
    #[cfg(test)]
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn windsor_debug_walk_eta(
        &self,
        guid: ObjectGuid,
        dest: (f32, f32, f32, f32),
    ) -> u32 {
        self.windsor_walk_eta_ms(guid, dest)
    }

    /// `windsor_complete_quest` (`quest_stormwind_rendezvous.cpp:77-95`,
    /// S19e, disposition i): credit 6403 to every group member (or the
    /// solo player) whose status is `QUEST_STATUS_INCOMPLETE`, via the
    /// status-guarded `area_explored_or_event_happens` seam (xp.rs).
    fn windsor_complete_quest(&mut self, guid: ObjectGuid) {
        const QUEST_THE_GREAT_MASQUERADE: u32 = 6403;
        let Some(player) = self.windsor_state_mut(guid).and_then(|s| s.player_guid) else {
            return;
        };
        for member in self.escort_group_members(player) {
            if self
                .players
                .get(&member)
                .is_some_and(|e| e.player.quest_status(QUEST_THE_GREAT_MASQUERADE) == 3)
            {
                self.area_explored_or_event_happens(member, QUEST_THE_GREAT_MASQUERADE);
            }
        }
    }

    /// `windsor_end_scene`.
    fn windsor_end_scene(&mut self, guid: ObjectGuid) {
        // `SetStandState(STAND)` + home `MovePoint(0, MOVE_NONE, o)` per
        // found royal ; Onyxia aura/cast below as before.
        // The walk-speed ETA (`GetSpeed(MOVE_WALK)`) now resolves via
        // `windsor_walk_eta_ms`; `phase_finale` still latches.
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

    /// `windsor_just_died`.
    pub(super) fn windsor_just_died(&mut self, guid: ObjectGuid) {
        self.windsor_poke_rowe(guid);
        // Delayed `DespawnOrUnsummon(7 * MINUTE)` : the corpse
        // persists for `windsor_update_corpse`. The kill path already
        // staged a plain respawn; it yields to the delayed flow (
        // re-times the corpse, recorded deviation: return lands at
        // 7min + delay, not delay).
        let delay = self.creature_respawn_delay(guid);
        self.respawns_due.remove(&guid);
        self.despawn_creature_after(guid, 7 * 60 * 1_000, delay);
    }

    /// `windsor_move_in_line_of_sight` (; routed via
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
        // `set_facing_to_object(m_creature)` on the guard.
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

    /// `windsor_spell_hit` (; routed via
    /// `creature_script_spell_hit`).
    #[allow(clippy::unused_self)]
    pub(super) fn windsor_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == WINDSOR_SPELL_WINDSOR_DEATH {
            // `SetFeignDeath(true)` (`quest_stormwind_rendezvous.cpp:230`;
            // body `Unit.cpp:9284-9313`, S19e, disposition i): unit
            // state + dead dynflag + stop + combat stop.
            if let Some(u) = self.unit_base_mut(guid) {
                u.add_unit_state(mangos_entities::unit::UNIT_STATE_FEIGN_DEATH);
            }
            let flags = self.object_get_field(guid, offsets::UNIT_DYNAMIC_FLAGS);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_DYNAMIC_FLAGS),
                flags | NARM_UNIT_DYNFLAG_DEAD,
            );
            self.stop_moving(guid);
            self.combat_stop(guid, false);
        }
    }

    /// `windsor_guard` (header).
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

    /// `windsor_update` (pre-tick part).
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn windsor_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Idle/afk despawn.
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
        // Guard kneel timers.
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
                // `set_facing_to(WindsorEventMove[i+7].o)`.
                self.set_orientation(guard, WINDSOR_EVENT_MOVE[i + 7].3);
                self.unit_set_byte(guard, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.guard_need[i] = false;
                }
            }
        }
        // `Begin` walk-out.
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
        // Dismount.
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
                // Horse dismiss : dismount first.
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
                    // `set_facing_to_object(pMercutio)`.
                    self.set_facing_to_object(guid, mercutio);
                }
            }
        }
        // Shoo the horse.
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
        // Pre-quest greet ; the escort part needs `BeginQuest`.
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
                        // `set_facing_to_object(pPlayer)`.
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

    /// `windsor_update_tick` escort-tick machine, cases
    /// . Walk-speed ETAs use `move_speed_of(MOVE_WALK)` (S19e,
    /// disposition i).
    #[allow(clippy::cast_precision_loss)]
    fn windsor_walk_eta_ms(&self, guid: ObjectGuid, dest: (f32, f32, f32, f32)) -> u32 {
        let distance = self.unit_position(guid).map_or(0.0, |p| {
            let dx = p.x - dest.0;
            let dy = p.y - dest.1;
            (dx * dx + dy * dy).sqrt()
        });
        let speed = self.move_speed_of(guid, mangos_entities::unit::MOVE_WALK);
        (1000.0 + distance / (speed * 0.001)) as u32
    }

    #[allow(clippy::too_many_lines)] // long update body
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
        // `float X/Y` scratch is per-case below.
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
                // `set_facing_to(0.659f)`.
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
                    // Invisible Katrana (`SetDisplayId(11686)`,
                    //).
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
                    // `unmount` on the general.
                    self.unit_unmount(general);
                }
                let w = WINDSOR_WAYPOINTS[1];
                self.creature_move_point(guid, 0, Position::new(w.0, w.1, w.2, 0.0), 0, 0.0, 0.0);
                // `Timer = 1000 + dist / (GetSpeed(MOVE_WALK) * 0.001)`
                // (`quest_stormwind_rendezvous.cpp:383`, S19e).
                let eta = self.windsor_walk_eta_ms(guid, w);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = eta;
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
                    // `set_facing_to_object(pGuard[0])`.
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
                    // `set_facing_to_object(pGuard[3])`.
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
                    // `set_facing_to_object(m_creature)`.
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
                    // `Timer = 1000 + dist / (GetSpeed(MOVE_WALK) * 0.001)`
                    // (`quest_stormwind_rendezvous.cpp:481`, S19e).
                    let eta = self.windsor_walk_eta_ms(guid, w);
                    if let Some(s) = self.windsor_state_mut(guid) {
                        s.timer_ms = eta;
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
                    // `set_facing_to(WindsorEventMove[13].o)`
                    // and `SetFacingToObject(General)` on Windsor.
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
                    // `set_facing_to_object(pGuard)`.
                    self.set_facing_to_object(guid, guard);
                }
                self.do_script_text(WINDSOR_SAY_WINDSOR10, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 5000;
                }
            }
            // No cases 25-27 (waypoint movement only, below).
            28 => {
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.need_check = true;
                }
            }
            29 => {
                if let Some(general) =
                    self.nearest_creature_with_entry(guid, WINDSOR_NPC_MARCUS_JONATHAN, 150.0)
                {
                    // `ForcedDespawn` + `Respawn`: reset
                    // in place now.
                    self.despawn_creature_now(general, u32::MAX);
                    self.respawn_creature(general);
                }
            }
            _ => {}
        }
        self.windsor_update_tick_tail(guid, tick, event_guard_id);
    }

    /// `windsor_update_tick_tail` escort-tick machine, cases 43-78
    /// plus the post-switch escort movement.
    #[allow(clippy::too_many_lines)] // long update body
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
            // No cases 44-49 (waypoint movement only, below).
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
                    // `set_facing_to_object(Onyxia)`.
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
                    // Morph :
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
                    // `Timer = 1000 + dist / (GetSpeed(MOVE_WALK) * 0.001)`
                    // (`quest_stormwind_rendezvous.cpp:606`, S19e).
                    let eta = self.windsor_walk_eta_ms(guid, w);
                    if let Some(s) = self.windsor_state_mut(guid) {
                        s.timer_ms = eta;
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
                    // NPC_STORMWIND_ROYAL_GUARD, 25.0f)`.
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
                        // Guard morph :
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
                    // `Var` unused after the loop.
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
                        // `Bolvar->SetFactionTemporary(FACTION_BOLVAR_COMBAT,
                        // TEMPFACTION_RESTORE_COMBAT_STOP)`
                        // (`quest_stormwind_rendezvous.cpp:658`): the
                        // faction lands on Bolvar, not the dragons, via
                        // the S6 temporary-faction stage.
                        self.set_faction_temporary(
                            bolvar,
                            WINDSOR_FACTION_BOLVAR_COMBAT,
                            crate::state::TEMPFACTION_RESTORE_COMBAT_STOP,
                        );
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
                            // `set_target_guid(Bolvar)`.
                            self.bot_set_target(drag, bolvar);
                            // `add_threat` + mutual `SetInCombatWith`
                            //.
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
                    // `ForcedDespawn` + `SetRespawnDelay/Time(30 * MINUTE)`: out now, back in 30min.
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
            // Case 74 falls through into 75 (no `break`).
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
                    // `ForcedDespawn` + `SetRespawnDelay/Time(30 * MINUTE)`: same shape as case 73.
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
                // `CompleteQuest()` + say (`quest_stormwind_rendezvous.cpp:722`,
                // S19e, disposition i).
                self.windsor_complete_quest(guid);
                self.do_script_text(WINDSOR_SAY_WINDSOR21, guid, None, -1);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.timer_ms = 8000;
                }
            }
            78 => {
                self.do_script_text(WINDSOR_SAY_WINDSOR22, guid, None, -1);
                // `CastSpell(m_creature, 5, true)` death visual.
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
        // Escort-guard movement.
        if let Some(id) = event_guard_id {
            if let Some(guard) = self.windsor_guard(guid, id as usize) {
                let w = WINDSOR_EVENT_MOVE[(id + 7) as usize];
                self.creature_move_point(guard, 0, Position::new(w.0, w.1, w.2, 0.0), 0, 0.0, 0.0);
                // `GuardTimer = 1000 + dist / (GetSpeed(MOVE_WALK) * 0.001)`
                // (`quest_stormwind_rendezvous.cpp:742`, S19e).
                let eta = self.windsor_walk_eta_ms(guard, w);
                if let Some(s) = self.windsor_state_mut(guid) {
                    s.guard_timer_ms[id as usize] = eta;
                    s.guard_need[id as usize] = true;
                }
            }
            if let Some(s) = self.windsor_state_mut(guid) {
                s.timer_ms = 1000;
            }
        }
        // Waypoint legs . Orientation legs reuse the table `o`.
        if tick > 26 && tick < 44 {
            let w = WINDSOR_WAYPOINTS[(tick - 25) as usize];
            self.creature_move_point(guid, 0, Position::new(w.0, w.1, w.2, w.3), 0, 0.0, 0.0);
            // `Timer = 1000 + dist / (GetSpeed(MOVE_WALK) * 0.001)`
            // (`quest_stormwind_rendezvous.cpp:752`, S19e).
            let eta = self.windsor_walk_eta_ms(guid, w);
            if let Some(s) = self.windsor_state_mut(guid) {
                s.timer_ms = eta;
            }
        } else if tick > 44 && tick < 50 {
            let w = WINDSOR_WAYPOINTS[(tick - 26) as usize];
            self.creature_move_point(guid, 0, Position::new(w.0, w.1, w.2, w.3), 0, 0.0, 0.0);
            // `Timer = 1000 + dist / (GetSpeed(MOVE_WALK) * 0.001)`
            // (`quest_stormwind_rendezvous.cpp:760`, S19e).
            let eta = self.windsor_walk_eta_ms(guid, w);
            if let Some(s) = self.windsor_state_mut(guid) {
                s.timer_ms = eta;
            }
        } else if self.windsor_state_mut(guid).is_some_and(|s| s.phase_finale) {
            // Post-combat Bolvar walk-off.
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
                    // `Bolvar->ClearTemporaryFaction`
                    // (`quest_stormwind_rendezvous.cpp:772`) via the
                    // S6 helper (restores the template faction).
                    self.clear_temporary_faction(bolvar);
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

    /// `rowe_windsor_up` (`quest_stormwind_rendezvous.cpp:946`):
    /// `m_bWindsorUp` proxy for the hello branch.
    pub(crate) fn rowe_windsor_up(&self, guid: ObjectGuid) -> bool {
        self.ai
            .get(&guid)
            .and_then(|ai| ai.script.as_ref())
            .is_some_and(|s| matches!(s, CreatureScriptAi::SquireRowe(r) if r.windsor_up))
    }

    /// `rowe_gossip_select` (`quest_stormwind_rendezvous.cpp:962-983`):
    /// event-processed + player, walk off, gossip-flag clear.
    /// `UNIT_NPC_FLAG_GOSSIP` (`UnitDefines.h`).
    pub(crate) fn rowe_gossip_select(&mut self, player: ObjectGuid, guid: ObjectGuid) {
        const UNIT_NPC_FLAG_GOSSIP: u32 = 0x0000_0001;
        if let Some(s) = self.rowe_state_mut(guid) {
            s.event_processed = true;
            s.player_guid = player;
        }
        self.set_walk(guid, false);
        self.object_remove_flag(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            UNIT_NPC_FLAG_GOSSIP,
        );
    }

    /// `rowe_reset` (header: `reset` is empty).
    #[allow(clippy::unused_self)]
    pub(super) fn rowe_reset(&mut self, _guid: ObjectGuid) {}

    /// `rowe_reset_creature` (S19e, disposition ii): wired — `PokeRowe`
    /// calls it (`quest_stormwind_rendezvous.cpp:65-72`;
    /// `windsor_poke_rowe`, `cai_ek_instances.rs` the kindred caller).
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

    /// `rowe_movement_inform`.
    pub(super) fn rowe_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Gates on `POINT_MOTION_TYPE`; the dispatcher only fires for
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
                // `SAY_SIGNAL_SENT`: is only read here; no gossip-id
                // const emitted for the other gossip menu ids (9063-9066,
                // other kinds) — inline like the guard-text ids.
                self.do_script_text(14_389, guid, None, -1);
                if let Some(s) = self.rowe_state_mut(guid) {
                    s.event_processed = false;
                }
            }
            _ => {}
        }
    }

    /// `rowe_update`.
    #[allow(clippy::too_many_lines)] // long update body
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
                    // `SummonGameObject(GO_FLARE_OF_JUSTICE 181987, ...)`: the `10 * IN_MILLISECONDS` reads as
                    // 10_000 seconds (respawn-time units), kept exact.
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
                        // Wires the fresh Windsor AI directly
                        // ; state may not be bound yet in Rust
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
                        // `mount(MOUNT_WINDSOR)`.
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
                    // 0, o)` : walk the spawn point, facing home.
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
        // `else` base update: generic combat arm.
        let _ = self.script_combat_drive(guid, true);
    }

    fn bartleby_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BartlebyAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Bartleby(s)) => Some(s),
            _ => None,
        }
    }

    /// `bartleby_reset`.
    pub(super) fn bartleby_reset(&mut self, guid: ObjectGuid) {
        // `if (GetFactionTemplateId() != m_uiNormalFaction)
        // SetFactionTemplateId(m_uiNormalFaction)`
        // (`stormwind_city.cpp:54-55`) via the S6 faction write.
        let normal = self
            .bartleby_state_mut(guid)
            .map_or(0, |s| s.normal_faction);
        if normal != 0 && self.unit_faction_template_id(guid) != normal {
            self.set_faction_template_id(guid, normal);
        }
    }

    /// `bartleby_attacked_by` (; routed via
    /// `creature_script_attacked_by`).
    pub(super) fn bartleby_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // Friendly gate (`stormwind_city.cpp:60`): friendlies never
        // start the fight.
        if attacker.is_empty() || self.unit_friendly_to(guid, attacker) {
            return;
        }
        self.attack_start(guid, attacker);
    }

    /// `bartleby_damage_taken` (; routed via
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
        // `AreaExploredOrEventHappens(QUEST_BEAT)` on a player
        // attacker (`stormwind_city.cpp`) via the quest-credit half
        // the S6 family reuses (`xp.rs`).
        if attacker.is_player() {
            self.area_explored_or_event_happens(attacker, BART_QUEST_BEAT);
        }
        self.enter_evade_mode(guid);
    }

    /// F6 (JEF-290 S19e appendix): `pub(super)` for the summoned-died
    /// loopback test (thug-slot read).
    pub(super) fn dashel_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DashelAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::DashelStonefist(s)) => Some(s),
            _ => None,
        }
    }

    /// `dashel_reset`.
    pub(super) fn dashel_reset(&mut self, guid: ObjectGuid) {
        // `Reset` during the quest fight = quest failed.
        let failed = self
            .dashel_state_mut(guid)
            .is_some_and(|s| s.quest_fight_started);
        if failed {
            // `GroupEventFailHappens` on the stored player
            // (`stormwind_city.cpp`) via the quest-credit half the S6
            // family reuses (`xp.rs`).
            let player = self
                .dashel_state_mut(guid)
                .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
            if !player.is_empty() {
                self.group_event_fail_happens(player, DASH_QUEST_MISSING_DIPLO_PT8);
            }
            let thugs = self
                .dashel_state_mut(guid)
                .map(|s| s.thugs.clone())
                .unwrap_or_default();
            for thug in thugs {
                if self.creatures.contains_key(&thug) {
                    // `TemporarySummon::UnSummon`.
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
        // `set_faction_template_id(FACTION_IRONFORGE 122)`.
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 122);
    }

    /// `dashel_attacked_by` (; routed via
    /// `creature_script_attacked_by`).
    pub(super) fn dashel_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // Friendly gate (`stormwind_city.cpp:166`): friendlies never
        // start the fight.
        if attacker.is_empty() || self.unit_friendly_to(guid, attacker) {
            return;
        }
        self.attack_start(guid, attacker);
    }

    /// `dashel_damage_taken` (; routed via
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
        // `uiDamage > GetHealth || GetHealthPercent < 20.0f`.
        let health = self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH);
        if *damage <= health && self.creature_health_percent(guid) >= 20.0 {
            return;
        }
        *damage = 0;
        self.do_script_text(DASH_SAY_PROGRESS_2, guid, None, -1);
        // `RemoveAllAuras` + `SetFactionTemplateId(35)`
        // + `DeleteThreatList` + `CombatStop` +
        // `MoveTargetedHome`.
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
            // Per-thug `RemoveAllAuras` + `DeleteThreatList` +
            // `CombatStop` + `SetFactionTemplateId(35)`
            // + `MoveTargetedHome`.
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

    /// `dashel_reset_thug`.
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
        // `move_point(0, reset, MOVE_WALK_MODE)` : point id 0
        // with walk speed; `set_walk` selects the walk generator speed.
        self.set_walk(target, true);
        self.creature_move_point(target, 0, Position::new(p.0, p.1, p.2, 0.0), 0, 0.0, 0.0);
        // `despawn_or_unsummon(3000)` : despawn after 3s; the
        // delay arm is unmodeled, despawn is immediate here.
        self.despawn_creature_now(target, 0);
    }

    /// `dashel_start_quest_fight` (`stormwind_city.cpp:155,457`, S19e,
    /// disposition i): called from `dashel_quest_accept` below.
    fn dashel_start_quest_fight(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.dashel_state_mut(guid) {
            s.quest_fight_started = true;
        }
    }

    /// `dashel_quest_accept` (`stormwind_city.cpp:419-460`): stores the
    /// player, arms the quest fight, summons both Old Town thugs at their
    /// scripted posts, and sends thugs + Dashel at the player. The
    /// accept-false arm (missing thug 1) has no host veto (see note at
    /// the gossip site).
    pub(crate) fn dashel_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid) {
        const NPC_OLD_TOWN_THUG: u32 = 4969;
        const THUG_POSTS: [(f32, f32, f32, f32); 2] = [
            (-8_676.075, 443.744_02, 99.632_21, 3.981_758),
            (-8_685.417, 443.130_83, 99.526_92, 5.759_635),
        ];
        // `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (oracle summon kind).
        const TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        let mut thugs = [ObjectGuid::EMPTY; 2];
        for (i, post) in THUG_POSTS.iter().enumerate() {
            let Some(thug) = self.summon_creature(
                NPC_OLD_TOWN_THUG,
                Position::new(post.0, post.1, post.2, post.3),
                npc,
                TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                30_000,
            ) else {
                continue;
            };
            self.attack_start(thug, player);
            self.object_remove_flag(
                thug,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            thugs[i] = thug;
        }
        self.attack_start(npc, player);
        if let Some(s) = self.dashel_state_mut(npc) {
            s.player_guid = player;
            s.thugs = thugs.to_vec();
        }
        self.dashel_start_quest_fight(npc);
    }

    /// `dashel_update`. The `default`
    /// arm calls base `update_ai`; implemented as the shared combat
    /// drive.
    #[allow(clippy::too_many_lines)] // long update body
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
                    // Recheck liveness (gm kills etc.).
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
                    // `GroupEventHappens` on the stored player
                    // (`stormwind_city.cpp`) via the quest-credit half
                    // the S6 family reuses (`xp.rs`).
                    let player = self
                        .dashel_state_mut(guid)
                        .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
                    if !player.is_empty()
                        && let Some(pos) = self.unit_position(guid)
                    {
                        self.group_event_happens(player, DASH_QUEST_MISSING_DIPLO_PT8, pos);
                    }
                    self.dashel_reset(guid);
                }
            }
            _ => {
                // `MDQP_NONE`: `update_ai(uiDiff)`.
                let _ = self.script_combat_drive(guid, true);
            }
        }
    }

    /// `dashel_just_reached_home` (; routed via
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

    /// `dashel_just_died`.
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
                // `TemporarySummon::UnSummon`.
                self.despawn_creature_now(thug, 0);
            }
        }
        if let Some(s) = self.dashel_state_mut(guid) {
            s.thugs.fill(ObjectGuid::EMPTY);
        }
    }

    /// `dashel_summoned_just_died` (`stormwind_city.cpp`, S19e,
    /// disposition iv).
    // F6 (JEF-290 S19e appendix): wired via the `DashelStonefist` arm of
    // `creature_script_summoned_creature_just_died` (content.rs).
    pub(super) fn dashel_summoned_just_died(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if let Some(s) = self.dashel_state_mut(guid) {
            for t in &mut s.thugs {
                if *t == victim {
                    *t = ObjectGuid::EMPTY;
                }
            }
        }
    }

    /// `dashel_summoned_despawn` (routed via
    /// `creature_script_summoned_creature_despawn`).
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

    /// `npc_malfurionAI` ctor + `Reset`.
    /// `reset` is empty; the ctor runs once at spawn (flag strip,
    /// visibility off, temple emote) while the reset dispatch also fires on
    /// evade — the integrator should gate the one-time arm at spawn.
    pub(super) fn malfurion_reset(&mut self, guid: ObjectGuid) {
        // Ctor `m_inDungeon = GetMap()->IsDungeon()`
        // (`sunken_temple.cpp:66`); the `MapEntry::is_dungeon`
        // seam matches (`Map.h:94`).
        let in_dungeon = self
            .stores
            .maps
            .get(self.map_id)
            .is_some_and(mangos_world_data::map_template::MapEntry::is_dungeon);
        if let Some(s) = self.malfurion_state_mut(guid) {
            s.say_timer_ms = 3000;
            s.speech = 0;
            s.in_dungeon = in_dungeon;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !(MALF_UNIT_NPC_FLAG_QUESTGIVER | MALF_UNIT_NPC_FLAG_GOSSIP),
        );
        // One-time spawn arm (ctor): invisible +
        // emote in the dungeon. `in_dungeon` is still never
        // seeded (map-dungeon helper missing), so this stays
        // inert until then — recorded. Runs per reset here,
        // once per spawn — recorded.
        if self.malfurion_state_mut(guid).is_some_and(|s| s.in_dungeon) {
            self.set_visibility(guid, UnitVisibility::Off);
            self.do_script_text(MALF_EMOTE_MALFURION1, guid, None, -1);
        }
    }

    /// `malfurion_update`.
    #[allow(clippy::too_many_lines)] // long update body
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
                // `SetVisibility(VISIBILITY_ON)`.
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

    /// `archaedas_reset` . Spawn coords are seeded from the spawn-home
    /// coord (oracle ctor `GetRespawnCoord`, `boss_archaedas.cpp:65`),
    /// S19e disposition i; `just_created` stays ctor state (see
    /// `ArchaedasAi::new`); the flag arm runs here.
    pub(super) fn archaedas_reset(&mut self, guid: ObjectGuid) {
        let home = self.creatures.get(&guid).map(|c| c.home_position);
        if let (Some(s), Some(home)) = (self.archaedas_state_mut(guid), home) {
            s.spawn_x = home.x;
            s.spawn_y = home.y;
            s.spawn_z = home.z;
        }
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

    /// `archaedas_spell_hit` (; routed via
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

    /// `archaedas_killed_unit`.
    pub(super) fn archaedas_killed_unit(&mut self, guid: ObjectGuid, _victim: ObjectGuid) {
        self.do_script_text(ARCH_SAY_SLAY, guid, None, -1);
    }

    /// `archaedas_just_reached_home` (; routed via
    /// `creature_script_just_reached_home`).
    pub(super) fn archaedas_just_reached_home(&mut self, guid: ObjectGuid) {
        self.archaedas_reset(guid);
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS, ULD_NOT_STARTED);
    }

    /// `archaedas_enter_evade` (`boss_archaedas.cpp:220-231`): re-acquire
    /// the nearest hostile in aggro range still inside the room (38yd 2D
    /// from spawn, same shape as the update's room check) and skip the
    /// base evade (reset + walk home) plus the FAIL write. Returns true
    /// when re-acquired so the dispatcher skips the reset.
    pub(super) fn archaedas_enter_evade(&mut self, guid: ObjectGuid) -> bool {
        if let Some(target) = self.select_nearest_hostile_in_aggro_range(guid, true, false) {
            let inside = match (
                self.archaedas_state_mut(guid)
                    .map(|s| (s.spawn_x, s.spawn_y)),
                self.unit_position(target),
            ) {
                (Some((sx, sy)), Some(tp)) => {
                    let dx = tp.x - sx;
                    let dy = tp.y - sy;
                    dx * dx + dy * dy <= 38.0 * 38.0
                }
                _ => false,
            };
            if inside {
                self.attack_start(guid, target);
                return true;
            }
        }
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS, ULD_FAIL);
        false
    }

    /// `archaedas_just_died`.
    pub(super) fn archaedas_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS, DONE);
    }

    /// `archaedas_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn archaedas_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Spawn-time `JustReachedHome`.
        let just_created = self
            .archaedas_state_mut(guid)
            .is_some_and(|s| s.just_created);
        if just_created {
            if let Some(s) = self.archaedas_state_mut(guid) {
                s.just_created = false;
            }
            self.archaedas_just_reached_home(guid);
        }
        // Dormant until the altar event starts the encounter.
        if self.instance_get_data(ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS) != Some(IN_PROGRESS) {
            return;
        }
        // Awaken animation (`int32` timer).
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
            // Awaken acquisition (`boss_archaedas.cpp:139`): nearest
            // hostile target in 80.0.
            if let Some(target) = self.select_nearest_target(guid, 80.0) {
                self.attack_start(guid, target);
            }
            return;
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Room check.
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
        // Wake a wall minion every 10s (; re-sets IN_PROGRESS).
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
        // Guardians at 66%.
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
        // Vault warders at 33%.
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
            // `RemoveFlag(IMMUNE_TO_PLAYER | IMMUNE_TO_NPC |
            // NOT_SELECTABLE)` + `SetFactionTemporary(415,
            // TEMPFACTION_RESTORE_RESPAWN |
            // TEMPFACTION_RESTORE_COMBAT_STOP)` (`boss_archaedas.cpp:190-196`)
            // via the S6 temporary-faction stage.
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
                    self.set_faction_temporary(
                        warder,
                        415,
                        crate::state::TEMPFACTION_RESTORE_RESPAWN
                            | crate::state::TEMPFACTION_RESTORE_COMBAT_STOP,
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
        // Ground Tremor.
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

    /// `archaedas_minion_reset`.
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
        // S5/D19 recorded deviation (open marker closed):
        // `EnableMoveInLosEvent` (`Creature.h:507`) only flips
        // unit states (`UnitDefines.h:430-432`), not a
        // motion-master arm. Rust models none of those states
        // and arms MLOS statically per script type;
        // `ArchaedasMinion` is in
        // `creature_script_has_move_in_line_of_sight`, so the
        // drive already delivers it (`boss_archaedas.cpp:283`
        // arm). S7 owns any drive change.
    }

    /// `archaedas_minion_enter_evade` (`boss_archaedas.cpp:285-298`):
    /// primary re-acquire via the nearest hostile in aggro range,
    /// falling back to Archaedas's victim; an acquired target replaces
    /// the base evade (no reset, no walk home). Returns true when
    /// re-acquired so the dispatcher skips the reset. With no target
    /// the original skips the base too — the engine still runs the
    /// generic reset + walk home (residual deviation, same as before).
    pub(super) fn archaedas_minion_enter_evade(&mut self, guid: ObjectGuid) -> bool {
        let mut target = self.select_nearest_hostile_in_aggro_range(guid, true, false);
        if target.is_none() {
            target = self
                .instance_get_data64(11)
                .and_then(|a| self.unit_victim(a));
        }
        if let Some(target) = target {
            self.attack_start(guid, target);
            return true;
        }
        false
    }

    /// `archaedas_minion_join_combat` (S19e, disposition ii): wired —
    /// called from the update + spell-hit paths (same file).
    fn archaedas_minion_join_combat(&mut self, guid: ObjectGuid) {
        // `SetData64(1, me)` unfreezes the minion (`uld_set_data64`,
        // `ULD_UNIT_FLAG_FROZEN` handling lives in the instance implementation).
        self.instance_set_data64(1, guid);
        if let Some(s) = self.archaedas_minion_state_mut(guid) {
            s.awake = true;
        }
        // Join-combat acquisition (`boss_archaedas.cpp:306`): nearest
        // hostile target in 80.0.
        if let Some(target) = self.select_nearest_target(guid, 80.0) {
            self.attack_start(guid, target);
        }
    }

    /// `archaedas_minion_spell_hit` (; routed via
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

    /// `archaedas_minion_move_in_line_of_sight` (; routed via
    /// `creature_script_move_in_line_of_sight`).
    pub(super) fn archaedas_minion_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        // Gates the base proximity-aggro on `bAwake`.
        if !self
            .archaedas_minion_state_mut(guid)
            .is_some_and(|s| s.awake)
        {
            return;
        }
        let _ = victim;
        self.try_proximity_aggro(guid);
    }

    /// `archaedas_minion_update`.
    #[allow(clippy::too_many_lines)] // long update body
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
        // stone-dwarf visual.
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
        // IN_PROGRESS.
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
        // Earthen Custodian heal.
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
        // Vault Warder trample.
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
        // `ui_arcing__timer` (/273) is never read by the
        // UpdateAI either (dropped from state; see struct docs).
    }

    fn ironaya_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut IronayaAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Ironaya(s)) => Some(s),
            _ => None,
        }
    }

    /// `ironaya_reset` (; only the bools — `Arcing_Timer`
    /// is never initialized by the, `hasMoved` is ctor state).
    pub(super) fn ironaya_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.ironaya_state_mut(guid) {
            s.casted_knockaway = false;
            s.casted_wstomp = false;
        }
    }

    /// `ironaya_aggro`.
    pub(super) fn ironaya_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.do_script_text(IRON_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
    }

    /// `ironaya_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn ironaya_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // First-victim engage : while still flagged immune, pull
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
        // Knockaway once at 50%.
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
            // Retarget off the knocked-away victim :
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
        // Arcing Smash : reads the never-initialized timer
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
        // Stomp once at 25%.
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

    /// `stone_keeper_reset`.
    pub(super) fn stone_keeper_reset(&mut self, guid: ObjectGuid) {
        let trample = self.rng.urand(4000, 9000);
        if let Some(s) = self.stone_keeper_state_mut(guid) {
            s.trample_timer_ms = trample;
        }
    }

    /// `stone_keeper_enter_evade` (`uldaman.cpp:79-89`): re-acquire a
    /// nearby hostile and skip `Reset` + the FAIL write (and the base
    /// walk-home); otherwise `Reset` + FAIL. Returns true when
    /// re-acquired so the dispatcher skips the reset. With no target
    /// the original skips the base too — the engine still runs the
    /// generic walk home (residual deviation, same as before).
    pub(super) fn stone_keeper_enter_evade(&mut self, guid: ObjectGuid) -> bool {
        if let Some(target) = self.select_nearest_hostile_in_aggro_range(guid, true, false) {
            self.attack_start(guid, target);
            return true;
        }
        self.stone_keeper_reset(guid);
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS, ULD_FAIL);
        false
    }

    /// `stone_keeper_just_died`.
    pub(super) fn stone_keeper_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS, IN_PROGRESS);
    }

    /// `stone_keeper_update`.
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

    /// `jadespine_reset`.
    pub(super) fn jadespine_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.jadespine_state_mut(guid) {
            s.slumber_timer_ms = 2000;
        }
    }

    /// `jadespine_update`.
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
        // Sleep the current target, then pick a new one :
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

    /// `AnnoraAI` ctor + `Reset`. `reset` is
    /// empty and `Aggro` is empty; spawn effects (invisible + immune) are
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
        // `SetVisibility(VISIBILITY_OFF)`.
        self.set_visibility(guid, UnitVisibility::Off);
    }

    /// `annora_aggro` (: explicit no-op).
    #[allow(clippy::unused_self)]
    pub(super) fn annora_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
    }

    /// `annora_update`.
    pub(super) fn annora_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let _ = diff_ms;
        if self.annora_state_mut(guid).is_some_and(|s| !s.spawned) {
            // `GetCreatureListWithEntryInGrid(7078, 30.0f)` live count
            //.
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
                // `SetVisibility(VISIBILITY_ON)`.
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
        // Always runs the targetless combat arm.
        let _ = self.script_combat_drive(guid, true);
    }

    /// `windsor_update_corpse` (`quest_stormwind_rendezvous.cpp`, S19e,
    /// disposition iv).
    // F6 (JEF-290 S19e appendix): wired via `creature_script_corpse_update`
    // from `update_corpse_decay` (the `UpdateAI_corpse` counterpart,
    // `Creature.cpp:843`).
    pub(super) fn windsor_update_corpse(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.windsor_state_mut(guid).is_some_and(|s| s.phase_finale) {
            return;
        }
        // `get_respawn_coord` + `SetFacingTo(O)` on
        // Bolvar/Anduin/Onyxia : the respawn O is the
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
        // Finale : the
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

    fn blastmaster_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut BlastmasterEmiShortfuseAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_blastmaster_emi_shortfuseAI::Reset` (`gnomeregan.cpp:147-160`).
    pub(crate) fn blastmaster_reset(&mut self, guid: ObjectGuid) {
        if self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        if let Some(s) = self.blastmaster_state_mut(guid) {
            s.phase = 0;
            s.phase_timer_ms = 0;
            s.southern_opened = false;
            s.northern_opened = false;
            s.summoned.clear();
        }
        // `EnableMoveInLosEvent`: the static arm below is always on
        // (S5 predicate-verified), so no call is needed.
    }

    /// `npc_blastmaster_emi_shortfuseAI::StartEvent` (`:258-268`).
    pub(crate) fn blastmaster_start_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        self.instance_set_data(GNO_TYPE_GRUBBIS, IN_PROGRESS);
        if let Some(s) = self.blastmaster_state_mut(guid) {
            s.phase = 1;
            s.phase_timer_ms = 1000;
            s.player_guid = player;
        }
    }

    /// `DoSummonPack` (`:162-172`).
    fn blastmaster_summon_pack(&mut self, guid: ObjectGuid, index: u8) {
        for (pack, entry, x, y, z, o) in BLAST_SUMMON_INFO {
            if pack > index {
                break;
            }
            if pack == index {
                self.summon_creature(
                    entry,
                    Position::new(x, y, z, o),
                    guid,
                    BLAST_TEMPSUMMON_DEAD_DESPAWN,
                    0,
                );
            }
        }
    }

    /// `npc_blastmaster_emi_shortfuseAI::WaypointStart` (`:270-296`).
    pub(crate) fn blastmaster_waypoint_start(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            10 => {
                if self
                    .blastmaster_state_mut(guid)
                    .is_some_and(|s| !s.southern_opened)
                    && let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_SOUTH)
                {
                    self.go_use_direct(guid, door);
                    if let Some(s) = self.blastmaster_state_mut(guid) {
                        s.southern_opened = true;
                    }
                }
            }
            12 => self.do_script_text(BLAST_SAY_CHARGE_1, guid, None, -1),
            16 => {
                self.do_script_text(BLAST_SAY_CHARGE_3, guid, None, -1);
                if self
                    .blastmaster_state_mut(guid)
                    .is_some_and(|s| !s.northern_opened)
                    && let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_NORTH)
                {
                    self.go_use_direct(guid, door);
                    if let Some(s) = self.blastmaster_state_mut(guid) {
                        s.northern_opened = true;
                    }
                }
            }
            _ => {}
        }
    }

    /// `npc_blastmaster_emi_shortfuseAI::WaypointReached` (`:298-339`).
    pub(crate) fn blastmaster_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        // `EMOTE_STATE_USESTANDING` (`SharedDefines.h:521`).
        const EMOTE_STATE_USESTANDING: u32 = 69;
        let arm_timer = |this: &mut Self, ms: u32| {
            if let Some(s) = this.blastmaster_state_mut(guid) {
                s.phase_timer_ms = ms;
            }
        };
        match point {
            4 => arm_timer(self, 1000),
            9 => arm_timer(self, 2000),
            // Oracle cases 11/16 and 13/17 share bodies; merged.
            11 | 16 => {
                let _ = self.unit_set_emote_state(guid, EMOTE_STATE_USESTANDING);
                arm_timer(self, 15_000);
            }
            13 | 17 => {
                let _ = self.unit_set_emote_state(guid, EMOTE_STATE_USESTANDING);
                arm_timer(self, 10_000);
            }
            15 => {
                self.escort_set_paused(guid, true);
                if let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_SOUTH) {
                    self.set_facing_to_object(guid, door);
                }
                self.do_script_text(BLAST_SAY_BLOW_1_10, guid, None, -1);
                arm_timer(self, 5000);
            }
            19 => {
                arm_timer(self, 2000);
                // "And keep paused from now on!"
                self.escort_set_paused(guid, true);
            }
            _ => {}
        }
    }

    /// `npc_blastmaster_emi_shortfuseAI::UpdateEscortAI` phase machine
    /// (`:341-603`): OOC phases gated on no victim, `++m_uiPhase` after
    /// each fired arm. `DoMeleeAttackIfReady` rides the generic AI.
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(crate) fn blastmaster_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // `EMOTE_ONESHOT_CHEER` = 4, `EMOTE_ONESHOT_POINT` = 25
        // (`SharedDefines.h:475`+); state clears write 0 (lane precedent).
        const EMOTE_ONESHOT_CHEER: u32 = 4;
        const EMOTE_ONESHOT_POINT: u32 = 25;
        // `FACTION_ESCORT_N_NEUTRAL_PASSIVE` (`ScriptMgr.h:96`).
        const FACTION_ESCORT_NEUTRAL_PASSIVE: u32 = 113;
        if self.current_victim(guid).is_some() {
            return;
        }
        let timer = self
            .blastmaster_state_mut(guid)
            .map_or(0, |s| s.phase_timer_ms);
        if timer == 0 {
            return;
        }
        if timer > diff_ms {
            if let Some(s) = self.blastmaster_state_mut(guid) {
                s.phase_timer_ms -= diff_ms;
            }
            return;
        }
        let phase = self.blastmaster_state_mut(guid).map_or(0, |s| s.phase);
        let player = self
            .blastmaster_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
        match phase {
            1 => {
                self.do_script_text(BLAST_SAY_START, guid, None, -1);
                self.set_faction_temporary(
                    guid,
                    FACTION_ESCORT_NEUTRAL_PASSIVE,
                    crate::state::TEMPFACTION_RESTORE_RESPAWN,
                );
                let _ = self.object_set_field(guid, u32::from(offsets::UNIT_NPC_FLAGS), 0);
                let _ = self.object_set_field(guid, u32::from(offsets::UNIT_DYNAMIC_FLAGS), 0);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 5000;
                }
            }
            2 => {
                self.do_script_text(BLAST_SAY_INTRO_1, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    // 6s delay, but 2500ms for escortstarting.
                    s.phase_timer_ms = 3500;
                }
            }
            3 => {
                self.escort_start(guid, false, Some(player), 0, false, false);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
            4 => {
                self.do_script_text(BLAST_SAY_INTRO_2, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
            5 => {
                self.do_script_text(BLAST_SAY_INTRO_3, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 6000;
                }
            }
            6 => {
                self.do_script_text(BLAST_SAY_INTRO_4, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 9000;
                }
            }
            7 => {
                if let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_SOUTH) {
                    self.set_facing_to_object(guid, door);
                }
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 2000;
                }
            }
            8 => {
                self.do_script_text(BLAST_SAY_LOOK_1, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 5000;
                }
            }
            9 => {
                self.do_script_text(BLAST_SAY_HEAR_1, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 2000;
                }
            }
            10 => {
                self.blastmaster_summon_pack(guid, 1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
            11 => {
                self.blastmaster_summon_pack(guid, 2);
                self.instance_set_data(GNO_TYPE_EXPLOSIVE_CHARGE, GNO_DATA_EXPLOSIVE_CHARGE_1);
                let _ = self.unit_set_emote_state(guid, 0);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 1;
                }
            }
            // Oracle phases 12/27 share the default timer-clear
            // body; covered by the trailing merged arm.
            13 => {
                self.blastmaster_summon_pack(guid, 3);
                self.instance_set_data(GNO_TYPE_EXPLOSIVE_CHARGE, GNO_DATA_EXPLOSIVE_CHARGE_2);
                let _ = self.unit_set_emote_state(guid, 0);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 11_000;
                }
            }
            // Oracle phases 14/29 share the timer-arm body; merged.
            14 | 29 => {
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 1;
                }
            }
            15 => {
                if !player.is_empty() {
                    self.set_facing_to_object(guid, player);
                }
                self.do_script_text(BLAST_SAY_CHARGE_2, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
            16 => {
                self.do_script_text(BLAST_SAY_BLOW_1_5, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 5000;
                }
            }
            17 => {
                self.do_script_text(BLAST_SAY_BLOW_1, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 1000;
                }
            }
            18 => {
                self.do_cast_spell_if_can(guid, BLAST_SPELL_EXPLOSION_SOUTH, CastTarget::SelfCast);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 500;
                }
            }
            19 => {
                if let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_SOUTH) {
                    self.go_use_direct(guid, door);
                }
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.southern_opened = false;
                }
                self.instance_set_data(GNO_TYPE_EXPLOSIVE_CHARGE, GNO_DATA_EXPLOSIVE_CHARGE_USE);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 5000;
                }
            }
            20 => {
                self.handle_emote_command(guid, EMOTE_ONESHOT_CHEER);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 6000;
                }
            }
            21 => {
                self.do_script_text(BLAST_SAY_FINISH_1, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 6000;
                }
            }
            22 => {
                self.do_script_text(BLAST_SAY_LOOK_2, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 3000;
                }
            }
            23 => {
                if let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_NORTH) {
                    self.set_facing_to_object(guid, door);
                }
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 3000;
                }
            }
            24 => {
                self.do_script_text(BLAST_SAY_HEAR_2, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 8000;
                }
            }
            25 => {
                self.escort_set_paused(guid, false);
                self.blastmaster_summon_pack(guid, 4);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
            26 => {
                self.blastmaster_summon_pack(guid, 5);
                self.instance_set_data(GNO_TYPE_EXPLOSIVE_CHARGE, GNO_DATA_EXPLOSIVE_CHARGE_3);
                let _ = self.unit_set_emote_state(guid, 0);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 1;
                }
            }
            28 => {
                self.blastmaster_summon_pack(guid, 6);
                self.instance_set_data(GNO_TYPE_EXPLOSIVE_CHARGE, GNO_DATA_EXPLOSIVE_CHARGE_4);
                let _ = self.unit_set_emote_state(guid, 0);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 10_000;
                }
            }
            30 => {
                self.do_script_text(BLAST_SAY_CHARGE_4, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
            31 => {
                if let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_NORTH) {
                    self.set_facing_to_object(guid, door);
                }
                self.do_script_text(BLAST_SAY_BLOW_2_10, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 5000;
                }
            }
            32 => {
                self.do_script_text(BLAST_SAY_BLOW_2_5, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 1000;
                }
            }
            33 => {
                self.blastmaster_summon_pack(guid, 7);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 1000;
                }
            }
            34 => {
                if let Some(grubbis) =
                    self.nearest_creature_with_entry(guid, BLAST_NPC_GRUBBIS, 100.0)
                {
                    self.do_script_text(BLAST_SAY_GRUBBIS_SPAWN, grubbis, None, -1);
                }
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
            35 => {
                if let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_NORTH) {
                    self.set_facing_to_object(guid, door);
                }
                self.handle_emote_command(guid, EMOTE_ONESHOT_CHEER);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 5000;
                }
            }
            36 => {
                self.do_script_text(BLAST_SAY_BLOW_SOON, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 5000;
                }
            }
            37 => {
                self.do_script_text(BLAST_SAY_BLOW_2, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 2000;
                }
            }
            38 => {
                self.handle_emote_command(guid, EMOTE_ONESHOT_POINT);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 1000;
                }
            }
            39 => {
                self.do_cast_spell_if_can(guid, BLAST_SPELL_EXPLOSION_NORTH, CastTarget::SelfCast);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 500;
                }
            }
            40 => {
                if let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_NORTH) {
                    self.go_use_direct(guid, door);
                }
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.northern_opened = false;
                }
                self.instance_set_data(GNO_TYPE_EXPLOSIVE_CHARGE, GNO_DATA_EXPLOSIVE_CHARGE_USE);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 8000;
                }
            }
            41 => {
                self.do_cast_spell_if_can(guid, BLAST_SPELL_FIREWORKS_RED, CastTarget::SelfCast);
                self.do_script_text(BLAST_SAY_FINISH_2, guid, None, -1);
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
            // Oracle phases 12/27 share the default timer-clear
            // body; merged into the default arm.
            _ => {
                if let Some(s) = self.blastmaster_state_mut(guid) {
                    s.phase_timer_ms = 0;
                }
            }
        }
        if let Some(s) = self.blastmaster_state_mut(guid) {
            s.phase = s.phase.saturating_add(1);
        }
    }

    /// `npc_blastmaster_emi_shortfuseAI::JustSummoned` (`:174-194`).
    pub(crate) fn blastmaster_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        let entry = self.creature(created).map_or(0, |c| c.info.entry);
        match entry {
            BLAST_NPC_CAVERNDEEP_BURROWER | BLAST_NPC_CAVERNDEEP_AMBUSHER => {
                let door_field = if self
                    .blastmaster_state_mut(summoner)
                    .is_some_and(|s| s.phase > 20)
                {
                    GNO_GO_CAVE_IN_NORTH
                } else {
                    GNO_GO_CAVE_IN_SOUTH
                };
                if let Some(door) = self.instance_get_data64(door_field)
                    && let Some(dest) = self.contact_point(created, door, 2.0)
                {
                    self.creature_move_point(created, 1, dest, MOVE_PATHFINDING, 0.0, 0.0);
                }
            }
            BLAST_NPC_CHOMPER => {
                // `JoinCreatureGroup(grubbis, 3, angle, FORMATION|AGGRO)`
                // (`:190`; S17 formation seam). Angle mirrors
                // `GetAngle(blastmaster) - orientation + 2pi`.
                if let Some(grubbis) =
                    self.nearest_creature_with_entry(summoner, BLAST_NPC_GRUBBIS, 10.0)
                {
                    let (cx, cy) = self
                        .unit_position(created)
                        .map_or((0.0, 0.0), |p| (p.x, p.y));
                    let (bx, by, bo) = self
                        .unit_position(summoner)
                        .map_or((0.0, 0.0, 0.0), |p| (p.x, p.y, p.o));
                    let angle = (by - cy).atan2(bx - cx) - bo + 2.0 * core::f32::consts::PI;
                    self.join_creature_group(
                        created,
                        created.counter(),
                        grubbis,
                        grubbis.counter(),
                        3.0,
                        angle,
                        OPTION_ESCORT_FORMATION,
                    );
                }
            }
            _ => {}
        }
        if let Some(s) = self.blastmaster_state_mut(summoner) {
            s.summoned.push(created);
        }
    }

    /// `SummonedCreatureJustDied` (`:196-205`): grubbis death completes
    /// the instance and re-arms the phase timer.
    pub(crate) fn blastmaster_summoned_creature_just_died(
        &mut self,
        summoner: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if self.creature(victim).map_or(0, |c| c.info.entry) == BLAST_NPC_GRUBBIS {
            self.instance_set_data(GNO_TYPE_GRUBBIS, DONE);
            if let Some(s) = self.blastmaster_state_mut(summoner) {
                s.phase_timer_ms = 1000;
            }
        }
        if let Some(s) = self.blastmaster_state_mut(summoner) {
            s.summoned.retain(|g| *g != victim);
        }
    }

    /// `MoveInLineOfSight` (`:209-216`): charge preparation would
    /// suppress the aggro scan, but no MLOS dispatcher arm exists for
    /// escorts — the generic escort handling rides the framework
    /// (matching galen/willix, which carry no MLOS arms either).
    /// `AttackStart` (`:218-225`): true (handled = suppressed) while
    /// preparing a charge, false (generic attack) otherwise.
    pub(crate) fn blastmaster_attack_start(&mut self, guid: ObjectGuid) -> bool {
        self.blastmaster_state_mut(guid)
            .is_some_and(|s| s.preparing_charge())
    }

    /// `AttackedBy` (`:227-237`): aggro text once per combat.
    pub(crate) fn blastmaster_attacked_by(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let fire = match self.blastmaster_state_mut(guid) {
            Some(s) => {
                if s.did_aggro_text {
                    false
                } else {
                    s.did_aggro_text = true;
                    true
                }
            }
            None => return,
        };
        if fire && self.rng.urand(0, 2) == 0 {
            let text = if self.rng.urand(0, 1) == 0 {
                BLAST_SAY_AGGRO_1
            } else {
                BLAST_SAY_AGGRO_2
            };
            self.do_script_text(text, guid, Some(who), -1);
        }
    }

    /// `JustDied` (`:239-256`): fail the instance, close opened
    /// cave-ins, despawn the pack.
    pub(crate) fn blastmaster_just_died(&mut self, guid: ObjectGuid) {
        self.instance_set_data(GNO_TYPE_GRUBBIS, GNO_FAIL);
        let southern = self
            .blastmaster_state_mut(guid)
            .is_some_and(|s| s.southern_opened);
        let northern = self
            .blastmaster_state_mut(guid)
            .is_some_and(|s| s.northern_opened);
        if southern && let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_SOUTH) {
            self.go_use_direct(guid, door);
        }
        if northern && let Some(door) = self.instance_get_data64(GNO_GO_CAVE_IN_NORTH) {
            self.go_use_direct(guid, door);
        }
        let summoned = self
            .blastmaster_state_mut(guid)
            .map_or(Vec::new(), |s| s.summoned.clone());
        for g in summoned {
            self.despawn_creature_now(g, 0);
        }
    }
}
