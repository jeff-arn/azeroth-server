//! Eastern Kingdoms zone quest + creature scripts (EPL-headed batch).
//!
//! Lane `cai_ek_zones`: per-script consts + state (13 `*Ai` structs) and the
//! `Map` bodies for the EK-zone creature scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*` arms)
//! stays in the parent `content` module and routes here.
//!
//! Covers the EK zones: arathi highlands, duskwood, eastern plaguelands,
//! elwynn forest, hinterlands, loch modan, redridge mountains, searing gorge,
//! silverpine forest, undercity, wetlands (census below).

#[allow(clippy::wildcard_imports)]
use super::*;
use crate::creature_groups::{
    OPTION_AGGRO_TOGETHER, OPTION_ESCORT_FORMATION, OPTION_EVADE_TOGETHER, OPTION_FORMATION_MOVE,
};
use crate::motion::MOVE_PATHFINDING;

// ===== lane cai_ek_zones (consts + state) =====
#[allow(dead_code)] // used by undispatched hooks
const DUSK_NPC_STITCHES: u32 = 412;
#[allow(dead_code)] // used by undispatched hooks
const ERIS_NPC_ERIS: u32 = 14_494;
const ERIS_NPC_CLEANER: u32 = 14_503;
#[allow(dead_code)] // used by undispatched hooks
const ERIS_POS_ARCHER_SPAWN0: usize = 5;
/// `POS_PEASANT_SPAWN` (`eastern_plaguelands.cpp:78`).
const ERIS_POS_PEASANT_SPAWN: usize = 0;
/// `SAY_PEASANT_SPAWN_1..4` (`:66-69`).
const ERIS_SAY_PEASANT_SPAWN_1: i32 = 9_712;
/// `SAY_PEASANT_SPAWN_2`.
const ERIS_SAY_PEASANT_SPAWN_2: i32 = 9_713;
/// `SAY_PEASANT_SPAWN_3`.
const ERIS_SAY_PEASANT_SPAWN_3: i32 = 9_714;
/// `SAY_PEASANT_SPAWN_4`.
const ERIS_SAY_PEASANT_SPAWN_4: i32 = 9_715;
#[allow(dead_code)] // used by undispatched hooks
const ERIS_POS_END: usize = 13;
#[allow(dead_code)] // used by undispatched hooks
const OBS_NPC_DORIUS: u32 = 8_421;
// EK-zone creature AI bodies, one per script.
// Shapes follow `boss_herod` / `mob_scarlet_trainee` in content.rs:
// per-script state struct + `new`, `impl Map` hook methods named
// `<snake>_<hook>`, `script_combat_drive` head, `do_cast_spell_if_can`
// casts, `do_script_text(id, speaker, Option<target>, -1)`.
// Reused from content.rs (NOT redefined): `DONE`, `IN_PROGRESS`,
// `GO_STATE_ACTIVE`, `GO_STATE_READY`, `STAND_STATE_STAND`,
// `STAND_STATE_KNEEL`, `RFD_TEMPSUMMON_DEAD_DESPAWN` (kind 7),
// `BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (kind 1),
// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT` (kind 4),
// `MC_TEMPSUMMON_MANUAL_DESPAWN` (kind 8),
// `ULD_UNIT_FLAG_IMMUNE_TO_PLAYER`, `ULD_UNIT_FLAG_IMMUNE_TO_NPC`,
// `ULD_UNIT_FLAG_NOT_SELECTABLE`.
// Per-script census {script_name, variant, state, hooks}:
// - npc_twilight_corrupter -> TwilightCorrupter, TwilightCorrupterAi,
//   reset/aggro/update.
// - watcher_blomberg -> WatcherBlomberg, WatcherBlombergAi,
//   reset/reset_creature(N)/update.
// - commander_felstrom -> CommanderFelstrom, CommanderFelstromAi,
//   reset/just_died/update.
// - npc_sirra_vonindi -> SirraVonindi, SirraVonindiAi,
//   reset/reset_creature(N)/update.
// - npc_eris_havenfire -> ErisHavenfire, ErisHavenfireAi,
//   reset/attacked_by/move_in_line_of_sight/just_summoned/
//   summoned_movement_inform/summoned_creature_just_died/update.
// - npc_eris_havenfire_peasant -> ErisHavenfirePeasant,
//   ErisHavenfirePeasantAi, reset/killed_unit(no-op)/damage_taken/
//   spell_hit/move_in_line_of_sight (explicit no-op)/movement_inform/update.
// - npc_joseph_redpath -> JosephRedpath, JosephRedpathAi,
//   reset/movement_inform/update.
// - npc_demetria -> Demetria, DemetriaAi,
//   reset/movement_inform/just_died/update.
// - npc_guard_didier -> GuardDidier, GuardDidierAi, reset/
//   just_respawned/just_died/just_reached_home/
//   group_member_just_died(N)/damage_taken/attack_start.
// - npc_caravan_mule -> CaravanMule, STATELESS, reset/damage_taken/
//   attack_start (F6: variant + arms wired).
// - npc_henze_faulk -> HenzeFaulk, HenzeFaulkAi, reset/
//   move_in_line_of_sight (explicit no-op)/spell_hit/update.
// - npc_obsidion -> Obsidion, ObsidionAi, reset/aggro/
//   summoned_creature_despawn/just_respawned/update.
// - npc_lady_sylvanas_windrunner -> Sylvanas, SylvanasAi,
//   reset/enter_combat/update.
// - npc_slims_friend -> SlimsFriend, SlimsFriendAi, reset/
//   attacked_by/attack_start/update.
// - npc_professor_phizzlethorpe -> Phizzlethorpe, PhizzlethorpeAi,
//   waypoint_reached/aggro/just_summoned.
// - npc_shakes_o_breen -> Shakes, ShakesAi,
//   reset/just_summoned/summoned_just_died/summoned_movement_inform/
//   escort_update.
// - npc_kinelory -> Kinelory, KineloryAi,
//   reset/just_respawned/waypoint_reached/aggro/escort_update.
// - npc_watcher_selkin -> Selkin, SelkinAi, reset (walk-off).
// - npc_stitches -> Stitches, StitchesAi,
//   reset/just_died/killed_unit/just_summoned/summoned_just_died/
//   waypoint_reached (+ `LaunchStitches` wired into the converted
//   Sirra summon path).
// - npc_rinji -> Rinji, RinjiAi,
//   reset/just_respawned/just_summoned/waypoint_reached/escort_update/aggro.
// - npc_miran -> Miran, MiranAi,
//   reset/just_summoned/summoned_just_died/waypoint_reached.
// - npc_corporal_keeshan -> Keeshan, KeeshanAi,
//   reset/waypoint_start/waypoint_reached/escort_update.
// - npc_deathstalker_erland -> Erland, ErlandAi,
//   reset/move_in_line_of_sight/waypoint_reached/aggro.
// - npc_tapoke_slim_jahn -> Tapoke, TapokeAi,
//   reset/just_died/just_respawned/waypoint_reached/aggro/attacked_by/
//   just_started_escort/damage_taken/escort_update (+ friend despawn in
//   the Mikhail accept arm).
// - npc_kernobee -> Kernobee, KernobeeAi,
//   just_respawned/just_died/escort_update (follower machine; the
//   `StartQuest` front half stays wired in `script_hooks`).
// Narrowed to the S16 encounter tail (encounter-scale, not waypoint
// escorts): `npc_grark_lorkrub` outro machine (fake death + self-kill)
// and the Darrowshire `BeginEvent` GO machine (`eastern_plaguelands.cpp`;
// GO-AI encounter choreography).
// - npc_galen_goodward -> GalenGoodward, GalenGoodwardAi,
//   reset/aggro/waypoint_start/waypoint_reached/escort_update
//   (+ quest-accept Start in `script_hooks`).
// (N) = implemented, no dispatcher yet (blomberg/sirra
// `reset_creature`); the rest route via the dispatchers named below
// (didier `group_member_just_died` routes via the S17
// `notify_creature_group_member_died` dispatch; caravan-mule hooks wired
// by F6 via the `CaravanMule` variant + reset/damage_taken/attack_start
// arms).

// ---- `npc_twilight_corrupter` ----
/// Aggro text.
const DUSK_AGGRO_TEXT: i32 = 11_269;
/// `SPELL_SOUL_CORRUPTION`.
const DUSK_SPELL_SOUL_CORRUPTION: u32 = 25_805;
/// `SPELL_CREATURE_OF_NIGHTMARE`.
const DUSK_SPELL_CREATURE_OF_NIGHTMARE: u32 = 25_806;
/// `SPELL_SWELL_OF_SOULS`.
const DUSK_SPELL_SWELL_OF_SOULS: u32 = 21_307;
/// `NPC_WATCHER_DODDS`.
const DUSK_NPC_WATCHER_DODDS: u32 = 888;
/// `NPC_WATCHER_PAIGE`.
const DUSK_NPC_WATCHER_PAIGE: u32 = 499;
/// `SELECT_FLAG_NO_TOTEM`;
/// `SelectAttackingTarget` default.
const DUSK_SELECT_FLAG_NO_TOTEM: u32 = 0x100;
/// `MOVE_PATHFINDING` ; same bit as `motion.rs`.
const DUSK_MOVE_PATHFINDING: u32 = 0x001;
/// Suicide spell.
const DUSK_SPELL_SUICIDE: u32 = 3_488;
/// Killer entry that suppresses loot.
/// `TwilightCorrupterAi` state.
pub(crate) struct TwilightCorrupterAi {
    soul_corruption_timer_ms: u32,
    creature_of_nightmare_timer_ms: u32,
    check_timer_ms: u32,
    engaged: bool,
    nightmare_player: ObjectGuid,
    nightmare_aggro: f32,
    player_guids: [ObjectGuid; 40],
}

impl TwilightCorrupterAi {
    pub(super) fn new() -> Self {
        Self {
            soul_corruption_timer_ms: 0,
            creature_of_nightmare_timer_ms: 0,
            check_timer_ms: 0,
            engaged: false,
            nightmare_player: ObjectGuid::EMPTY,
            nightmare_aggro: 0.0,
            player_guids: [ObjectGuid::EMPTY; 40],
        }
    }
}

/// `WatcherBlombergAi` state.
pub(crate) struct WatcherBlombergAi {
    engaged: bool,
    say_timer_ms: u32,
    dodds: ObjectGuid,
    paige: ObjectGuid,
}

impl WatcherBlombergAi {
    pub(super) fn new() -> Self {
        Self {
            engaged: false,
            say_timer_ms: 0,
            dodds: ObjectGuid::EMPTY,
            paige: ObjectGuid::EMPTY,
        }
    }
}

/// `CommanderFelstromAi` state.
pub(crate) struct CommanderFelstromAi {
    suicide: bool,
    suicide_timer_ms: u32,
}

impl CommanderFelstromAi {
    pub(super) fn new() -> Self {
        Self {
            suicide: false,
            suicide_timer_ms: 0,
        }
    }
}

/// `SirraVonindiAi` state.
pub(crate) struct SirraVonindiAi {
    stitches: ObjectGuid,
    timer_ms: u32,
    can_summon: bool,
}

impl SirraVonindiAi {
    #[allow(clippy::type_complexity)]
    pub(super) fn new() -> Self {
        Self {
            stitches: ObjectGuid::EMPTY,
            timer_ms: 3000,
            can_summon: false,
        }
    }
}

// ---- `npc_eris_havenfire` ----
/// `NPC_PEASANT_0` (injured).
const ERIS_NPC_PEASANT_0: u32 = 14_484;
/// `NPC_PEASANT_1` (plagued).
const ERIS_NPC_PEASANT_1: u32 = 14_485;
/// `NPC_WARRIOR`.
const ERIS_NPC_WARRIOR: u32 = 14_486;
/// `NPC_ARCHER`.
const ERIS_NPC_ARCHER: u32 = 14_489;
/// `NPC_CLEANER`.
/// `GO_LIGHT`.
const ERIS_GO_LIGHT: u32 = 179_693;
/// `SPELL_SEETHING_PLAGUE`.
const ERIS_SPELL_SEETHING_PLAGUE: u32 = 23_072;
/// `SPELL_SHOOT`.
const ERIS_SPELL_SHOOT: u32 = 23_073;
/// `SPELL_BLESSING_OF_NORDRASSIL`.
const ERIS_SPELL_BLESSING_OF_NORDRASSIL: u32 = 23_108;
/// `SPELL_DEATHS_DOOR`.
const ERIS_SPELL_DEATHS_DOOR: u32 = 23_127;
/// `SHEATH_STATE_RANGED`.
const ERIS_SHEATH_RANGED: u8 = 2;
/// `UNIT_FLAG_PVP`.
const ERIS_UNIT_FLAG_PVP: u32 = 0x1000;
/// Peasant spawn / destination / archer anchors
/// ; warrior spawns index 2..=4.
/// Peasant destination anchor.
/// First archer anchor.
/// One past the last archer anchor.
/// Event anchors.
#[allow(dead_code)] // used by undispatched hooks
const ERIS_EVENT: [[f32; 4]; 13] = [
    [3_358.11, -3_049.806, 166.226, 1.87],
    [3_327.0, -2_970.0, 161.0, 0.0],
    [3_366.0, -3_045.0, 166.0, 3.3],
    [3_345.0, -3_054.0, 167.0, 0.4],
    [3_364.0, -3_057.0, 166.0, 2.0],
    [3_327.076, -3_017.983, 171.549_7, 5.777],
    [3_313.686, -3_038.046, 168.586_3, 0.072],
    [3_333.0, -3_052.0, 175.0, 0.61],
    [3_380.0, -3_040.0, 174.0, 3.388_5],
    [3_381.0, -3_060.0, 184.0, 2.599_1],
    [3_371.481, -3_070.03, 175.166, 1.952],
    [3_347.108, -3_071.311, 177.91, 1.356],
    [3_358.73, -3_075.985, 174.794, 1.575],
];
/// `DEATH_POST_SPAWNS_COUNT`.
const ERIS_DEATH_POST_SPAWNS_COUNT: usize = 14;
/// Death-post gameobject spawns
/// ; entry, x, y, z, o, rot0..3.
#[allow(clippy::type_complexity)] // Spawn table
const ERIS_DEATH_POST_SPAWNS: [(u32, f32, f32, f32, f32, f32, f32, f32, f32); 14] = [
    (
        179_694, 3_355.48, -3_010.68, 175.212, 5.061_46, 0.0, 0.0, -0.573_576, 0.819_152,
    ),
    (
        179_698, 3_352.82, -3_007.79, 177.409, 2.530_72, 0.0, 0.0, 0.953_716, 0.300_708,
    ),
    (
        179_695,
        3_353.07,
        -3_009.16,
        176.615,
        3.019_41,
        0.0,
        0.0,
        0.998_135,
        0.061_051_8,
    ),
    (
        179_699, 3_354.08, -3_010.35, 172.769, 2.460_91, 0.0, 0.0, 0.942_641, 0.333_808,
    ),
    (
        179_696, 3_353.87, -3_007.88, 171.79, 5.183_63, 0.0, 0.0, -0.522_498, 0.852_641,
    ),
    (
        179_696, 3_353.28, -3_013.75, 173.584, 1.204_28, 0.0, 0.0, 0.566_406, 0.824_126,
    ),
    (
        179_696, 3_353.34, -3_009.84, 173.532, 1.989_67, 0.0, 0.0, 0.838_67, 0.544_64,
    ),
    (
        179_698, 3_353.8, -3_009.6, 175.499, 0.802_851, 0.0, 0.0, 0.390_731, 0.920_505,
    ),
    (
        179_699, 3_355.88, -3_014.61, 173.609, 5.585_05, 0.0, 0.0, -0.342_02, 0.939_693,
    ),
    (
        179_699, 3_354.33, -3_012.57, 173.045, 5.061_46, 0.0, 0.0, -0.573_576, 0.819_152,
    ),
    (
        179_696, 3_354.29, -3_011.48, 171.916, 2.809_97, 0.0, 0.0, 0.986_285, 0.165_05,
    ),
    (
        179_695, 3_354.74, -3_013.16, 176.816, 2.617_99, 0.0, 0.0, 0.965_925, 0.258_821,
    ),
    (
        179_698,
        3_355.1,
        -3_013.5,
        176.482,
        0.139_625_5,
        0.0,
        0.0,
        0.069_755_5,
        0.997_564,
    ),
    (
        179_699, 3_351.66, -3_007.61, 175.0, 4.537_86, 0.0, 0.0, -0.766_044, 0.642_789,
    ),
];
/// `POINT_START_COMBAT` / `POINT_END_EVENT`
///.
const ERIS_POINT_START_COMBAT: u32 = 0;
/// Peasant arrival point.
const ERIS_POINT_END_EVENT: u32 = 1;
/// Peasant say ids.
const ERIS_SAY_PEASANT_RANDOM_3: i32 = 9_683;
/// Peasant say ids.
const ERIS_SAY_PEASANT_RANDOM_2: i32 = 9_680;
/// Peasant say ids.
const ERIS_SAY_PEASANT_RANDOM_1: i32 = 9_682;
/// Peasant end says.
const ERIS_SAY_PEASANT_END_4: i32 = 9_653;
/// Peasant end says.
const ERIS_SAY_PEASANT_END_3: i32 = 9_650;
/// Peasant end says.
const ERIS_SAY_PEASANT_END_2: i32 = 9_652;
/// Peasant end says.
const ERIS_SAY_PEASANT_END_1: i32 = 9_654;
/// Eris fail says.
const ERIS_SAY_ERIS_FAIL_1: i32 = 9_648;
/// Eris fail says.
const ERIS_SAY_ERIS_FAIL_2: i32 = 9_649;
/// Peasant spawn says.
/// Peasant spawn says.
/// Peasant spawn says.
/// Peasant spawn says.
/// `SAY_ERIS_END`.
const ERIS_SAY_ERIS_END: i32 = 9_728;
/// `SAY_ERIS_HEAL`.
const ERIS_SAY_ERIS_HEAL: i32 = 9_655;
/// `MOVE_PATHFINDING` ; same bit as `motion.rs`.
const ERIS_MOVE_PATHFINDING: u32 = 0x001;

/// `ErisHavenfireAi` state.
pub(crate) struct ErisHavenfireAi {
    wave: u32,
    wave_timer_ms: [u32; 2],
    buff_timer_ms: u32,
    archer_timer_ms: [u32; 8],
    villager_died: u32,
    villager_survived: u32,
    player: ObjectGuid,
    archer_guids: [ObjectGuid; 8],
    villager_guids: [ObjectGuid; 50],
    death_post_guids: [ObjectGuid; 14],
    quest_started: bool,
    cleaner_spawn: bool,
}

impl ErisHavenfireAi {
    pub(super) fn new() -> Self {
        Self {
            wave: 0,
            wave_timer_ms: [0, 0],
            buff_timer_ms: 0,
            archer_timer_ms: [0; 8],
            villager_died: 0,
            villager_survived: 0,
            player: ObjectGuid::EMPTY,
            archer_guids: [ObjectGuid::EMPTY; 8],
            villager_guids: [ObjectGuid::EMPTY; 50],
            death_post_guids: [ObjectGuid::EMPTY; 14],
            quest_started: false,
            cleaner_spawn: false,
        }
    }
}

/// `ErisHavenfirePeasantAi` state
///.
pub(crate) struct ErisHavenfirePeasantAi {
    x: f32,
    y: f32,
    z: f32,
    cx: f32,
    cy: f32,
    cz: f32,
    need_to_move: bool,
    say_timer_ms: u32,
}

impl ErisHavenfirePeasantAi {
    pub(super) fn new() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            cx: 0.0,
            cy: 0.0,
            cz: 0.0,
            need_to_move: false,
            say_timer_ms: 0,
        }
    }
}

// ---- `npc_joseph_redpath` ----
/// Joseph/Redpath say ids.
const JOSEPH_SAY_JOSEPH_1: i32 = 7_397;
/// Pamela reply.
const JOSEPH_SAY_PAMELA_1: i32 = 7_399;
/// Pamela reply.
const JOSEPH_SAY_PAMELA_2: i32 = 7_400;
/// Pamela reply.
const JOSEPH_SAY_PAMELA_3: i32 = 7_401;
/// Joseph say.
const JOSEPH_SAY_JOSEPH_2: i32 = 7_398;
/// Pamela reply.
const JOSEPH_SAY_PAMELA_4: i32 = 7_402;
/// Joseph say.
const JOSEPH_SAY_JOSEPH_3: i32 = 7_403;
/// `NPC_PAMELA_REDPATH`.
const JOSEPH_NPC_PAMELA_REDPATH: u32 = 10_926;
/// `UNIT_NPC_FLAG_GOSSIP`.
const JOSEPH_UNIT_NPC_FLAG_GOSSIP: u32 = 0x1;
/// `MOVE_PATHFINDING` ; same bit as `motion.rs`.
const JOSEPH_MOVE_PATHFINDING: u32 = 0x001;

/// `JosephRedpathAi` state.
#[allow(clippy::struct_field_names)] // member-for-member
pub(crate) struct JosephRedpathAi {
    // Reader is `joseph_redpath_begin_event` (F6: called from the
    // redpath gossip-hello arm). Fields are `pub(super)` for the
    // BeginEvent loopback test (escort-arming read).
    pub(super) event_started: bool,
    pub(super) event_step: u32,
    pub(super) event_timer_ms: u32,
}

impl JosephRedpathAi {
    pub(super) fn new() -> Self {
        Self {
            event_started: false,
            event_step: 0,
            event_timer_ms: 0,
        }
    }
}

// ---- `npc_demetria` ----
/// `NPC_SCARLET_TROOPER`.
const DEM_NPC_SCARLET_TROOPER: u32 = 12_352;
/// `SPELL_MIND_BLAST`.
const DEM_SPELL_MIND_BLAST: u32 = 17_194;
/// `SPELL_DOMINATE_MIND`.
const DEM_SPELL_DOMINATE_MIND: u32 = 14_515;
/// `SPELL_SHADOW_WORD_PAIN`.
const DEM_SPELL_SHADOW_WORD_PAIN: u32 = 17_146;
/// `SPELL_MIND_FLAY`.
const DEM_SPELL_MIND_FLAY: u32 = 17_165;
/// `SPELL_DISPELL_MAGIC_FRIENDLY`.
/// `SPELL_DISPELL_MAGIC2`.
const DEM_SPELL_DISPELL_MAGIC2: u32 = 19_476;
/// `SPELL_PSYCHIC_SCREAM2`.
const DEM_SPELL_PSYCHIC_SCREAM2: u32 = 13_704;
/// `SPELL_SHADOWFORM`.
const DEM_SPELL_SHADOWFORM: u32 = 16_592;
/// Resurrect visual.
const DEM_SPELL_RESURRECT_VISUAL: u32 = 20_770;
/// `SELECT_FLAG_NO_TOTEM`;
/// `SelectAttackingTarget` default.
const DEM_SELECT_FLAG_NO_TOTEM: u32 = 0x100;

/// `DemetriaAi` state.
pub(crate) struct DemetriaAi {
    trooper_guids: [ObjectGuid; 9],
    mind_blast_ms: u32,
    dominate_mind_ms: u32,
    shadow_word_pain_ms: u32,
    mind_flay_ms: u32,
    dispel_magic_ms: u32,
    resurrect_ms: u32,
    psychic_scream_hp: u8,
}

impl DemetriaAi {
    pub(super) fn new() -> Self {
        Self {
            trooper_guids: [ObjectGuid::EMPTY; 9],
            mind_blast_ms: 0,
            dominate_mind_ms: 0,
            shadow_word_pain_ms: 0,
            mind_flay_ms: 0,
            dispel_magic_ms: 0,
            resurrect_ms: 0,
            psychic_scream_hp: 0,
        }
    }
}

