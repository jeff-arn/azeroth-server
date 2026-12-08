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
use crate::creature_groups::OPTION_ESCORT_FORMATION;

// ===== lane cai_ek_zones (consts + state) =====
#[allow(dead_code)] // used by undispatched hooks
const DUSK_NPC_STITCHES: u32 = 412;
#[allow(dead_code)] // used by undispatched hooks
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
// - npc_caravan_mule -> CaravanMule, STATELESS, reset/damage_taken(N)/
//   attack_start(N).
// - npc_henze_faulk -> HenzeFaulk, HenzeFaulkAi, reset/
//   move_in_line_of_sight (explicit no-op)/spell_hit/update.
// - npc_obsidion -> Obsidion, ObsidionAi, reset/aggro/
//   summoned_creature_despawn/just_respawned/update.
// - npc_lady_sylvanas_windrunner -> Sylvanas, SylvanasAi,
//   reset/enter_combat/update.
// - npc_slims_friend -> SlimsFriend, SlimsFriendAi, reset/
//   attacked_by/attack_start/update.
// - npc_professor_phizzlethorpe, npc_shakes_o_breen, npc_kinelory,
//   npc_watcher_selkin, npc_stitches, npc_rinji, npc_miran,
//   npc_corporal_keeshan, npc_deathstalker_erland, npc_tapoke_slim_jahn:
//   all `npc_escortAI`-derived -> follow-up escort-content slice owns
//   these scripts (see unresolved).
// - npc_galen_goodward -> GalenGoodward, GalenGoodwardAi,
//   reset/aggro/waypoint_start/waypoint_reached/escort_update
//   (+ quest-accept Start in `script_hooks`).
// (N) = implemented, no dispatcher yet (caravan-mule hooks,
// blomberg/sirra `reset_creature`); the rest route via the dispatchers
// named below (didier `group_member_just_died` routes via the S17
// `notify_creature_group_member_died` dispatch).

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
    #[allow(dead_code)] // Field; reader unmodeled (see lane unresolved)
    event_started: bool,
    event_step: u32,
    event_timer_ms: u32,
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

    /// `watcher_blomberg_reset`.
    pub(super) fn watcher_blomberg_reset(&mut self, guid: ObjectGuid) {
        self.set_walk(guid, false);
    }

    /// `watcher_blomberg_reset_creature`.
    /// NO-DISPATCHER-YET (see unresolved).
    #[allow(dead_code)] // NO-DISPATCHER-YET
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
        // NEEDS-MAP-HELPER: `ForceValuesUpdateAtIndex(UNIT_DYNAMIC_FLAGS)`
        //.
        if let Some(s) = self.commander_felstrom_state_mut(guid) {
            s.suicide_timer_ms = 1500;
            s.suicide = false;
        }
    }

    /// `commander_felstrom_just_died`.
    #[allow(clippy::unused_self)]
    pub(super) fn commander_felstrom_just_died(&mut self, guid: ObjectGuid) {
        let _ = guid;
        // NEEDS-MAP-HELPER: killer-entry check (`== 771`) +
        // `SetLootRecipient(nullptr)`.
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

    /// `sirra_vonindi_reset` (empty).
    #[allow(clippy::unused_self)]
    pub(super) fn sirra_vonindi_reset(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `sirra_vonindi_reset_creature`.
    /// NO-DISPATCHER-YET (see unresolved).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn sirra_vonindi_reset_creature(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sirra_vonindi_state_mut(guid) {
            s.can_summon = false;
            s.timer_ms = 3000;
        }
    }

    /// `sirra_vonindi_stitches_died`.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn sirra_vonindi_stitches_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sirra_vonindi_state_mut(guid) {
            // `10 * MINUTE * IN_MILLISECONDS`.
            s.timer_ms = 600_000;
            s.stitches = ObjectGuid::EMPTY;
        }
    }

    /// `sirra_vonindi_summon_stitches`.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    /// `sirra_vonindi_summon_stitches`: rewarded glue
    /// (`QuestRewarded_npc_sirra_vonindi`); the `LaunchStitches`
    /// cross-AI wiring stays a narrowed remainder (see body note).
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
            // NEEDS-MAP-HELPER: `LaunchStitches` cross-AI wiring
            // (`m_townCrierGuid`, `m_sirraVonIndiGuide`, `Start`;
            //).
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
        // NEEDS-MAP-HELPER: pet branch (`IsPet`, `who != m_playerGUID ||
        // IsPet`;).
        if self.player(who).is_none() || who == player {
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
                // NEEDS-MAP-HELPER: `player->SetCombatTimer(1500)`
                //.
                if self.rng.urand(0, 3) > 0 {
                    if let Some(victim) = self.unit_victim(summoned) {
                        // NEEDS-MAP-HELPER: `SendMeleeAttackStop(victim)`
                        //.
                        let _ = victim;
                    }
                    self.add_threat(summoned, player, 200.0);
                    // `Clear(false)`.
                    self.motion_clear(summoned);
                    self.creature_move_chase(summoned, player, 0.0, 0.0);
                    if let Some(victim) = self.unit_victim(summoned) {
                        // NEEDS-MAP-HELPER: `SendMeleeAttackStart(victim)`
                        //.
                        let _ = victim;
                    }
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
        // NEEDS-MAP-HELPER: quest check (`GetQuestStatus(7622)`) +
        // `FailQuest(7622)`.
        let _ = player;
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
        // NEEDS-MAP-HELPER: quest check (`GetQuestStatus(7622)`) +
        // `AreaExploredOrEventHappens(7622)`
        //.
        let _ = player;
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
        if let Some(player) = self.eris_player(guid) {
            // NEEDS-MAP-HELPER: `player->SetCombatTimer(1500)`
            //.
            let _ = player;
        }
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
        // unconditionally — the roll's result is never observable, and the
        // NEEDS-MAP-HELPER marker is removed.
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
        // NEEDS-MAP-HELPER: player-caster branch (`IsPlayer`, eris
        // lookup (entry 14494), cleaner summon (3358.1096, -3049.8063,
        // 166.226, kind 4, 1000ms), `AttackStart(player)`, cross-AI
        // `FailEvent`;).
        let _ = caster;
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
    fn joseph_redpath_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut JosephRedpathAi> {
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
    ///.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn joseph_redpath_begin_event(&mut self, guid: ObjectGuid) {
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
            // NEEDS-MAP-HELPER: dead-trooper search (alive-filtered
            // `FindNearestCreature(12352, 40.0)`; the shared nearest
            // helper has no alive filter;).
            if let Some(dead) =
                self.nearest_creature_with_entry(guid, DEM_NPC_SCARLET_TROOPER, 40.0)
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
            // NEEDS-MAP-HELPER: friendly-CCed search in 15.0
            // (`CreatureListSearcher`;) +
            // `SPELL_DISPELL_MAGIC_FRIENDLY` on the first hit.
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
    /// STATELESS (no member state; `SetReactState(REACT_PASSIVE)` only).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn caravan_mule_reset(&mut self, guid: ObjectGuid) {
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

    /// `caravan_mule_damage_taken`.
    /// NO-DISPATCHER-YET.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn caravan_mule_damage_taken(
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
    /// Override. NO-DISPATCHER-YET (see unresolved).
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn caravan_mule_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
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

    /// `obsidion_start_event`.
    #[allow(dead_code)] // NO-DISPATCHER-YET
    fn obsidion_start_event(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.obsidion_state_mut(guid) {
            s.talk_timer_ms = 5000;
            s.next_text = OBS_SAY_DORIUS1;
            s.event_running = true;
        }
        if let Some(dorius) = self.summon_creature(
            OBS_NPC_DORIUS,
            Position::new(-6_460.25, -1_244.86, 180.36, 3.04),
            guid,
            BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            180_000,
        ) && let Some(s) = self.obsidion_state_mut(guid)
        {
            s.dorius = dorius;
        }
    }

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
        // NEEDS-MAP-HELPER: `GetCharmInfo` + `CanReachWithMeleeAutoAttack`
        // gate.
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
        // NEEDS-MAP-HELPER: charm-owner branch (`GetCharmInfo`,
        // `GetCharmerOrOwner`, `GetAttackerForHelper`,
        // `HasUnitState(FOLLOW)`, `MoveFollow(PET_FOLLOW_DIST,
        // PET_FOLLOW_ANGLE)`;).
    }
}