// ---- `npc_guard_didier` ----
/// `SAY_MULE_DIED`.
const DID_SAY_MULE_DIED: i32 = 12_118;
/// `SPELL_MARK_OF_DIDIER`.
const DID_SPELL_MARK_OF_DIDIER: u32 = 28_114;
/// `UNIT_NPC_FLAG_GOSSIP`.
const DID_UNIT_NPC_FLAG_GOSSIP: u32 = 0x1;
/// `UNIT_FLAG_SPAWNING`.
/// `EMOTE_ONESHOT_CRY`.
const DID_EMOTE_ONESHOT_CRY: u32 = 18;

/// `GuardDidierAi` state.
pub(crate) struct GuardDidierAi {
    mule_died: bool,
}

impl GuardDidierAi {
    pub(super) fn new() -> Self {
        Self { mule_died: false }
    }
}

// ---- `npc_henze_faulk` ----
/// Heal say.
const HENZE_SAY_HEAL: i32 = 2_283;
/// Heal-trigger spell.
const HENZE_SPELL_HEAL_TRIGGER: u32 = 8_593;
/// `UNIT_DYNFLAG_DEAD`.
const HENZE_UNIT_DYNFLAG_DEAD: u32 = 0x20;

/// `HenzeFaulkAi` state.
pub(crate) struct HenzeFaulkAi {
    life_timer_ms: u32,
    spell_hit: bool,
}

impl HenzeFaulkAi {
    pub(super) fn new() -> Self {
        Self {
            life_timer_ms: 0,
            spell_hit: false,
        }
    }
}

// ---- `npc_obsidion` ----
/// Talk chain.
const OBS_SAY_DORIUS1: i32 = 4_393;
/// Talk chain.
/// Talk chain.
/// Talk chain.
/// Talk chain.
/// Talk chain.
const OBS_SAY_DORIUS6: i32 = 4_398;
/// Lathoric morph line.
const OBS_SAY_LATHORIC1: i32 = 4_391;
/// Fight-start line.
const OBS_SAY_LATHORIC2: i32 = 4_392;
/// `NPC_DORIUS`.
/// `NPC_LATHORIC_THE_BLACK`.
const OBS_NPC_LATHORIC_THE_BLACK: u32 = 8_391;
/// `SPELL_GROUND_SMASH`.
const OBS_SPELL_GROUND_SMASH: u32 = 12_734;
/// `SPELL_KNOCK_AWAY`.
const OBS_SPELL_KNOCK_AWAY: u32 = 10_101;

/// `ObsidionAi` state.
pub(crate) struct ObsidionAi {
    next_text: i32,
    talk_timer_ms: u32,
    ground_smash_ms: u32,
    knock_away_ms: u32,
    player_list: Vec<ObjectGuid>,
    dorius: ObjectGuid,
    event_running: bool,
}

impl ObsidionAi {
    pub(super) fn new() -> Self {
        Self {
            next_text: 0,
            talk_timer_ms: 0,
            ground_smash_ms: 0,
            knock_away_ms: 0,
            player_list: Vec::new(),
            dorius: ObjectGuid::EMPTY,
            event_running: false,
        }
    }
}

// ---- `npc_lady_sylvanas_windrunner` ----
/// `SPELL_SUMMON_SKEL`.
const SYLV_SPELL_SUMMON_SKEL: u32 = 20_464;
/// `SPELL_FADE`.
const SYLV_SPELL_FADE: u32 = 20_672;
/// `SPELL_BLACK_ARROW`.
const SYLV_SPELL_BLACK_ARROW: u32 = 20_733;
/// `SPELL_MULTI_SHOT`.
const SYLV_SPELL_MULTI_SHOT: u32 = 20_735;
/// `SPELL_SHOOT`.
const SYLV_SPELL_SHOOT: u32 = 20_463;
/// Aggro sound.
const SYLV_SOUND_AGGRO: u32 = 5_886;
/// `SELECT_FLAG_NO_TOTEM`;
/// `SelectAttackingTarget` default.
const SYLV_SELECT_FLAG_NO_TOTEM: u32 = 0x100;

/// `SylvanasAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct SylvanasAi {
    summ_skel_ms: u32,
    fade_ms: u32,
    faded_ms: u32,
    black_arrow_ms: u32,
    multi_shot_ms: u32,
    shoot_ms: u32,
}

impl SylvanasAi {
    pub(super) fn new() -> Self {
        Self {
            summ_skel_ms: 0,
            fade_ms: 0,
            faded_ms: 0,
            black_arrow_ms: 0,
            multi_shot_ms: 0,
            shoot_ms: 0,
        }
    }
}

// ---- `npc_slims_friend` ----
/// `SPELL_SLOWING_POISON`.
const SLIMS_SPELL_SLOWING_POISON: u32 = 7_992;
/// Spawn aura.
const SLIMS_SPELL_POISON_PROC: u32 = 3_616;
/// `SPELL_BACKSTAB`.
const SLIMS_SPELL_BACKSTAB: u32 = 15_582;

/// `SlimsFriendAi` state.
pub(crate) struct SlimsFriendAi {
    slowing_poison_ms: u32,
    backstab_ms: u32,
}

impl SlimsFriendAi {
    pub(super) fn new() -> Self {
        Self {
            slowing_poison_ms: 0,
            backstab_ms: 0,
        }
    }
}

// ---- `npc_rinji` (S7b escort-content) ----
/// Says (`hinterlands.cpp:37-43`).
pub(crate) const RINJI_SAY_FREE: i32 = 3787;
pub(crate) const RINJI_SAY_BY_OUTRUNNER: i32 = 3827;
pub(crate) const RINJI_SAY_HELP_1: i32 = 3862;
pub(crate) const RINJI_SAY_HELP_2: i32 = 3861;
pub(crate) const RINJI_SAY_COMPLETE: i32 = 3790;
pub(crate) const RINJI_SAY_PROGRESS_1: i32 = 3817;
pub(crate) const RINJI_SAY_PROGRESS_2: i32 = 3818;
/// `QUEST_RINJI_TRAPPED`.
pub(crate) const RINJI_QUEST_TRAPPED: u32 = 2742;
/// Ambush entries (`:46-47`).
pub(crate) const RINJI_NPC_RANGER: u32 = 2694;
pub(crate) const RINJI_NPC_OUTRUNNER: u32 = 2691;
/// `TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN` (= 2), 60s.
pub(crate) const RINJI_TEMPSUMMON_AMBUSH: u32 = 2;
/// Ambush spawn/move spots (`:57-59`).
pub(crate) const RINJI_AMBUSH_SPAWN: [[f32; 3]; 2] = [
    [191.296_2, -2_839.329_3, 107.388],
    [70.972_466, -2_848.674_8, 109.459],
];
pub(crate) const RINJI_AMBUSH_MOVETO: [[f32; 3]; 2] = [
    [166.630_38, -2_824.780_3, 108.153],
    [70.886_59, -2_874.335_4, 116.675],
];

/// `npc_rinjiAI` state (`:70-73`): outrunner latch, post-event
/// counter + timer, ambush spawn id.
pub(crate) struct RinjiAi {
    pub(super) by_outrunner: bool,
    pub(super) post_event_count: u32,
    pub(super) post_event_timer_ms: u32,
    pub(super) spawn_id: usize,
}

impl RinjiAi {
    pub(super) fn new() -> Self {
        Self {
            by_outrunner: false,
            post_event_count: 0,
            post_event_timer_ms: 3000,
            spawn_id: 0,
        }
    }
}

// ---- `npc_miran` (S7b escort-content) ----
/// Says (`loch_modan.cpp:38-41`).
pub(crate) const MIRAN_SAY_1: i32 = 510;
pub(crate) const MIRAN_SAY_2: i32 = 511;
pub(crate) const MIRAN_SAY_3: i32 = 498;
pub(crate) const MIRAN_SAY_DARK_IRON_DWARF: i32 = 1936;
/// `QUEST_PROTECTING_THE_SHIPMENT`, raider entry.
pub(crate) const MIRAN_QUEST_PROTECTING: u32 = 309;
pub(crate) const MIRAN_NPC_RAIDER: u32 = 2149;
/// Ambush spawn spots (`loch_modan.cpp:46`).
pub(crate) const MIRAN_AMBUSH_SPAWN: [[f32; 4]; 2] = [
    [-5691.93, -3745.91, 319.159, 2.21],
    [-5706.98, -3745.39, 318.728, 1.04],
];
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (= 1), 25s.
pub(crate) const MIRAN_TEMPSUMMON_RAIDER: u32 = 1;

/// `npc_miranAI` state (`:52`): live-raider count.
pub(crate) struct MiranAi {
    pub(super) dwarves: u8,
}

impl MiranAi {
    pub(super) fn new() -> Self {
        Self { dwarves: 0 }
    }
}

// ---- `npc_corporal_keeshan` (S7b escort-content) ----
/// Says (`redridge_mountains.cpp:43-47`; `SAY_1` lives in the
/// `script_hooks` accept arm).
pub(crate) const KEESHAN_SAY_2: i32 = 26;
pub(crate) const KEESHAN_SAY_3: i32 = 27;
pub(crate) const KEESHAN_SAY_4: i32 = 29;
pub(crate) const KEESHAN_SAY_5: i32 = 30;
/// `QUEST_MISSING_IN_ACTION`.
pub(crate) const KEESHAN_QUEST_MISSING: u32 = 219;
/// Spells (`:40-41`).
pub(crate) const KEESHAN_SPELL_MOCKING_BLOW: u32 = 21_008;
pub(crate) const KEESHAN_SPELL_SHIELD_BASH: u32 = 11_972;
/// `UNIT_STAND_STATE_SIT` (== 1) / `STAND` (== 0).
pub(crate) const KEESHAN_STAND_SIT: u8 = 1;
pub(crate) const KEESHAN_STAND_STAND: u8 = 0;

/// `npc_corporal_keeshan_escortAI` state (`:54-55`): combat timers.
pub(crate) struct KeeshanAi {
    pub(super) mocking_blow_timer_ms: u32,
    pub(super) shield_bash_timer_ms: u32,
}

impl KeeshanAi {
    pub(super) fn new() -> Self {
        Self {
            // `Reset` (also the ctor path): 5000 / 8000.
            mocking_blow_timer_ms: 5000,
            shield_bash_timer_ms: 8000,
        }
    }
}

// ---- `npc_deathstalker_erland` (S7b escort-content) ----
/// Says (`silverpine_forest.cpp:48-60`; `SAY_START_1`/faction live in
/// the `script_hooks` accept arm).
pub(crate) const ERLAND_SAY_START_2: i32 = 482;
pub(crate) const ERLAND_SAY_AGGRO_1: i32 = 543;
pub(crate) const ERLAND_SAY_AGGRO_2: i32 = 544;
pub(crate) const ERLAND_SAY_AGGRO_3: i32 = 541;
pub(crate) const ERLAND_SAY_END: i32 = 484;
pub(crate) const ERLAND_SAY_RANE: i32 = 534;
pub(crate) const ERLAND_SAY_RANE_REPLY: i32 = 535;
pub(crate) const ERLAND_SAY_CHECK_NEXT: i32 = 536;
pub(crate) const ERLAND_SAY_QUINN: i32 = 537;
pub(crate) const ERLAND_SAY_QUINN_REPLY: i32 = 539;
pub(crate) const ERLAND_SAY_BYE: i32 = 538;
/// `QUEST_ERLAND`, entries, escort faction.
pub(crate) const ERLAND_QUEST_ERLAND: u32 = 435;
pub(crate) const ERLAND_NPC_RANE: u32 = 1950;
pub(crate) const ERLAND_NPC_QUINN: u32 = 1951;

/// `npc_deathstalker_erlandAI` state (`:77-78`): tracked Rane/Quinn.
pub(crate) struct ErlandAi {
    pub(super) rane_guid: ObjectGuid,
    pub(super) quinn_guid: ObjectGuid,
}

impl ErlandAi {
    pub(super) fn new() -> Self {
        Self {
            rane_guid: ObjectGuid::EMPTY,
            quinn_guid: ObjectGuid::EMPTY,
        }
    }
}

// ---- `npc_watcher_selkin` (S7b escort-content) ----
/// `watcher_selkinAI` (`duskwood.cpp:254-266`): walk-off escort, no
/// hooks. Stateless.
pub(crate) struct SelkinAi;

impl SelkinAi {
    pub(super) fn new() -> Self {
        Self
    }
}

// ---- `npc_professor_phizzlethorpe` (S7b escort-content) ----
/// Says (`arathi_highlands.cpp:32-43`; `SAY_1` lives in the
/// `script_hooks` accept arm).
pub(crate) const PHIZ_SAY_2: i32 = 846;
pub(crate) const PHIZ_SAY_3: i32 = 847;
pub(crate) const PHIZ_EMOTE_4: i32 = 848;
pub(crate) const PHIZ_SAY_AGGRO: i32 = 859;
pub(crate) const PHIZ_SAY_5: i32 = 849;
pub(crate) const PHIZ_SAY_6: i32 = 850;
pub(crate) const PHIZ_SAY_7: i32 = 851;
pub(crate) const PHIZ_EMOTE_8: i32 = 889;
pub(crate) const PHIZ_SAY_9: i32 = 890;
/// `QUEST_SUNKEN_TREASURE`, surge entry.
pub(crate) const PHIZ_QUEST_SUNKEN: u32 = 665;
pub(crate) const PHIZ_NPC_VENGEFUL_SURGE: u32 = 2776;
/// `TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN` (= 2), 600s.
pub(crate) const PHIZ_TEMPSUMMON_SURGE: u32 = 2;

/// `npc_professor_phizzlethorpeAI` (`:51-58`): stateless.
pub(crate) struct PhizzlethorpeAi;

impl PhizzlethorpeAi {
    pub(super) fn new() -> Self {
        Self
    }
}

// ---- `npc_shakes_o_breen` (S7b escort-content) ----
/// Says (`arathi_highlands.cpp:123-129`; `YELL_1` lives in the
/// `script_hooks` accept arm).
pub(crate) const SHAKES_NAGA_YELL_1: i32 = 854;
pub(crate) const SHAKES_SAY_2: i32 = 863;
/// `QUEST_DEATH_FROM_BELOW`, naga entries.
pub(crate) const SHAKES_QUEST_DEATH: u32 = 667;
pub(crate) const SHAKES_NPC_RAIDER: u32 = 2595;
pub(crate) const SHAKES_NPC_SORCERESS: u32 = 2596;
/// Naga coords (`:131-136`).
pub(crate) const SHAKES_NAGA_COORDS: [[f32; 4]; 4] = [
    [-2154.049, -1969.738, 15.371, 5.54],
    [-2157.606, -1972.53, 15.552, 5.54],
    [-2157.533, -1968.904, 15.41, 5.54],
    [-2109.839, -2017.029, 6.008, 5.54],
];
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (= 1), 60s (`:185`).
pub(crate) const SHAKES_TEMPSUMMON_NAGA: u32 = 1;

/// `npc_shakes_o_breenAI` state (`:144-148`).
pub(crate) struct ShakesAi {
    pub(super) wave: u8,
    pub(super) naga_alive: u8,
    pub(super) event_timer_ms: u32,
    pub(super) player_check_timer_ms: u32,
}

impl ShakesAi {
    pub(super) fn new() -> Self {
        Self {
            wave: 0,
            naga_alive: 0,
            event_timer_ms: 20_000,
            player_check_timer_ms: 3000,
        }
    }
}

// ---- `npc_kinelory` (S7b escort-content) ----
/// Says/emotes (`arathi_highlands.cpp:297-308`; `SAY_START` lives in
/// the `script_hooks` accept arm).
pub(crate) const KIN_SAY_REACH_BOTTOM: i32 = 817;
pub(crate) const KIN_SAY_AGGRO_KINELORY: i32 = 897;
pub(crate) const KIN_SAY_AGGRO_JORELL: i32 = 896;
pub(crate) const KIN_SAY_WATCH_BACK: i32 = 818;
pub(crate) const KIN_EMOTE_BELONGINGS: i32 = 819;
pub(crate) const KIN_SAY_DATA_FOUND: i32 = 821;
pub(crate) const KIN_SAY_ESCAPE: i32 = 822;
pub(crate) const KIN_SAY_FINISH: i32 = 892;
pub(crate) const KIN_EMOTE_HAND_PACK: i32 = 891;
/// Spells, entries, quest (`:310-317`).
pub(crate) const KIN_SPELL_REJUVENATION: u32 = 3627;
pub(crate) const KIN_SPELL_BEAR_FORM: u32 = 4948;
pub(crate) const KIN_NPC_JORELL: u32 = 2733;
pub(crate) const KIN_NPC_QUAE: u32 = 2712;
pub(crate) const KIN_QUEST_HINTS: u32 = 660;

/// `npc_kineloryAI` state (`:321-324`): bear/heal timers.
pub(crate) struct KineloryAi {
    pub(super) bear_form_timer_ms: u32,
    pub(super) heal_timer_ms: u32,
}

impl KineloryAi {
    pub(super) fn new() -> Self {
        Self {
            bear_form_timer_ms: 5000,
            heal_timer_ms: 2000,
        }
    }
}

// ---- `npc_tapoke_slim_jahn` (S7b escort-content) ----
/// Says (`wetlands.cpp:39-43`).
pub(crate) const TAP_SAY_PROGRESS_1: i32 = 5827;
pub(crate) const TAP_SAY_FRIEND_2: i32 = 5828;
pub(crate) const TAP_SAY_PROGRESS_3: i32 = 1743;
pub(crate) const TAP_SAY_PROGRESS_4: i32 = 1744;
pub(crate) const TAP_SAY_MIKHAIL_5: i32 = 4169;
/// `QUEST_MISSING_DIPLOMAT_PART11`.
pub(crate) const TAP_QUEST_MISSING: u32 = 1249;
/// `NPC_MIKHAIL`, `NPC_SLIMS_FRIEND`.
pub(crate) const TAP_NPC_MIKHAIL: u32 = 4963;
pub(crate) const TAP_NPC_SLIMS_FRIEND: u32 = 4971;
/// Factions (`:47-51`).
pub(crate) const TAP_FACTION_FRIENDLY: u32 = 11;
pub(crate) const TAP_FACTION_FRIENDLY_TO_ALL: u32 = 35;
pub(crate) const TAP_FACTION_NEUTRAL: u32 = 189;
/// Spells (`:53-55`).
pub(crate) const TAP_SPELL_CALL_FRIENDS: u32 = 16_457;
pub(crate) const TAP_SPELL_PUMMEL: u32 = 12_555;
pub(crate) const TAP_SPELL_STEALTH: u32 = 6634;
/// Waypoints (`:65-66`).
pub(crate) const TAP_WP_MAILBOX: u32 = 3;
pub(crate) const TAP_WP_GATE: u32 = 9;
/// `EMOTE_ONESHOT_BEG` (= 20), `TALK` (= 53).
pub(crate) const TAP_EMOTE_BEG: u32 = 20;
pub(crate) const TAP_EMOTE_TALK: u32 = 53;

/// `npc_tapoke_slim_jahnAI` state (`:70-82`).
pub(crate) struct TapokeAi {
    pub(super) beaten: bool,
    pub(super) next_phase_delay_ms: u32,
    pub(super) dialog_phase: u8,
    pub(super) pummel_timer_ms: u32,
    pub(super) just_created: bool,
}

impl TapokeAi {
    pub(super) fn new() -> Self {
        Self {
            beaten: false,
            next_phase_delay_ms: 0,
            dialog_phase: 0,
            pummel_timer_ms: 1400,
            just_created: true,
        }
    }
}

// ---- `npc_stitches` (S7b escort-content) ----
/// Says/yells (`duskwood.cpp:375-386`).
pub(crate) const STIT_STITCHES_YELL_1: i32 = 277;
pub(crate) const STIT_STITCHES_YELL_2: i32 = 278;
pub(crate) const STIT_TOWNCRIER_YELL_1: i32 = 89;
pub(crate) const STIT_TOWNCRIER_YELL_2: i32 = 90;
pub(crate) const STIT_TOWNCRIER_YELL_3: i32 = 91;
pub(crate) const STIT_TOWNCRIER_YELL_4: i32 = 92;
pub(crate) const STIT_TOWNCRIER_YELL_5: i32 = 93;
/// `CUTFORD_YELL` (276) has no call site in the oracle.
/// Entries (`duskwood.cpp:374-382`; Dodds/Paige ride the Blomberg AI).
pub(crate) const STIT_NPC_TOWN_CRIER: u32 = 468;
pub(crate) const STIT_NPC_CUTFORD: u32 = 1436;
pub(crate) const STIT_NPC_HUTCHINS: u32 = 1001;
pub(crate) const STIT_NPC_BLOMBERG_ENTRY: u32 = 1000;
pub(crate) const STIT_NPC_SELKIN_ENTRY: u32 = 1100;
pub(crate) const STIT_SPELL_AURA_OF_ROT: u32 = 3106;
/// Watchman summon table (`:392-397`): entry, x, y, z, o.
pub(crate) const STIT_WATCHMAN: [(u32, f32, f32, f32, f32); 9] = [
    (1001, -10_912.09, -394.11, 41.11, 5.93),
    (1000, -10_909.53, -397.48, 41.14, 5.93),
    (1436, -10_910.27, -519.03, 52.99, 5.93),
    (1100, -10_618.22, -1185.36, 28.58, 5.93),
    (1099, -10_618.9, -1182.15, 28.57, 5.93),
    (1098, -10_616.64, -1181.67, 28.49, 5.93),
    (1101, -10_615.99, -1184.56, 28.46, 5.93),
    (1203, -10_574.31, -1179.06, 28.03, 3.05),
    (1204, -10_575.13, -1170.07, 28.25, 3.61),
];
/// Hutches/blomberg/catford staging points (`:501-533`).
pub(crate) const STIT_HUTCHINS_STAGE: [f32; 4] = [-10_905.52, -374.1, 39.88, 0.0];
/// Oracle literals keep f32 rounding bit-for-bit.
#[allow(clippy::excessive_precision)]
pub(crate) const STIT_BLOMBERG_STAGE: [f32; 4] = [-10_902.212, -375.488_5, 40.000_954, 0.0];
/// Oracle literals keep f32 rounding bit-for-bit.
#[allow(clippy::excessive_precision)]
pub(crate) const STIT_CUTFORD_STAGE: [f32; 3] = [-10_904.632, -425.087, 42.189_217];

/// `npc_stitchesAI` state (`:414-419`): watchman guids, coupled NPC
/// guids, aura/launch timers + latch.
pub(crate) struct StitchesAi {
    pub(super) watchmen: Vec<ObjectGuid>,
    pub(super) town_crier: ObjectGuid,
    pub(super) dodds: ObjectGuid,
    pub(super) paige: ObjectGuid,
    pub(super) sirra: ObjectGuid,
    pub(super) aura_of_rot_timer_ms: u32,
    pub(super) launch_timer_ms: u32,
    pub(super) launch_checked: bool,
}

impl StitchesAi {
    pub(super) fn new() -> Self {
        Self {
            watchmen: Vec::new(),
            town_crier: ObjectGuid::EMPTY,
            dodds: ObjectGuid::EMPTY,
            paige: ObjectGuid::EMPTY,
            sirra: ObjectGuid::EMPTY,
            aura_of_rot_timer_ms: 0,
            launch_timer_ms: 10_000,
            launch_checked: false,
        }
    }
}

// ---- `npc_kernobee` (S7b escort-content; follower half) ----
/// Says (`gnomeregan.cpp:650-654`; `SAY_KERNOBEE_START` 3881 and
/// `SAY_BOMB_START` 3927 live in the `script_hooks` accept arm).
pub(crate) const KERN_SAY_BOMB_SEE_END: i32 = 3949;
pub(crate) const KERN_SAY_SEE_END: i32 = 3948;
pub(crate) const KERN_SAY_END: i32 = 3929;
/// `QUEST_A_FINE_MESS`, bomb entry, explosion spell, end positions
/// (`:645-661`).
pub(crate) const KERN_QUEST_FINE_MESS: u32 = 2904;
pub(crate) const KERN_NPC_BOMB: u32 = 7897;
pub(crate) const KERN_SPELL_EXPLOSION: u32 = 27_745;
pub(crate) const KERN_POS_SEE_END: [f32; 3] = [-390.82, 42.34, -154.795];
pub(crate) const KERN_POS_END: [f32; 3] = [-330.92, -3.03, -152.85];
/// `UNIT_STAND_STATE_DEAD` (= 7).
pub(crate) const KERN_STAND_DEAD: u8 = 7;

/// `npc_kernobeeAI` state (`:692-704`): next-step machine + timers,
/// can-see-end latch, bomb guid.
pub(crate) struct KernobeeAi {
    pub(super) next_step: u8,
    pub(super) timer_ms: u32,
    pub(super) end_pos_timer_ms: u32,
    pub(super) can_see_end: bool,
    pub(super) bomb: ObjectGuid,
}

impl KernobeeAi {
    pub(super) fn new() -> Self {
        // The oracle ctor runs `QuestReset` (`:837-840`): step timer
        // 2000, end-pos timer 10000.
        Self {
            next_step: 0,
            timer_ms: 2000,
            end_pos_timer_ms: 10_000,
            can_see_end: false,
            bomb: ObjectGuid::EMPTY,
        }
    }
}

// ---- `npc_galen_goodward` ----
/// `QUEST_GALENS_ESCAPE` (`swamp_of_sorrows.cpp:37`).
pub(crate) const GALEN_QUEST_GALENS_ESCAPE: u32 = 1_393;
/// `GO_GALENS_CAGE` (`:39`).
pub(crate) const GALEN_GO_GALENS_CAGE: u32 = 37_118;
/// `FACTION_ESCORT_N_NEUTRAL_ACTIVE` (`QuestAccept`
/// sets 495 via `SetFactionTemporary`; the commented
/// `SetFactionTemplateId` arm is not applied).
pub(crate) const GALEN_FACTION_ESCORT_ACTIVE: u32 = 495;
/// Caged-door lookup radius (`INTERACTION_DISTANCE`).
pub(crate) const GALEN_CAGE_RADIUS: f32 = 5.0;

/// `GalenGoodwardAi` state (`swamp_of_sorrows.cpp:49-60`):
/// caged-door guid + periodic-say timer. The escort
/// state itself lives in `Map::escorts`.
pub(crate) struct GalenGoodwardAi {
    pub(super) cage_guid: ObjectGuid,
    pub(super) periodic_say_ms: u32,
}

impl GalenGoodwardAi {
    pub(super) fn new() -> Self {
        Self {
            cage_guid: ObjectGuid::EMPTY,
            periodic_say_ms: 6_000,
        }
    }
}

// ---- `impl Map` creature-script bodies ----

impl Map {
    /// `npc_twilight_corrupterAI` state accessor.
    fn twilight_corrupter_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut TwilightCorrupterAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::TwilightCorrupter(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_watcher_blombergAI` state accessor.
    fn watcher_blomberg_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WatcherBlombergAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::WatcherBlomberg(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_commander_felstromAI` state accessor.
    fn commander_felstrom_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut CommanderFelstromAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::CommanderFelstrom(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_sirra_vonindiAI` state accessor.
    fn sirra_vonindi_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SirraVonindiAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::SirraVonindi(s)) => Some(s),
            _ => None,
        }
    }

    /// `twilight_corrupter_reset`.
    pub(super) fn twilight_corrupter_reset(&mut self, guid: ObjectGuid) {
        let soul = self.rng.urand(6000, 18_000);
        let nightmare = self.rng.urand(10_000, 20_000);
        if let Some(s) = self.twilight_corrupter_state_mut(guid) {
            s.soul_corruption_timer_ms = soul;
            s.creature_of_nightmare_timer_ms = nightmare;
            s.check_timer_ms = 1000;
            s.nightmare_player = ObjectGuid::EMPTY;
            s.nightmare_aggro = 0.0;
            s.engaged = false;
            s.player_guids.fill(ObjectGuid::EMPTY);
        }
    }

    /// `twilight_corrupter_aggro`.
    pub(super) fn twilight_corrupter_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let say = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::TwilightCorrupter(s)) if !s.engaged),
        );
        if say {
            self.do_script_text(DUSK_AGGRO_TEXT, guid, None, -1);
            if let Some(s) = self.twilight_corrupter_state_mut(guid) {
                s.engaged = true;
            }
        }
    }

    /// `twilight_corrupter_fill_player_list`.
    /// Quirk: no `break` in the inner loop, so one threat entry
    /// fills every empty slot.
    fn twilight_corrupter_fill_player_list(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.twilight_corrupter_state_mut(guid) {
            s.player_guids.fill(ObjectGuid::EMPTY);
        }
        let mut players = Vec::new();
        if let Some(ai) = self.ai.get(&guid) {
            for h in ai.threat.threat_list() {
                let t = mangos_threat::HostileRef::target(h);
                if t.is_player() {
                    players.push(t);
                }
            }
        }
        for t in players {
            if let Some(s) = self.twilight_corrupter_state_mut(guid) {
                for slot in &mut s.player_guids {
                    if *slot == ObjectGuid::EMPTY {
                        *slot = t;
                    }
                }
            }
        }
    }

    /// `twilight_corrupter_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn twilight_corrupter_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let soul_due = {
            let Some(s) = self.twilight_corrupter_state_mut(guid) else {
                return;
            };
            if s.soul_corruption_timer_ms < diff_ms {
                true
            } else {
                s.soul_corruption_timer_ms -= diff_ms;
                false
            }
        };
        // Self-cast (`DoCastSpellIfCan(m_creature, ...)`); the
        // drive `victim` is unused here.
        let _ = victim;
        if soul_due
            && self.do_cast_spell_if_can(guid, DUSK_SPELL_SOUL_CORRUPTION, CastTarget::SelfCast)
        {
            let next = self.rng.urand(20_000, 30_000);
            if let Some(s) = self.twilight_corrupter_state_mut(guid) {
                s.soul_corruption_timer_ms = next;
            }
        }
        let nightmare = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::TwilightCorrupter(s)) => Some(s.nightmare_player),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if nightmare != ObjectGuid::EMPTY {
            let gone = self.player(nightmare).is_none();
            if gone {
                if let Some(s) = self.twilight_corrupter_state_mut(guid) {
                    s.nightmare_player = ObjectGuid::EMPTY;
                    s.nightmare_aggro = 0.0;
                }
            } else if !self.bot_has_aura(nightmare, DUSK_SPELL_CREATURE_OF_NIGHTMARE) {
                let aggro = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::TwilightCorrupter(s)) => Some(s.nightmare_aggro),
                        _ => None,
                    })
                    .unwrap_or(0.0);
                // `modify_threat_percent(pTarget, -100)` then
                // `addThreatDirectly(pTarget, CoNPlayerAggro)`.
                self.modify_threat_percent_of(guid, nightmare, -100);
                // REMAINDER: no direct-threat helper; `add_threat` adds
                // through the generic path.
                self.add_threat(guid, nightmare, aggro);
                if let Some(s) = self.twilight_corrupter_state_mut(guid) {
                    s.nightmare_player = ObjectGuid::EMPTY;
                    s.nightmare_aggro = 0.0;
                }
            }
        }
        let nightmare_due = {
            let Some(s) = self.twilight_corrupter_state_mut(guid) else {
                return;
            };
            if s.creature_of_nightmare_timer_ms < diff_ms {
                true
            } else {
                s.creature_of_nightmare_timer_ms -= diff_ms;
                false
            }
        };
        if nightmare_due {
            let target = self.select_attacking_target(guid, 0, 0, DUSK_SELECT_FLAG_NO_TOTEM);
            if let Some(target) = target
                && target.is_player()
            {
                let aggro = self.threat_on(guid, target);
                if let Some(s) = self.twilight_corrupter_state_mut(guid) {
                    s.nightmare_player = target;
                    s.nightmare_aggro = aggro;
                }
                if self.do_cast_spell_if_can(
                    guid,
                    DUSK_SPELL_CREATURE_OF_NIGHTMARE,
                    CastTarget::Unit(target),
                ) {
                    let next = self.rng.urand(35_000, 40_000);
                    if let Some(s) = self.twilight_corrupter_state_mut(guid) {
                        s.creature_of_nightmare_timer_ms = next;
                    }
                }
            }
        }
        let check_due = {
            let Some(s) = self.twilight_corrupter_state_mut(guid) else {
                return;
            };
            if s.check_timer_ms < diff_ms {
                true
            } else {
                s.check_timer_ms -= diff_ms;
                false
            }
        };
        if check_due {
            self.twilight_corrupter_fill_player_list(guid);
            // Soul sweep : each tracked
            // player present-but-dead gets the soul emote plus the
            // swell self-cast, then its slot clears.
            let dead: Vec<ObjectGuid> = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::TwilightCorrupter(s)) => Some(s.player_guids.to_vec()),
                    _ => None,
                })
                .unwrap_or_default()
                .into_iter()
                .filter(|t| !t.is_empty() && self.player(*t).is_some() && !self.unit_is_alive(*t))
                .collect();
            for t in &dead {
                let line = format!(
                    "Twilight Corrupter squeezes the last bit of life out of {} and swallows their soul.",
                    self.object_name(*t)
                );
                self.monster_say_text(guid, MonsterSayKind::TextEmote, &line, None);
                let _ = self.cast_spell(
                    guid,
                    DUSK_SPELL_SWELL_OF_SOULS,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
            if let Some(s) = self.twilight_corrupter_state_mut(guid) {
                for d in &dead {
                    if let Some(slot) = s.player_guids.iter_mut().find(|g| *g == d) {
                        *slot = ObjectGuid::EMPTY;
                    }
                }
                s.check_timer_ms = 1000;
            }
        }
    }

    /// `watcher_blomberg_reset` + `ResetCreature` fold
    /// (`duskwood.cpp:202-216`, S19e, disposition i).
    pub(super) fn watcher_blomberg_reset(&mut self, guid: ObjectGuid) {
        self.set_walk(guid, false);
        self.watcher_blomberg_reset_creature(guid);
    }

    /// `watcher_blomberg_reset_creature`
    /// (`duskwood.cpp:212-216`, S19e, disposition i).
    fn watcher_blomberg_reset_creature(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.watcher_blomberg_state_mut(guid) {
            s.engaged = false;
            s.say_timer_ms = 3000;
        }
    }

    /// `watcher_blomberg_update`.
    /// The yell/escort block runs out of combat, before the base
    /// base `update_ai` (unmodeled).
    pub(super) fn watcher_blomberg_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let engaged = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::WatcherBlomberg(s)) if s.engaged),
        );
        if !engaged {
            let due = {
                let Some(s) = self.watcher_blomberg_state_mut(guid) else {
                    return;
                };
                if s.say_timer_ms < diff_ms {
                    true
                } else {
                    s.say_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                // Warn call.
                self.monster_say_text(
                    guid,
                    MonsterSayKind::Say,
                    "The abomination is coming! Dodds! Paige! Come here and help us!",
                    None,
                );
                if let Some(s) = self.watcher_blomberg_state_mut(guid) {
                    s.engaged = true;
                }
                if let Some(dodds) =
                    self.nearest_creature_with_entry(guid, DUSK_NPC_WATCHER_DODDS, 200.0)
                {
                    if let Some(s) = self.watcher_blomberg_state_mut(guid) {
                        s.dodds = dodds;
                    }
                    self.creature_move_point(
                        dodds,
                        0,
                        Position::new(-10_903.04, -377.539_1, 40.065_773, 0.0),
                        DUSK_MOVE_PATHFINDING,
                        0.0,
                        1.19,
                    );
                }
                if let Some(paige) =
                    self.nearest_creature_with_entry(guid, DUSK_NPC_WATCHER_PAIGE, 200.0)
                {
                    if let Some(s) = self.watcher_blomberg_state_mut(guid) {
                        s.paige = paige;
                    }
                    self.creature_move_point(
                        paige,
                        0,
                        Position::new(-10_906.222, -375.957_2, 39.960_278, 0.0),
                        DUSK_MOVE_PATHFINDING,
                        0.0,
                        1.19,
                    );
                }
            }
        }
        // `update_ai(uiDiff)` base.
    }

    /// `commander_felstrom_reset`.
    pub(super) fn commander_felstrom_reset(&mut self, guid: ObjectGuid) {
        // `ForceValuesUpdateAtIndex(UNIT_DYNAMIC_FLAGS)`
        // (`duskwood.cpp:280-285`, S19e, disposition i).
        self.touch_dynflags(guid);
        if let Some(s) = self.commander_felstrom_state_mut(guid) {
            s.suicide_timer_ms = 1500;
            s.suicide = false;
        }
    }

    /// `commander_felstrom_just_died`.
    #[allow(clippy::unused_self)]
    pub(super) fn commander_felstrom_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // Recorded deviation (S19e, duskwood.cpp:287-291): the
        // killer-entry check (`== 771`) + `SetLootRecipient(nullptr)`
        // needs the killer guid, which the just-died hook does not
        // pass (`creature_script_just_died` drops `killer` before the
        // `CommanderFelstrom` arm in content.rs).
    }

    /// `commander_felstrom_update`.
    pub(super) fn commander_felstrom_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let due = {
            let Some(s) = self.commander_felstrom_state_mut(guid) else {
                return;
            };
            if s.suicide_timer_ms < diff_ms {
                true
            } else {
                s.suicide_timer_ms -= diff_ms;
                false
            }
        };
        if due && self.creature_health_percent(guid) <= 10.0 {
            let armed = self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::CommanderFelstrom(s)) if !s.suicide),
            );
            // REMAINDER: casts triggered (`DoCastSpellIfCan(...,
            // 3488, true)`); the shared helper issues untriggered casts.
            if armed
                && self.do_cast_spell_if_can(guid, DUSK_SPELL_SUICIDE, CastTarget::SelfCast)
                && let Some(s) = self.commander_felstrom_state_mut(guid)
            {
                s.suicide = true;
            }
        }
    }

    /// `sirra_vonindi_reset` (empty) + `ResetCreature` fold
    /// (`duskwood.cpp:330-341`, S19e, disposition i).
    pub(super) fn sirra_vonindi_reset(&mut self, guid: ObjectGuid) {
        self.sirra_vonindi_reset_creature(guid);
    }

    /// `sirra_vonindi_reset_creature` (`duskwood.cpp:336-341`,
    /// S19e, disposition i).
    fn sirra_vonindi_reset_creature(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sirra_vonindi_state_mut(guid) {
            s.can_summon = false;
            s.timer_ms = 3000;
        }
    }

    /// `sirra_vonindi_stitches_died` (S19e, disposition ii):
    /// wired — called from the update path below
    /// (`cai_ek_zones.rs:4854`).
    fn sirra_vonindi_stitches_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sirra_vonindi_state_mut(guid) {
            // `10 * MINUTE * IN_MILLISECONDS`.
            s.timer_ms = 600_000;
            s.stitches = ObjectGuid::EMPTY;
        }
    }

    /// `sirra_vonindi_summon_stitches` (S19e, disposition ii):
    /// wired — `QuestRewarded_npc_sirra_vonindi` glue called from
    /// `gossip/script_hooks.rs:935`; the `LaunchStitches` cross-AI
    /// wiring stays a narrowed remainder (see body note).
    pub(crate) fn sirra_vonindi_summon_stitches(&mut self, guid: ObjectGuid) -> bool {
        let (stitches, can_summon) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::SirraVonindi(s)) => Some((s.stitches, s.can_summon)),
                _ => None,
            })
            .unwrap_or((ObjectGuid::EMPTY, false));
        if self.creatures.contains_key(&stitches) {
            return false;
        }
        if !can_summon {
            return false;
        }
        let created = self.summon_creature(
            DUSK_NPC_STITCHES,
            Position::new(-10_277.63, 54.27, 42.2, 4.22),
            guid,
            RFD_TEMPSUMMON_DEAD_DESPAWN,
            0,
        );
        // Stitches summon: scale 2.0, implemented below; the `bActive`
        // summon flag has no `SummonState` bit (active-object update
        // unmodeled).
        if let Some(created) = created {
            let _ =
                self.object_set_float_value(created, u32::from(offsets::OBJECT_FIELD_SCALE_X), 2.0);
            if let Some(s) = self.sirra_vonindi_state_mut(guid) {
                s.can_summon = false;
                s.stitches = created;
            }
            // `LaunchStitches` (`duskwood.cpp:648-661`; S7b).
            self.stitches_launch(created, guid);
            return true;
        }
        false
    }

    /// `sirra_vonindi_update`.
    /// Out-of-combat summon timer only; then runs the
    /// base `update_ai` base (unmodeled).
    pub(super) fn sirra_vonindi_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (stitches, can_summon) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::SirraVonindi(s)) => Some((s.stitches, s.can_summon)),
                _ => None,
            })
            .unwrap_or((ObjectGuid::EMPTY, false));
        if stitches == ObjectGuid::EMPTY && !can_summon {
            let due = {
                let Some(s) = self.sirra_vonindi_state_mut(guid) else {
                    return;
                };
                if s.timer_ms < diff_ms {
                    true
                } else {
                    s.timer_ms -= diff_ms;
                    false
                }
            };
            if due && let Some(s) = self.sirra_vonindi_state_mut(guid) {
                s.can_summon = true;
            }
        }
        // `update_ai(uiDiff)` base.
    }

    /// `npc_eris_havenfireAI` state accessor.
    fn eris_havenfire_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ErisHavenfireAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::ErisHavenfire(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_eris_havenfireAI` quest-player lookup.
    fn eris_player(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        let p = self.ai.get(&guid).and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::ErisHavenfire(s)) => Some(s.player),
            _ => None,
        })?;
        if p == ObjectGuid::EMPTY {
            None
        } else {
            Some(p)
        }
    }

    /// `eris_havenfire_reset`.
    pub(super) fn eris_havenfire_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.eris_havenfire_state_mut(guid) {
            s.wave = 0;
            s.villager_died = 0;
            s.villager_survived = 0;
            s.quest_started = false;
            s.cleaner_spawn = false;
            s.wave_timer_ms = [10_000, 110_000];
            s.buff_timer_ms = 100_000;
            s.archer_timer_ms = [5000; 8];
            s.archer_guids = [ObjectGuid::EMPTY; 8];
            s.villager_guids = [ObjectGuid::EMPTY; 50];
            s.death_post_guids = [ObjectGuid::EMPTY; 14];
        }
        // S5/D19 recorded deviation (open marker closed):
        // `EnableMoveInLosEvent` (`Creature.h:507`) only flips
        // unit states (`UnitDefines.h:430-432`), not a
        // motion-master arm. Rust models none of those states
        // and arms MLOS statically per script type;
        // `ErisHavenfire` is in
        // `creature_script_has_move_in_line_of_sight`, so the
        // drive already delivers it. S7 owns any drive change.
    }

    /// `eris_havenfire_attacked_by`
    /// empty; routed via `creature_script_attacked_by`).
    #[allow(clippy::unused_self)]
    pub(super) fn eris_havenfire_attacked_by(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `eris_havenfire_move_in_line_of_sight`
    /// (; routed via `creature_script_move_in_line_of_sight`).
    pub(super) fn eris_havenfire_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        let (started, cleaner, player) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ErisHavenfire(s)) => {
                    Some((s.quest_started, s.cleaner_spawn, s.player))
                }
                _ => None,
            })
            .unwrap_or((false, true, ObjectGuid::EMPTY));
        if !started || cleaner {
            return;
        }
        // Pet branch (`IsPet`, `who != m_playerGUID || IsPet`;
        // `eastern_plaguelands.cpp:179-195`, S19e, disposition i).
        if !self.is_pet(who) && (self.player(who).is_none() || who == player) {
            return;
        }
        if let Some(cleaner) = self.summon_creature(
            ERIS_NPC_CLEANER,
            Position::new(3_358.11, -3_049.806, 166.226, 1.87),
            guid,
            TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
            1000,
        ) {
            self.enter_combat(cleaner, who);
            self.creature_move_chase(cleaner, who, 0.0, 0.0);
            if let Some(s) = self.eris_havenfire_state_mut(guid) {
                s.quest_started = false;
                s.cleaner_spawn = true;
            }
            let player = self.eris_player(guid);
            self.eris_havenfire_fail_event(guid, player, false);
        }
    }

    /// `eris_havenfire_set_attack`
    ///.
    #[allow(clippy::cast_precision_loss)]
    fn eris_havenfire_set_attack(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        let me = self.unit_position(guid).unwrap_or_default();
        let mut mobs = Vec::new();
        for (g, c) in &self.creatures {
            if !matches!(c.info.entry, ERIS_NPC_PEASANT_0 | ERIS_NPC_PEASANT_1) {
                continue;
            }
            if !self.unit_is_alive(*g) {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 100.0 * 100.0 {
                    mobs.push(*g);
                }
            }
        }
        for mob in mobs {
            let threat = self.rng.urand(100, 200) as f32;
            self.add_threat(summoned, mob, threat);
        }
        if let Some(player) = self.eris_player(guid) {
            if self.unit_is_alive(player) {
                self.add_threat(summoned, player, 50.0);
                // Recorded deviation (S19e,
                // eastern_plaguelands.cpp:197-228): no player
                // combat-timer seam on `Map`, so `SetCombatTimer(1500)`
                // and the `SendMeleeAttackStop/Start` wire packets have
                // no helper; the threat + chase below is the
                // reachable remainder.
                if self.rng.urand(0, 3) > 0 {
                    self.add_threat(summoned, player, 200.0);
                    // `Clear(false)`.
                    self.motion_clear(summoned);
                    self.creature_move_chase(summoned, player, 0.0, 0.0);
                }
            }
        }
    }

    /// `eris_havenfire_despawn_all`
    ///.
    fn eris_havenfire_despawn_all(&mut self, guid: ObjectGuid) {
        let me = self.unit_position(guid).unwrap_or_default();
        let mut dead = Vec::new();
        for (g, c) in &self.creatures {
            if !matches!(
                c.info.entry,
                ERIS_NPC_PEASANT_0 | ERIS_NPC_PEASANT_1 | ERIS_NPC_WARRIOR | ERIS_NPC_ARCHER
            ) {
                continue;
            }
            if !self.unit_is_alive(*g) {
                continue;
            }
            if let Some(p) = self.object_position(*g) {
                let dx = p.x - me.x;
                let dy = p.y - me.y;
                if dx * dx + dy * dy <= 150.0 * 150.0 {
                    dead.push(*g);
                }
            }
        }
        for g in dead {
            // `forced_despawn`.
            self.despawn_creature_now(g, 0);
        }
        let posts: Vec<ObjectGuid> = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ErisHavenfire(s)) => Some(s.death_post_guids.to_vec()),
                _ => None,
            })
            .unwrap_or_default();
        for go in posts {
            if go != ObjectGuid::EMPTY {
                self.despawn_gameobject_now(go);
            }
        }
        if let Some(s) = self.eris_havenfire_state_mut(guid) {
            s.death_post_guids = [ObjectGuid::EMPTY; 14];
        }
    }

    /// `eris_havenfire_just_summoned`
    ///.
    pub(super) fn eris_havenfire_just_summoned(&mut self, guid: ObjectGuid, summoned: ObjectGuid) {
        let entry = self.creatures.get(&summoned).map(|c| c.info.entry);
        match entry {
            Some(ERIS_NPC_ARCHER) => {
                self.unit_set_byte(summoned, offsets::UNIT_FIELD_BYTES_2, 0, ERIS_SHEATH_RANGED);
                if let Some(s) = self.eris_havenfire_state_mut(guid) {
                    let mut j: usize = 0;
                    while s.archer_guids[j] != ObjectGuid::EMPTY && j < 7 {
                        j += 1;
                    }
                    s.archer_guids[j] = summoned;
                }
            }
            Some(ERIS_NPC_WARRIOR) => {
                self.eris_havenfire_set_attack(guid, summoned);
            }
            Some(ERIS_NPC_PEASANT_1) => {
                // REMAINDER: triggered cast
                // (`CastSpell(summoned, SEETHING_PLAGUE, true)`);
                // implemented as the aura path.
                self.apply_aura_by_id(summoned, ERIS_SPELL_SEETHING_PLAGUE, summoned);
                if let Some(s) = self.eris_havenfire_state_mut(guid) {
                    let mut j: usize = 0;
                    while s.villager_guids[j] != ObjectGuid::EMPTY && j < 49 {
                        j += 1;
                    }
                    if j < 50 {
                        s.villager_guids[j] = summoned;
                    }
                }
                let flags = self.object_get_field(summoned, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    summoned,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags | ERIS_UNIT_FLAG_PVP,
                );
            }
            Some(ERIS_NPC_PEASANT_0) => {
                if let Some(s) = self.eris_havenfire_state_mut(guid) {
                    let mut j: usize = 0;
                    while s.villager_guids[j] != ObjectGuid::EMPTY && j < 49 {
                        j += 1;
                    }
                    if j < 50 {
                        s.villager_guids[j] = summoned;
                    }
                }
                let flags = self.object_get_field(summoned, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    summoned,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags | ERIS_UNIT_FLAG_PVP,
                );
            }
            _ => {}
        }
    }

    /// `eris_havenfire_summoned_movement_inform`
    /// (; routed via `creature_script_summoned_movement_inform`).
    pub(super) fn eris_havenfire_summoned_movement_inform(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
        point_id: u32,
    ) {
        let entry = self.creatures.get(&summoned).map(|c| c.info.entry);
        if !matches!(entry, Some(ERIS_NPC_PEASANT_0 | ERIS_NPC_PEASANT_1)) {
            return;
        }
        if point_id != ERIS_POINT_END_EVENT {
            return;
        }
        let survived = {
            let Some(s) = self.eris_havenfire_state_mut(guid) else {
                return;
            };
            s.villager_survived += 1;
            s.villager_survived
        };
        match self.rng.urand(0, 14) {
            0 => self.do_script_text(ERIS_SAY_PEASANT_END_1, summoned, None, -1),
            1 => self.do_script_text(ERIS_SAY_PEASANT_END_2, summoned, None, -1),
            2 => self.do_script_text(ERIS_SAY_PEASANT_END_3, summoned, None, -1),
            3 => self.do_script_text(ERIS_SAY_PEASANT_END_4, summoned, None, -1),
            _ => {}
        }
        if let Some(s) = self.eris_havenfire_state_mut(guid) {
            let mut j: usize = 0;
            while s.villager_guids[j] != summoned && j < 49 {
                j += 1;
            }
            if j < 50 {
                s.villager_guids[j] = ObjectGuid::EMPTY;
            }
        }
        // `forced_despawn`.
        self.despawn_creature_now(summoned, 0);
        if survived >= 50 {
            let player = self.eris_player(guid);
            self.eris_havenfire_complete_event(guid, player);
        }
    }

    /// `eris_havenfire_summoned_creature_just_died`
    ///.
    pub(super) fn eris_havenfire_summoned_creature_just_died(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) {
        let entry = self.creatures.get(&victim).map(|c| c.info.entry);
        if matches!(entry, Some(ERIS_NPC_PEASANT_0 | ERIS_NPC_PEASANT_1)) {
            let died = {
                let Some(s) = self.eris_havenfire_state_mut(guid) else {
                    return;
                };
                s.villager_died
            };
            if (died as usize) < ERIS_DEATH_POST_SPAWNS_COUNT {
                let spawn = ERIS_DEATH_POST_SPAWNS[died as usize];
                // `SummonGameObject(spawn.0..spawn.8, 1200000, false)`: the long
                // lifetime kept exact.
                if let Some(post) = self.summon_gameobject(
                    guid,
                    spawn.0,
                    Position::new(spawn.1, spawn.2, spawn.3, spawn.4),
                    [spawn.5, spawn.6, spawn.7, spawn.8],
                    1_200_000,
                    false,
                ) {
                    if let Some(s) = self.eris_havenfire_state_mut(guid)
                        && let Some(slot) = s.death_post_guids.get_mut(died as usize)
                    {
                        *slot = post;
                    }
                }
            }
            let died = {
                let Some(s) = self.eris_havenfire_state_mut(guid) else {
                    return;
                };
                s.villager_died += 1;
                s.villager_died
            };
            if died >= 15 {
                let player = self.eris_player(guid);
                self.eris_havenfire_fail_event(guid, player, true);
            }
        }
        if let Some(s) = self.eris_havenfire_state_mut(guid) {
            let mut j: usize = 0;
            while s.villager_guids[j] != victim && j < 49 {
                j += 1;
            }
            if j < 50 {
                s.villager_guids[j] = ObjectGuid::EMPTY;
            }
        }
    }

    /// `eris_havenfire_fail_event`
    ///.
    fn eris_havenfire_fail_event(
        &mut self,
        guid: ObjectGuid,
        player: Option<ObjectGuid>,
        npc_despawn: bool,
    ) {
        // Quest check (`GetQuestStatus(7622) == QUEST_STATUS_INCOMPLETE`) +
        // `FailQuest(7622)` (`eastern_plaguelands.cpp:344-347`, S19e,
        // disposition i).
        if let Some(player) = player
            && self
                .players
                .get(&player)
                .is_some_and(|e| e.player.quest_status(7622) == 3)
        {
            self.fail_quest(player, 7622);
        }
        if self.rng.urand(0, 1) == 1 {
            self.do_script_text(ERIS_SAY_ERIS_FAIL_1, guid, None, -1);
        } else {
            self.do_script_text(ERIS_SAY_ERIS_FAIL_2, guid, None, -1);
        }
        if let Some(light) = self.nearest_gameobject_with_entry(guid, ERIS_GO_LIGHT, 100.0) {
            // `add_object_to_remove_list`
            //.
            self.despawn_gameobject_now(light);
        }
        // `CombatStop`.
        self.combat_stop(guid, false);
        self.eris_havenfire_despawn_all(guid);
        if npc_despawn {
            // `disappear_and_die`.
            self.despawn_creature_now(guid, 0);
        } else {
            self.eris_havenfire_reset(guid);
        }
    }

    /// `eris_havenfire_begin_event` (quest-accept entry).
    pub(crate) fn eris_havenfire_begin_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if let Some(s) = self.eris_havenfire_state_mut(guid) {
            s.wave = 0;
            s.villager_died = 0;
            s.villager_survived = 0;
            s.cleaner_spawn = false;
            s.quest_started = true;
            s.player = player;
            s.wave_timer_ms = [10_000, 100_000];
            s.buff_timer_ms = 95_000;
            s.archer_timer_ms = [5000; 8];
            s.archer_guids = [ObjectGuid::EMPTY; 8];
            s.villager_guids = [ObjectGuid::EMPTY; 50];
        }
        for a in ERIS_EVENT
            .iter()
            .skip(ERIS_POS_ARCHER_SPAWN0)
            .take(ERIS_POS_END - ERIS_POS_ARCHER_SPAWN0)
        {
            self.summon_creature(
                ERIS_NPC_ARCHER,
                Position::new(a[0], a[1], a[2], a[3]),
                guid,
                RFD_TEMPSUMMON_DEAD_DESPAWN,
                0,
            );
        }
        if self
            .nearest_gameobject_with_entry(guid, ERIS_GO_LIGHT, 100.0)
            .is_none()
        {
            // `SummonGameObject(GO_LIGHT, 3327.0, -2970.0, 160.034,
            // 5.2135, ...)` : permanent.
            self.summon_gameobject(
                guid,
                ERIS_GO_LIGHT,
                Position::new(3327.0, -2970.0, 160.034, 5.213_5),
                [0.0; 4],
                0,
                false,
            );
        }
    }

    /// `eris_havenfire_generate_wave_number`
    ///.
    fn eris_havenfire_generate_wave_number(&mut self, guid: ObjectGuid, peasants: bool) -> u32 {
        let wave = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ErisHavenfire(s)) => Some(s.wave),
                _ => None,
            })
            .unwrap_or(0);
        if wave > 4 && peasants {
            return 0;
        }
        if peasants {
            if wave == 3 {
                13
            } else if wave == 4 {
                16
            } else {
                12
            }
        } else {
            self.rng.urand(2, 6)
        }
    }

    /// `eris_havenfire_new_wave`
    ///.
    fn eris_havenfire_new_wave(&mut self, guid: ObjectGuid, peasants: bool) {
        let count = self.eris_havenfire_generate_wave_number(guid, peasants);
        let rnd = self.rng.urand(1, 4);
        // `NewWave` (`eastern_plaguelands.cpp:397-444`): per-head
        // `GetRandomPoint` (6.0 around `POS_PEASANT_SPAWN` / 5.0 around
        // warrior anchors 2..=4) + `SummonCreature`
        // (`TEMPSUMMON_DEAD_DESPAWN`, 0); the first summoned peasant bumps
        // `m_wave` and yells one of `SAY_PEASANT_SPAWN_*`.
        let mut yell = false;
        for i in 0..count {
            let (entry, radius, anchor) = if peasants {
                let entry = if i >= rnd {
                    ERIS_NPC_PEASANT_0
                } else {
                    ERIS_NPC_PEASANT_1
                };
                (entry, 6.0, ERIS_EVENT[ERIS_POS_PEASANT_SPAWN])
            } else {
                #[allow(clippy::cast_possible_truncation)] // `urand(2, 4)` fits
                let w = self.rng.urand(2, 4) as usize;
                (ERIS_NPC_WARRIOR, 5.0, ERIS_EVENT[w])
            };
            let center = Position::new(anchor[0], anchor[1], anchor[2], anchor[3]);
            let at = self.random_point(center, radius).unwrap_or(center);
            if let Some(created) = self.summon_creature(
                entry,
                Position::new(at.x, at.y, at.z, 0.0),
                guid,
                RFD_TEMPSUMMON_DEAD_DESPAWN,
                0,
            ) {
                if peasants && !yell {
                    yell = true;
                    if let Some(s) = self.eris_havenfire_state_mut(guid) {
                        s.wave += 1;
                    }
                    let say = match self.rng.urand(0, 3) {
                        0 => ERIS_SAY_PEASANT_SPAWN_1,
                        1 => ERIS_SAY_PEASANT_SPAWN_2,
                        2 => ERIS_SAY_PEASANT_SPAWN_3,
                        _ => ERIS_SAY_PEASANT_SPAWN_4,
                    };
                    self.do_script_text(say, created, None, -1);
                }
            }
        }
    }

    /// `eris_havenfire_complete_event`
    ///.
    fn eris_havenfire_complete_event(&mut self, guid: ObjectGuid, player: Option<ObjectGuid>) {
        // Quest check (`GetQuestStatus(7622) == QUEST_STATUS_INCOMPLETE`) +
        // `AreaExploredOrEventHappens(7622)`
        // (`eastern_plaguelands.cpp:466-472`, S19e, disposition i).
        if let Some(player) = player
            && self
                .players
                .get(&player)
                .is_some_and(|e| e.player.quest_status(7622) == 3)
        {
            self.area_explored_or_event_happens(player, 7622);
        }
        self.do_script_text(ERIS_SAY_ERIS_END, guid, None, -1);
        if let Some(light) = self.nearest_gameobject_with_entry(guid, ERIS_GO_LIGHT, 30.0) {
            self.despawn_gameobject_now(light);
        }
        // `CombatStop`.
        self.combat_stop(guid, false);
        self.eris_havenfire_despawn_all(guid);
        self.eris_havenfire_reset(guid);
    }

    /// `eris_havenfire_update`
    ///.
    #[allow(clippy::too_many_lines)]
    pub(super) fn eris_havenfire_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let (started, cleaner) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ErisHavenfire(s)) => {
                    Some((s.quest_started, s.cleaner_spawn))
                }
                _ => None,
            })
            .unwrap_or((false, true));
        if !started || cleaner {
            return;
        }
        // Recorded deviation (S19e, eastern_plaguelands.cpp:486-494):
        // no player combat-timer seam on `Map`, so
        // `SetCombatTimer(1500)` (keeps the quest player in combat)
        // has no helper; the wave timers below carry the event.
        let _ = self.eris_player(guid);
        for i in 0..2 {
            let due = {
                let Some(s) = self.eris_havenfire_state_mut(guid) else {
                    return;
                };
                if s.wave_timer_ms[i] < diff_ms {
                    true
                } else {
                    s.wave_timer_ms[i] -= diff_ms;
                    false
                }
            };
            if due {
                if i == 0 {
                    self.eris_havenfire_new_wave(guid, true);
                    if let Some(s) = self.eris_havenfire_state_mut(guid) {
                        s.wave_timer_ms[i] = 80_000;
                    }
                } else {
                    let next = self.rng.urand(10_000, 14_000);
                    if let Some(s) = self.eris_havenfire_state_mut(guid) {
                        s.wave_timer_ms[i] = next;
                    }
                    // `(rand % 7) > 0` (~85%).
                    if self.rng.urand(0, 6) > 0 {
                        self.eris_havenfire_new_wave(guid, false);
                    }
                }
            }
        }
        let buff_due = {
            let Some(s) = self.eris_havenfire_state_mut(guid) else {
                return;
            };
            if s.buff_timer_ms < diff_ms {
                true
            } else {
                s.buff_timer_ms -= diff_ms;
                false
            }
        };
        if buff_due
            && self.do_cast_spell_if_can(
                guid,
                ERIS_SPELL_BLESSING_OF_NORDRASSIL,
                CastTarget::SelfCast,
            )
        {
            let player = self.eris_player(guid);
            if let Some(player) = player {
                self.do_script_text(ERIS_SAY_ERIS_HEAL, guid, Some(player), -1);
            }
            let next = self.rng.urand(75_000, 90_000);
            if let Some(s) = self.eris_havenfire_state_mut(guid) {
                s.buff_timer_ms = next;
            }
        }
        for i in 0..8 {
            let due = {
                let Some(s) = self.eris_havenfire_state_mut(guid) else {
                    return;
                };
                if s.archer_timer_ms[i] < diff_ms {
                    true
                } else {
                    s.archer_timer_ms[i] -= diff_ms;
                    false
                }
            };
            if !due {
                continue;
            }
            let archer = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::ErisHavenfire(s)) => Some(s.archer_guids[i]),
                    _ => None,
                })
                .unwrap_or(ObjectGuid::EMPTY);
            if archer == ObjectGuid::EMPTY {
                continue;
            }
            if !self.creatures.contains_key(&archer) {
                continue;
            }
            let villagers: Vec<ObjectGuid> = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::ErisHavenfire(s)) => Some(s.villager_guids.to_vec()),
                    _ => None,
                })
                .unwrap_or_default()
                .into_iter()
                .filter(|g| *g != ObjectGuid::EMPTY && self.unit_is_alive(*g))
                .collect();
            if villagers.is_empty() {
                continue;
            }
            let count = villagers.len() as u32;
            let target = villagers[self.rng.urand(0, count - 1) as usize];
            // REMAINDER: triggered cast
            // (`pArcher->CastSpell(pTarget, SPELL_SHOOT, true)`); the
            // shared helper issues untriggered casts.
            if self.do_cast_spell_if_can(archer, ERIS_SPELL_SHOOT, CastTarget::Unit(target)) {
                let next = self.rng.urand(3000, 4400);
                if let Some(s) = self.eris_havenfire_state_mut(guid) {
                    s.archer_timer_ms[i] = next;
                }
            }
        }
    }

    /// `npc_eris_havenfire_peasantAI` state accessor.
    fn eris_peasant_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ErisHavenfirePeasantAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::ErisHavenfirePeasant(s)) => Some(s),
            _ => None,
        }
    }

    /// `eris_peasant_reset`
    ///.
    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::similar_names)]
    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::similar_names)]
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn eris_peasant_reset(&mut self, guid: ObjectGuid) {
        // No `GetRandomPoint` roll here (S5b-verified stale):
        // `eastern_plaguelands.cpp:600-618` rolls into `X/Y/Z` only when
        // all three are exactly 0.0, then overwrites them with literals
        // unconditionally — the roll's result is never observable.
        let roll_cx = self.rng.urand(0, 12) as f32;
        let roll_cy = self.rng.urand(0, 12) as f32;
        let roll_x = self.rng.urand(0, 6) as f32;
        let roll_y = self.rng.urand(0, 6) as f32;
        let say = self.rng.urand(10_000, 30_000);
        if let Some(s) = self.eris_peasant_state_mut(guid) {
            s.cx = 3_347.801 + roll_cx;
            s.cy = -3_048.162 + roll_cy;
            s.cz = 163.679_32;
            s.x = 3_324.0 + roll_x;
            s.y = -2_973.0 + roll_y;
            s.z = 161.0;
            s.need_to_move = true;
            s.say_timer_ms = say;
        }
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = false;
        }
    }

    /// `eris_peasant_killed_unit`
    /// (empty).
    #[allow(clippy::unused_self)]
    pub(super) fn eris_peasant_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let _ = (guid, victim);
    }

    /// `eris_peasant_damage_taken`
    /// (; routed via `creature_script_damage_taken`).
    pub(super) fn eris_peasant_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        let _ = guid;
        let entry = self.creatures.get(&attacker).map(|c| c.info.entry);
        if entry == Some(ERIS_NPC_ARCHER) {
            *damage = self.rng.urand(80, 105);
        }
    }

    /// `eris_peasant_spell_hit`
    /// (; routed via `creature_script_spell_hit`).
    pub(super) fn eris_peasant_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id == ERIS_SPELL_SHOOT {
            if self.rng.urand(0, 10) == 0 {
                // REMAINDER: triggered cast
                // (`CastSpell(self, DEATHS_DOOR, true)`); implemented
                // as the aura path.
                self.apply_aura_by_id(guid, ERIS_SPELL_DEATHS_DOOR, guid);
            }
            return;
        }
        // Player-caster branch (`IsPlayer`, eris lookup (entry 14494),
        // cleaner summon (3358.1096, -3049.8063, 166.226, kind 4,
        // 1000ms), `AttackStart(player)`, cross-AI `FailEvent`;
        // `eastern_plaguelands.cpp:624-662`, S19e, disposition i).
        if self.player(caster).is_none() {
            return;
        }
        let Some(eris) = self.nearest_creature_with_entry(guid, ERIS_NPC_ERIS, 100.0) else {
            return;
        };
        let (started, cleaner, quest_player) = self
            .ai
            .get(&eris)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ErisHavenfire(s)) => {
                    Some((s.quest_started, s.cleaner_spawn, s.player))
                }
                _ => None,
            })
            .unwrap_or((false, true, ObjectGuid::EMPTY));
        if !started || cleaner || caster == quest_player {
            return;
        }
        if let Some(cleaner) = self.summon_creature(
            ERIS_NPC_CLEANER,
            Position::new(3358.1096, -3049.8063, 166.226, 1.87),
            guid,
            TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
            1000,
        ) {
            self.attack_start(cleaner, caster);
            if let Some(s) = self.eris_havenfire_state_mut(eris) {
                s.quest_started = false;
                s.cleaner_spawn = true;
            }
            let player = self.eris_player(eris);
            self.eris_havenfire_fail_event(eris, player, false);
        }
    }

    /// `eris_peasant_move_in_line_of_sight`
    /// (empty; routed via `creature_script_move_in_line_of_sight`).
    #[allow(clippy::unused_self)]
    pub(super) fn eris_peasant_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        _who: ObjectGuid,
    ) {
        let _ = guid;
    }

    /// `eris_peasant_movement_inform`
    /// . Takes both motion
    /// type and point; the dispatcher implies `POINT_MOTION_TYPE`.
    pub(super) fn eris_peasant_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        if point_id != ERIS_POINT_START_COMBAT {
            return;
        }
        let peasant = self
            .creatures
            .get(&guid)
            .is_none_or(|c| c.info.entry == ERIS_NPC_PEASANT_0);
        let speed = if peasant { 1.0 } else { 1.7 };
        self.set_walk(guid, true);
        let (x, y, z) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::ErisHavenfirePeasant(s)) => Some((s.x, s.y, s.z)),
                _ => None,
            })
            .unwrap_or((0.0, 0.0, 0.0));
        self.creature_move_point(
            guid,
            ERIS_POINT_END_EVENT,
            Position::new(x, y, z, 0.0),
            ERIS_MOVE_PATHFINDING,
            speed,
            0.0,
        );
        if let Some(s) = self.eris_peasant_state_mut(guid) {
            s.cx = 0.0;
            s.cy = 0.0;
            s.cz = 0.0;
        }
    }

    /// `eris_peasant_update`
    /// . No combat drive (OOC walk
    /// + chatter only).
    pub(super) fn eris_peasant_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let need = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::ErisHavenfirePeasant(s)) if s.need_to_move),
        );
        if need {
            let peasant = self
                .creatures
                .get(&guid)
                .is_none_or(|c| c.info.entry == ERIS_NPC_PEASANT_0);
            let speed = if peasant { 1.0 } else { 1.7 };
            // REMAINDER: `is_walking` guard unmodeled; walk forced.
            self.set_walk(guid, true);
            let (cx, cy, cz) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::ErisHavenfirePeasant(s)) => Some((s.cx, s.cy, s.cz)),
                    _ => None,
                })
                .unwrap_or((0.0, 0.0, 0.0));
            self.creature_move_point(
                guid,
                ERIS_POINT_START_COMBAT,
                Position::new(cx, cy, cz, 0.0),
                ERIS_MOVE_PATHFINDING,
                speed,
                0.0,
            );
            if let Some(s) = self.eris_peasant_state_mut(guid) {
                s.need_to_move = false;
            }
        }
        // REMAINDER: `is_walking` re-check unmodeled
        //.
        self.set_walk(guid, true);
        let due = {
            let Some(s) = self.eris_peasant_state_mut(guid) else {
                return;
            };
            if s.say_timer_ms < diff_ms {
                true
            } else {
                s.say_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `rand % 30`.
            match self.rng.urand(0, 29) {
                0 => self.do_script_text(ERIS_SAY_PEASANT_RANDOM_1, guid, None, -1),
                1 => self.do_script_text(ERIS_SAY_PEASANT_RANDOM_2, guid, None, -1),
                2 => self.do_script_text(ERIS_SAY_PEASANT_RANDOM_3, guid, None, -1),
                _ => {}
            }
            let next = self.rng.urand(20_000, 50_000);
            if let Some(s) = self.eris_peasant_state_mut(guid) {
                s.say_timer_ms = next;
            }
        }
    }

    /// `npc_joseph_redpathAI` state accessor.
    /// F6 (JEF-290 S19e appendix): `pub(super)` for the `BeginEvent`
    /// loopback test (escort-arming read).
    pub(super) fn joseph_redpath_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut JosephRedpathAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::JosephRedpath(s)) => Some(s),
            _ => None,
        }
    }

    /// `joseph_redpath_reset`
    /// empty).
    #[allow(clippy::unused_self)]
    pub(super) fn joseph_redpath_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `joseph_redpath_begin_event`
    /// (`eastern_plaguelands.cpp:1679-1680` `BeginEvent`, S19e,
    /// disposition iv).
    /// F6 (JEF-290 S19e appendix): called from
    /// `npc_joseph_redpath_gossip_hello` (`gossip/script_hooks.rs`).
    pub(crate) fn joseph_redpath_begin_event(&mut self, guid: ObjectGuid) {
        let started = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::JosephRedpath(s)) if s.event_started),
        );
        if !started && let Some(s) = self.joseph_redpath_state_mut(guid) {
            s.event_timer_ms = 30_000;
            s.event_step = 0;
            s.event_started = true;
        }
    }

    /// `joseph_redpath_movement_inform`
    /// . Does not check the
    /// motion type; the dispatcher implies `POINT_MOTION_TYPE`.
    pub(super) fn joseph_redpath_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        match point_id {
            0 => {
                self.creature_move_point(
                    guid,
                    1,
                    Position::new(1_434.22, -3_668.756, 76.671, 0.0),
                    JOSEPH_MOVE_PATHFINDING,
                    1.5,
                    0.0,
                );
            }
            1 => {
                self.creature_move_point(
                    guid,
                    2,
                    Position::new(1_438.526, -3_632.733, 78.268, 0.0),
                    JOSEPH_MOVE_PATHFINDING,
                    1.2,
                    0.0,
                );
                self.do_script_text(JOSEPH_SAY_JOSEPH_1, guid, None, -1);
                if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_timer_ms = 3000;
                }
            }
            2 => {
                if let Some(pamela) =
                    self.nearest_creature_with_entry(guid, JOSEPH_NPC_PAMELA_REDPATH, 150.0)
                {
                    self.do_script_text(JOSEPH_SAY_PAMELA_2, pamela, None, -1);
                    self.set_walk(guid, false);
                    // `pamela->GetContactPoint(me, 1.0)` +
                    // `MovePoint(3, x, y, z, PATHFINDING, 4.0)`
                    //.
                    if let Some(dest) = self.contact_point(guid, pamela, 1.0) {
                        self.creature_move_point(guid, 3, dest, JOSEPH_MOVE_PATHFINDING, 4.0, 0.0);
                    }
                    if let Some(s) = self.joseph_redpath_state_mut(guid) {
                        s.event_timer_ms = 0;
                    }
                } else if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_timer_ms = 1;
                }
            }
            3 => {
                if let Some(pamela) =
                    self.nearest_creature_with_entry(guid, JOSEPH_NPC_PAMELA_REDPATH, 20.0)
                {
                    // Mutual `SetFacingToObject`
                    //.
                    self.set_facing_to_object(guid, pamela);
                    self.set_facing_to_object(pamela, guid);
                }
                if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_timer_ms = 2000;
                }
            }
            _ => {}
        }
    }

    /// `joseph_redpath_update`
    /// . No combat drive (event
    /// timer only).
    #[allow(clippy::too_many_lines)]
    pub(super) fn joseph_redpath_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let timer = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::JosephRedpath(s)) => Some(s.event_timer_ms),
                _ => None,
            })
            .unwrap_or(0);
        if timer == 0 {
            return;
        }
        if timer > diff_ms {
            if let Some(s) = self.joseph_redpath_state_mut(guid) {
                s.event_timer_ms -= diff_ms;
            }
            return;
        }
        let step = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::JosephRedpath(s)) => Some(s.event_step),
                _ => None,
            })
            .unwrap_or(u32::MAX);
        match step {
            0 => {
                let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags & !JOSEPH_UNIT_NPC_FLAG_GOSSIP,
                );
                if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_step += 1;
                    s.event_timer_ms = 0;
                }
                self.creature_move_point(
                    guid,
                    0,
                    Position::new(1_431.501, -3_684.229, 75.726, 0.0),
                    JOSEPH_MOVE_PATHFINDING,
                    1.5,
                    0.0,
                );
            }
            1 => {
                if let Some(pamela) =
                    self.nearest_creature_with_entry(guid, JOSEPH_NPC_PAMELA_REDPATH, 150.0)
                {
                    self.do_script_text(JOSEPH_SAY_PAMELA_1, pamela, None, -1);
                    self.creature_move_point(
                        pamela,
                        0,
                        Position::new(1_450.733, -3_599.974, 85.621, 0.0),
                        JOSEPH_MOVE_PATHFINDING,
                        4.0,
                        0.0,
                    );
                }
                if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_step += 1;
                    s.event_timer_ms = 0;
                }
            }
            2 => {
                if let Some(pamela) =
                    self.nearest_creature_with_entry(guid, JOSEPH_NPC_PAMELA_REDPATH, 150.0)
                {
                    self.do_script_text(JOSEPH_SAY_PAMELA_3, pamela, None, -1);
                }
                if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_step += 1;
                    s.event_timer_ms = 5000;
                }
            }
            3 => {
                self.do_script_text(JOSEPH_SAY_JOSEPH_2, guid, None, -1);
                if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_step += 1;
                    s.event_timer_ms = 3000;
                }
            }
            4 => {
                if let Some(pamela) =
                    self.nearest_creature_with_entry(guid, JOSEPH_NPC_PAMELA_REDPATH, 150.0)
                {
                    self.do_script_text(JOSEPH_SAY_PAMELA_4, pamela, None, -1);
                }
                if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_step += 1;
                    s.event_timer_ms = 4000;
                }
            }
            5 => {
                self.do_script_text(JOSEPH_SAY_JOSEPH_3, guid, None, -1);
                let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags | JOSEPH_UNIT_NPC_FLAG_GOSSIP,
                );
                // `forced_despawn(6000/4000)`
                //.
                if let Some(pamela) =
                    self.nearest_creature_with_entry(guid, JOSEPH_NPC_PAMELA_REDPATH, 150.0)
                {
                    self.despawn_creature_now(pamela, 4);
                }
                self.despawn_creature_now(guid, 6);
                if let Some(s) = self.joseph_redpath_state_mut(guid) {
                    s.event_timer_ms = 0;
                }
            }
            _ => {}
        }
    }

    /// `npc_demetriaAI` state accessor.
    fn demetria_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DemetriaAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Demetria(s)) => Some(s),
            _ => None,
        }
    }

    /// `demetria_reset`.
    pub(super) fn demetria_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.demetria_state_mut(guid) {
            s.mind_blast_ms = 3000;
            s.shadow_word_pain_ms = 9000;
            s.mind_flay_ms = 15_000;
            s.dominate_mind_ms = 6000;
            s.psychic_scream_hp = 30;
            s.dispel_magic_ms = 0;
            s.resurrect_ms = 10_000;
        }
        self.apply_aura_by_id(guid, DEM_SPELL_SHADOWFORM, guid);
    }

    /// `demetria_despawn_troopers`
    ///.
    fn demetria_despawn_troopers(&mut self, guid: ObjectGuid) {
        let troopers: Vec<ObjectGuid> = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Demetria(s)) => Some(s.trooper_guids.to_vec()),
                _ => None,
            })
            .unwrap_or_default();
        for t in troopers {
            if self.creatures.contains_key(&t) {
                // `add_object_to_remove_list`
                //.
                self.despawn_creature_now(t, 0);
            }
        }
    }

    /// `demetria_movement_inform`
    /// . Guards
    /// `WAYPOINT_MOTION_TYPE` (not point motion).
    /// Routed via `creature_script_movement_inform`.
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn demetria_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        if point_id == 0 {
            if self
                .nearest_creature_with_entry(guid, DEM_NPC_SCARLET_TROOPER, 60.0)
                .is_some()
            {
                // `forced_despawn`.
                self.despawn_creature_now(guid, 0);
                return;
            }
            // Formation joins (`eastern_plaguelands.cpp:738-748`, S17):
            // Demetria self-joins (leader, dist 0), then each
            // trooper joins with dist 3.0 and the relative angle
            // (`FORMATION_MOVE|AGGRO_TOGETHER|EVADE_TOGETHER`).
            // The trooper guids stay recorded too (the despawn
            // arm reads them, mirroring `guidScarletTrooper`).
            let me = self.unit_position(guid).unwrap_or_default();
            let o = me.o;
            self.join_creature_group(
                guid,
                guid.counter(),
                guid,
                guid.counter(),
                0.0,
                0.0,
                OPTION_ESCORT_FORMATION,
            );
            for i in 1..=9u32 {
                let angle = i as f32 * 2.0 * core::f32::consts::PI / 9.0;
                let x = me.x + 3.0 * angle.cos();
                let y = me.y + 3.0 * angle.sin();
                let created = self.summon_creature(
                    DEM_NPC_SCARLET_TROOPER,
                    Position::new(x, y, me.z, o),
                    guid,
                    MC_TEMPSUMMON_MANUAL_DESPAWN,
                    0,
                );
                if let Some(created) = created {
                    self.join_creature_group(
                        created,
                        created.counter(),
                        guid,
                        guid.counter(),
                        3.0,
                        angle - o,
                        OPTION_ESCORT_FORMATION,
                    );
                    if let Some(s) = self.demetria_state_mut(guid) {
                        s.trooper_guids[(i - 1) as usize] = created;
                    }
                }
            }
            return;
        }
        if point_id == 99 {
            self.demetria_despawn_troopers(guid);
            // `forced_despawn`.
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `demetria_just_died`.
    pub(super) fn demetria_just_died(&mut self, guid: ObjectGuid) {
        self.demetria_despawn_troopers(guid);
    }

    /// `demetria_do_ressurect_unit`
    /// Thekal pattern).
    fn demetria_do_ressurect_unit(&mut self, dead: ObjectGuid, victim: Option<ObjectGuid>) {
        let pos = self.unit_position(dead).unwrap_or_default();
        self.unit_set_byte(dead, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        let flags = self.object_get_field(dead, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            dead,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !ULD_UNIT_FLAG_NOT_SELECTABLE,
        );
        let max = self.object_get_field(dead, offsets::UNIT_FIELD_MAXHEALTH);
        let _ = self.object_set_field(dead, u32::from(offsets::UNIT_FIELD_HEALTH), max);
        // `Respawn` + `NearTeleportTo(x, y, z, o)` : back
        // now at the corpse position; the explicit `Update(0, 0)` is
        // subsumed by the next tick.
        self.respawn_creature(dead);
        self.relocate_unit(dead, pos);
        // `send_spell_go(creature, 20770)`.
        self.send_spell_go_simple(dead, DEM_SPELL_RESURRECT_VISUAL, dead);
        if let Some(victim) = victim {
            self.attack_start(dead, victim);
        }
    }

    /// Nearest DEAD creature by entry (`FindNearestCreature(entry,
    /// range, aliveOnly = false)`; the shared helper only ever finds
    /// live targets, so this filter is inverted).
    fn nearest_dead_creature_with_entry(
        &self,
        searcher: ObjectGuid,
        entry: u32,
        radius: f32,
    ) -> Option<ObjectGuid> {
        let sp = self.object_position(searcher)?;
        self.creatures
            .values()
            .filter(|c| c.info.entry == entry && !c.unit.is_alive())
            .map(|c| {
                (
                    c.unit.guid(),
                    crate::visibility::dist2d(sp, c.unit.world.position()),
                )
            })
            .filter(|(_, d)| *d <= radius)
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(g, _)| g)
    }

    /// `demetria_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn demetria_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Resurrect scan runs before the drive (no victim required).
        let resurrect_due = {
            let Some(s) = self.demetria_state_mut(guid) else {
                return;
            };
            if s.resurrect_ms < diff_ms {
                true
            } else {
                s.resurrect_ms -= diff_ms;
                false
            }
        };
        if resurrect_due {
            // Dead-trooper search: `FindNearestCreature(12352, 40.0, false)`
            // (`eastern_plaguelands.cpp:781-791`, S19e, disposition i).
            if let Some(dead) =
                self.nearest_dead_creature_with_entry(guid, DEM_NPC_SCARLET_TROOPER, 40.0)
            {
                let victim = self.unit_victim(guid);
                self.demetria_do_ressurect_unit(dead, victim);
                if let Some(s) = self.demetria_state_mut(guid) {
                    s.resurrect_ms = 10_000;
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        if !self.bot_has_aura(guid, DEM_SPELL_SHADOWFORM) {
            self.do_cast_spell_if_can(guid, DEM_SPELL_SHADOWFORM, CastTarget::SelfCast);
        }
        let blast_due = {
            let Some(s) = self.demetria_state_mut(guid) else {
                return;
            };
            if s.mind_blast_ms < diff_ms {
                true
            } else {
                s.mind_blast_ms -= diff_ms;
                false
            }
        };
        let roll_6 = self.rng.urand(4000, 5000);
        if blast_due
            && self.do_cast_spell_if_can(guid, DEM_SPELL_MIND_BLAST, CastTarget::Unit(victim))
            && let Some(s) = self.demetria_state_mut(guid)
        {
            let next = roll_6;
            s.mind_blast_ms = next;
        }
        let pain_due = {
            let Some(s) = self.demetria_state_mut(guid) else {
                return;
            };
            if s.shadow_word_pain_ms < diff_ms {
                true
            } else {
                s.shadow_word_pain_ms -= diff_ms;
                false
            }
        };
        if pain_due {
            let target = self.select_attacking_target(guid, 0, 0, DEM_SELECT_FLAG_NO_TOTEM);
            let roll_5 = self.rng.urand(18_000, 24_000);
            if let Some(target) = target
                && self.do_cast_spell_if_can(
                    guid,
                    DEM_SPELL_SHADOW_WORD_PAIN,
                    CastTarget::Unit(target),
                )
                && let Some(s) = self.demetria_state_mut(guid)
            {
                s.shadow_word_pain_ms = roll_5;
            }
        }
        let flay_due = {
            let Some(s) = self.demetria_state_mut(guid) else {
                return;
            };
            if s.mind_flay_ms < diff_ms {
                true
            } else {
                s.mind_flay_ms -= diff_ms;
                false
            }
        };
        if flay_due {
            let target = self.select_attacking_target(guid, 0, 0, DEM_SELECT_FLAG_NO_TOTEM);
            let roll_4 = self.rng.urand(15_000, 18_000);
            if let Some(target) = target
                && self.do_cast_spell_if_can(guid, DEM_SPELL_MIND_FLAY, CastTarget::Unit(target))
                && let Some(s) = self.demetria_state_mut(guid)
            {
                s.mind_flay_ms = roll_4;
            }
        }
        let dominate_due = {
            let Some(s) = self.demetria_state_mut(guid) else {
                return;
            };
            if s.dominate_mind_ms < diff_ms {
                true
            } else {
                s.dominate_mind_ms -= diff_ms;
                false
            }
        };
        if dominate_due {
            let target = self.select_attacking_target(guid, 0, 1, DEM_SELECT_FLAG_NO_TOTEM);
            let roll_3 = self.rng.urand(20_000, 25_000);
            if let Some(target) = target
                && self.do_cast_spell_if_can(
                    guid,
                    DEM_SPELL_DOMINATE_MIND,
                    CastTarget::Unit(target),
                )
                && let Some(s) = self.demetria_state_mut(guid)
            {
                s.dominate_mind_ms = roll_3;
            }
        }
        let dispel_due = {
            let Some(s) = self.demetria_state_mut(guid) else {
                return;
            };
            if s.dispel_magic_ms < diff_ms {
                true
            } else {
                s.dispel_magic_ms -= diff_ms;
                false
            }
        };
        if dispel_due {
            // Recorded deviation (S19e, eastern_plaguelands.cpp:824-837;
            // predicate `GridNotifiers.h:844-851`): the
            // `FriendlyCCedInRangeCheck` creature-list search has no
            // `Map` seam (searches are entry-specific), so the
            // `SPELL_DISPELL_MAGIC_FRIENDLY` cast is left out and the
            // victim dispel below is the reachable remainder.
            if self.do_cast_spell_if_can(guid, DEM_SPELL_DISPELL_MAGIC2, CastTarget::Unit(victim))
                && let Some(s) = self.demetria_state_mut(guid)
            {
                s.dispel_magic_ms = 6000;
            }
        }
        let hp_check = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Demetria(s)) => Some(s.psychic_scream_hp),
                _ => None,
            })
            .unwrap_or(0);
        if self.creature_health_percent(guid) < f32::from(hp_check)
            && self.do_cast_spell_if_can(guid, DEM_SPELL_PSYCHIC_SCREAM2, CastTarget::SelfCast)
            && let Some(s) = self.demetria_state_mut(guid)
        {
            s.psychic_scream_hp = 0;
        }
    }

    /// `npc_guard_didierAI` state accessor.
    fn guard_didier_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GuardDidierAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::GuardDidier(s)) => Some(s),
            _ => None,
        }
    }

    /// `guard_didier_reset`
    /// empty).
    #[allow(clippy::unused_self)]
    pub(super) fn guard_didier_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `guard_didier_just_respawned`
    /// (; routed via `creature_script_just_respawned`).
    pub(super) fn guard_didier_just_respawned(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.guard_didier_state_mut(guid) {
            s.mule_died = false;
        }
        // Respawn : passive
        // react plus gossip menu 7165 (read by the gossip flow).
        self.unit_set_react_state(guid, REACT_PASSIVE);
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.gossip_menu_id = 7165;
        }
    }

    /// `guard_didier_just_died` (`eastern_plaguelands.cpp:1762-1773`).
    pub(super) fn guard_didier_just_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.guard_didier_state_mut(guid) {
            s.mule_died = false;
        }
        // Group-wide `DespawnOrUnsummon(1)` over `GetCreatureGroup`
        // members (S17 formation store): alive members despawn via the
        // same immediate arm Didier's own flow uses.
        self.do_for_creature_group_members(guid, |map, member| {
            if map.unit_is_alive(member) {
                map.despawn_creature_now(member, 0);
            }
        });
    }

    /// `guard_didier_just_reached_home`
    /// (; routed via `creature_script_just_reached_home`).
    pub(super) fn guard_didier_just_reached_home(&mut self, guid: ObjectGuid) {
        let mule_died = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::GuardDidier(s)) if s.mule_died),
        );
        if mule_died {
            if let Some(s) = self.guard_didier_state_mut(guid) {
                s.mule_died = false;
            }
            // `GetMotionMaster->Clear` + `MoveIdle`
            //.
            self.motion_clear(guid);
            self.creature_move_idle(guid);
            self.do_script_text(DID_SAY_MULE_DIED, guid, None, -1);
            self.handle_emote_command(guid, DID_EMOTE_ONESHOT_CRY);
            // Gossip menu 7168.
            if let Some(c) = self.creatures.get_mut(&guid) {
                c.gossip_menu_id = 7168;
            }
            let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                flags | DID_UNIT_NPC_FLAG_GOSSIP,
            );
            // Group aura-strip (`RemoveAurasDueToSpell(28114)`) +
            // `DespawnOrUnsummon(90s)` over `GetCreatureGroup` members
            // (S17 formation store; same arm as Didier's own below).
            self.do_for_creature_group_members(guid, |map, member| {
                if map.unit_is_alive(member) {
                    map.cancel_aura(member, DID_SPELL_MARK_OF_DIDIER);
                    map.despawn_creature_now(member, 90);
                }
            });
            // `despawn_or_unsummon(90 * IN_MILLISECONDS)`
            //.
            self.despawn_creature_now(guid, 90);
            self.cancel_aura(guid, DID_SPELL_MARK_OF_DIDIER);
        }
        // Passive react.
        self.unit_set_react_state(guid, REACT_PASSIVE);
    }

    /// `guard_didier_group_member_just_died`
    /// (`eastern_plaguelands.cpp:1795`; routed via
    /// `notify_creature_group_member_died`). The oracle ignores which
    /// member died and just arms the mule-died latch.
    pub(super) fn guard_didier_group_member_just_died(
        &mut self,
        guid: ObjectGuid,
        _dead: ObjectGuid,
        _is_leader: bool,
    ) {
        if let Some(s) = self.guard_didier_state_mut(guid) {
            s.mule_died = true;
        }
    }

    /// `guard_didier_enable_combat`
    /// (`eastern_plaguelands.cpp:1803-1812`).
    fn guard_didier_enable_combat(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        // Self-aggressive first, then the escort-group fan-out over
        // `GetCreatureGroup` members (S17 formation store). The attack
        // itself rides the caller's `AttackStart` dispatch.
        self.unit_set_react_state(guid, REACT_AGGRESSIVE);
        self.do_for_creature_group_members(guid, |map, member| {
            if map.unit_is_alive(member) && map.react_state_of(member) != REACT_AGGRESSIVE {
                map.unit_set_react_state(member, REACT_AGGRESSIVE);
                map.attack_start(member, attacker);
            }
        });
    }

    /// `guard_didier_damage_taken`
    /// (; routed via `creature_script_damage_taken`).
    pub(super) fn guard_didier_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // `!HasReactState(REACT_AGGRESSIVE)` gate.
        if self.react_state_of(guid) != REACT_AGGRESSIVE {
            self.guard_didier_enable_combat(guid, attacker);
            self.guard_didier_attack_start(guid, attacker);
        }
    }

    /// `guard_didier_attack_start`
    /// . Override.
    /// Routed via `creature_script_attack_start`.
    pub(super) fn guard_didier_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // Passive branch (`eastern_plaguelands.cpp:1837`): in-range
        // victims `EnableCombat` (then engage below); out-of-range victims
        // take `AddThreat` and return without engaging.
        if self.react_state_of(guid) == REACT_PASSIVE {
            let limit = self.attack_distance(guid, victim);
            let in_range = match (self.unit_position(guid), self.unit_position(victim)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    let dz = a.z - b.z;
                    dx * dx + dy * dy + dz * dz <= limit * limit
                }
                _ => false,
            };
            if in_range {
                self.guard_didier_enable_combat(guid, victim);
            } else {
                // Always add threat even when passive, to avoid
                // constantly evading (oracle comment).
                self.add_threat(guid, victim, 0.0);
                return;
            }
        }
        self.attack_start(guid, victim);
    }

    /// `caravan_mule_reset`.
    /// STATELESS (`SetReactState(REACT_PASSIVE)` only,
    /// `eastern_plaguelands.cpp:1865`, S19e, disposition iv).
    /// F6 (JEF-290 S19e appendix): `CaravanMule` variant registered in
    /// `for_script`; wired via `creature_script_reset` (content.rs).
    pub(super) fn caravan_mule_reset(&mut self, guid: ObjectGuid) {
        // Ctor + `Reset` passive react
        //.
        self.unit_set_react_state(guid, REACT_PASSIVE);
    }

    /// `caravan_mule_enable_combat`
    /// (`eastern_plaguelands.cpp:1855-1866`, same fan-out as Didier's).
    fn caravan_mule_enable_combat(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        // Self-aggressive first, then the escort-group fan-out over
        // `GetCreatureGroup` members (S17 formation store).
        self.unit_set_react_state(guid, REACT_AGGRESSIVE);
        self.do_for_creature_group_members(guid, |map, member| {
            if map.unit_is_alive(member) && map.react_state_of(member) != REACT_AGGRESSIVE {
                map.unit_set_react_state(member, REACT_AGGRESSIVE);
                map.attack_start(member, attacker);
            }
        });
    }

    /// `caravan_mule_damage_taken`
    /// (`eastern_plaguelands.cpp:1883-1890`, S19e, disposition iv).
    /// F6 (JEF-290 S19e appendix): `CaravanMule` variant registered in
    /// `for_script`; wired via `creature_script_damage_taken` (content.rs).
    pub(super) fn caravan_mule_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        _damage: &mut u32,
    ) {
        // `!HasReactState(REACT_AGGRESSIVE)` gate.
        if self.react_state_of(guid) != REACT_AGGRESSIVE {
            self.caravan_mule_enable_combat(guid, attacker);
            self.caravan_mule_attack_start(guid, attacker);
        }
    }

    /// `caravan_mule_attack_start`.
    /// Override (`eastern_plaguelands.cpp:1892-1908`, S19e, disposition iv).
    /// F6 (JEF-290 S19e appendix): `CaravanMule` variant registered in
    /// `for_script`; wired via `creature_script_attack_start` (content.rs).
    pub(super) fn caravan_mule_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        // Passive branch (`eastern_plaguelands.cpp:1892`): in-range
        // victims `EnableCombat` (then engage below); out-of-range victims
        // take `AddThreat` and return without engaging.
        if self.react_state_of(guid) == REACT_PASSIVE {
            let limit = self.attack_distance(guid, victim);
            let in_range = match (self.unit_position(guid), self.unit_position(victim)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    let dz = a.z - b.z;
                    dx * dx + dy * dy + dz * dz <= limit * limit
                }
                _ => false,
            };
            if in_range {
                self.caravan_mule_enable_combat(guid, victim);
            } else {
                // Always add threat even when passive, to avoid
                // constantly evading (oracle comment).
                self.add_threat(guid, victim, 0.0);
                return;
            }
        }
        self.attack_start(guid, victim);
    }

    /// `npc_henze_faulkAI` state accessor.
    fn henze_faulk_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut HenzeFaulkAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::HenzeFaulk(s)) => Some(s),
            _ => None,
        }
    }

    /// `henze_faulk_reset`.
    pub(super) fn henze_faulk_reset(&mut self, guid: ObjectGuid) {
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_DYNAMIC_FLAGS),
            HENZE_UNIT_DYNFLAG_DEAD,
        );
        // `set_stand_state(UNIT_STAND_STATE_DEAD)` (== 7).
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, 7);
        if let Some(s) = self.henze_faulk_state_mut(guid) {
            s.life_timer_ms = 120_000;
            s.spell_hit = false;
        }
    }

    /// `henze_faulk_move_in_line_of_sight`
    /// empty; routed via `creature_script_move_in_line_of_sight`).
    #[allow(clippy::unused_self)]
    pub(super) fn henze_faulk_move_in_line_of_sight(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let _ = guid;
    }

    /// `henze_faulk_spell_hit`.
    /// Routed via `creature_script_spell_hit`.
    pub(super) fn henze_faulk_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        if spell_id != HENZE_SPELL_HEAL_TRIGGER {
            return;
        }
        let hit = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::HenzeFaulk(s)) if !s.spell_hit),
        );
        if !hit {
            return;
        }
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_DYNAMIC_FLAGS), 0);
        self.do_script_text(HENZE_SAY_HEAL, guid, Some(caster), -1);
        if let Some(s) = self.henze_faulk_state_mut(guid) {
            s.spell_hit = true;
        }
    }

    /// `henze_faulk_update` . No
    /// combat drive (OOC lie-down timer only).
    pub(super) fn henze_faulk_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // `is_standing_up` (`STAND` or `DEAD`;).
        let standing = matches!(
            self.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_1) & 0xFF,
            0 | 7
        );
        if !standing {
            return;
        }
        let due = {
            let Some(s) = self.henze_faulk_state_mut(guid) else {
                return;
            };
            if s.life_timer_ms < diff_ms {
                true
            } else {
                s.life_timer_ms -= diff_ms;
                false
            }
        };
        if due {
            // `m_creature->AI->EnterEvadeMode`
            //.
            self.enter_evade_mode(guid);
        }
    }

    /// `npc_obsidionAI` state accessor.
    fn obsidion_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ObsidionAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Obsidion(s)) => Some(s),
            _ => None,
        }
    }

    /// `obsidion_reset`.
    pub(super) fn obsidion_reset(&mut self, guid: ObjectGuid) {
        let dorius = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Obsidion(s)) => Some(s.dorius),
                _ => None,
            })
            .unwrap_or(ObjectGuid::EMPTY);
        if self.creatures.contains_key(&dorius) {
            // `delete_later`.
            self.despawn_creature_now(dorius, 0);
        }
        // `set_stand_state(UNIT_STAND_STATE_DEAD)` (== 7).
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, 7);
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | ULD_UNIT_FLAG_IMMUNE_TO_PLAYER | ULD_UNIT_FLAG_IMMUNE_TO_NPC,
        );
        if let Some(s) = self.obsidion_state_mut(guid) {
            s.ground_smash_ms = 8000;
            s.knock_away_ms = 12_000;
            s.player_list.clear();
            s.event_running = false;
            s.dorius = ObjectGuid::EMPTY;
        }
    }

    /// `obsidion_aggro`.
    pub(super) fn obsidion_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !ULD_UNIT_FLAG_IMMUNE_TO_PLAYER & !ULD_UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    // `obsidion_StartEvent` (`searing_gorge.cpp:90-96`).
    // Recorded deviation (S19e, disposition iii): the body is retired.
    // `StartEvent` is called only from
    // `QuestAccept_npc_dying_archaeologist`
    // (`searing_gorge.cpp:195-211`), and the port's host hook
    // (gossip/script_hooks.rs:618) starts Obsidion through the
    // escort framework (`escort_start`) instead, so the talk-timer
    // arm and the Dorius summon have no dispatcher left to feed
    // them (`obsidion_update`'s `event_running` gate stays shut).
    /// `obsidion_summoned_creature_despawn`
    /// (; routed via `creature_script_summoned_creature_despawn`).
    pub(super) fn obsidion_summoned_creature_despawn(
        &mut self,
        guid: ObjectGuid,
        summoned: ObjectGuid,
    ) {
        let entry = self.creatures.get(&summoned).map(|c| c.info.entry);
        if entry != Some(OBS_NPC_LATHORIC_THE_BLACK) {
            return;
        }
        if self.unit_is_alive(guid) && self.ai_in_combat(guid) {
            return;
        }
        self.obsidion_reset(guid);
    }

    /// `obsidion_just_respawned`.
    /// Routed via `creature_script_just_respawned`.
    pub(super) fn obsidion_just_respawned(&mut self, guid: ObjectGuid) {
        self.obsidion_reset(guid);
    }

    /// `obsidion_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn obsidion_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let running = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Obsidion(s)) if s.event_running),
        );
        if !running {
            return;
        }
        if !self.ai_in_combat(guid) {
            let (next, dorius) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Obsidion(s)) => Some((s.next_text, s.dorius)),
                    _ => None,
                })
                .unwrap_or((0, ObjectGuid::EMPTY));
            if next == OBS_SAY_LATHORIC1
                && let Some(dorius_creature) = self.creatures.get(&dorius)
                && dorius_creature.info.entry != OBS_NPC_LATHORIC_THE_BLACK
            {
                // Dorius reveal.
                self.creature_update_entry(dorius, OBS_NPC_LATHORIC_THE_BLACK);
            }
            if (OBS_SAY_LATHORIC1..=OBS_SAY_DORIUS6).contains(&next) {
                let due = {
                    let Some(s) = self.obsidion_state_mut(guid) else {
                        return;
                    };
                    if s.talk_timer_ms < diff_ms {
                        true
                    } else {
                        s.talk_timer_ms -= diff_ms;
                        false
                    }
                };
                if due {
                    if self.creatures.contains_key(&dorius) {
                        self.do_script_text(next, dorius, None, -1);
                    }
                    if let Some(s) = self.obsidion_state_mut(guid) {
                        s.next_text += 1;
                        if s.next_text > OBS_SAY_DORIUS6 {
                            s.next_text = OBS_SAY_LATHORIC1;
                        }
                        if s.next_text == OBS_SAY_DORIUS1 {
                            s.next_text += 10;
                        }
                        s.talk_timer_ms = 6000;
                    }
                }
            }
            if next == OBS_SAY_LATHORIC2 {
                let players: Vec<ObjectGuid> = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Obsidion(s)) => Some(s.player_list.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                for player in players {
                    if self.player(player).is_none() {
                        continue;
                    }
                    // `set_stand_state(UNIT_STAND_STATE_STAND)`
                    //.
                    self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                    let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags & !ULD_UNIT_FLAG_IMMUNE_TO_NPC,
                    );
                    self.attack_start(guid, player);
                    let lathoric = self
                        .ai
                        .get(&guid)
                        .and_then(|ai| match &ai.script {
                            Some(CreatureScriptAi::Obsidion(s)) => Some(s.dorius),
                            _ => None,
                        })
                        .unwrap_or(ObjectGuid::EMPTY);
                    if self.creatures.contains_key(&lathoric) {
                        let flags = self.object_get_field(lathoric, offsets::UNIT_FIELD_FLAGS);
                        let _ = self.object_set_field(
                            lathoric,
                            u32::from(offsets::UNIT_FIELD_FLAGS),
                            flags & !ULD_UNIT_FLAG_IMMUNE_TO_PLAYER,
                        );
                        self.attack_start(lathoric, player);
                    }
                    break;
                }
            }
        }
        // Combat timers (head).
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let smash_due = {
            let Some(s) = self.obsidion_state_mut(guid) else {
                return;
            };
            if s.ground_smash_ms < diff_ms {
                true
            } else {
                s.ground_smash_ms -= diff_ms;
                false
            }
        };
        if smash_due
            && self.do_cast_spell_if_can(guid, OBS_SPELL_GROUND_SMASH, CastTarget::Unit(victim))
            && let Some(s) = self.obsidion_state_mut(guid)
        {
            s.ground_smash_ms = 8000;
        }
        let knock_due = {
            let Some(s) = self.obsidion_state_mut(guid) else {
                return;
            };
            if s.knock_away_ms < diff_ms {
                true
            } else {
                s.knock_away_ms -= diff_ms;
                false
            }
        };
        if knock_due
            && self.do_cast_spell_if_can(guid, OBS_SPELL_KNOCK_AWAY, CastTarget::Unit(victim))
            && let Some(s) = self.obsidion_state_mut(guid)
        {
            s.knock_away_ms = 12_000;
        }
    }

    /// `boss_sylvanasAI` state accessor.
    fn sylvanas_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SylvanasAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::Sylvanas(s)) => Some(s),
            _ => None,
        }
    }

    /// `sylvanas_reset`.
    pub(super) fn sylvanas_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sylvanas_state_mut(guid) {
            s.summ_skel_ms = 25_000;
            s.fade_ms = 50_000;
            s.faded_ms = 0;
            s.black_arrow_ms = 15_000;
            s.multi_shot_ms = 10_000;
            s.shoot_ms = 10_000;
        }
    }

    /// `sylvanas_enter_combat`.
    /// `enter_combat`, not `Aggro`; routed via `creature_script_aggro`.
    pub(super) fn sylvanas_enter_combat(&mut self, guid: ObjectGuid) {
        // `play_distance_sound(5886)`.
        self.play_direct_sound(guid, SYLV_SOUND_AGGRO, None);
    }

    /// `sylvanas_update`.
    /// `<=` timer semantics exact.
    #[allow(clippy::too_many_lines)]
    pub(super) fn sylvanas_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let faded = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Sylvanas(s)) => Some(s.faded_ms),
                _ => None,
            })
            .unwrap_or(0);
        if faded != 0 {
            if faded > diff_ms {
                if let Some(s) = self.sylvanas_state_mut(guid) {
                    s.faded_ms -= diff_ms;
                }
                return;
            }
            if let Some(s) = self.sylvanas_state_mut(guid) {
                s.faded_ms = 0;
            }
            // `GetMotionMaster->Clear`.
            self.stop_moving(guid);
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        let skel_due = {
            let Some(s) = self.sylvanas_state_mut(guid) else {
                return;
            };
            if s.summ_skel_ms <= diff_ms {
                true
            } else {
                s.summ_skel_ms -= diff_ms;
                false
            }
        };
        if skel_due
            && self.do_cast_spell_if_can(guid, SYLV_SPELL_SUMMON_SKEL, CastTarget::SelfCast)
            && let Some(s) = self.sylvanas_state_mut(guid)
        {
            s.summ_skel_ms = 25_000;
        }
        let fade_due = {
            let Some(s) = self.sylvanas_state_mut(guid) else {
                return;
            };
            if s.fade_ms <= diff_ms {
                true
            } else {
                s.fade_ms -= diff_ms;
                false
            }
        };
        if fade_due && self.do_cast_spell_if_can(guid, SYLV_SPELL_FADE, CastTarget::SelfCast) {
            // `MoveFollow(victim, 30.0f, angle)`.
            let angle = match (self.object_position(guid), self.object_position(victim)) {
                (Some(from), Some(to)) => (to.y - from.y).atan2(to.x - from.x),
                _ => 0.0,
            };
            self.creature_move_follow(guid, victim, 30.0, angle);
            if let Some(s) = self.sylvanas_state_mut(guid) {
                s.fade_ms = 50_000;
                s.black_arrow_ms = 0;
                s.multi_shot_ms = 0;
                s.shoot_ms = 0;
                s.faded_ms = 5000;
            }
        }
        let arrow_due = {
            let Some(s) = self.sylvanas_state_mut(guid) else {
                return;
            };
            if s.black_arrow_ms <= diff_ms {
                true
            } else {
                s.black_arrow_ms -= diff_ms;
                false
            }
        };
        if arrow_due {
            let target = self.select_attacking_target(guid, 0, 0, SYLV_SELECT_FLAG_NO_TOTEM);
            if let Some(target) = target
                && self.do_cast_spell_if_can(guid, SYLV_SPELL_BLACK_ARROW, CastTarget::Unit(target))
                && let Some(s) = self.sylvanas_state_mut(guid)
            {
                s.black_arrow_ms = 15_000;
            }
        }
        let multi_due = {
            let Some(s) = self.sylvanas_state_mut(guid) else {
                return;
            };
            if s.multi_shot_ms <= diff_ms {
                true
            } else {
                s.multi_shot_ms -= diff_ms;
                false
            }
        };
        if multi_due {
            let target = self.select_attacking_target(guid, 0, 0, SYLV_SELECT_FLAG_NO_TOTEM);
            if let Some(target) = target
                && self.do_cast_spell_if_can(guid, SYLV_SPELL_MULTI_SHOT, CastTarget::Unit(target))
                && let Some(s) = self.sylvanas_state_mut(guid)
            {
                s.multi_shot_ms = 10_000;
            }
        }
        let shoot_due = {
            let Some(s) = self.sylvanas_state_mut(guid) else {
                return;
            };
            if s.shoot_ms <= diff_ms {
                true
            } else {
                s.shoot_ms -= diff_ms;
                false
            }
        };
        if shoot_due
            && self.do_cast_spell_if_can(guid, SYLV_SPELL_SHOOT, CastTarget::Unit(victim))
            && let Some(s) = self.sylvanas_state_mut(guid)
        {
            s.shoot_ms = 10_000;
        }
        // `enter_evade_if_out_of_combat_area(uiDiff)`;
        // the shared leash check runs again here.
        if self.should_leash_evade(guid) {
            self.enter_evade_mode(guid);
        }
    }

    /// `npc_slims_friendAI` state accessor.
    fn slims_friend_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SlimsFriendAi> {
        match &mut self.ai.get_mut(&guid)?.script {
            Some(CreatureScriptAi::SlimsFriend(s)) => Some(s),
            _ => None,
        }
    }

    /// `slims_friend_reset`.
    pub(super) fn slims_friend_reset(&mut self, guid: ObjectGuid) {
        let poison = self.rng.urand(5000, 8900);
        if let Some(s) = self.slims_friend_state_mut(guid) {
            s.slowing_poison_ms = poison;
            s.backstab_ms = 500;
        }
        self.apply_aura_by_id(guid, SLIMS_SPELL_POISON_PROC, guid);
    }

    /// `slims_friend_attack_start`.
    /// Override; routed via `creature_script_attack_start`.
    pub(super) fn slims_friend_attack_start(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        // `attack(pWho, true)` gate unmodeled.
        self.attack_start(guid, who);
        self.creature_move_chase(guid, who, 0.0, 0.0);
    }

    /// `slims_friend_attacked_by`.
    /// Routed via `creature_script_attacked_by`.
    pub(super) fn slims_friend_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        if self.unit_victim(guid).is_some() {
            return;
        }
        // `GetCharmInfo` + `CanReachWithMeleeAutoAttack` gate
        // (`wetlands.cpp:88-94`, S19e, disposition i): the charmer read
        // is the stored `UNIT_FIELD_CHARMEDBY` (same backing read as
        // the visibility resolve), and the reach check is
        // `Map::can_reach_melee`.
        let charmer = self.unit_base(guid).map_or(ObjectGuid::EMPTY, |u| {
            u.world
                .object
                .values()
                .get_guid(offsets::UNIT_FIELD_CHARMEDBY)
        });
        if charmer.is_empty() || !self.can_reach_melee(guid, attacker) {
            return;
        }
        self.slims_friend_attack_start(guid, attacker);
    }

    /// `slims_friend_update_combat`.
    fn slims_friend_update_combat(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32) {
        let poison_due = {
            let Some(s) = self.slims_friend_state_mut(guid) else {
                return;
            };
            if s.slowing_poison_ms < diff_ms {
                true
            } else {
                s.slowing_poison_ms -= diff_ms;
                false
            }
        };
        // `CF_AURA_NOT_PRESENT` flag.
        let roll_2 = self.rng.urand(8400, 15_300);
        if poison_due
            && !self.bot_has_aura(victim, SLIMS_SPELL_SLOWING_POISON)
            && self.do_cast_spell_if_can(guid, SLIMS_SPELL_SLOWING_POISON, CastTarget::Unit(victim))
            && let Some(s) = self.slims_friend_state_mut(guid)
        {
            s.slowing_poison_ms = roll_2;
        }
        let backstab_due = {
            let Some(s) = self.slims_friend_state_mut(guid) else {
                return;
            };
            if s.backstab_ms < diff_ms {
                true
            } else {
                s.backstab_ms -= diff_ms;
                false
            }
        };
        let roll_1 = self.rng.urand(2100, 5600);
        if backstab_due
            && self.do_cast_spell_if_can(guid, SLIMS_SPELL_BACKSTAB, CastTarget::Unit(victim))
            && let Some(s) = self.slims_friend_state_mut(guid)
        {
            s.backstab_ms = roll_1;
        }
    }

    /// `slims_friend_update` . No
    /// `script_combat_drive` (victim-or-charmed-owner dispatch).
    pub(super) fn slims_friend_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if let Some(victim) = self.unit_victim(guid) {
            self.slims_friend_update_combat(guid, victim, diff_ms);
        }
        // Charm-owner branch (`GetCharmInfo`, `GetCharmerOrOwner`,
        // `GetAttackerForHelper`, `HasUnitState(FOLLOW)`,
        // `MoveFollow(PET_FOLLOW_DIST, PET_FOLLOW_ANGLE)`;
        // `wetlands.cpp:124-146`, S19e, disposition i). The owner's own
        // victim stands in for `GetAttackerForHelper`; the follow arm
        // runs only while the unit-state flag is unset.
        let owner = self.unit_base(guid).map_or(ObjectGuid::EMPTY, |u| {
            u.world
                .object
                .values()
                .get_guid(offsets::UNIT_FIELD_CHARMEDBY)
        });
        if owner.is_empty() {
            return;
        }
        if let Some(target) = self.unit_victim(owner) {
            self.slims_friend_attack_start(guid, target);
            return;
        }
        let following = self
            .unit_base(guid)
            .is_some_and(|u| u.has_unit_state(mangos_entities::unit::UNIT_STATE_FOLLOW));
        if !following {
            self.creature_move_follow(guid, owner, PET_FOLLOW_DIST, PET_FOLLOW_ANGLE);
        }
    }

    fn rinji_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut RinjiAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Rinji(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_rinjiAI::Reset` (`:75-79`).
    pub(crate) fn rinji_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.rinji_state_mut(guid) {
            s.post_event_count = 0;
            s.post_event_timer_ms = 3000;
        }
    }

    /// `npc_rinjiAI::JustRespawned` (`:81-87`): latch reset +
    /// `UNIT_FLAG_IMMUNE_TO_NPC` restore (base respawn rides the
    /// framework).
    pub(crate) fn rinji_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if let Some(s) = self.rinji_state_mut(guid) {
            s.by_outrunner = false;
            s.spawn_id = 0;
        }
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `DoSpawnAmbush` (`:107-118`).
    fn rinji_spawn_ambush(&mut self, guid: ObjectGuid, first: bool) {
        let id = match self.rinji_state_mut(guid) {
            Some(s) => {
                if !first {
                    s.spawn_id = 1;
                }
                s.spawn_id.min(1)
            }
            None => return,
        };
        let spawn = RINJI_AMBUSH_SPAWN[id];
        self.summon_creature(
            RINJI_NPC_RANGER,
            Position::new(spawn[0], spawn[1], spawn[2], 0.0),
            guid,
            RINJI_TEMPSUMMON_AMBUSH,
            60_000,
        );
        for _ in 0..2 {
            self.summon_creature(
                RINJI_NPC_OUTRUNNER,
                Position::new(spawn[0], spawn[1], spawn[2], 0.0),
                guid,
                RINJI_TEMPSUMMON_AMBUSH,
                60_000,
            );
        }
    }

    /// `npc_rinjiAI::JustSummoned` (`:120-124`).
    pub(crate) fn rinji_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        let id = self
            .rinji_state_mut(summoner)
            .map_or(0, |s| s.spawn_id.min(1));
        let dest = RINJI_AMBUSH_MOVETO[id];
        self.set_walk(created, false);
        self.creature_move_point(
            created,
            0,
            Position::new(dest[0], dest[1], dest[2], 0.0),
            MOVE_PATHFINDING,
            0.0,
            0.0,
        );
    }

    /// `npc_rinjiAI::WaypointReached` (`:126-151`).
    pub(crate) fn rinji_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        let Some(player) = self.escort_player(guid) else {
            return;
        };
        let pos = self.unit_position(guid).unwrap_or_default();
        match point {
            1 => self.do_script_text(RINJI_SAY_FREE, guid, Some(player), -1),
            7 => self.rinji_spawn_ambush(guid, true),
            13 => self.rinji_spawn_ambush(guid, false),
            17 => {
                self.do_script_text(RINJI_SAY_COMPLETE, guid, Some(player), -1);
                self.group_event_happens(player, RINJI_QUEST_TRAPPED, pos);
                self.escort_set_run(guid, true);
                if let Some(s) = self.rinji_state_mut(guid) {
                    s.post_event_count = 1;
                }
            }
            _ => {}
        }
    }

    /// `npc_rinjiAI::UpdateEscortAI` (`:153-192`): the victim gate is
    /// `SelectHostileTarget || GetVictim` (framework victim read);
    /// melee rides the generic AI.
    pub(crate) fn rinji_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.current_victim(guid).is_some() {
            return;
        }
        let (count, timer) = self
            .rinji_state_mut(guid)
            .map_or((0, 0), |s| (s.post_event_count, s.post_event_timer_ms));
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) || count == 0 {
            return;
        }
        if timer > diff_ms {
            if let Some(s) = self.rinji_state_mut(guid) {
                s.post_event_timer_ms -= diff_ms;
            }
            return;
        }
        if let Some(s) = self.rinji_state_mut(guid) {
            s.post_event_timer_ms = 3000;
        }
        let Some(player) = self.escort_player(guid) else {
            // Player gone: despawn (the `ForcedDespawn` arm).
            self.despawn_creature_now(guid, 0);
            return;
        };
        match count {
            1 => {
                self.do_script_text(RINJI_SAY_PROGRESS_1, guid, Some(player), -1);
                if let Some(s) = self.rinji_state_mut(guid) {
                    s.post_event_count = 2;
                }
            }
            2 => {
                self.do_script_text(RINJI_SAY_PROGRESS_2, guid, Some(player), -1);
                if let Some(s) = self.rinji_state_mut(guid) {
                    s.post_event_count = 0;
                }
            }
            _ => {}
        }
    }

    /// `npc_rinjiAI::Aggro` (`:89-105`): outrunner latch, then 3-in-4
    /// help yell.
    pub(crate) fn rinji_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        if self.creature(who).map_or(0, |c| c.info.entry) == RINJI_NPC_OUTRUNNER {
            let fresh = match self.rinji_state_mut(guid) {
                Some(s) => {
                    if s.by_outrunner {
                        false
                    } else {
                        s.by_outrunner = true;
                        true
                    }
                }
                None => return,
            };
            if fresh {
                self.do_script_text(RINJI_SAY_BY_OUTRUNNER, who, None, -1);
            }
        }
        if self.rng.urand(0, 3) != 0 {
            let text = if self.rng.urand(0, 1) == 0 {
                RINJI_SAY_HELP_1
            } else {
                RINJI_SAY_HELP_2
            };
            self.do_script_text(text, guid, None, -1);
        }
    }

    fn miran_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut MiranAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Miran(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_miranAI::Reset` (`:54-58`): count clears off-escort.
    pub(crate) fn miran_reset(&mut self, guid: ObjectGuid) {
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING)
            && let Some(s) = self.miran_state_mut(guid)
        {
            s.dwarves = 0;
        }
    }

    /// `JustSummoned` (`:87-96`): entry-gated; raiders attack Miran.
    pub(crate) fn miran_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        if self.creature(created).map_or(0, |c| c.info.entry) != MIRAN_NPC_RAIDER {
            return;
        }
        let first = match self.miran_state_mut(summoner) {
            Some(s) => {
                let first = s.dwarves == 0;
                s.dwarves = s.dwarves.saturating_add(1);
                first
            }
            None => return,
        };
        if first {
            self.do_script_text(MIRAN_SAY_DARK_IRON_DWARF, created, None, -1);
        }
        self.attack_start(created, summoner);
    }

    /// `SummonedCreatureJustDied` (`:77-85`): entry-gated decrement.
    pub(crate) fn miran_summoned_creature_just_died(
        &mut self,
        summoner: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if self.creature(victim).map_or(0, |c| c.info.entry) != MIRAN_NPC_RAIDER {
            return;
        }
        if let Some(s) = self.miran_state_mut(summoner) {
            s.dwarves = s.dwarves.wrapping_sub(1);
            if s.dwarves == 0 {
                self.do_script_text(MIRAN_SAY_2, summoner, None, -1);
            }
        }
    }

    /// `WaypointReached` (`:60-75`): ambush at 19, credit at 23.
    /// No update machine exists; melee rides the generic AI.
    pub(crate) fn miran_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            19 => {
                self.do_script_text(MIRAN_SAY_1, guid, None, -1);
                for s in MIRAN_AMBUSH_SPAWN {
                    self.summon_creature(
                        MIRAN_NPC_RAIDER,
                        Position::new(s[0], s[1], s[2], s[3]),
                        guid,
                        MIRAN_TEMPSUMMON_RAIDER,
                        25_000,
                    );
                }
            }
            23 => {
                self.do_script_text(MIRAN_SAY_3, guid, None, -1);
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, MIRAN_QUEST_PROTECTING, pos);
                }
            }
            _ => {}
        }
    }

    fn keeshan_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KeeshanAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Keeshan(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_corporal_keeshan_escortAI::Reset` (`:57-61`).
    pub(crate) fn keeshan_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.keeshan_state_mut(guid) {
            s.mocking_blow_timer_ms = 5000;
            s.shield_bash_timer_ms = 8000;
        }
    }

    /// `WaypointStart` (`:63-77`).
    pub(crate) fn keeshan_waypoint_start(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            27 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(KEESHAN_SAY_3, guid, Some(player), -1);
                }
                self.set_stand_state(guid, KEESHAN_STAND_STAND);
            }
            54 => {
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(KEESHAN_SAY_5, guid, Some(player), -1);
                }
            }
            _ => {}
        }
    }

    /// `WaypointReached` (`:79-94`).
    pub(crate) fn keeshan_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            26 => {
                self.set_stand_state(guid, KEESHAN_STAND_SIT);
                if let Some(player) = self.escort_player(guid) {
                    self.do_script_text(KEESHAN_SAY_2, guid, Some(player), -1);
                }
            }
            53 => {
                self.do_script_text(KEESHAN_SAY_4, guid, None, -1);
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, KEESHAN_QUEST_MISSING, pos);
                }
            }
            _ => {}
        }
    }

    /// `UpdateEscortAI` (`:96-119`): fixed-period combat timers
    /// (melee rides the generic AI).
    pub(crate) fn keeshan_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.current_victim(guid) else {
            return;
        };
        let mock_due = match self.keeshan_state_mut(guid) {
            Some(s) => {
                if s.mocking_blow_timer_ms < diff_ms {
                    s.mocking_blow_timer_ms = 5000;
                    true
                } else {
                    s.mocking_blow_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if mock_due {
            self.do_cast_spell_if_can(guid, KEESHAN_SPELL_MOCKING_BLOW, CastTarget::Unit(victim));
        }
        let bash_due = match self.keeshan_state_mut(guid) {
            Some(s) => {
                if s.shield_bash_timer_ms < diff_ms {
                    s.shield_bash_timer_ms = 8000;
                    true
                } else {
                    s.shield_bash_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if bash_due {
            self.do_cast_spell_if_can(guid, KEESHAN_SPELL_SHIELD_BASH, CastTarget::Unit(victim));
        }
    }

    /// `npc_watcher_selkinAI::Reset` (`duskwood.cpp:261`): walk off.
    pub(crate) fn selkin_reset(&mut self, guid: ObjectGuid) {
        self.set_walk(guid, false);
    }

    fn erland_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ErlandAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Erland(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_deathstalker_erlandAI::Reset` (`:138-145`): tracked pair
    /// clears off-escort.
    pub(crate) fn erland_reset(&mut self, guid: ObjectGuid) {
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING)
            && let Some(s) = self.erland_state_mut(guid)
        {
            s.rane_guid = ObjectGuid::EMPTY;
            s.quinn_guid = ObjectGuid::EMPTY;
        }
    }

    /// `MoveInLineOfSight` (`:80-97`): latch Rane/Quinn once within
    /// 30yd (map distance); the base call rides the framework (no MLOS
    /// dispatcher arm exists for escorts, matching galen/willix).
    pub(crate) fn erland_move_in_line_of_sight(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        let entry = self.creature(who).map_or(0, |c| c.info.entry);
        if entry != ERLAND_NPC_RANE && entry != ERLAND_NPC_QUINN {
            return;
        }
        let near = match (self.unit_position(guid), self.unit_position(who)) {
            (Some(m), Some(p)) => crate::visibility::dist3d(m, p) < 30.0,
            _ => false,
        };
        if !near {
            return;
        }
        if let Some(s) = self.erland_state_mut(guid) {
            if entry == ERLAND_NPC_RANE && s.rane_guid.is_empty() {
                s.rane_guid = who;
            }
            if entry == ERLAND_NPC_QUINN && s.quinn_guid.is_empty() {
                s.quinn_guid = who;
            }
        }
    }

    /// `WaypointReached` (`:99-136`): player-gated dialogue + credit.
    pub(crate) fn erland_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        let Some(player) = self.escort_player(guid) else {
            return;
        };
        let pos = self.unit_position(guid).unwrap_or_default();
        match point {
            0 => self.do_script_text(ERLAND_SAY_START_2, guid, Some(player), -1),
            13 => {
                self.do_script_text(ERLAND_SAY_END, guid, Some(player), -1);
                self.group_event_happens(player, ERLAND_QUEST_ERLAND, pos);
            }
            14 => {
                let rane = self
                    .erland_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.rane_guid);
                if !rane.is_empty() {
                    self.do_script_text(ERLAND_SAY_RANE, rane, Some(guid), -1);
                }
            }
            15 => self.do_script_text(ERLAND_SAY_RANE_REPLY, guid, None, -1),
            16 => self.do_script_text(ERLAND_SAY_CHECK_NEXT, guid, None, -1),
            24 => self.do_script_text(ERLAND_SAY_QUINN, guid, None, -1),
            25 => {
                let quinn = self
                    .erland_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.quinn_guid);
                if !quinn.is_empty() {
                    self.do_script_text(ERLAND_SAY_QUINN_REPLY, quinn, Some(guid), -1);
                }
            }
            26 => self.do_script_text(ERLAND_SAY_BYE, guid, None, -1),
            _ => {}
        }
    }

    /// `Aggro` (`:147-161`): always yells one of three.
    pub(crate) fn erland_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        let roll = self.rng.urand(0, 2);
        let text = match roll {
            0 => ERLAND_SAY_AGGRO_1,
            1 => ERLAND_SAY_AGGRO_2,
            _ => ERLAND_SAY_AGGRO_3,
        };
        self.do_script_text(text, guid, Some(who), -1);
    }

    /// `npc_professor_phizzlethorpeAI::WaypointReached` (`:57-95`):
    /// player-gated dialogue + surge summons + credit.
    pub(crate) fn phizzlethorpe_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        let Some(player) = self.escort_player(guid) else {
            return;
        };
        let pos = self.unit_position(guid).unwrap_or_default();
        match point {
            4 => self.do_script_text(PHIZ_SAY_2, guid, Some(player), -1),
            5 => self.do_script_text(PHIZ_SAY_3, guid, Some(player), -1),
            8 => self.do_script_text(PHIZ_EMOTE_4, guid, None, -1),
            9 => {
                for s in [
                    [-2056.41, -2144.01, 20.59, 5.70],
                    [-2050.17, -2140.02, 19.54, 5.17],
                ] {
                    self.summon_creature(
                        PHIZ_NPC_VENGEFUL_SURGE,
                        Position::new(s[0], s[1], s[2], s[3]),
                        guid,
                        PHIZ_TEMPSUMMON_SURGE,
                        600_000,
                    );
                }
            }
            10 => self.do_script_text(PHIZ_SAY_5, guid, Some(player), -1),
            11 => {
                self.do_script_text(PHIZ_SAY_6, guid, Some(player), -1);
                self.escort_set_run(guid, true);
            }
            19 => self.do_script_text(PHIZ_SAY_7, guid, Some(player), -1),
            20 => {
                self.do_script_text(PHIZ_EMOTE_8, guid, None, -1);
                self.do_script_text(PHIZ_SAY_9, guid, Some(player), -1);
                self.group_event_happens(player, PHIZ_QUEST_SUNKEN, pos);
            }
            _ => {}
        }
    }

    /// `Aggro` (`:97`): yell (target is always self in the oracle).
    pub(crate) fn phizzlethorpe_aggro(&mut self, guid: ObjectGuid) {
        self.do_script_text(PHIZ_SAY_AGGRO, guid, None, -1);
    }

    /// `JustSummoned` (`:99`): surges attack Phizzlethorpe.
    pub(crate) fn phizzlethorpe_just_summoned(
        &mut self,
        summoner: ObjectGuid,
        created: ObjectGuid,
    ) {
        self.attack_start(created, summoner);
    }

    fn shakes_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut ShakesAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Shakes(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_shakes_o_breenAI::Reset` (`:154-164`): wave state clears
    /// off-escort; the event timer always re-arms.
    pub(crate) fn shakes_reset(&mut self, guid: ObjectGuid) {
        const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
        let escorting = self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING);
        if let Some(s) = self.shakes_state_mut(guid) {
            s.event_timer_ms = 20_000;
            if !escorting {
                s.wave = 0;
                s.naga_alive = 0;
            }
        }
        if !escorting {
            self.object_add_flag(
                guid,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNIT_NPC_FLAG_QUESTGIVER,
            );
        }
    }

    /// `DoSummon` (`:168`): 60s naga at a table coord.
    fn shakes_summon(&mut self, guid: ObjectGuid, entry: u32, index: usize) {
        let c = SHAKES_NAGA_COORDS[index.min(3)];
        self.summon_creature(
            entry,
            Position::new(c[0], c[1], c[2], c[3]),
            guid,
            SHAKES_TEMPSUMMON_NAGA,
            60_000,
        );
    }

    /// `DoWaveSummon` (`:170-190`).
    fn shakes_wave_summon(&mut self, guid: ObjectGuid) {
        let wave = match self.shakes_state_mut(guid) {
            Some(s) => {
                s.wave = s.wave.saturating_add(1);
                s.wave
            }
            None => return,
        };
        if wave == 3 {
            self.do_script_text(SHAKES_SAY_2, guid, None, -1);
        }
        match wave {
            1 | 3 => {
                self.shakes_summon(guid, SHAKES_NPC_RAIDER, 0);
                self.shakes_summon(guid, SHAKES_NPC_RAIDER, 1);
                self.shakes_summon(guid, SHAKES_NPC_SORCERESS, 2);
            }
            2 => {
                self.shakes_summon(guid, SHAKES_NPC_RAIDER, 0);
                self.shakes_summon(guid, SHAKES_NPC_RAIDER, 1);
            }
            _ => {}
        }
    }

    /// `FinishEvent` (`:192-207`): credit + state clear + reset, or
    /// disappear on failure.
    fn shakes_finish_event(&mut self, guid: ObjectGuid, success: bool) {
        if success {
            if let Some(player) = self.escort_player(guid) {
                let pos = self.unit_position(guid).unwrap_or_default();
                self.group_event_happens(player, SHAKES_QUEST_DEATH, pos);
            }
            self.escort_stop(guid);
            self.shakes_reset(guid);
        } else {
            self.disappear_and_die(guid);
        }
    }

    /// `JustSummoned` (`:209-220`): first-wave raider yells once;
    /// naga walk to the beach point (`SetNoXP` unmodeled: XP flags
    /// live in DB static flags).
    pub(crate) fn shakes_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        let created_entry = self.creature(created).map_or(0, |c| c.info.entry);
        let yell = match self.shakes_state_mut(summoner) {
            Some(s) => {
                let yell = s.wave == 1 && created_entry == SHAKES_NPC_RAIDER && s.naga_alive == 0;
                s.naga_alive = s.naga_alive.saturating_add(1);
                yell
            }
            None => return,
        };
        if yell {
            self.do_script_text(SHAKES_NAGA_YELL_1, created, None, -1);
        }
        let dest = SHAKES_NAGA_COORDS[3];
        self.set_walk(created, false);
        self.creature_move_point(
            created,
            0,
            Position::new(dest[0], dest[1], dest[2], 0.0),
            MOVE_PATHFINDING,
            0.0,
            0.0,
        );
    }

    /// `SummonedCreatureJustDied` (`:222-226`): count down (`loot`
    /// is unmodeled in the port).
    pub(crate) fn shakes_summoned_creature_just_died(&mut self, summoner: ObjectGuid) {
        if let Some(s) = self.shakes_state_mut(summoner) {
            s.naga_alive = s.naga_alive.wrapping_sub(1);
        }
    }

    /// `SummonedMovementInform` (`:228-235`): arrival trades threat.
    pub(crate) fn shakes_summoned_movement_inform(
        &mut self,
        summoner: ObjectGuid,
        created: ObjectGuid,
        point_id: u32,
    ) {
        if point_id == 0 {
            self.add_threat(summoner, created, 10.0);
            self.add_threat(created, summoner, 10.0);
        }
    }

    /// `UpdateEscortAI` (`:237-272`): 150yd player check + 20s waves;
    /// the base call rides the framework tick.
    pub(crate) fn shakes_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        let check_due = match self.shakes_state_mut(guid) {
            Some(s) => {
                if s.player_check_timer_ms < diff_ms {
                    s.player_check_timer_ms = 3000;
                    true
                } else {
                    s.player_check_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if check_due {
            let in_range = match (self.escort_player(guid), self.unit_position(guid)) {
                (Some(p), Some(m)) => self
                    .unit_position(p)
                    .is_some_and(|q| crate::visibility::dist3d(m, q) < 150.0),
                _ => false,
            };
            if !in_range {
                self.shakes_finish_event(guid, false);
                return;
            }
        }
        let wave_due = match self.shakes_state_mut(guid) {
            Some(s) => {
                if s.event_timer_ms < diff_ms {
                    true
                } else {
                    s.event_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if !wave_due {
            return;
        }
        let (wave, alive) = self
            .shakes_state_mut(guid)
            .map_or((0, 0), |s| (s.wave, s.naga_alive));
        if wave < 3 {
            self.shakes_wave_summon(guid);
            if let Some(s) = self.shakes_state_mut(guid) {
                s.event_timer_ms = 20_000;
            }
        } else if alive > 0 {
            if let Some(s) = self.shakes_state_mut(guid) {
                s.event_timer_ms = 1000;
            }
        } else {
            self.shakes_finish_event(guid, true);
        }
    }

    fn kinelory_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KineloryAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Kinelory(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_kineloryAI::Reset` (`:326-330`): rolled combat timers.
    pub(crate) fn kinelory_reset(&mut self, guid: ObjectGuid) {
        let bear = self.rng.urand(5000, 7000);
        let heal = self.rng.urand(2000, 5000);
        if let Some(s) = self.kinelory_state_mut(guid) {
            s.bear_form_timer_ms = bear;
            s.heal_timer_ms = heal;
        }
    }

    /// `JustRespawned` (`:332-336`): immune flag (base rides the
    /// framework).
    pub(crate) fn kinelory_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `WaypointReached` (`:338-371`).
    pub(crate) fn kinelory_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            9 => self.do_script_text(KIN_SAY_REACH_BOTTOM, guid, None, -1),
            16 => {
                self.do_script_text(KIN_SAY_WATCH_BACK, guid, None, -1);
                self.do_script_text(KIN_EMOTE_BELONGINGS, guid, None, -1);
            }
            17 => self.do_script_text(KIN_SAY_DATA_FOUND, guid, None, -1),
            18 => {
                self.do_script_text(KIN_SAY_ESCAPE, guid, None, -1);
                if let Some(player) = self.escort_player(guid) {
                    self.set_facing_to_object(guid, player);
                }
                self.escort_set_run(guid, true);
            }
            33 => {
                self.do_script_text(KIN_SAY_FINISH, guid, None, -1);
                if let Some(quae) = self.nearest_creature_with_entry(guid, KIN_NPC_QUAE, 10.0) {
                    self.do_script_text(KIN_EMOTE_HAND_PACK, guid, Some(quae), -1);
                    self.set_facing_to_object(guid, quae);
                }
            }
            34 => {
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, KIN_QUEST_HINTS, pos);
                }
            }
            _ => {}
        }
    }

    /// `Aggro` (`:373-379`): Jorell gets his own text, else a 1-in-10
    /// yell.
    pub(crate) fn kinelory_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.creature(who).map_or(0, |c| c.info.entry) == KIN_NPC_JORELL {
            self.do_script_text(KIN_SAY_AGGRO_JORELL, who, Some(guid), -1);
        } else if self.rng.urand(0, 9) == 0 {
            self.do_script_text(KIN_SAY_AGGRO_KINELORY, guid, None, -1);
        }
    }

    /// `UpdateEscortAI` (`:381-406`): bear/heal timers gated on the
    /// victim (melee rides the generic AI). Re-arms are `CAST_OK`
    /// gated: a failed cast retries next tick.
    pub(crate) fn kinelory_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.current_victim(guid).is_none() {
            return;
        }
        let bear_roll = self.rng.urand(25_000, 30_000);
        let bear_due = self
            .kinelory_state_mut(guid)
            .is_some_and(|s| s.bear_form_timer_ms < diff_ms);
        if bear_due {
            if self.do_cast_spell_if_can(guid, KIN_SPELL_BEAR_FORM, CastTarget::SelfCast)
                && let Some(s) = self.kinelory_state_mut(guid)
            {
                s.bear_form_timer_ms = bear_roll;
            }
        } else if let Some(s) = self.kinelory_state_mut(guid) {
            s.bear_form_timer_ms -= diff_ms;
        }
        let heal_roll = self.rng.urand(15_000, 25_000);
        let heal_ready = self
            .kinelory_state_mut(guid)
            .is_some_and(|s| s.heal_timer_ms < diff_ms)
            && self.creature_health_percent(guid) < 0.8;
        if heal_ready {
            if self.do_cast_spell_if_can(guid, KIN_SPELL_REJUVENATION, CastTarget::SelfCast)
                && let Some(s) = self.kinelory_state_mut(guid)
            {
                s.heal_timer_ms = heal_roll;
            }
        } else if let Some(s) = self.kinelory_state_mut(guid) {
            if s.heal_timer_ms >= diff_ms {
                s.heal_timer_ms -= diff_ms;
            }
        }
    }

    fn tapoke_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut TapokeAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Tapoke(s)) => Some(s),
            _ => None,
        }
    }

    /// Slim's guardian friend, if present.
    fn tapoke_find_friend(&self, guid: ObjectGuid) -> Option<ObjectGuid> {
        self.pets
            .iter()
            .find(|(pet, st)| {
                st.owner == guid
                    && self
                        .creatures
                        .get(*pet)
                        .is_some_and(|c| c.info.entry == TAP_NPC_SLIMS_FRIEND)
            })
            .map(|(pet, _)| *pet)
    }

    /// `DespawnFriendIfExists` (`:406-410`): unsummon-delete the pet.
    pub(crate) fn tapoke_despawn_friend(&mut self, guid: ObjectGuid) {
        if let Some(friend) = self.tapoke_find_friend(guid) {
            // `Unsummon(PET_SAVE_AS_DELETED)`: permanent removal.
            self.despawn_creature_now(friend, 0);
        }
    }

    /// `npc_tapoke_slim_jahnAI::Reset` (`:196-202`): rolled pummel.
    pub(crate) fn tapoke_reset(&mut self, guid: ObjectGuid) {
        let pummel = self.rng.urand(1400, 2700);
        if let Some(s) = self.tapoke_state_mut(guid) {
            s.next_phase_delay_ms = 0;
            s.dialog_phase = 0;
            s.beaten = false;
            s.pummel_timer_ms = pummel;
        }
    }

    /// `JustDied` (`:205-210`): friend cleanup; the quest-fail rides
    /// the framework (matches the `npc_escortAI::JustDied` base call).
    pub(crate) fn tapoke_just_died(&mut self, guid: ObjectGuid) {
        self.tapoke_despawn_friend(guid);
    }

    /// `JustRespawned` (`:212-226`): faction restore + Mikhail
    /// announce (respawn-delay backup/restore has no helper; the
    /// respawn system owns the delay).
    pub(crate) fn tapoke_just_respawned(&mut self, guid: ObjectGuid) {
        self.set_faction_template_id(guid, TAP_FACTION_FRIENDLY);
        if let Some(mikhail) = self.nearest_creature_with_entry(guid, TAP_NPC_MIKHAIL, 20.0) {
            self.do_script_text(TAP_SAY_MIKHAIL_5, mikhail, None, -1);
        }
    }

    /// `WaypointReached` (`:228-250`): run + attackable at the
    /// mailbox; fail + cleanup at the gate.
    pub(crate) fn tapoke_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            TAP_WP_MAILBOX => {
                self.escort_set_run(guid, true);
                self.set_faction_template_id(guid, TAP_FACTION_NEUTRAL);
            }
            TAP_WP_GATE => {
                if let Some(player) = self.escort_player(guid) {
                    self.group_event_fail_happens(player, TAP_QUEST_MISSING);
                }
                self.tapoke_despawn_friend(guid);
            }
            _ => {}
        }
    }

    /// `Aggro` (`:252-263`): call the friend once (`CAST_OK` gated);
    /// the say only fires while escorting.
    pub(crate) fn tapoke_aggro(&mut self, guid: ObjectGuid) {
        if self.tapoke_find_friend(guid).is_some() {
            return;
        }
        if self.do_cast_spell_if_can(guid, TAP_SPELL_CALL_FRIENDS, CastTarget::SelfCast)
            && self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING)
        {
            self.do_script_text(TAP_SAY_PROGRESS_1, guid, None, -1);
        }
    }

    /// `AttackedBy` (`:265-271`): engage when victim-less and not
    /// friendly to the attacker.
    pub(crate) fn tapoke_attacked_by(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if who.is_empty() || self.current_victim(guid).is_some() {
            return;
        }
        // `IsFriendlyTo` has no helper; the faction-189 neutral shape
        // engages (recorded approximation).
        self.attack_start(guid, who);
    }

    /// `JustStartedEscort` (`:368-372`): stealth + waypoint options
    /// (no pathfinding, 750ms first delay).
    pub(crate) fn tapoke_just_started_escort(&mut self, guid: ObjectGuid) {
        self.do_cast_spell_if_can(guid, TAP_SPELL_STEALTH, CastTarget::SelfCast);
        self.escort_configure_waypoints(guid, false, 750);
    }

    /// `DamageTaken` (`:374-404`): zero the killing blow, play beaten.
    pub(crate) fn tapoke_damage_taken(&mut self, guid: ObjectGuid, damage: &mut u32) {
        const UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        let hp = self.creatures.get(&guid).map_or(0, |c| c.unit.health());
        let pct = self.creature_health_percent(guid);
        if *damage <= hp && pct >= 0.2 {
            return;
        }
        *damage = 0;
        if let Some(s) = self.tapoke_state_mut(guid) {
            s.beaten = true;
        }
        if let Some(friend) = self.tapoke_find_friend(guid) {
            self.combat_stop(friend, true);
            self.remove_all_auras(friend);
            self.delete_threat_list(friend);
            self.object_add_flag(
                friend,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_SPAWNING | UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.do_script_text(TAP_SAY_FRIEND_2, friend, None, -1);
        }
        self.escort_set_paused(guid, true);
        self.set_faction_template_id(guid, TAP_FACTION_FRIENDLY_TO_ALL);
        self.remove_all_auras(guid);
        self.delete_threat_list(guid);
        self.combat_stop(guid, true);
        self.escort_set_run(guid, false);
    }

    /// `UpdateEscortAI` (`:273-366`): beaten dialog machine, else
    /// CAST_OK-gated pummel (melee rides the generic AI).
    pub(crate) fn tapoke_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.tapoke_state_mut(guid).is_some_and(|s| s.just_created) {
            if let Some(s) = self.tapoke_state_mut(guid) {
                s.just_created = false;
            }
            self.tapoke_just_respawned(guid);
        }
        let beaten = self.tapoke_state_mut(guid).is_some_and(|s| s.beaten);
        if beaten {
            let fire = match self.tapoke_state_mut(guid) {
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
            if !fire {
                return;
            }
            let phase = self.tapoke_state_mut(guid).map_or(0, |s| s.dialog_phase);
            match phase {
                0 => {
                    if let Some(player) = self.escort_player(guid) {
                        self.set_facing_to_object(guid, player);
                        if let Some(friend) = self.tapoke_find_friend(guid) {
                            self.set_facing_to_object(friend, player);
                        }
                    }
                    if let Some(s) = self.tapoke_state_mut(guid) {
                        s.next_phase_delay_ms = 2000;
                    }
                }
                1 => {
                    self.tapoke_despawn_friend(guid);
                    self.handle_emote_command(guid, TAP_EMOTE_BEG);
                    self.do_script_text(TAP_SAY_PROGRESS_3, guid, None, -1);
                    if let Some(s) = self.tapoke_state_mut(guid) {
                        s.next_phase_delay_ms = 4000;
                    }
                }
                2 => {
                    self.handle_emote_command(guid, TAP_EMOTE_TALK);
                    self.do_script_text(TAP_SAY_PROGRESS_4, guid, None, -1);
                    if let Some(s) = self.tapoke_state_mut(guid) {
                        s.next_phase_delay_ms = 6000;
                    }
                }
                3 => {
                    if let Some(player) = self.escort_player(guid) {
                        let pos = self.unit_position(guid).unwrap_or_default();
                        self.group_event_happens(player, TAP_QUEST_MISSING, pos);
                    }
                    self.escort_stop(guid);
                    // `ForcedDespawn(1000)` + 2s respawn: the respawn
                    // delay restore (`SetRespawnDelay`) has no helper.
                    self.despawn_creature_now(guid, 2);
                    if let Some(s) = self.tapoke_state_mut(guid) {
                        s.next_phase_delay_ms = 0;
                        s.dialog_phase = 0;
                        s.beaten = false;
                    }
                    return;
                }
                _ => {}
            }
            if let Some(s) = self.tapoke_state_mut(guid) {
                s.dialog_phase = s.dialog_phase.saturating_add(1);
            }
            return;
        }
        let Some(victim) = self.current_victim(guid) else {
            return;
        };
        let pummel_roll = self.rng.urand(7300, 15_000);
        let pummel_due = self
            .tapoke_state_mut(guid)
            .is_some_and(|s| s.pummel_timer_ms < diff_ms);
        if pummel_due {
            if self.do_cast_spell_if_can(guid, TAP_SPELL_PUMMEL, CastTarget::Unit(victim))
                && let Some(s) = self.tapoke_state_mut(guid)
            {
                s.pummel_timer_ms = pummel_roll;
            }
        } else if let Some(s) = self.tapoke_state_mut(guid) {
            s.pummel_timer_ms -= diff_ms;
        }
    }

    fn stitches_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut StitchesAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Stitches(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_stitchesAI::Reset` (`:421-426`).
    pub(crate) fn stitches_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.stitches_state_mut(guid) {
            s.aura_of_rot_timer_ms = 0;
            s.launch_timer_ms = 10_000;
            s.launch_checked = false;
        }
    }

    /// `DespawnWatcher` (`:459-469`).
    fn stitches_despawn_watchers(&mut self, guid: ObjectGuid) {
        let watchers = self
            .stitches_state_mut(guid)
            .map_or(Vec::new(), |s| s.watchmen.clone());
        for w in watchers {
            if self.creatures.get(&w).is_some_and(|c| c.unit.is_alive()) {
                self.disappear_and_die(w);
            }
            if let Some(s) = self.stitches_state_mut(guid) {
                s.watchmen.retain(|x| *x != w);
            }
        }
    }

    /// `npc_stitchesAI::JustDied` (`:428-447`): town-crier yell,
    /// watcher cleanup, Dodds/Paige home, Sirra's `StitchesDied`.
    pub(crate) fn stitches_just_died(&mut self, guid: ObjectGuid) {
        let (crier, dodds, paige, sirra) = self.stitches_state_mut(guid).map_or(
            (
                ObjectGuid::EMPTY,
                ObjectGuid::EMPTY,
                ObjectGuid::EMPTY,
                ObjectGuid::EMPTY,
            ),
            |s| (s.town_crier, s.dodds, s.paige, s.sirra),
        );
        if !crier.is_empty()
            && self
                .creatures
                .get(&crier)
                .is_some_and(|c| c.unit.is_alive())
        {
            self.do_script_text(STIT_TOWNCRIER_YELL_5, crier, None, -1);
        }
        self.stitches_despawn_watchers(guid);
        if !dodds.is_empty() {
            self.creature_move_home(dodds);
        }
        if !paige.is_empty() {
            self.creature_move_home(paige);
        }
        if !sirra.is_empty() {
            self.sirra_vonindi_stitches_died(sirra);
        }
    }

    /// `KilledUnit` (`:449-457`): Selkin's death pages the crier.
    pub(crate) fn stitches_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if victim.is_empty()
            || self.creature(victim).map_or(0, |c| c.info.entry) != STIT_NPC_SELKIN_ENTRY
        {
            return;
        }
        let crier = self
            .stitches_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.town_crier);
        if !crier.is_empty()
            && self
                .creatures
                .get(&crier)
                .is_some_and(|c| c.unit.is_alive())
        {
            self.do_script_text(STIT_TOWNCRIER_YELL_3, crier, None, -1);
        }
    }

    /// `SummonWatchman` (`:471`): 10s temp summon.
    fn stitches_summon_watchman(&mut self, guid: ObjectGuid, index: usize) -> Option<ObjectGuid> {
        // `TEMPSUMMON_DEAD_DESPAWN` (= 7).
        const DEAD_DESPAWN: u32 = 7;
        let w = STIT_WATCHMAN[index.min(STIT_WATCHMAN.len() - 1)];
        self.summon_creature(
            w.0,
            Position::new(w.1, w.2, w.3, w.4),
            guid,
            DEAD_DESPAWN,
            10_000,
        )
    }

    /// `AddToFormation` (`:473-479`): 4yd, MOVE | AGGRO | EVADE.
    fn stitches_add_to_formation(&mut self, leader: ObjectGuid, member: ObjectGuid) {
        if leader.is_empty() || member.is_empty() {
            return;
        }
        let (mx, my) = self
            .unit_position(member)
            .map_or((0.0, 0.0), |p| (p.x, p.y));
        let (lx, ly, lo) = self
            .unit_position(leader)
            .map_or((0.0, 0.0, 0.0), |p| (p.x, p.y, p.o));
        // `GetAngle` minus orientation, wrapped (matches the
        // blastmaster chomper join).
        let angle = (my - ly).atan2(mx - lx) - lo + 2.0 * core::f32::consts::PI;
        self.join_creature_group(
            member,
            member.counter(),
            leader,
            leader.counter(),
            4.0,
            angle,
            OPTION_FORMATION_MOVE | OPTION_AGGRO_TOGETHER | OPTION_EVADE_TOGETHER,
        );
    }

    /// `JustSummoned` (`:481-509`): watchman staging + Selkin start.
    /// `SetCombatStartPosition` has no helper (home covers respawn).
    pub(crate) fn stitches_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        if let Some(s) = self.stitches_state_mut(summoner) {
            s.watchmen.push(created);
        }
        match self.creature(created).map_or(0, |c| c.info.entry) {
            STIT_NPC_HUTCHINS => {
                self.set_walk(created, false);
                let p = STIT_HUTCHINS_STAGE;
                self.creature_move_point(
                    created,
                    0,
                    Position::new(p[0], p[1], p[2], 0.0),
                    MOVE_PATHFINDING,
                    0.0,
                    0.0,
                );
                self.creature_set_home_position(created, Position::new(p[0], p[1], p[2], p[3]));
            }
            STIT_NPC_BLOMBERG_ENTRY => {
                self.set_walk(created, false);
                let p = STIT_BLOMBERG_STAGE;
                self.creature_move_point(
                    created,
                    0,
                    Position::new(p[0], p[1], p[2], 0.0),
                    MOVE_PATHFINDING,
                    0.0,
                    0.0,
                );
                self.creature_set_home_position(created, Position::new(p[0], p[1], p[2], p[3]));
                // Dodds/Paige guids ride the converted Blomberg AI
                // (`watcher_blomberg.cpp`: `DoddsGuid`/`PaigeGuid`).
                if let Some(CreatureScriptAi::WatcherBlomberg(b)) =
                    self.ai.get(&created).and_then(|ai| ai.script.as_ref())
                {
                    let (dodds, paige) = (b.dodds, b.paige);
                    if let Some(s) = self.stitches_state_mut(summoner) {
                        s.dodds = dodds;
                        s.paige = paige;
                    }
                }
            }
            STIT_NPC_SELKIN_ENTRY => {
                // `pSummonedAI->Start(true)`: walk-off escort, no
                // player/quest binding.
                self.escort_start(created, true, None, 0, false, false);
            }
            _ => {}
        }
    }

    /// `SummonedCreatureJustDied` (`:511`).
    pub(crate) fn stitches_summoned_creature_just_died(
        &mut self,
        summoner: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if let Some(s) = self.stitches_state_mut(summoner) {
            s.watchmen.retain(|g| *g != victim);
        }
    }

    /// `LaunchStitches` (`duskwood.cpp:648-661`): town-crier capture
    /// (400yd) + sirra guid + default `Start()` (run, no player/quest),
    /// from the converted Sirra summon path.
    pub(crate) fn stitches_launch(&mut self, stitches: ObjectGuid, sirra: ObjectGuid) {
        if let Some(crier) = self.nearest_creature_with_entry(stitches, STIT_NPC_TOWN_CRIER, 400.0)
        {
            if let Some(s) = self.stitches_state_mut(stitches) {
                s.town_crier = crier;
            }
        }
        if let Some(s) = self.stitches_state_mut(stitches) {
            s.sirra = sirra;
        }
        self.escort_start(stitches, true, None, 0, false, false);
    }

    /// `WaypointReached` (`:513-~600`).
    #[allow(clippy::too_many_lines)] // waypoint transcription
    pub(crate) fn stitches_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            10 | 29 => self.do_script_text(STIT_STITCHES_YELL_1, guid, None, -1),
            30 => {
                let crier = self
                    .stitches_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.town_crier);
                if !crier.is_empty()
                    && self
                        .creatures
                        .get(&crier)
                        .is_some_and(|c| c.unit.is_alive())
                {
                    self.do_script_text(STIT_TOWNCRIER_YELL_1, crier, None, -1);
                }
            }
            31 => {
                self.stitches_summon_watchman(guid, 0);
                self.stitches_summon_watchman(guid, 1);
            }
            34 => {
                if let Some(cutford) =
                    self.nearest_creature_with_entry(guid, STIT_NPC_CUTFORD, 300.0)
                {
                    if let Some(s) = self.stitches_state_mut(guid) {
                        s.watchmen.push(cutford);
                    }
                    self.set_walk(cutford, false);
                    // `GetDistance2d(40.0)` (2D read).
                    let near = match (self.unit_position(guid), self.unit_position(cutford)) {
                        (Some(m), Some(p)) => {
                            let dx = m.x - p.x;
                            let dy = m.y - p.y;
                            (dx * dx + dy * dy).sqrt() <= 40.0
                        }
                        _ => false,
                    };
                    if near {
                        self.attack_start(cutford, guid);
                    } else {
                        let p = STIT_CUTFORD_STAGE;
                        self.creature_move_point(
                            cutford,
                            0,
                            Position::new(p[0], p[1], p[2], 0.0),
                            MOVE_PATHFINDING,
                            0.0,
                            0.0,
                        );
                        self.creature_set_home_position(
                            cutford,
                            Position::new(p[0], p[1], p[2], 0.0),
                        );
                    }
                }
            }
            35 => {
                let crier = self
                    .stitches_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.town_crier);
                if !crier.is_empty()
                    && self
                        .creatures
                        .get(&crier)
                        .is_some_and(|c| c.unit.is_alive())
                {
                    self.do_script_text(STIT_TOWNCRIER_YELL_2, crier, None, -1);
                }
            }
            39 => {
                let leader = self.stitches_summon_watchman(guid, 3);
                let m4 = self.stitches_summon_watchman(guid, 4);
                let m5 = self.stitches_summon_watchman(guid, 5);
                let m6 = self.stitches_summon_watchman(guid, 6);
                if let (Some(l), Some(a), Some(b), Some(c)) = (leader, m4, m5, m6) {
                    self.stitches_add_to_formation(l, a);
                    self.stitches_add_to_formation(l, b);
                    self.stitches_add_to_formation(l, c);
                    self.set_walk(l, false);
                }
            }
            61 => {
                self.do_script_text(STIT_STITCHES_YELL_1, guid, None, -1);
                self.stitches_summon_watchman(guid, 7);
                self.stitches_summon_watchman(guid, 8);
                let crier = self
                    .stitches_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.town_crier);
                if !crier.is_empty()
                    && self
                        .creatures
                        .get(&crier)
                        .is_some_and(|c| c.unit.is_alive())
                {
                    self.do_script_text(STIT_TOWNCRIER_YELL_4, crier, None, -1);
                }
            }
            65 => {
                if let Some(pos) = self.unit_position(guid) {
                    self.creature_set_home_position(guid, Position::new(pos.x, pos.y, pos.z, 1.64));
                }
                self.escort_stop(guid);
                self.creature_move_random(guid, true, 0.0, 0);
            }
            _ => {}
        }
    }

    /// `Aggro` (`duskwood.cpp:581-585`): 1-in-4 yell.
    pub(crate) fn stitches_aggro(&mut self, guid: ObjectGuid) {
        if self.rng.urand(0, 3) == 0 {
            self.do_script_text(STIT_STITCHES_YELL_2, guid, None, -1);
        }
    }

    /// `UpdateEscortAI` (`:587-618`): 10s emergency launch when never
    /// started, then a 3s victim-targeted Aura of Rot recast in combat
    /// (melee rides the generic AI tick).
    pub(crate) fn stitches_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let launch_due = match self.stitches_state_mut(guid) {
            Some(s) if !s.launch_checked => {
                if s.launch_timer_ms < diff_ms {
                    true
                } else {
                    s.launch_timer_ms -= diff_ms;
                    false
                }
            }
            Some(_) | None => false,
        };
        if launch_due {
            // `Start()` with defaults (run, no player/quest `:596,657`).
            if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
                self.escort_start(guid, true, None, 0, false, false);
            }
            if let Some(s) = self.stitches_state_mut(guid) {
                s.launch_checked = true;
            }
        }
        let Some(victim) = self.current_victim(guid) else {
            return;
        };
        let aura_due = match self.stitches_state_mut(guid) {
            Some(s) => {
                if s.aura_of_rot_timer_ms < diff_ms {
                    true
                } else {
                    s.aura_of_rot_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        // `DoCastSpellIfCan(victim, SPELL_AURA_OF_ROT) == CAST_OK`
        // re-arms 3000 (`:608-616`); a failed cast retries next tick.
        if aura_due
            && self.do_cast_spell_if_can(guid, STIT_SPELL_AURA_OF_ROT, CastTarget::Unit(victim))
            && let Some(s) = self.stitches_state_mut(guid)
        {
            s.aura_of_rot_timer_ms = 3000;
        }
    }

    fn kernobee_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut KernobeeAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Kernobee(s)) => Some(s),
            _ => None,
        }
    }

    /// `JustRespawned` (`:679-683`): immune flag (base rides the
    /// framework).
    pub(crate) fn kernobee_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `StartQuest` tail (`:848-870`): the `script_hooks` accept arm
    /// already says/stands/unflags/follows the bomb half; this stores
    /// the bomb and arms step 1.
    pub(crate) fn kernobee_on_quest_accept(&mut self, guid: ObjectGuid, bomb: ObjectGuid) {
        if let Some(s) = self.kernobee_state_mut(guid) {
            s.bomb = bomb;
            s.next_step = 1;
            // `StartQuest` (`:859`) leaves the step timer at the
            // `QuestReset` value (2000); step 1 re-arms it to 500 only
            // on a miss.
            s.timer_ms = 2000;
        }
    }

    /// `QuestReset` (`:834-840`): dead-stand + timers + step reset
    /// (ctor calls it once; the pre-quest lying visual on first spawn
    /// is DB data).
    fn kernobee_quest_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.kernobee_state_mut(guid) {
            s.next_step = 0;
            s.timer_ms = 2000;
            s.end_pos_timer_ms = 10_000;
            s.can_see_end = false;
        }
        self.set_stand_state(guid, KERN_STAND_DEAD);
    }

    /// `npc_kernobeeAI::JustDied` (`:827-833`): base (the framework
    /// fails the quest) + `QuestReset` + bomb cleanup.
    pub(crate) fn kernobee_just_died(&mut self, guid: ObjectGuid) {
        let bomb = self
            .kernobee_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.bomb);
        if !bomb.is_empty() && self.creatures.contains_key(&bomb) {
            self.disappear_and_die(bomb);
        }
        self.kernobee_quest_reset(guid);
    }

    /// `npc_kernobeeAI::UpdateFollowerAI` (`:685-825`): steps 5/6 run
    /// pre-gate; the rest of the next-step/end-pos machine runs
    /// off-combat while following (combat rides the generic follower
    /// tick; melee rides the generic AI).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(crate) fn kernobee_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let bomb = self
            .kernobee_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.bomb);
        let next = self.kernobee_state_mut(guid).map_or(0, |s| s.next_step);
        // Steps 5/6 (complete-state machine) run before the combat gate.
        if next == 5 || next == 6 {
            let due = match self.kernobee_state_mut(guid) {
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
            if next == 5 {
                // `CastSpell(creature, SPELL_EXPLOSION, true)` (`:694`):
                // triggered. A missing bomb leaves the timer elapsed so
                // the step retries, as the oracle does.
                if self.creatures.contains_key(&bomb) {
                    let _ = self.cast_spell(
                        bomb,
                        KERN_SPELL_EXPLOSION,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                    if let Some(s) = self.kernobee_state_mut(guid) {
                        s.next_step = 6;
                        s.timer_ms = 200;
                    }
                }
            } else if !bomb.is_empty() && self.creatures.contains_key(&bomb) {
                if let Some(s) = self.kernobee_state_mut(guid) {
                    s.next_step = 0;
                }
                self.disappear_and_die(bomb);
                self.disappear_and_die(guid);
            } else if let Some(s) = self.kernobee_state_mut(guid) {
                s.timer_ms = 200;
            }
            return;
        }
        if self.current_victim(guid).is_some()
            || !self.escort_has_state(guid, crate::escort::STATE_FOLLOW_INPROGRESS)
            || self.escort_has_state(guid, crate::escort::STATE_FOLLOW_COMPLETE)
        {
            return;
        }
        if bomb.is_empty() || next == 0 {
            return;
        }
        if next == 1 {
            let due = match self.kernobee_state_mut(guid) {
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
            // `FindNearestCreature(NPC_ALARM_A_BOMB_2600, 10.0)`.
            let near = self
                .nearest_creature_with_entry(guid, KERN_NPC_BOMB, 10.0)
                .is_some();
            if near {
                // `SetWalk(true)`: speed influences follower speed.
                self.set_walk(guid, true);
                self.follower_set_paused(guid, false);
                if let Some(s) = self.kernobee_state_mut(guid) {
                    // 5 minutes.
                    s.timer_ms = 300_000;
                    s.next_step = 2;
                }
            } else if let Some(s) = self.kernobee_state_mut(guid) {
                s.timer_ms = 500;
            }
            return;
        }
        if next == 2 {
            let due = match self.kernobee_state_mut(guid) {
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
            if due && self.creatures.contains_key(&bomb) {
                // Triggered (`:746`).
                let _ = self.cast_spell(
                    bomb,
                    KERN_SPELL_EXPLOSION,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                if let Some(s) = self.kernobee_state_mut(guid) {
                    // Skip to they both die.
                    s.next_step = 6;
                    s.timer_ms = 200;
                }
            }
            // Falls through to the end-pos check below on the same tick.
        }
        let end_due = match self.kernobee_state_mut(guid) {
            Some(s) => {
                if s.end_pos_timer_ms < diff_ms {
                    s.end_pos_timer_ms = 200;
                    true
                } else {
                    s.end_pos_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if !end_due {
            return;
        }
        let (step, seen) = self
            .kernobee_state_mut(guid)
            .map_or((0, false), |s| (s.next_step, s.can_see_end));
        // `IsWithinDist3d(..., 2 * INTERACTION_DISTANCE)` (`:760-779`):
        // 3D within 10.0 of the see-end / end positions.
        let near = |me: Option<Position>, pos: [f32; 3]| {
            me.is_some_and(|m| {
                let dx = m.x - pos[0];
                let dy = m.y - pos[1];
                let dz = m.z - pos[2];
                (dx * dx + dy * dy + dz * dz).sqrt() < 10.0
            })
        };
        let bomb_at_end = near(self.unit_position(bomb), KERN_POS_SEE_END);
        let me_at_see_end = near(self.unit_position(guid), KERN_POS_SEE_END);
        let me_at_end = near(self.unit_position(guid), KERN_POS_END);
        if step == 2 && bomb_at_end {
            if let Some(s) = self.kernobee_state_mut(guid) {
                s.next_step = 3;
                s.timer_ms = 20_000;
            }
            self.do_script_text(KERN_SAY_BOMB_SEE_END, bomb, None, -1);
        }
        if !seen && me_at_see_end {
            self.do_script_text(KERN_SAY_SEE_END, guid, None, -1);
            if let Some(s) = self.kernobee_state_mut(guid) {
                s.can_see_end = true;
            }
        } else if seen && me_at_end {
            self.do_script_text(KERN_SAY_END, guid, None, -1);
            if let Some(s) = self.kernobee_state_mut(guid) {
                s.next_step = 5;
                s.timer_ms = 2500;
            }
            self.follower_set_complete(guid, true);
            if let Some(player) = self.follower_leader(guid) {
                let pos = self.unit_position(guid).unwrap_or_default();
                self.group_event_happens(player, KERN_QUEST_FINE_MESS, pos);
            }
            // The commented `MovePoint`/`ForcedDespawn` arms stay dropped.
        }
        if step == 3 {
            let due = match self.kernobee_state_mut(guid) {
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
            if due && self.creatures.contains_key(&bomb) {
                // Triggered self-detonation plus mutual full-health
                // damage (`:801-803`).
                let _ = self.cast_spell(
                    bomb,
                    KERN_SPELL_EXPLOSION,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                let hp = self.creatures.get(&guid).map_or(0, |c| c.unit.health());
                self.deal_damage(bomb, guid, hp.max(1), false);
                let bhp = self.creatures.get(&bomb).map_or(0, |c| c.unit.health());
                self.deal_damage(bomb, bomb, bhp.max(1), false);
                if let Some(s) = self.kernobee_state_mut(guid) {
                    s.next_step = 4;
                    s.timer_ms = 200;
                }
            }
        }
        if step == 4 {
            let due = match self.kernobee_state_mut(guid) {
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
            if due && self.creatures.contains_key(&bomb) {
                let bhp = self.creatures.get(&bomb).map_or(0, |c| c.unit.health());
                self.deal_damage(bomb, bomb, bhp.max(1), false);
                if let Some(s) = self.kernobee_state_mut(guid) {
                    s.next_step = 0;
                }
                let hp = self.creatures.get(&guid).map_or(0, |c| c.unit.health());
                self.deal_damage(bomb, guid, hp.max(1), false);
            }
        }
    }
}
