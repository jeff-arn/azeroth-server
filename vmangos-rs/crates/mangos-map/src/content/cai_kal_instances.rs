//! Maraudon + Onyxia + Zul'Farrak escort-batch creature scripts.
//!
//! Lane `cai_kal_instances`: per-script consts + state (9 `*Ai` structs;
//! `OnyxianWhelp` is STATELESS, hooks only) and the `Map` bodies for the
//! Kalimdor-instance creature scripts. Shared content-script dispatch
//! (`CreatureScriptAi` variants, `for_script` arms, `creature_script_*`
//! arms) stays in the parent `content` module and routes here.
//!
//! Covers Maraudon, Onyxia's Lair, Zul'Farrak, Wailing Caverns and Westfall
//! (per-script census below; `npc_willix_the_importer` is converted,
//! remaining escort batches owned as noted).

#[allow(clippy::wildcard_imports)]
use super::*;
use crate::motion::{MOVE_FLY_MODE, MOVE_PATHFINDING, MOVE_RUN_MODE, MOVE_WALK_MODE};

// ===== lane cai_kal_instances (consts + state) =====
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors + `creature_script_*` dispatcher arms all
// present (parent routes here).
//
// Per script {script_name, variant, state struct, hooks}:
// - celebras_the_cursed -> CelebrasTheCursed, CelebrasTheCursedAi,
// reset/just_died/update.
// - celebras_spirit -> CelebrasSpirit, CelebrasSpiritAi,
//   reset/just_started_escort/waypoint_reached/escort_update/book_read
//   (+ quest-accept Start + `go_book_celebras` hello in `script_hooks`/
//   `go_ai`; forced gossip-menu show narrows to flags).
// - go_book_celebras -> GO hello arm (S12 GO entity) now calls
//   `celebras_spirit_book_read`.
// - go_book_celebras -> GO kind, not implemented.
// - boss_landslide -> Landslide, LandslideAi, reset/update.
// - boss_noxxion -> Noxxion, NoxxionAi, reset/just_died/update +
// noxxion_summon_adds helper.
// - boss_onyxia -> Onyxia, OnyxiaAi, reset/aggro/just_died/enter_evade/
//   just_summoned/killed_unit/movement_inform/update + phase/transition helpers.
// - npc_onyxian_whelp -> OnyxianWhelp, STATELESS, aggro/update.
// - npc_sergeant_bly -> SergeantBly, SergeantBlyAi,
// reset/update/on_script_event(NODISP).
// - npc_weegli_blastfuse -> WeegliBlastfuse, WeegliBlastfuseAi,
//   reset/attack_start/movement_inform/on_script_event(NODISP)/update +
// destroy_door/run_after_explosion_1/2 helpers.
// - ward_zumrah -> WardZumrah, WardZumrahAi, reset/update.
// - go_shallow_grave / go_troll_cage / go_table_theka -> GO kinds;
//   at_zumrah / at_antusul -> areatrigger kinds (not implemented).
// - npc_belnistrasz -> Belnistrasz, BelnistraszAi,
//   reset/attacked_by/attack_start(gated)/just_summoned/just_died/
//   waypoint_reached/escort_update (+ quest-accept Start in
//   `script_hooks`; `go_gong` hello already wired in `go_ai`).
// - go_gong -> GO hello arm (S12 GO entity; basic support matches the
//   oracle's not-blizzlike stub).
// - npc_willix_the_importer -> WillixImporter, WillixImporterAi,
//   aggro/waypoint_reached/just_summoned/just_respawned;
//   npc_snufflenose_gopher -> FollowerAI-derived (`SnufflenoseGopherAi`,
//   S12 GO entity; converted from the S8b narrow): `DoFindNewTuber` +
//   `MovementInform` tuber-complete + `UpdateAI` pause timer +
//   follow-pause toggle + found-tuber list, on the GO grid-list scan
//   (`gameobjects_with_entry_in_radius`), `contact_point`,
//   `set_gameobject_respawn_time` (Refresh arm) and
//   `object_remove_flag(INTERACT_COND)`.
// - npc_disciple_of_naralex -> DiscipleOfNaralex, DiscipleOfNaralexAi,
//   reset/script-event start/enter_evade(custom)/aggro(custom)/
//   waypoint_reached/movement_inform(fly chain)/just_summoned/just_died/
//   summoned_just_died/attacked_by/escort_update (+ gossip hello/select
//   in `script_hooks`; quest 7944 completion stays with unported
//   Naralex).
// - npc_evolving_ectoplasm -> EvolvingEctoplasm, EvolvingEctoplasmAi,
// reset/spell_hit/update.
//
// Reused from content.rs (NOT redefined): DONE, IN_PROGRESS,
// MAR_TYPE_CELEBRAS, ONY_DATA_ONYXIA_EVENT, ZF_EVENT_PYRAMID,
// ZF_EVENT_END_DOOR, ZF_ENTRY_BLY/RAVEN/ORO/WEEGLI/MURTA/UKORZ,
// ZF_PYRAMID_ARRIVED_AT_STAIR, ZF_PYRAMID_WAVE_1,
// ZF_PYRAMID_KILLED_ALL_TROLLS, ZF_GO_END_DOOR, CAGE_PYRAMID_CAGES_OPEN
// (= 1), CAGE_FACTION_FREED (= 250), STAND_STATE_STAND, SHEATH_MELEE.
//
// ---- defines ----
// `SPELL_WRATH`:, `SPELL_ENTANGLINGROOTS`:,
// `SPELL_CORRUPT_FORCES`:. GO ids / says / quest ids are
// escort-or-GO-owned (census only); dropped here.
const CELEBRAS_SPELL_WRATH: u32 = 21_807;
const CELEBRAS_SPELL_ENTANGLING_ROOTS: u32 = 12_747;
const CELEBRAS_SPELL_CORRUPT_FORCES: u32 = 21_968;

// ---- defines ----
const LANDSLIDE_SPELL_KNOCKAWAY: u32 = 18_670;
const LANDSLIDE_SPELL_TRAMPLE: u32 = 5568;
const LANDSLIDE_SPELL_LANDSLIDE: u32 = 21_808;

// ---- defines ----
const NOXXION_SPELL_TOXIC_VOLLEY: u32 = 21_687;
const NOXXION_SPELL_UPPERCUT: u32 = 22_916;
// `DoSpawnCreature(13456, ...)` add entry (literal).
const NOXXION_NPC_ADD: u32 = 13_456;
/// `UNIT_FLAG_NOT_SELECTABLE` ; same bit as
/// `ST_UNIT_FLAG_NOT_SELECTABLE` / `DOOMGRIP_UNIT_FLAG_NOT_SELECTABLE`.
const NOXXION_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
/// `TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN`.
const NOXXION_TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN: u32 = 2;
// Display ids 11172 (Noxxion) / 11686 (invisible) intentionally have no
// consts: the display writes ride `unit_set_display_id` (S19e;
// vael `MODEL_INVISIBLE` precedent). Faction literals 14/35 stay inline
// with comments (phalanx precedent).

// ---- enum ----
// Commented-out `SPELL_ENGULFINGFLAMES`: / `SPELL_BREATH`: /
// `SPELL_SUMMONWHELP`:: never cast; dropped (see unresolved).
// `SPELL_DEEPBREATH`: is in the live enum but no AI body reads it
// (breaths fire via the `aMoveData` row spells); dropped (see unresolved).
const ONY_SAY_AGGRO: i32 = 8286;
const ONY_SAY_KILL: i32 = 8287;
const ONY_SAY_PHASE_2_TRANS: i32 = 8288;
const ONY_SAY_PHASE_3_TRANS: i32 = 8290;
const ONY_EMOTE_BREATH: i32 = 7213;
const ONY_SPELL_WING_BUFFET: u32 = 18_500;
const ONY_SPELL_FLAME_BREATH: u32 = 18_435;
const ONY_SPELL_CLEAVE: u32 = 19_983;
const ONY_SPELL_TAIL_SWEEP: u32 = 15_847;
const ONY_SPELL_KNOCK_AWAY: u32 = 19_633;
const ONY_SPELL_BELLOWING_ROAR: u32 = 18_431;
const ONY_SPELL_FIREBALL: u32 = 18_392;
const ONY_SPELL_HEATED_GROUND_EAST: u32 = 22_191;
const ONY_SPELL_HEATED_GROUND_WEST: u32 = 22_197;
const ONY_SPELL_HOVER: u32 = 17_131;
const ONY_SPELL_BREATH_NORTH_TO_SOUTH: u32 = 17_086;
const ONY_SPELL_BREATH_SOUTH_TO_NORTH: u32 = 18_351;
const ONY_SPELL_BREATH_EAST_TO_WEST: u32 = 18_576;
const ONY_SPELL_BREATH_WEST_TO_EAST: u32 = 18_609;
const ONY_SPELL_BREATH_SE_TO_NW: u32 = 18_564;
const ONY_SPELL_BREATH_NW_TO_SE: u32 = 18_584;
const ONY_SPELL_BREATH_SW_TO_NE: u32 = 18_596;
const ONY_SPELL_BREATH_NE_TO_SW: u32 = 18_617;
const ONY_NPC_ONYXIAN_WHELP: u32 = 11_262;
/// `NPC_ONYXIAN_WARDER`:: aggro respawn sweep.
const ONY_NPC_ONYXIAN_WARDER: u32 = 12_129;
/// `EncounterState::NOT_STARTED` ; same value as
/// `ZF_NOT_STARTED` / `SCH_NOT_STARTED`, restated per script.
const ONY_NOT_STARTED: u32 = 0;
const ONY_DEPART_FLIGHT: u32 = 20;
const ONY_LANDING_FLIGHT: u32 = 21;
const ONY_PHASE_ONE: u8 = 1;
const ONY_PHASE_TWO: u8 = 2;
const ONY_PHASE_THREE: u8 = 3;
/// `ONYXIA_AGGRO_RANGE`.
const ONY_AGGRO_RANGE: f32 = 58.0;
/// `ONYXIA_NORMAL_SPEED` (`MOVE_RUN`).
const ONY_NORMAL_SPEED: f32 = 1.285_71;
/// `ONYXIA_BREATH_SPEED` (`MOVE_RUN`).
const ONY_BREATH_SPEED: f32 = 3.0;
/// `EMOTE_ONESHOT_LIFTOFF`.
const ONY_EMOTE_LIFTOFF: u32 = 292;
/// `EMOTE_ONESHOT_LAND` (nefarian precedent).
const ONY_EMOTE_LAND: u32 = 293;
/// `UNIT_STAND_STATE_SLEEP` ; `STAND` reuses the
/// existing `STAND_STATE_STAND` in `content.rs` (ST_ precedent).
const ONY_STAND_STATE_SLEEP: u8 = 3;
/// `TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN`.
const ONY_TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN: u32 = 2;
/// `MOVE_PATHFINDING` ; same bit as
/// `RFD_MOVE_PATHFINDING`, restated per script.
const ONY_MOVE_PATHFINDING: u32 = 0x001;
/// `MOVE_FLY_MODE`.
const ONY_MOVE_FLY_MODE: u32 = 0x008;
/// `aMoveData`: (loc id, end id, breath spell, x, y, z,
/// ground z). S19e (iii): floats truncated to f32-stable digits;
/// values kept otherwise.
const ONY_MOVE_DATA: [(u32, u32, u32, f32, f32, f32, f32); 8] = [
    (
        0,
        4,
        ONY_SPELL_BREATH_NE_TO_SW,
        10.2191,
        -247.912,
        -65.896,
        -85.846_68,
    ),
    (
        1,
        5,
        ONY_SPELL_BREATH_EAST_TO_WEST,
        -31.4963,
        -250.123,
        -65.1278,
        -89.127_85,
    ),
    (
        2,
        6,
        ONY_SPELL_BREATH_SE_TO_NW,
        -63.5156,
        -240.096,
        -65.477,
        -85.066_696,
    ),
    (
        3,
        7,
        ONY_SPELL_BREATH_SOUTH_TO_NORTH,
        -65.8444,
        -213.809,
        -65.2985,
        -84.298_46,
    ),
    (
        4,
        0,
        ONY_SPELL_BREATH_SW_TO_NE,
        -58.2509,
        -189.020,
        -65.790,
        -85.292_27,
    ),
    (
        5,
        1,
        ONY_SPELL_BREATH_WEST_TO_EAST,
        -33.5561,
        -182.682,
        -65.9457,
        -88.945_69,
    ),
    (
        6,
        2,
        ONY_SPELL_BREATH_NW_TO_SE,
        6.8951,
        -180.246,
        -65.896,
        -85.634_29,
    ),
    (
        7,
        3,
        ONY_SPELL_BREATH_NORTH_TO_SOUTH,
        22.8763,
        -217.152,
        -65.0548,
        -85.054_054,
    ),
];
/// `afSpawnLocations`: (x, y, z).
const ONY_SPAWN_LOCATIONS: [[f32; 3]; 2] =
    [[-30.127, -254.463, -89.440], [-30.817, -177.106, -89.258]];

// ---- enums ----
// `blyAndCrewFactions`: `FACTION_FRIENDLY`: only appears in
// a commented-out line; dropped (see unresolved).
const BLY_SAY_1: i32 = 3882;
const BLY_SAY_2: i32 = 3884;
const BLY_SAY_WEEGLI: i32 = 3811;
const BLY_SPELL_SHIELD_BASH: u32 = 11_972;
const BLY_SPELL_REVENGE: u32 = 12_170;
/// `FACTION_HOSTILE` (`blyAndCrewFactions`).
const BLY_FACTION_HOSTILE: u32 = 14;
// `FACTION_FREED`: reuses `CAGE_FACTION_FREED`; gossip text/menu ids
// are handler-owned (census only).

// `weegliSpells`: `SPELL_WEEGLIS_BARREL`: and
// `SPELL_GOBLIN_LAND_MINE`: are never cast (no UpdateAI arm);
// dropped (see unresolved).
const WEEGLI_SPELL_BOMB: u32 = 8858;
const WEEGLI_SPELL_SHOOT: u32 = 6660;
const WEEGLI_SAY_OHNO: i32 = 3744;
const WEEGLI_SAY_OK_I_GO: i32 = 3785;
const WEEGLI_SAY_CHIEF_DOOR: i32 = 6067;
/// Explosive charge gameobject.
const WEEGLI_GO_EXPLOSIVE_CHARGE: u32 = 144_065;
/// `SHEATH_STATE_RANGED` (eris precedent).
const WEEGLI_SHEATH_RANGED: u8 = 2;
// `LandMine_Timer` (30000, ctor-only, never read) dropped (see unresolved).
// `explosiveGUID` now lives on the lane state (spawn seam); its
// `UseDoorOrButton` consumer rides the GO-use marker below (see unresolved).

// `ward_zumrahAI` spell (literal).
const ZUMRAH_WARD_SPELL_SKELETON: u32 = 11_088;

// ---- `EvolvingEctoplasmAI` enum ----
const ECTO_SPELL_IMMUNE_FIRE: u32 = 7942;
const ECTO_SPELL_IMMUNE_FROST: u32 = 7940;
const ECTO_SPELL_IMMUNE_NATURE: u32 = 7941;
const ECTO_SPELL_IMMUNE_SHADOW: u32 = 7743;
const ECTO_SPELL_TRANSFORM_RED: u32 = 7943;
const ECTO_SPELL_TRANSFORM_BLUE: u32 = 7944;
const ECTO_SPELL_TRANSFORM_GREEN: u32 = 7945;
const ECTO_SPELL_TRANSFORM_BLACK: u32 = 7946;

// ---- state structs (member order) ----

/// `DaphneStilwellAi` state (`westfall.cpp:
/// 56-61`): last reached waypoint + shoot timer.
/// The escort state itself lives in `Map::escorts`
///.
pub(crate) struct DaphneStilwellAi {
    pub(super) wp_holder: u32,
    pub(super) shoot_timer: u32,
}

impl DaphneStilwellAi {
    pub(super) fn new() -> Self {
        Self {
            wp_holder: 0,
            shoot_timer: 0,
        }
    }
}

// ---- `npc_willix_the_importer` ----
/// `QUEST_WILLIX_THE_IMPORTER` (`razorfen_kraul.cpp:37`).
pub(crate) const WILLIX_QUEST_IMPORTER: u32 = 1_144;
/// `FACTION_ESCORT_N_NEUTRAL_PASSIVE` (`QuestAccept`
/// sets 113 via `SetFactionTemporary`).
pub(crate) const WILLIX_FACTION_ESCORT_PASSIVE: u32 = 113;
/// `NPC_RAGING_AGAMAR` (waypoint ambush summon `:50`).
pub(crate) const WILLIX_NPC_RAGING_AGAMAR: u32 = 4_514;
/// Waypoint ambush packs (`aBoarSpawn`).
pub(crate) const WILLIX_BOAR_SPAWNS: [[f32; 4]; 4] = [
    [2151.42, 1733.18, 52.10, 0.0],
    [2144.463, 1726.89, 51.93, 0.0],
    [1956.433, 1597.97, 81.75, 0.0],
    [1958.971, 1599.01, 81.44, 0.0],
];

/// `WillixImporterAi` state (`razorfen_kraul.cpp:58-60`):
/// the oracle keeps no members (`Reset` is empty).
/// The escort state itself lives in `Map::escorts`.
pub(crate) struct WillixImporterAi;

impl WillixImporterAi {
    pub(super) fn new() -> Self {
        Self
    }
}

/// `npc_snufflenose_gopherAI` state (`razorfen_kraul.cpp:158-283`,
/// S12 GO entity): FollowerAI-derived; tuber-search movement flag,
/// current tuber, already-found tubers, and the follow-pause timer.
/// The follow leader itself rides the generic follower framework
/// (`follower_start`); the ctor owner-follow has no Rust trigger
/// (static spawns carry no owner), so a leaderless gopher searches
/// tubers but never follows until something starts its follow.
pub(crate) struct SnufflenoseGopherAi {
    movement_active: bool,
    target_tuber: ObjectGuid,
    found_tubers: Vec<ObjectGuid>,
    follow_paused_timer_ms: u32,
}

impl SnufflenoseGopherAi {
    pub(super) fn new() -> Self {
        Self {
            movement_active: false,
            target_tuber: ObjectGuid::EMPTY,
            found_tubers: Vec::new(),
            follow_paused_timer_ms: 3_000,
        }
    }
}

/// `celebrasSpiritAI` says (`boss_celebras_the_cursed.cpp:37-47`).
pub(crate) const CELEB_SAY_WP_1: i32 = 8953;
pub(crate) const CELEB_SAY_WP_3: i32 = 8954;
pub(crate) const CELEB_SAY_WP_5: i32 = 8949;
pub(crate) const CELEB_SAY_WP_6: i32 = 8955;
pub(crate) const CELEB_SAY_PRE_READ: i32 = 8950;
pub(crate) const CELEB_SAY_POST_READ: i32 = 8948;
pub(crate) const CELEB_EMOTE_CHANNEL: i32 = 8951;
/// `SPELL_CHANNEL` 21916 is never cast (commented out `:246`).
/// GO ids (`boss_celebras_the_cursed.cpp:31-33`).
pub(crate) const CELEB_GO_AURA: u32 = 178_964;
pub(crate) const CELEB_GO_CREATOR: u32 = 178_560;
pub(crate) const CELEB_GO_TOME: u32 = 178_965;
/// `QUEST_SCEPTER` (also in `script_hooks` accept arm).
pub(crate) const CELEB_QUEST_SCEPTER: u32 = 7046;
/// `NPC_CELEBRAS_REDEEMED` reuses `MAR_NPC_CELEBRAS_REDEEMED` (13716).
/// `MINUTE` (6 * MINUTE aura respawn).
pub(crate) const CELEB_MINUTE_SECS: u32 = 60;
/// `UNIT_NPC_FLAG_QUESTGIVER | UNIT_NPC_FLAG_GOSSIP` (`:266`).
pub(crate) const CELEB_NPC_FLAGS_END: u32 = 0x03;

/// `celebrasSpiritAI` state (`:131-143`): escort phase + event timer,
/// aura GO, book-read latch. The escort state itself lives in
/// `Map::escorts`.
pub(crate) struct CelebrasSpiritAi {
    pub(super) phase: u8,
    pub(super) event_timer_ms: u32,
    pub(super) aura_guid: ObjectGuid,
    pub(super) book_read: bool,
}

impl CelebrasSpiritAi {
    pub(super) fn new() -> Self {
        Self {
            phase: 0,
            event_timer_ms: 0,
            aura_guid: ObjectGuid::EMPTY,
            book_read: false,
        }
    }
}

// ---- `npc_belnistrasz` (S7b escort-content) ----
/// Says (`razorfen_downs.cpp:37-47`; `SAY_READY` lives in the
/// `script_hooks` accept arm).
pub(crate) const BELN_SAY_START_RIT: i32 = 4501;
pub(crate) const BELN_SAY_AGGRO_1: i32 = 9008;
pub(crate) const BELN_SAY_AGGRO_2: i32 = 9007;
pub(crate) const BELN_SAY_3_MIN: i32 = 4504;
pub(crate) const BELN_SAY_2_MIN: i32 = 4505;
pub(crate) const BELN_SAY_1_MIN: i32 = 4506;
pub(crate) const BELN_SAY_FINISH: i32 = 4507;
/// Summon entries (`:48-51`).
pub(crate) const BELN_NPC_SPAWNER: u32 = 8611;
pub(crate) const BELN_NPC_BOAR: u32 = 7333;
pub(crate) const BELN_NPC_QUILGUARD: u32 = 7329;
pub(crate) const BELN_NPC_GEOMANCER: u32 = 7335;
pub(crate) const BELN_NPC_PLAGUEMAW: u32 = 7356;
/// GO ids (`:54-56`); oven/mouth fires deactivate at the finish.
pub(crate) const BELN_GO_BRAZIER: u32 = 152_097;
pub(crate) const BELN_GO_OVEN_FIRE: u32 = 151_951;
pub(crate) const BELN_GO_MOUTH_FIRE: u32 = 151_973;
/// `QUEST_EXTINGUISHING_THE_IDOL` (also in `script_hooks` accept arm).
pub(crate) const BELN_QUEST_EXTINGUISHING: u32 = 3525;
/// Spells (`:58-63`).
pub(crate) const BELN_SPELL_FIREBALL: u32 = 9053;
pub(crate) const BELN_SPELL_FROST_NOVA: u32 = 11_831;
pub(crate) const BELN_SPELL_IDOL_SHUTDOWN: u32 = 12_774;
/// Spawner coords (`m_fSpawnerCoord`).
pub(crate) const BELN_SPAWNER_COORDS: [[f32; 4]; 3] = [
    [2582.79, 954.392, 52.4821, 3.78736],
    [2569.42, 956.380, 52.2732, 5.42797],
    [2570.62, 942.393, 53.7433, 0.71558],
];
/// Brazier summon pos (`:231`).
pub(crate) const BELN_BRAZIER_POS: [f32; 4] = [2577.196, 947.0781, 53.16757, 2.356_195];
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (= 2) for spawner/plaguemaw
/// summons (`:129,153,162`).
pub(crate) const BELN_TEMPSUMMON_TIMED_OR_DEAD: u32 = 2;

/// `npc_belnistraszAI` state (`:71-97`): ritual phase + timer,
/// aggro-text latch, combat timers. `pInstance` reads go through
/// the RFD instance dispatchers.
pub(crate) struct BelnistraszAi {
    pub(super) ritual_phase: u8,
    pub(super) ritual_timer_ms: u32,
    pub(super) aggro_said: bool,
    pub(super) fireball_timer_ms: u32,
    pub(super) frost_nova_timer_ms: u32,
}

impl BelnistraszAi {
    pub(super) fn new() -> Self {
        Self {
            ritual_phase: 0,
            ritual_timer_ms: 1000,
            aggro_said: false,
            fireball_timer_ms: 1000,
            frost_nova_timer_ms: 6000,
        }
    }
}

// ---- `npc_disciple_of_naralex` (S7b escort-content) ----
/// Says/emotes (`wailing_caverns.cpp:40-64`).
pub(crate) const DISC_SAY_CAST_MARK: i32 = 1255;
pub(crate) const DISC_SAY_1ST_WP: i32 = 1256;
pub(crate) const DISC_SAY_AFTER_1ST_TRASH: i32 = 1257;
pub(crate) const DISC_SAY_BEFORE_CIRCLE: i32 = 1258;
pub(crate) const DISC_SAY_AFTER_CIRCLE: i32 = 1259;
pub(crate) const DISC_SAY_BEFORE_CHAMBER: i32 = 1263;
pub(crate) const DISC_SAY_BEFORE_RITUAL: i32 = 1264;
pub(crate) const DISC_EMOTE_1: i32 = 1265;
pub(crate) const DISC_EMOTE_NARALEX_1: i32 = 1268;
pub(crate) const DISC_SAY_ATTACKED: i32 = 1273;
pub(crate) const DISC_EMOTE_NARALEX_2: i32 = 1269;
pub(crate) const DISC_SAY_MUTANUS_SPAWNED: i32 = 1276;
pub(crate) const DISC_SAY_NARALEX_AWAKEN: i32 = 1271;
pub(crate) const DISC_SAY_DISCIPLE_FINAL: i32 = 1267;
pub(crate) const DISC_SAY_NARALEX_FINAL1: i32 = 1272;
pub(crate) const DISC_SAY_NARALEX_FINAL2: i32 = 2103;
/// Spells (`:37-44`).
pub(crate) const DISC_SPELL_SLEEP: u32 = 1090;
pub(crate) const DISC_SPELL_POTION: u32 = 8141;
pub(crate) const DISC_SPELL_CLEANSING: u32 = 6270;
pub(crate) const DISC_SPELL_AWAKENING: u32 = 6271;
pub(crate) const DISC_SPELL_SHAPESHIFT: u32 = 8153;
/// `SPELL_MARK` (`:37`).
pub(crate) const DISC_SPELL_MARK: u32 = 5232;
/// Trash summon entries (`:56-60`).
pub(crate) const DISC_NPC_RAPTOR: u32 = 3636;
pub(crate) const DISC_NPC_VIPER: u32 = 5755;
pub(crate) const DISC_NPC_MOCCASIN: u32 = 5762;
pub(crate) const DISC_NPC_ECTOPLASM: u32 = 5763;
pub(crate) const DISC_NPC_MUTANUS: u32 = 3654;
/// Trash summon positions (`Position[10]`).
pub(crate) const DISC_SUMMON_POS: [[f32; 3]; 10] = [
    [-52.9, 269.8, -92.8],
    [-58.5, 279.8, -92.8],
    [-49.6, 278.2, -92.8],
    [142.7, 254.0, -102.2],
    [140.5, 219.8, -102.4],
    [92.2, 261.9, -101.5],
    [100.3, 268.6, -102.2],
    [123.8, 271.9, -102.4],
    [151.9, 234.3, -102.5],
    [127.6, 200.8, -101.8],
];
/// WC instance fields (`def_wailing_caverns.h`).
pub(crate) const DISC_TYPE_DISCIPLE: u32 = 4;
pub(crate) const DISC_TYPE_MUTANUS: u32 = 5;
pub(crate) const DISC_DATA_NARALEX: u32 = 6;
pub(crate) const DISC_SPECIAL: u32 = 4;
pub(crate) const DISC_GOSSIP_MENU_SPECIAL: u32 = 202;
/// `FACTION_ESCORT_N_NEUTRAL_ACTIVE` (`ScriptMgr.h:100`).
pub(crate) const DISC_FACTION_ACTIVE: u32 = 250;
/// `TEMPSUMMON_DEAD_DESPAWN` (trash summons `:278`).
pub(crate) const DISC_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
/// Fly-out chain (`:546-547`, `:202-244`): point ids + speed.
pub(crate) const DISC_FLY_SPEED: f32 = 35.0;

/// `npc_disciple_of_naralexAI` state (`:74-94`): event/sleep/potion/
/// cleansing timers, waypoint point + subevent phase, yell/aggro
/// latches, escort player, live summons. The escort state itself
/// lives in `Map::escorts`.
pub(crate) struct DiscipleOfNaralexAi {
    pub(super) event_timer_ms: u32,
    pub(super) sleep_timer_ms: u32,
    pub(super) potion_timer_ms: u32,
    pub(super) cleansing_timer_ms: u32,
    pub(super) point: u32,
    pub(super) subevent_phase: i8,
    pub(super) yelled: bool,
    pub(super) is_aggro: bool,
    pub(super) player_guid: ObjectGuid,
    pub(super) summoned: Vec<ObjectGuid>,
}

impl DiscipleOfNaralexAi {
    pub(super) fn new() -> Self {
        Self {
            event_timer_ms: 0,
            sleep_timer_ms: 5000,
            potion_timer_ms: 5000,
            cleansing_timer_ms: 0,
            point: 0,
            subevent_phase: 0,
            yelled: false,
            is_aggro: false,
            player_guid: ObjectGuid::EMPTY,
            summoned: Vec::new(),
        }
    }

    /// `OnCastWaypoint` (`:97-100`).
    pub(super) fn on_cast_waypoint(&self) -> bool {
        self.point == 30
            || (self.point == 15 && (self.subevent_phase == 2 || self.subevent_phase == 3))
    }

    /// `OnFightWaypoint` (`:103-106`).
    pub(super) fn on_fight_waypoint(&self) -> bool {
        self.point == 7
    }
}

/// `CelebrasTheCursedAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct CelebrasTheCursedAi {
    wrath_timer_ms: u32,
    entangling_roots_timer_ms: u32,
    corrupt_forces_timer_ms: u32,
}

impl CelebrasTheCursedAi {
    pub(super) fn new() -> Self {
        Self {
            wrath_timer_ms: 8000,
            entangling_roots_timer_ms: 2000,
            corrupt_forces_timer_ms: 30_000,
        }
    }
}

/// `LandslideAi` state.
#[allow(clippy::struct_field_names)]
pub(crate) struct LandslideAi {
    knock_away_timer_ms: u32,
    trample_timer_ms: u32,
    landslide_timer_ms: u32,
}

impl LandslideAi {
    pub(super) fn new() -> Self {
        Self {
            knock_away_timer_ms: 8000,
            trample_timer_ms: 2000,
            landslide_timer_ms: 0,
        }
    }
}

/// `NoxxionAi` state.
pub(crate) struct NoxxionAi {
    toxic_volley_timer_ms: u32,
    uppercut_timer_ms: u32,
    adds_timer_ms: u32,
    invisible_timer_ms: u32,
    invisible: bool,
}

impl NoxxionAi {
    pub(super) fn new() -> Self {
        Self {
            toxic_volley_timer_ms: 7000,
            uppercut_timer_ms: 16_000,
            adds_timer_ms: 19_000,
            invisible_timer_ms: 15_000,
            invisible: false,
        }
    }
}

/// `OnyxiaAi` state (order; `m_pInstance` /
/// `GOListe` are Map-owned, `m_pPointData` is derived from `move_point`,
/// `m_bEruptPhase` is never read — all dropped, see unresolved).
pub(crate) struct OnyxiaAi {
    phase: u8,
    transition: bool,
    trans_timer_ms: u32,
    trans_count: u8,
    flame_breath_timer_ms: u32,
    cleave_timer_ms: u32,
    tail_sweep_timer_ms: u32,
    wing_buffet_timer_ms: u32,
    knock_away_timer_ms: u32,
    fireball_timer_ms: u32,
    movement_timer_ms: u32,
    deep_breath_timer_ms: u32,
    deep_breath_casting: bool,
    move_point: u8,
    summon_whelps_timer_ms: u32,
    whelp_timer_ms: u32,
    summon_count: u8,
    whelps_to_summon: u8,
    summoning_whelps: bool,
    bellowing_roar_timer_ms: u32,
    aggro_radius_timer_ms: u32,
    leash_check_timer_ms: u32,
    summon_check_timer_ms: u32,
}

impl OnyxiaAi {
    pub(super) fn new() -> Self {
        Self {
            phase: 0,
            transition: false,
            trans_timer_ms: 0,
            trans_count: 0,
            flame_breath_timer_ms: 0,
            cleave_timer_ms: 0,
            tail_sweep_timer_ms: 0,
            wing_buffet_timer_ms: 0,
            knock_away_timer_ms: 0,
            fireball_timer_ms: 0,
            movement_timer_ms: 0,
            deep_breath_timer_ms: 0,
            deep_breath_casting: false,
            move_point: 0,
            summon_whelps_timer_ms: 0,
            whelp_timer_ms: 0,
            summon_count: 0,
            whelps_to_summon: 0,
            summoning_whelps: false,
            bellowing_roar_timer_ms: 0,
            aggro_radius_timer_ms: 0,
            leash_check_timer_ms: 0,
            summon_check_timer_ms: 0,
        }
    }
}

/// `SergeantBlyAi` state (order; `pInstance` is
/// Map-owned).
pub(crate) struct SergeantBlyAi {
    post_gossip_step: u32,
    text_timer_ms: u32,
    shield_bash_timer_ms: u32,
    revenge_timer_ms: u32,
    player_guid: ObjectGuid,
}

impl SergeantBlyAi {
    pub(super) fn new() -> Self {
        Self {
            post_gossip_step: 0,
            text_timer_ms: 0,
            shield_bash_timer_ms: 0,
            revenge_timer_ms: 0,
            player_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `WeegliBlastfuseAi` state (order; `pInstance`
/// is Map-owned).
#[allow(clippy::struct_excessive_bools)] // member-for-member
pub(crate) struct WeegliBlastfuseAi {
    bomb_timer_ms: u32,
    destroying_door: bool,
    run_away: bool,
    disappear: bool,
    regen: bool,
    /// `m_explosiveGUID`: the summoned charge.
    explosive_guid: ObjectGuid,
}

impl WeegliBlastfuseAi {
    pub(super) fn new() -> Self {
        Self {
            bomb_timer_ms: 10_000,
            destroying_door: false,
            run_away: false,
            disappear: false,
            regen: false,
            explosive_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `WardZumrahAi` state.
pub(crate) struct WardZumrahAi {
    skeleton_timer_ms: u32,
}

impl WardZumrahAi {
    pub(super) fn new() -> Self {
        Self {
            skeleton_timer_ms: 5000,
        }
    }
}

/// `EvolvingEctoplasmAi` state.
pub(crate) struct EvolvingEctoplasmAi {
    immune_timer_ms: u32,
    is_immune: bool,
}

impl EvolvingEctoplasmAi {
    pub(super) fn new() -> Self {
        Self {
            immune_timer_ms: 0,
            is_immune: false,
        }
    }
}

// ---- `impl Map` creature-script bodies ----

impl Map {
    fn celebras_the_cursed_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut CelebrasTheCursedAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::CelebrasTheCursed(s)) => Some(s),
            _ => None,
        })
    }

    fn landslide_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut LandslideAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Landslide(s)) => Some(s),
            _ => None,
        })
    }

    fn noxxion_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut NoxxionAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Noxxion(s)) => Some(s),
            _ => None,
        })
    }

    fn onyxia_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut OnyxiaAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::Onyxia(s)) => Some(s),
            _ => None,
        })
    }

    fn sergeant_bly_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SergeantBlyAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SergeantBly(s)) => Some(s),
            _ => None,
        })
    }

    fn weegli_blastfuse_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WeegliBlastfuseAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::WeegliBlastfuse(s)) => Some(s),
            _ => None,
        })
    }

    fn ward_zumrah_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut WardZumrahAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::WardZumrah(s)) => Some(s),
            _ => None,
        })
    }

    fn evolving_ectoplasm_state_mut(
        &mut self,
        guid: ObjectGuid,
    ) -> Option<&mut EvolvingEctoplasmAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::EvolvingEctoplasm(s)) => Some(s),
            _ => None,
        })
    }

    fn snufflenose_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut SnufflenoseGopherAi> {
        self.ai.get_mut(&guid).and_then(|ai| match &mut ai.script {
            Some(CreatureScriptAi::SnufflenoseGopher(s)) => Some(s),
            _ => None,
        })
    }

    /// `npc_snufflenose_gopherAI::Reset` (`razorfen_kraul.cpp:168-172`,
    /// ctor say/follow at `:160-166`): faction 35, movement off, pause
    /// timer 3000, spawn say.
    ///
    /// The ctor owner-follow and paused flag have no Rust trigger
    /// (static spawns carry no owner), so reset only arms the
    /// AI-local half; the follow starts when something calls
    /// `follower_start` on the gopher.
    pub(crate) fn snufflenose_reset(&mut self, guid: ObjectGuid) {
        const SAY_GOPHER_SPAWN: i32 = 1_638;
        self.set_faction_template_id(guid, 35);
        if let Some(s) = self.snufflenose_state_mut(guid) {
            s.movement_active = false;
            s.follow_paused_timer_ms = 3_000;
        }
        self.do_script_text(SAY_GOPHER_SPAWN, guid, None, -1);
    }

    /// `npc_snufflenose_gopherAI::DoFindNewTuber`
    /// (`razorfen_kraul.cpp:220-253`): nearest valid blueleaf tuber
    /// (20920) in 60.0, say found, walk its contact point, pause the
    /// follow. Always needs new ones: found tubers are skipped.
    pub(crate) fn snufflenose_do_find_new_tuber(&mut self, guid: ObjectGuid) {
        const GO_BLUELEAF_TUBER: u32 = 20_920;
        const SAY_GOPHER_FOUND: i32 = 1_592;
        // Script AI materializes lazily (`ensure_ai` runs at
        // runtime touch points, not at spawn); the dummy command
        // is the gopher's first touch.
        self.ensure_ai(guid);
        let found = self
            .snufflenose_state_mut(guid)
            .map_or(Vec::new(), |s| s.found_tubers.clone());
        let mut target = None;
        for tuber in self.gameobjects_with_entry_in_radius(guid, GO_BLUELEAF_TUBER, 60.0) {
            if found.contains(&tuber) || !self.snufflenose_is_valid_tuber(guid, tuber) {
                continue;
            }
            target = Some(tuber);
            break;
        }
        let Some(tuber) = target else {
            return;
        };
        self.do_script_text(SAY_GOPHER_FOUND, guid, None, -1);
        let dest = self.contact_point(guid, tuber, crate::state::CONTACT_DISTANCE);
        if let Some(s) = self.snufflenose_state_mut(guid) {
            s.target_tuber = tuber;
        }
        if let Some(dest) = dest {
            self.creature_move_point(guid, 1, dest, crate::motion::MOVE_PATHFINDING, 0.0, dest.o);
        }
        if let Some(s) = self.snufflenose_state_mut(guid) {
            s.movement_active = true;
        }
        self.follower_set_paused(guid, true);
    }

    /// `npc_snufflenose_gopherAI::IsValidTuber`
    /// (`razorfen_kraul.cpp:255-272`): a tuber counts while
    /// despawned with `INTERACT_COND` still set, in LOS of the
    /// viewpoint, and within 15 yards vertically. Static spawns
    /// carry no owner, so the viewpoint is always the gopher (the
    /// oracle prefers the owner when one exists). Already-found
    /// tubers are excluded by the caller.
    fn snufflenose_is_valid_tuber(&mut self, viewer: ObjectGuid, tuber: ObjectGuid) -> bool {
        const GO_FLAG_INTERACT_COND: u32 = 0x04;
        // `tuber->isSpawned()` invalidates: only the despawned
        // (uncovered, awaiting respawn) tubers count.
        if self
            .gameobjects
            .get(&tuber)
            .is_some_and(mangos_entities::gameobject::GameObject::is_spawned)
        {
            return false;
        }
        if self.object_get_field(tuber, offsets::GAMEOBJECT_FLAGS) & GO_FLAG_INTERACT_COND == 0 {
            return false;
        }
        if !self.object_los_clear(viewer, tuber) {
            return false;
        }
        let (Some(vpos), Some(tpos)) = (self.object_position(viewer), self.object_position(tuber))
        else {
            return false;
        };
        (vpos.z - tpos.z).abs() <= 15.0
    }

    /// `npc_snufflenose_gopherAI::MovementInform`
    /// (`razorfen_kraul.cpp:199-218`): point-motion arrival at the
    /// tuber uncovers it (respawn 3 min + `Refresh`, clear
    /// `INTERACT_COND`), records it found, and holds the follow
    /// pause 5 s. Arrivals while unpaused drop, as in the oracle.
    pub(crate) fn snufflenose_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        const GO_RESPAWN_THREE_MINUTES_SECS: u32 = 180;
        const GO_FLAG_INTERACT_COND: u32 = 0x04;
        self.ensure_ai(guid);
        if point_id == 0 || !self.escort_has_state(guid, crate::escort::STATE_FOLLOW_PAUSED) {
            return;
        }
        let tuber = self
            .snufflenose_state_mut(guid)
            .map_or(ObjectGuid::EMPTY, |s| s.target_tuber);
        if !tuber.is_empty() && self.gameobjects.contains_key(&tuber) {
            self.set_gameobject_respawn_time(tuber, GO_RESPAWN_THREE_MINUTES_SECS);
            self.object_remove_flag(
                tuber,
                u32::from(offsets::GAMEOBJECT_FLAGS),
                GO_FLAG_INTERACT_COND,
            );
            if let Some(s) = self.snufflenose_state_mut(guid)
                && !s.found_tubers.contains(&tuber)
            {
                s.found_tubers.push(tuber);
            }
        }
        if let Some(s) = self.snufflenose_state_mut(guid) {
            s.follow_paused_timer_ms = 5_000;
            s.movement_active = false;
        }
    }

    /// Search-state clear for the command-toggle arm
    /// (`EffectDummyCreature_npc_snufflenose_gopher`): unpausing
    /// clears the movement flag and the current tuber.
    pub(crate) fn snufflenose_cancel_search(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.snufflenose_state_mut(guid) {
            s.movement_active = false;
            s.target_tuber = ObjectGuid::EMPTY;
        }
    }

    /// `npc_snufflenose_gopherAI::UpdateAI` (`razorfen_kraul.cpp:274-283`):
    /// movement-active ticks skip; otherwise the pause timer runs
    /// down to the follow unpause. The generic follow update drives
    /// the actual motion (handled by the escort tick).
    pub(crate) fn snufflenose_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let active = self
            .snufflenose_state_mut(guid)
            .is_some_and(|s| s.movement_active);
        if active {
            return;
        }
        let due = match self.snufflenose_state_mut(guid) {
            Some(s) => {
                if s.follow_paused_timer_ms < diff_ms {
                    true
                } else {
                    s.follow_paused_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if due {
            self.follower_set_paused(guid, false);
        }
    }

    /// `celebras_the_cursed_reset`.
    pub(super) fn celebras_the_cursed_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.celebras_the_cursed_state_mut(guid) {
            s.wrath_timer_ms = 8000;
            s.entangling_roots_timer_ms = 2000;
            s.corrupt_forces_timer_ms = 30_000;
        }
    }

    /// `celebras_the_cursed_just_died`.
    pub(super) fn celebras_the_cursed_just_died(&mut self, _guid: ObjectGuid) {
        self.mar_set_data(MAR_TYPE_CELEBRAS, DONE);
    }

    /// `celebras_the_cursed_update`.
    pub(super) fn celebras_the_cursed_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // Wrath at a random target (`<` semantics kept).
        let wrath_due = {
            let Some(s) = self.celebras_the_cursed_state_mut(guid) else {
                return;
            };
            if s.wrath_timer_ms < diff_ms {
                true
            } else {
                s.wrath_timer_ms -= diff_ms;
                false
            }
        };
        if wrath_due {
            // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
            if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
                self.do_cast_spell_if_can(guid, CELEBRAS_SPELL_WRATH, CastTarget::Unit(target));
            }
            if let Some(s) = self.celebras_the_cursed_state_mut(guid) {
                s.wrath_timer_ms = 8000;
            }
        }
        // EntanglingRoots.
        let roots_due = {
            let Some(s) = self.celebras_the_cursed_state_mut(guid) else {
                return;
            };
            if s.entangling_roots_timer_ms < diff_ms {
                true
            } else {
                s.entangling_roots_timer_ms -= diff_ms;
                false
            }
        };
        if roots_due {
            self.do_cast_spell_if_can(
                guid,
                CELEBRAS_SPELL_ENTANGLING_ROOTS,
                CastTarget::Unit(victim),
            );
            if let Some(s) = self.celebras_the_cursed_state_mut(guid) {
                s.entangling_roots_timer_ms = 20_000;
            }
        }
        // CorruptForces.
        let corrupt_due = {
            let Some(s) = self.celebras_the_cursed_state_mut(guid) else {
                return;
            };
            if s.corrupt_forces_timer_ms < diff_ms {
                true
            } else {
                s.corrupt_forces_timer_ms -= diff_ms;
                false
            }
        };
        if corrupt_due {
            // `InterruptNonMeleeSpells(false)`.
            self.interrupt_non_melee_spells(guid, false, 0);
            self.do_cast_spell_if_can(guid, CELEBRAS_SPELL_CORRUPT_FORCES, CastTarget::SelfCast);
            if let Some(s) = self.celebras_the_cursed_state_mut(guid) {
                s.corrupt_forces_timer_ms = 20_000;
            }
        }
    }

    /// `landslide_reset`.
    pub(super) fn landslide_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.landslide_state_mut(guid) {
            s.knock_away_timer_ms = 8000;
            s.trample_timer_ms = 2000;
            s.landslide_timer_ms = 0;
        }
    }

    /// `landslide_update`.
    pub(super) fn landslide_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // KnockAway (`<` semantics kept).
        let knock_due = {
            let Some(s) = self.landslide_state_mut(guid) else {
                return;
            };
            if s.knock_away_timer_ms < diff_ms {
                true
            } else {
                s.knock_away_timer_ms -= diff_ms;
                false
            }
        };
        if knock_due {
            self.do_cast_spell_if_can(guid, LANDSLIDE_SPELL_KNOCKAWAY, CastTarget::Unit(victim));
            if let Some(s) = self.landslide_state_mut(guid) {
                s.knock_away_timer_ms = 15_000;
            }
        }
        // Trample.
        let trample_due = {
            let Some(s) = self.landslide_state_mut(guid) else {
                return;
            };
            if s.trample_timer_ms < diff_ms {
                true
            } else {
                s.trample_timer_ms -= diff_ms;
                false
            }
        };
        if trample_due {
            self.do_cast_spell_if_can(guid, LANDSLIDE_SPELL_TRAMPLE, CastTarget::SelfCast);
            if let Some(s) = self.landslide_state_mut(guid) {
                s.trample_timer_ms = 8000;
            }
        }
        // Landslide, gated on <50% health (; the 0 ms start value
        // fires immediately once the gate opens,).
        if self.creature_health_percent(guid) < 50.0 {
            let quake_due = {
                let Some(s) = self.landslide_state_mut(guid) else {
                    return;
                };
                if s.landslide_timer_ms < diff_ms {
                    true
                } else {
                    s.landslide_timer_ms -= diff_ms;
                    false
                }
            };
            if quake_due {
                // `InterruptNonMeleeSpells(false)`.
                self.interrupt_non_melee_spells(guid, false, 0);
                self.do_cast_spell_if_can(guid, LANDSLIDE_SPELL_LANDSLIDE, CastTarget::SelfCast);
                if let Some(s) = self.landslide_state_mut(guid) {
                    s.landslide_timer_ms = 60_000;
                }
            }
        }
    }

    /// `noxxion_reset`.
    pub(super) fn noxxion_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.noxxion_state_mut(guid) {
            s.toxic_volley_timer_ms = 7000;
            s.uppercut_timer_ms = 16_000;
            s.adds_timer_ms = 19_000;
            s.invisible_timer_ms = 15_000;
            s.invisible = false;
        }
    }

    /// `noxxion_just_died`.
    pub(super) fn noxxion_just_died(&mut self, guid: ObjectGuid) {
        // `DeMorph` (`boss_noxxion.cpp:50`, S19e): restore the native
        // display (`unit_set_display_id`, marli precedent).
        // `DeMorph` restore: set the display word back to the native
        // display the invisible phase never overwrote.
        let native = self.object_get_field(guid, offsets::UNIT_FIELD_NATIVEDISPLAYID);
        let _ = self.unit_set_display_id(guid, native);
        // `set_faction_template_id(GetCreatureInfo faction)`.
        let faction = self.creatures.get(&guid).map_or(0, |c| c.info.faction);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            faction,
        );
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !NOXXION_UNIT_FLAG_NOT_SELECTABLE,
        );
    }

    /// `noxxion_summon_adds`: herod-style frand scatter
    /// box for `do_spawn_creature(13456, 8.0f,...)` (nerubenkan
    /// precedent), then the summon engages the victim.
    fn noxxion_summon_adds(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        let me = self.unit_position(guid).unwrap_or_default();
        let jx = self.rng.frand(-8.0, 8.0);
        let jy = self.rng.frand(-8.0, 8.0);
        if let Some(created) = self.summon_creature(
            NOXXION_NPC_ADD,
            Position::new(me.x + jx, me.y + jy, me.z, 0.0),
            guid,
            NOXXION_TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN,
            90_000,
        ) {
            self.attack_start(created, victim);
        }
    }

    /// `noxxion_update`.
    pub(super) fn noxxion_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Invisibility runs before the drive (order, trainee pattern);
        // the `m_can_move` comment is dropped.
        let invisible = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Noxxion(s)) if s.invisible),
        );
        if invisible {
            let expired = {
                let Some(s) = self.noxxion_state_mut(guid) else {
                    return;
                };
                if s.invisible_timer_ms < diff_ms {
                    s.invisible = false;
                    true
                } else {
                    s.invisible_timer_ms -= diff_ms;
                    false
                }
            };
            if expired {
                // `set_faction_template_id(14)` (literal).
                let _ =
                    self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 14);
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags & !NOXXION_UNIT_FLAG_NOT_SELECTABLE,
                );
                // `set_display_id(11172)`.
                let _ = self.unit_set_display_id(guid, 11172);
            } else {
                // Do nothing while invisible.
                return;
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // ToxicVolley : re-arms only on CAST_OK, so a failed
        // cast retries next tick,.
        let volley_due = {
            let Some(s) = self.noxxion_state_mut(guid) else {
                return;
            };
            if s.toxic_volley_timer_ms < diff_ms {
                true
            } else {
                s.toxic_volley_timer_ms -= diff_ms;
                false
            }
        };
        if volley_due
            && self.do_cast_spell_if_can(guid, NOXXION_SPELL_TOXIC_VOLLEY, CastTarget::Unit(victim))
            && let Some(s) = self.noxxion_state_mut(guid)
        {
            s.toxic_volley_timer_ms = 9000;
        }
        // Uppercut : same CAST_OK-only re-arm.
        let uppercut_due = {
            let Some(s) = self.noxxion_state_mut(guid) else {
                return;
            };
            if s.uppercut_timer_ms < diff_ms {
                true
            } else {
                s.uppercut_timer_ms -= diff_ms;
                false
            }
        };
        if uppercut_due
            && self.do_cast_spell_if_can(guid, NOXXION_SPELL_UPPERCUT, CastTarget::Unit(victim))
            && let Some(s) = self.noxxion_state_mut(guid)
        {
            s.uppercut_timer_ms = 12_000;
        }
        // Adds : the `else` tick runs while invisible too,
        // exactly.
        let adds_due = {
            let Some(s) = self.noxxion_state_mut(guid) else {
                return;
            };
            let due = !s.invisible && s.adds_timer_ms < diff_ms;
            if !due {
                s.adds_timer_ms = s.adds_timer_ms.saturating_sub(diff_ms);
            }
            due
        };
        if adds_due {
            // `InterruptNonMeleeSpells(false)`.
            self.interrupt_non_melee_spells(guid, false, 0);
            // `set_faction_template_id(35)` (literal).
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                flags | NOXXION_UNIT_FLAG_NOT_SELECTABLE,
            );
            // `set_display_id(11686)`.
            let _ = self.unit_set_display_id(guid, 11686);
            for _ in 0..5 {
                self.noxxion_summon_adds(guid, victim);
            }
            if let Some(s) = self.noxxion_state_mut(guid) {
                s.invisible = true;
                s.invisible_timer_ms = 15_000;
                s.adds_timer_ms = 40_000;
            }
        }
    }

    /// `onyxia_reset`: `reset` owns the urand
    /// rolls, so they run here (`herod_reset` pattern). `m_pPointData`
    /// re-derives from `move_point` at each use.
    pub(super) fn onyxia_reset(&mut self, guid: ObjectGuid) {
        let flame = self.rng.urand(10_000, 20_000);
        let cleave = self.rng.urand(2000, 5000);
        let wing = self.rng.urand(10_000, 20_000);
        let knock = self.rng.urand(15_000, 25_000);
        if let Some(s) = self.onyxia_state_mut(guid) {
            s.phase = ONY_PHASE_ONE;
            s.transition = false;
            s.trans_timer_ms = 0;
            s.trans_count = 0;
            s.flame_breath_timer_ms = flame;
            s.cleave_timer_ms = cleave;
            s.tail_sweep_timer_ms = 5000;
            s.wing_buffet_timer_ms = wing;
            s.knock_away_timer_ms = knock;
            s.fireball_timer_ms = 3000;
            s.movement_timer_ms = 20_000;
            s.move_point = 7;
            s.deep_breath_timer_ms = 0;
            s.deep_breath_casting = false;
            s.summon_whelps_timer_ms = 5000;
            s.whelp_timer_ms = 1000;
            s.summon_count = 0;
            s.whelps_to_summon = 16;
            s.summoning_whelps = false;
            s.bellowing_roar_timer_ms = 10_000;
            s.aggro_radius_timer_ms = 5000;
            s.leash_check_timer_ms = 5000;
            s.summon_check_timer_ms = 5000;
        }
        self.ony_set_data(ONY_DATA_ONYXIA_EVENT, ONY_NOT_STARTED);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.combat_movement = true;
        }
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, ONY_NORMAL_SPEED);
        // Daemon sleep pose : walk on, fly/levitate off.
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, ONY_STAND_STATE_SLEEP);
        // Grounded sleep.
        self.unit_set_fly(guid, false);
        self.unit_set_levitate(guid, false);
        self.set_walk(guid, true);
    }

    /// `onyxia_aggro`.
    pub(super) fn onyxia_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        // Daemon stand fix.
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        self.do_script_text(ONY_SAY_AGGRO, guid, None, -1);
        self.set_in_combat_with_zone(guid);
        self.ony_set_data(ONY_DATA_ONYXIA_EVENT, IN_PROGRESS);
        // Dead-warder `Respawn` sweep within 200y.
        let me = self.unit_position(guid).unwrap_or_default();
        for warder in self.creatures_with_entry_in_radius(ONY_NPC_ONYXIAN_WARDER, me, 200.0) {
            if !self.unit_is_alive(warder) {
                self.respawn_creature(warder);
            }
        }
    }

    /// `onyxia_just_died`.
    pub(super) fn onyxia_just_died(&mut self, _guid: ObjectGuid) {
        self.ony_set_data(ONY_DATA_ONYXIA_EVENT, DONE);
    }

    /// `onyxia_enter_evade` pre-base work : whelp
    /// sweep; the dispatcher calls reset after.
    pub(super) fn onyxia_enter_evade(&mut self, guid: ObjectGuid) {
        // `GetCreatureListWithEntryInGrid(NPC_ONYXIAN_WHELP, 200.0f)`
        // (herod_just_died door pattern).
        let me = self.unit_position(guid).unwrap_or_default();
        let whelps: Vec<ObjectGuid> = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == ONY_NPC_ONYXIAN_WHELP)
            .filter_map(|(g, _)| {
                self.object_position(*g).map(|p| {
                    let dx = p.x - me.x;
                    let dy = p.y - me.y;
                    (*g, dx * dx + dy * dy)
                })
            })
            .filter(|(_, d)| *d <= 200.0 * 200.0)
            .map(|(g, _)| g)
            .collect();
        for whelp in whelps {
            self.despawn_creature_now(whelp, 0);
        }
    }

    /// `onyxia_just_summoned`.
    pub(super) fn onyxia_just_summoned(&mut self, guid: ObjectGuid, created: ObjectGuid) {
        // `SelectAttackingTarget(ATTACKING_TARGET_RANDOM, 0)`.
        if let Some(target) = self.select_attacking_target(guid, 0, 0, 0) {
            self.attack_start(created, target);
        }
        if let Some(s) = self.onyxia_state_mut(guid) {
            s.summon_count = s.summon_count.saturating_add(1);
        }
    }

    /// `onyxia_killed_unit`.
    pub(super) fn onyxia_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        if victim.is_player() && self.rng.urand(0, 1) == 0 {
            self.do_script_text(ONY_SAY_KILL, guid, None, -1);
        }
    }

    /// `onyxia_movement_inform`: the dispatcher only
    /// forwards `POINT_MOTION_TYPE`, so the `ui_type` filter is
    /// structural here (phalanx precedent).
    pub(super) fn onyxia_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // Restore target after movement in phase 2.
        let move_point = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Onyxia(s)) => Some(s.move_point),
                _ => None,
            })
            .unwrap_or(0);
        let loc_id = ONY_MOVE_DATA[(move_point % 8) as usize].0;
        if point_id == loc_id {
            let victim = self.unit_victim(guid);
            // `set_target_guid(victim)`.
            if let Some(victim) = victim {
                self.bot_set_target(guid, victim);
            }
        }
        match point_id {
            ONY_DEPART_FLIGHT => {
                // `set_orientation(0.0f)`.
                self.set_orientation(guid, 0.0);
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.trans_timer_ms = 1000;
                    s.trans_count = 1;
                }
                // Liftoff.
                self.unit_set_fly(guid, true);
                self.unit_set_levitate(guid, true);
                self.handle_emote_command(guid, ONY_EMOTE_LIFTOFF);
            }
            ONY_LANDING_FLIGHT => {
                // `set_orientation(0.0f)`.
                self.set_orientation(guid, 0.0);
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.trans_timer_ms = 1000;
                    s.trans_count = 3;
                }
                // Landing.
                self.unit_set_fly(guid, false);
                self.unit_set_levitate(guid, false);
                self.handle_emote_command(guid, ONY_EMOTE_LAND);
                self.do_cast_spell_if_can(guid, ONY_SPELL_BELLOWING_ROAR, CastTarget::SelfCast);
                let roar = self.rng.urand(15_000, 30_000);
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.bellowing_roar_timer_ms = roar;
                }
            }
            _ => {}
        }
    }

    /// `onyxia_delay_event_if_need`: pure helper, no
    /// `&mut self` (associated fn so callers can hold state borrows).
    fn onyxia_delay_event_if_need(event_ms: &mut u32, delay_ms: u32) {
        // Time runs in increments of 150 ms (comment).
        if *event_ms < delay_ms + 150 {
            *event_ms = delay_ms + 150;
        }
    }

    /// `onyxia_delay_cast_events`.
    fn onyxia_delay_cast_events(&mut self, guid: ObjectGuid, delay_ms: u32) {
        if let Some(s) = self.onyxia_state_mut(guid) {
            Self::onyxia_delay_event_if_need(&mut s.flame_breath_timer_ms, delay_ms);
            Self::onyxia_delay_event_if_need(&mut s.tail_sweep_timer_ms, delay_ms);
            Self::onyxia_delay_event_if_need(&mut s.cleave_timer_ms, delay_ms);
            Self::onyxia_delay_event_if_need(&mut s.wing_buffet_timer_ms, delay_ms);
            Self::onyxia_delay_event_if_need(&mut s.knock_away_timer_ms, delay_ms);
        }
    }

    /// `onyxia_check_aggro_radius` : the
    /// grid-bug workaround poll, before the drive (order).
    fn onyxia_check_aggro_radius(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.aggro_radius_timer_ms < diff_ms {
                s.aggro_radius_timer_ms = 1000;
                true
            } else {
                s.aggro_radius_timer_ms -= diff_ms;
                false
            }
        };
        if !due {
            return;
        }
        let in_combat = self.ai_in_combat(guid);
        let evading = self.ai.get(&guid).is_some_and(|ai| ai.evading);
        if in_combat || evading {
            return;
        }
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            let near = match (self.unit_position(guid), self.unit_position(player)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy <= ONY_AGGRO_RANGE * ONY_AGGRO_RANGE
                }
                _ => false,
            };
            // Targetable screen (`boss_onyxia.cpp:231`); the range
            // above is 2D (oracle `IsWithinDistInMap` is 3D). The
            // stealth strip below is `remove_spells_causing_aura`.
            if near && self.unit_is_alive(player) && self.unit_targetable_by(player, guid) {
                self.remove_spells_causing_aura(player, mangos_spells::defines::aura::MOD_STEALTH);
                self.attack_start(guid, player);
                self.set_in_combat_with_zone(guid);
                break;
            }
        }
    }

    /// `onyxia_leash_check`.
    fn onyxia_leash_check(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.leash_check_timer_ms < diff_ms {
                s.leash_check_timer_ms = 3500;
                true
            } else {
                s.leash_check_timer_ms -= diff_ms;
                false
            }
        };
        if !due {
            return;
        }
        let x = self.unit_position(guid).map_or(0.0, |p| p.x);
        if x < -95.0 {
            self.enter_evade_mode(guid);
        }
    }

    /// `onyxia_summon_check`.
    fn onyxia_summon_check(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.summon_check_timer_ms < diff_ms {
                s.summon_check_timer_ms = 3000;
                true
            } else {
                s.summon_check_timer_ms -= diff_ms;
                false
            }
        };
        if !due {
            return;
        }
        let Some(victim) = self.unit_victim(guid) else {
            return;
        };
        let flying = self.bot_has_aura(guid, ONY_SPELL_HOVER);
        let moving = self.unit_is_moving(guid);
        if flying && !moving {
            let far_west = self.unit_position(victim).is_some_and(|p| p.x < -105.0);
            if far_west {
                // `near_teleport_to(-12.866907,...)`.
                let at = Position::new(-12.866_907, -216.626, -88.057_81, 0.0);
                if victim.is_player() {
                    self.teleport_player_in_map(victim, at);
                } else {
                    self.teleport_creature_in_map(victim, at);
                }
            }
        } else if !flying {
            let far = match (self.unit_position(guid), self.unit_position(victim)) {
                (Some(a), Some(b)) => {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    dx * dx + dy * dy > 90.0 * 90.0
                }
                _ => false,
            };
            if far {
                // `near_teleport_to(-12.866907,...)`.
                let at = Position::new(-12.866_907, -216.626, -88.057_81, 0.0);
                if victim.is_player() {
                    self.teleport_player_in_map(victim, at);
                } else {
                    self.teleport_creature_in_map(victim, at);
                }
            }
        }
    }

    /// `onyxia_phase_one`.
    #[allow(clippy::too_many_lines)]
    fn onyxia_phase_one(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32) {
        // Grounded check : flying test is `HasAura(HOVER)`.
        if self.bot_has_aura(guid, ONY_SPELL_HOVER) {
            self.set_walk(guid, true);
            // Hover-grounded.
            self.unit_set_fly(guid, false);
            self.unit_set_levitate(guid, false);
        }
        // FlameBreath.
        let flame_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.flame_breath_timer_ms < diff_ms {
                true
            } else {
                s.flame_breath_timer_ms -= diff_ms;
                false
            }
        };
        if flame_due
            && self.do_cast_spell_if_can(guid, ONY_SPELL_FLAME_BREATH, CastTarget::Unit(victim))
        {
            self.onyxia_delay_cast_events(guid, 2000);
            let next = self.rng.urand(10_000, 20_000);
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.flame_breath_timer_ms = next;
            }
        }
        // Cleave.
        let cleave_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.cleave_timer_ms < diff_ms {
                true
            } else {
                s.cleave_timer_ms -= diff_ms;
                false
            }
        };
        if cleave_due && self.do_cast_spell_if_can(guid, ONY_SPELL_CLEAVE, CastTarget::Unit(victim))
        {
            let next = self.rng.urand(2000, 5000);
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.cleave_timer_ms = next;
            }
        }
        // WingBuffet, melee-reach gated.
        let wing_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.wing_buffet_timer_ms < diff_ms {
                true
            } else {
                s.wing_buffet_timer_ms -= diff_ms;
                false
            }
        };
        if wing_due
            && self.can_reach_melee(guid, victim)
            && self.do_cast_spell_if_can(guid, ONY_SPELL_WING_BUFFET, CastTarget::Unit(victim))
        {
            self.onyxia_delay_cast_events(guid, 1500);
            let next = self.rng.urand(15_000, 30_000);
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.wing_buffet_timer_ms = next;
            }
        }
        // KnockAway, melee-reach gated + threat wipe.
        let knock_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.knock_away_timer_ms < diff_ms {
                true
            } else {
                s.knock_away_timer_ms -= diff_ms;
                false
            }
        };
        if knock_due
            && self.can_reach_melee(guid, victim)
            && self.do_cast_spell_if_can(guid, ONY_SPELL_KNOCK_AWAY, CastTarget::Unit(victim))
        {
            if self.threat_on(guid, victim) > 0.0 {
                self.modify_threat_percent_of(guid, victim, -25);
            }
            self.onyxia_delay_cast_events(guid, 1500);
            let next = self.rng.urand(15_000, 30_000);
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.knock_away_timer_ms = next;
            }
        }
        // TailSweep.
        let tail_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.tail_sweep_timer_ms < diff_ms {
                true
            } else {
                s.tail_sweep_timer_ms -= diff_ms;
                false
            }
        };
        if tail_due && self.do_cast_spell_if_can(guid, ONY_SPELL_TAIL_SWEEP, CastTarget::SelfCast) {
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.tail_sweep_timer_ms = 3500;
            }
        }
    }

    /// `onyxia_do_movement`. Returns `true` for
    /// the Deep Breath arm. The breath cast uses the PRE-update row
    /// (`m_pPointData` re-get happens after the cast).
    fn onyxia_do_movement(&mut self, guid: ObjectGuid) -> bool {
        // `InterruptNonMeleeSpells(false)`.
        self.interrupt_non_melee_spells(guid, false, 0);
        let move_point = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Onyxia(s)) => Some(s.move_point),
                _ => None,
            })
            .unwrap_or(7);
        let row = ONY_MOVE_DATA[(move_point % 8) as usize];
        let roll = self.rng.urand(0, 99);
        let next_point = if roll < 35 {
            // Clockwise.
            (move_point + 1) % 8
        } else if roll < 70 {
            // Counter-clockwise.
            (move_point + 8 - 1) % 8
        } else {
            // Deep Breath.
            let deep_point = (move_point + 4) % 8;
            self.do_script_text(ONY_EMOTE_BREATH, guid, None, -1);
            // Triggered breath cast on the PRE-update row.
            self.do_cast_spell_if_can(guid, row.2, CastTarget::SelfCast);
            // `set_facing_to(GetAngle(new x, y))` : the
            // angle to the new (deep-breath) point through the
            // single orientation writer.
            let deep_row = ONY_MOVE_DATA[(deep_point % 8) as usize];
            if let Some(from) = self.object_position(guid) {
                self.set_orientation(guid, (deep_row.4 - from.y).atan2(deep_row.3 - from.x));
            }
            // `set_target_guid(ObjectGuid)`.
            self.bot_set_target(guid, ObjectGuid::EMPTY);
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.move_point = deep_point;
                s.deep_breath_casting = true;
                s.deep_breath_timer_ms = 5000;
            }
            return true;
        };
        if let Some(s) = self.onyxia_state_mut(guid) {
            s.move_point = next_point;
        }
        let dest = ONY_MOVE_DATA[(next_point % 8) as usize];
        self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, ONY_NORMAL_SPEED);
        self.creature_move_point(
            guid,
            dest.0,
            Position::new(dest.3, dest.4, dest.5, 0.0),
            ONY_MOVE_PATHFINDING | ONY_MOVE_FLY_MODE,
            0.0,
            0.0,
        );
        false
    }

    /// `onyxia_phase_two`.
    #[allow(clippy::too_many_lines)]
    fn onyxia_phase_two(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32) {
        // Movement.
        let movement_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.movement_timer_ms < diff_ms {
                true
            } else {
                s.movement_timer_ms -= diff_ms;
                false
            }
        };
        if movement_due {
            let movement = self.rng.urand(15_000, 25_000);
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.movement_timer_ms = movement;
                s.fireball_timer_ms = 5000;
            }
            if self.onyxia_do_movement(guid) {
                // Casting Deep Breath.
                let movement = self.rng.urand(20_000, 25_000);
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.movement_timer_ms = movement;
                    s.fireball_timer_ms = 10_000;
                }
            }
        }
        // Deep Breath transit (`<=` semantics kept).
        let deep_casting = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Onyxia(s)) if s.deep_breath_casting),
        );
        if deep_casting {
            let expired = {
                let Some(s) = self.onyxia_state_mut(guid) else {
                    return;
                };
                if s.deep_breath_timer_ms <= diff_ms {
                    true
                } else {
                    s.deep_breath_timer_ms -= diff_ms;
                    false
                }
            };
            if expired {
                let move_point = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Onyxia(s)) => Some(s.move_point),
                        _ => None,
                    })
                    .unwrap_or(7);
                let row = ONY_MOVE_DATA[(move_point % 8) as usize];
                self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, ONY_BREATH_SPEED);
                self.creature_move_point(
                    guid,
                    row.0,
                    Position::new(row.3, row.4, row.5, 0.0),
                    ONY_MOVE_PATHFINDING | ONY_MOVE_FLY_MODE,
                    0.0,
                    0.0,
                );
                // Heat up the egg pit during Deep Breath
                // Triggered self casts).
                self.do_cast_spell_if_can(guid, ONY_SPELL_HEATED_GROUND_EAST, CastTarget::SelfCast);
                self.do_cast_spell_if_can(guid, ONY_SPELL_HEATED_GROUND_WEST, CastTarget::SelfCast);
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.deep_breath_casting = false;
                    s.deep_breath_timer_ms = 0;
                }
            }
        }
        // Fireball.
        let fireball_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.fireball_timer_ms < diff_ms {
                true
            } else {
                s.fireball_timer_ms -= diff_ms;
                false
            }
        };
        if fireball_due {
            let movement_timer = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Onyxia(s)) => Some(s.movement_timer_ms),
                    _ => None,
                })
                .unwrap_or(0);
            let deep = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::Onyxia(s)) if s.deep_breath_casting)
            });
            // `m_uiMovementTimer > 3500 && IsStopped && !DeepBreath`.
            if movement_timer > 3500
                && !self.unit_is_moving(guid)
                && !deep
                && self.do_cast_spell_if_can(guid, ONY_SPELL_FIREBALL, CastTarget::Unit(victim))
            {
                if self.threat_on(guid, victim) > 0.0 {
                    self.modify_threat_percent_of(guid, victim, -100);
                }
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.fireball_timer_ms = 3000;
                }
            }
        }
        // Whelp summoning.
        let summoning = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::Onyxia(s)) if s.summoning_whelps),
        );
        if summoning {
            let (count, to_summon) = self
                .ai
                .get(&guid)
                .and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::Onyxia(s)) => Some((s.summon_count, s.whelps_to_summon)),
                    _ => None,
                })
                .unwrap_or((0, 0));
            if count < to_summon {
                let whelp_due = {
                    let Some(s) = self.onyxia_state_mut(guid) else {
                        return;
                    };
                    if s.whelp_timer_ms < diff_ms {
                        true
                    } else {
                        s.whelp_timer_ms -= diff_ms;
                        false
                    }
                };
                if whelp_due {
                    for nest in ONY_SPAWN_LOCATIONS {
                        self.summon_creature(
                            ONY_NPC_ONYXIAN_WHELP,
                            Position::new(nest[0], nest[1], nest[2], 0.0),
                            guid,
                            ONY_TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN,
                            300_000,
                        );
                    }
                    if let Some(s) = self.onyxia_state_mut(guid) {
                        s.whelp_timer_ms = 1000;
                    }
                }
            } else {
                let next = u8::try_from(self.rng.urand(0, 2)).unwrap_or(0);
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.summoning_whelps = false;
                    s.summon_count = 0;
                    s.whelps_to_summon = 5 + next;
                    s.summon_whelps_timer_ms = 30_000;
                }
            }
        } else {
            let summon_due = {
                let Some(s) = self.onyxia_state_mut(guid) else {
                    return;
                };
                if s.summon_whelps_timer_ms < diff_ms {
                    true
                } else {
                    s.summon_whelps_timer_ms -= diff_ms;
                    false
                }
            };
            if summon_due && let Some(s) = self.onyxia_state_mut(guid) {
                s.summoning_whelps = true;
            }
        }
    }

    /// `onyxia_phase_three`.
    #[allow(clippy::similar_names)]
    fn onyxia_phase_three(&mut self, guid: ObjectGuid, victim: ObjectGuid, diff_ms: u32) {
        // BellowingRoar (triggered cast).
        let roar_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.bellowing_roar_timer_ms < diff_ms {
                true
            } else {
                s.bellowing_roar_timer_ms -= diff_ms;
                false
            }
        };
        if roar_due
            && self.do_cast_spell_if_can(guid, ONY_SPELL_BELLOWING_ROAR, CastTarget::SelfCast)
        {
            let next = self.rng.urand(15_000, 30_000);
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.bellowing_roar_timer_ms = next;
            }
            // Do not be interrupted by other casts.
            self.onyxia_delay_cast_events(guid, 2000);
        }
        // Whelp summon.
        let spawn_due = {
            let Some(s) = self.onyxia_state_mut(guid) else {
                return;
            };
            if s.summon_whelps_timer_ms < diff_ms {
                true
            } else {
                s.summon_whelps_timer_ms -= diff_ms;
                false
            }
        };
        if spawn_due {
            let nest = if self.rng.urand(0, 1) == 0 {
                ONY_SPAWN_LOCATIONS[0]
            } else {
                ONY_SPAWN_LOCATIONS[1]
            };
            self.summon_creature(
                ONY_NPC_ONYXIAN_WHELP,
                Position::new(nest[0], nest[1], nest[2], 0.0),
                guid,
                ONY_TEMPSUMMON_TIMED_OR_CORPSE_DESPAWN,
                120_000,
            );
            let next = self.rng.urand(1000, 10_000);
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.summon_whelps_timer_ms = next;
            }
        }
        self.onyxia_phase_one(guid, victim, diff_ms);
    }

    /// `onyxia_phase_transition` . The trailing
    /// `m_uiTransTimer >= uiDiff` decrement runs after every
    /// arm, including debut calls with `uiDiff = 0`.
    #[allow(clippy::too_many_lines)]
    fn onyxia_phase_transition(&mut self, guid: ObjectGuid, diff_ms: u32, debut: bool) {
        if let Some(u) = self.unit_base_mut(guid) {
            u.clear_unit_state(mangos_entities::unit::UNIT_STATE_MELEE_ATTACKING);
        }
        let (phase, trans_count, trans_timer) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Onyxia(s)) => {
                    Some((s.phase, s.trans_count, s.trans_timer_ms))
                }
                _ => None,
            })
            .unwrap_or((0, 0, 0));
        if phase == ONY_PHASE_TWO {
            // P2 take-off event.
            if debut && trans_count == 0 {
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.combat_movement = false;
                }
                self.do_script_text(ONY_SAY_PHASE_2_TRANS, guid, None, -1);
                // `InterruptNonMeleeSpells(false)`.
                self.interrupt_non_melee_spells(guid, false, 0);
                // `GetMotionMaster->Clear(false)` + `MoveIdle`.
                self.creature_move_idle(guid);
                self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, ONY_NORMAL_SPEED);
                self.creature_move_point(
                    guid,
                    ONY_DEPART_FLIGHT,
                    Position::new(-57.750_64, -215.610_07, -85.094_73, 0.0),
                    ONY_MOVE_PATHFINDING,
                    0.0,
                    0.0,
                );
                // Handled by `MovementInform` (comment).
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.trans_timer_ms = 60_000;
                }
            } else if trans_timer < diff_ms && trans_count == 1 {
                // Recorded deviation (S19e, `boss_onyxia.cpp:588`):
                // `InterruptNonMeleeSpells(false)` is commented out in
                // the oracle here (oracle-dead, D7), so it stays out;
                // `Clear(false)` + `MoveIdle` fold into the idle call
                // below.
                self.creature_move_idle(guid);
                self.creature_move_point(
                    guid,
                    0,
                    Position::new(-57.204_933, -215.592_15, -85.156_93, 0.0),
                    ONY_MOVE_PATHFINDING | ONY_MOVE_FLY_MODE,
                    0.0,
                    0.0,
                );
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.trans_timer_ms = 2000;
                    s.trans_count = 2;
                }
            } else if trans_timer < diff_ms && trans_count == 2 {
                // Start flying (triggered `CastSpell(17131)`).
                self.do_cast_spell_if_can(guid, ONY_SPELL_HOVER, CastTarget::SelfCast);
                let move_point = self
                    .ai
                    .get(&guid)
                    .and_then(|ai| match &ai.script {
                        Some(CreatureScriptAi::Onyxia(s)) => Some(s.move_point),
                        _ => None,
                    })
                    .unwrap_or(7);
                let row = ONY_MOVE_DATA[(move_point % 8) as usize];
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.transition = false;
                    s.trans_timer_ms = 0;
                }
                self.creature_move_point(
                    guid,
                    row.0,
                    Position::new(row.3, row.4, row.5, 0.0),
                    ONY_MOVE_PATHFINDING | ONY_MOVE_FLY_MODE,
                    0.0,
                    0.0,
                );
            }
        } else if phase == ONY_PHASE_THREE {
            // P3 landing event.
            if debut && trans_count == 2 {
                self.do_reset_threat(guid);
                self.do_script_text(ONY_SAY_PHASE_3_TRANS, guid, None, -1);
                self.set_speed_rate(guid, mangos_entities::unit::MOVE_RUN, ONY_NORMAL_SPEED);
                // `InterruptNonMeleeSpells(false)`.
                self.interrupt_non_melee_spells(guid, false, 0);
                let south = self.unit_position(guid).is_some_and(|p| p.x < -40.0);
                if south {
                    self.creature_move_point(
                        guid,
                        ONY_LANDING_FLIGHT,
                        Position::new(-59.895, -214.876, -84.855, 0.0),
                        ONY_MOVE_FLY_MODE,
                        0.0,
                        0.0,
                    );
                } else {
                    self.creature_move_point(
                        guid,
                        ONY_LANDING_FLIGHT,
                        Position::new(-8.86, -212.752, -88.542, 0.0),
                        ONY_MOVE_FLY_MODE,
                        0.0,
                        0.0,
                    );
                }
                self.remove_auras_due_to_spell(guid, ONY_SPELL_HOVER);
                // Handled by `MovementInform` (comment).
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.trans_timer_ms = 60_000;
                }
            } else if trans_timer < diff_ms && trans_count == 3 {
                self.creature_move_point(
                    guid,
                    0,
                    Position::new(-8.860, -212.752, -87.482, 0.0),
                    ONY_MOVE_PATHFINDING | ONY_MOVE_FLY_MODE,
                    0.0,
                    0.0,
                );
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.trans_timer_ms = 2000;
                    s.trans_count = 4;
                }
            } else if trans_timer < diff_ms && trans_count == 4 {
                let victim = self.unit_victim(guid);
                // `set_target_guid(victim)`.
                if let Some(victim) = victim {
                    self.bot_set_target(guid, victim);
                }
                if let Some(ai) = self.ai.get_mut(&guid) {
                    ai.combat_movement = true;
                }
                if let Some(victim) = self.unit_victim(guid) {
                    self.creature_move_chase(guid, victim, 0.0, 0.0);
                }
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.transition = false;
                    s.trans_timer_ms = 0;
                }
                let flame = self.rng.urand(10_000, 15_000);
                let cleave = self.rng.urand(2000, 5000);
                let wing = self.rng.urand(10_000, 20_000);
                let knock = self.rng.urand(10_000, 20_000);
                if let Some(s) = self.onyxia_state_mut(guid) {
                    s.flame_breath_timer_ms = flame;
                    s.tail_sweep_timer_ms = 5000;
                    s.cleave_timer_ms = cleave;
                    s.wing_buffet_timer_ms = wing;
                    s.knock_away_timer_ms = knock;
                }
            }
        }
        // Tail decrement : `>=` keeps the initial 60000
        // whole on the debut tick (`uiDiff = 0`).
        if let Some(s) = self.onyxia_state_mut(guid)
            && s.trans_timer_ms >= diff_ms
        {
            s.trans_timer_ms -= diff_ms;
        }
    }

    /// `onyxia_update`.
    #[allow(clippy::too_many_lines)] // long update body
    pub(super) fn onyxia_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        self.onyxia_check_aggro_radius(guid, diff_ms);
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // While moving to a waypoint or casting Deep Breath, clear her
        // target (; cleared via `bot_set_target` below).
        let (transition, deep_casting, phase) = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::Onyxia(s)) => {
                    Some((s.transition, s.deep_breath_casting, s.phase))
                }
                _ => None,
            })
            .unwrap_or((false, false, 0));
        let moving = self.unit_is_moving(guid);
        if transition || deep_casting || (phase == ONY_PHASE_TWO && moving) {
            // `set_target_guid(ObjectGuid)`.
            self.bot_set_target(guid, ObjectGuid::EMPTY);
        }
        if transition {
            self.onyxia_phase_transition(guid, diff_ms, false);
            return;
        }
        self.onyxia_leash_check(guid, diff_ms);
        self.onyxia_summon_check(guid, diff_ms);
        // Phase switches : P2->P3 also requires grounded and
        // not breath-casting,.
        let hp = self.creature_health_percent(guid);
        if hp < 40.0 && phase == ONY_PHASE_TWO && !moving && !deep_casting {
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.phase = ONY_PHASE_THREE;
                s.transition = true;
            }
            self.onyxia_phase_transition(guid, 0, true);
            return;
        } else if hp < 65.0 && phase == ONY_PHASE_ONE {
            if let Some(s) = self.onyxia_state_mut(guid) {
                s.phase = ONY_PHASE_TWO;
                s.transition = true;
            }
            self.onyxia_phase_transition(guid, 0, true);
            return;
        }
        match phase {
            ONY_PHASE_ONE => self.onyxia_phase_one(guid, victim, diff_ms),
            ONY_PHASE_TWO => self.onyxia_phase_two(guid, victim, diff_ms),
            ONY_PHASE_THREE => self.onyxia_phase_three(guid, victim, diff_ms),
            _ => {}
        }
    }

    /// `onyxian_whelp_aggro`: stateless (no `OnyxiaWhelpAi`
    /// struct); the drive keeps victim+chase sync.
    pub(super) fn onyxian_whelp_aggro(&mut self, guid: ObjectGuid, _who: ObjectGuid) {
        self.set_in_combat_with_zone(guid);
    }

    /// `onyxian_whelp_update`: stateless melee.
    pub(super) fn onyxian_whelp_update(&mut self, guid: ObjectGuid, _diff_ms: u32) {
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    /// `sergeant_bly_reset`: the commented-out faction
    /// write stays dropped with the comment.
    pub(super) fn sergeant_bly_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.sergeant_bly_state_mut(guid) {
            s.shield_bash_timer_ms = 5000;
            s.revenge_timer_ms = 8000;
        }
    }

    /// `sergeant_bly_on_script_event` (gossip starter; event/data are
    /// ignored by the transcription, same as the oracle arm).
    pub(crate) fn sergeant_bly_on_script_event(
        &mut self,
        guid: ObjectGuid,
        _event: u32,
        _data: u32,
    ) {
        if let Some(s) = self.sergeant_bly_state_mut(guid) {
            s.post_gossip_step = 1;
            s.text_timer_ms = 0;
        }
    }

    /// `sergeant_bly_switch_faction_if_alive`.
    fn sergeant_bly_switch_faction_if_alive(&mut self, entry: u32) {
        if let Some(crew) = self.zf_get_data64(entry)
            && self.unit_is_alive(crew)
        {
            let _ = self.object_set_field(
                crew,
                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                BLY_FACTION_HOSTILE,
            );
        }
    }

    /// `sergeant_bly_update`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn sergeant_bly_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Gossip event chain runs before the drive (order); the
        // `if (!pInstance) return` is structural here.
        let step = self
            .ai
            .get(&guid)
            .and_then(|ai| match &ai.script {
                Some(CreatureScriptAi::SergeantBly(s)) => Some(s.post_gossip_step),
                _ => None,
            })
            .unwrap_or(0);
        if step > 0 && step < 4 {
            let due = {
                let Some(s) = self.sergeant_bly_state_mut(guid) else {
                    return;
                };
                if s.text_timer_ms < diff_ms {
                    true
                } else {
                    s.text_timer_ms -= diff_ms;
                    false
                }
            };
            if due {
                match step {
                    1 => {
                        self.do_script_text(BLY_SAY_1, guid, None, -1);
                        if let Some(s) = self.sergeant_bly_state_mut(guid) {
                            s.text_timer_ms = 5000;
                        }
                    }
                    2 => {
                        self.do_script_text(BLY_SAY_2, guid, None, -1);
                        if let Some(s) = self.sergeant_bly_state_mut(guid) {
                            s.text_timer_ms = 5000;
                        }
                    }
                    _ => {
                        let _ = self.object_set_field(
                            guid,
                            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                            BLY_FACTION_HOSTILE,
                        );
                        let player = self.ai.get(&guid).and_then(|ai| match &ai.script {
                            Some(CreatureScriptAi::SergeantBly(s)) => Some(s.player_guid),
                            _ => None,
                        });
                        if let Some(player) = player
                            && !player.is_empty()
                            && self.unit_is_alive(player)
                        {
                            self.attack_start(guid, player);
                        }
                        // Weegli blows the door.
                        if let Some(weegli) = self.zf_get_data64(ZF_ENTRY_WEEGLI) {
                            self.weegli_blastfuse_on_script_event(weegli, 0, 0);
                            self.do_script_text(BLY_SAY_WEEGLI, weegli, None, -1);
                        }
                        self.sergeant_bly_switch_faction_if_alive(ZF_ENTRY_RAVEN);
                        self.sergeant_bly_switch_faction_if_alive(ZF_ENTRY_ORO);
                        self.sergeant_bly_switch_faction_if_alive(ZF_ENTRY_MURTA);
                    }
                }
                if let Some(s) = self.sergeant_bly_state_mut(guid) {
                    s.post_gossip_step = s.post_gossip_step.saturating_add(1);
                }
            }
        }
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // ShieldBash / Revenge (`<=` semantics kept; the
        // "wrong spell" comment on Revenge is noted, not
        // changed).
        let bash_due = {
            let Some(s) = self.sergeant_bly_state_mut(guid) else {
                return;
            };
            if s.shield_bash_timer_ms <= diff_ms {
                true
            } else {
                s.shield_bash_timer_ms -= diff_ms;
                false
            }
        };
        if bash_due {
            self.do_cast_spell_if_can(guid, BLY_SPELL_SHIELD_BASH, CastTarget::Unit(victim));
            if let Some(s) = self.sergeant_bly_state_mut(guid) {
                s.shield_bash_timer_ms = 15_000;
            }
        }
        let revenge_due = {
            let Some(s) = self.sergeant_bly_state_mut(guid) else {
                return;
            };
            if s.revenge_timer_ms <= diff_ms {
                true
            } else {
                s.revenge_timer_ms -= diff_ms;
                false
            }
        };
        if revenge_due {
            self.do_cast_spell_if_can(guid, BLY_SPELL_REVENGE, CastTarget::Unit(victim));
            if let Some(s) = self.sergeant_bly_state_mut(guid) {
                s.revenge_timer_ms = 10_000;
            }
        }
    }

    /// `weegli_blastfuse_reset`: the body is
    /// commented out, so reset stays empty; ctor literals live in `new`.
    #[allow(clippy::unused_self)]
    pub(super) fn weegli_blastfuse_reset(&mut self, _guid: ObjectGuid) {}

    /// `weegli_blastfuse_attack_start` override : base
    /// start only (the ranged-kit comment stays a comment); its presence
    /// replaces the drive chase sync.
    pub(super) fn weegli_blastfuse_attack_start(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        self.attack_start(guid, victim);
    }

    /// `weegli_blastfuse_destroy_door`.
    fn weegli_blastfuse_destroy_door(&mut self, guid: ObjectGuid) {
        if !self.unit_is_alive(guid) {
            return;
        }
        // `set_faction_template_id(FACTION_FRIENDLY)` (literal 35).
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
        self.set_walk(guid, false);
        self.creature_move_point(
            guid,
            0,
            Position::new(1858.57, 1146.35, 14.745, 0.0),
            0,
            0.0,
            0.0,
        );
        // `SetCombatStartPosition`.
        self.creature_set_combat_start(guid);
        self.do_script_text(WEEGLI_SAY_OK_I_GO, guid, None, -1);
        if let Some(s) = self.weegli_blastfuse_state_mut(guid) {
            s.destroying_door = true;
        }
    }

    /// `weegli_blastfuse_on_script_event`: gossip starter (event/data are
    /// ignored by the transcription, same as the oracle arm).
    pub(crate) fn weegli_blastfuse_on_script_event(
        &mut self,
        guid: ObjectGuid,
        _event: u32,
        _data: u32,
    ) {
        self.weegli_blastfuse_destroy_door(guid);
    }

    /// `weegli_blastfuse_run_after_explosion_1`.
    fn weegli_blastfuse_run_after_explosion_1(&mut self, guid: ObjectGuid) {
        if !self.unit_is_alive(guid) {
            return;
        }
        self.creature_move_point(
            guid,
            1,
            Position::new(1863.77, 1176.99, 9.993, 0.0),
            0,
            0.0,
            0.0,
        );
        // `SetCombatStartPosition`.
        self.creature_set_combat_start(guid);
        if let Some(s) = self.weegli_blastfuse_state_mut(guid) {
            s.run_away = true;
        }
    }

    /// `weegli_blastfuse_run_after_explosion_2`.
    fn weegli_blastfuse_run_after_explosion_2(&mut self, guid: ObjectGuid) {
        if !self.unit_is_alive(guid) {
            return;
        }
        self.creature_move_point(
            guid,
            2,
            Position::new(1827.1, 1184.0, 8.993, 0.0),
            0,
            0.0,
            0.0,
        );
        // `SetCombatStartPosition`.
        self.creature_set_combat_start(guid);
        if let Some(s) = self.weegli_blastfuse_state_mut(guid) {
            s.disappear = true;
        }
    }

    /// `weegli_blastfuse_update`.
    pub(super) fn weegli_blastfuse_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // Full-heal pass once the pyramid falls (OOC first).
        let regen = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::WeegliBlastfuse(s)) if s.regen),
        );
        let flipped = !regen
            && self.zf_get_data(ZF_EVENT_PYRAMID) == Some(ZF_PYRAMID_KILLED_ALL_TROLLS)
            && self.weegli_blastfuse_state_mut(guid).is_some();
        if flipped && let Some(s) = self.weegli_blastfuse_state_mut(guid) {
            s.regen = true;
        }
        if flipped {
            for entry in [ZF_ENTRY_ORO, ZF_ENTRY_MURTA, ZF_ENTRY_BLY, ZF_ENTRY_RAVEN] {
                if let Some(ally) = self.zf_get_data64(entry)
                    && self.unit_is_alive(ally)
                {
                    let max = self.unit_value_u32(ally, offsets::UNIT_FIELD_MAXHEALTH);
                    let _ = self.object_set_field(ally, u32::from(offsets::UNIT_FIELD_HEALTH), max);
                }
            }
            if self.unit_is_alive(guid) {
                let max = self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH);
                let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), max);
            }
        }
        // `SetHealthPercent(100.0f)` on Oro, Murta, Bly, Raven and
        // self (`zulfarrak.cpp:291-306`, S19e): full-heal field write
        // per alive target (twins/cthun precedent).
        let Some(victim) = self.script_combat_drive(guid, true) else {
            return;
        };
        // While the pyramid stands, drag the crew onto our victim
        // (`unit_victim` none-ness stands in for the no-target screen).
        if self.zf_get_data(ZF_EVENT_PYRAMID) != Some(ZF_PYRAMID_KILLED_ALL_TROLLS) {
            for entry in [ZF_ENTRY_ORO, ZF_ENTRY_MURTA, ZF_ENTRY_BLY] {
                if let Some(ally) = self.zf_get_data64(entry)
                    && self.unit_victim(ally).is_none()
                {
                    self.attack_start(ally, victim);
                }
            }
        }
        // Bomb (`<` semantics kept).
        let bomb_due = {
            let Some(s) = self.weegli_blastfuse_state_mut(guid) else {
                return;
            };
            if s.bomb_timer_ms < diff_ms {
                true
            } else {
                s.bomb_timer_ms -= diff_ms;
                false
            }
        };
        if bomb_due {
            self.do_cast_spell_if_can(guid, WEEGLI_SPELL_BOMB, CastTarget::Unit(victim));
            if let Some(s) = self.weegli_blastfuse_state_mut(guid) {
                s.bomb_timer_ms = 10_000;
            }
        }
        // S19e (iii): Shoot-vs-melee: no `IsAttackReady` helper, so
        // range (`can_reach_melee`) decides here instead of the
        // swing-timer gate.
        if self.can_reach_melee(guid, victim) {
            self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, SHEATH_MELEE);
        } else {
            self.do_cast_spell_if_can(guid, WEEGLI_SPELL_SHOOT, CastTarget::Unit(victim));
            self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, WEEGLI_SHEATH_RANGED);
        }
    }

    /// `weegli_blastfuse_movement_inform`.
    #[allow(clippy::too_many_lines)] // long movement-inform body
    pub(super) fn weegli_blastfuse_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        // `PYRAMID_CAGES_OPEN` reuses the GO-lane `CAGE_` const: the ZF
        // instance lane omits it (go_troll_cage sets it).
        let phase = self.zf_get_data(ZF_EVENT_PYRAMID);
        if phase == Some(CAGE_PYRAMID_CAGES_OPEN) {
            // Inner `id == 1` gate only : no fallthrough to the
            // `else` arm when the phase matches but the point does not.
            if point_id == 1 {
                self.zf_set_data(ZF_EVENT_PYRAMID, ZF_PYRAMID_ARRIVED_AT_STAIR);
                self.do_script_text(WEEGLI_SAY_OHNO, guid, None, -1);
                // `SetCombatStartPosition`.
                self.creature_set_combat_start(guid);
                self.set_walk(guid, false);
                self.creature_move_point(
                    guid,
                    2,
                    Position::new(1883.27, 1268.72, 41.73, 0.0),
                    0,
                    0.0,
                    0.0,
                );
            }
        } else if phase == Some(ZF_PYRAMID_WAVE_1) && point_id == 2 {
            self.creature_move_point(
                guid,
                3,
                Position::new(1888.55, 1272.19, 41.67, 0.0),
                0,
                0.0,
                0.0,
            );
            // `SetCombatStartPosition` + `SetHomePosition`: home follows the arrival point.
            self.creature_set_combat_start(guid);
            self.creature_set_home_position(guid, Position::new(1888.55, 1272.19, 41.67, 0.0));
            self.set_walk(guid, true);
        } else {
            let destroying = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::WeegliBlastfuse(s)) if s.destroying_door)
            });
            if destroying {
                // `SummonGameObject(144065, 1856.314209, 1144.990479,
                // 15.486275, 5.6635, ..., -1, false)` charge :
                // permanent summon, tracked as `explosive_guid`.
                if let Some(charge) = self.summon_gameobject(
                    guid,
                    WEEGLI_GO_EXPLOSIVE_CHARGE,
                    Position::new(1856.314, 1144.99, 15.486, 5.663_5),
                    [0.0; 4],
                    u32::MAX,
                    false,
                ) {
                    if let Some(s) = self.weegli_blastfuse_state_mut(guid) {
                        s.explosive_guid = charge;
                    }
                }
                if let Some(s) = self.weegli_blastfuse_state_mut(guid) {
                    s.destroying_door = false;
                }
                self.weegli_blastfuse_run_after_explosion_1(guid);
            }
            let run_away = self.ai.get(&guid).is_some_and(
                |ai| matches!(&ai.script, Some(CreatureScriptAi::WeegliBlastfuse(s)) if s.run_away),
            );
            if run_away && point_id == 1 {
                // Barrel `SetSpellId(13259)` + `UseDoorOrButton`
                // (`zulfarrak.cpp:384-385`, S19e): arm the charge
                // through `go_set_spell_id` and fire it through the
                // GO-use seam; the end door rides `use_door`
                // (`DoUseDoorOrButton`, `:388`).
                let boom = self.ai.get(&guid).and_then(|ai| match &ai.script {
                    Some(CreatureScriptAi::WeegliBlastfuse(s)) => Some(s.explosive_guid),
                    _ => None,
                });
                if let Some(boom) = boom.filter(|g| !g.is_empty()) {
                    self.go_set_spell_id(boom, 13259);
                    self.go_use_direct(guid, boom);
                }
                let end_door = self.zf_get_data64(ZF_GO_END_DOOR);
                if let Some(door) = end_door.filter(|g| !g.is_empty()) {
                    self.use_door(door);
                }
                self.zf_set_data(ZF_EVENT_END_DOOR, DONE);
                if let Some(chief) = self.zf_get_data64(ZF_ENTRY_UKORZ) {
                    self.do_script_text(WEEGLI_SAY_CHIEF_DOOR, chief, None, -1);
                }
                self.weegli_blastfuse_run_after_explosion_2(guid);
                if let Some(s) = self.weegli_blastfuse_state_mut(guid) {
                    s.run_away = false;
                }
            }
            let disappear = self.ai.get(&guid).is_some_and(|ai| {
                matches!(&ai.script, Some(CreatureScriptAi::WeegliBlastfuse(s)) if s.disappear)
            });
            if disappear && point_id == 2 {
                self.despawn_creature_now(guid, 0);
            }
        }
    }

    /// `ward_zumrah_reset`.
    pub(super) fn ward_zumrah_reset(&mut self, guid: ObjectGuid) {
        // `SetDefaultMovementType(IDLE_MOTION_TYPE)`.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.default_movement_type = crate::motion::IDLE_MOTION_TYPE;
        }
        if let Some(s) = self.ward_zumrah_state_mut(guid) {
            s.skeleton_timer_ms = 5000;
        }
    }

    /// `ward_zumrah_update`: no target check in the
    ///, so no drive here.
    pub(super) fn ward_zumrah_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // `SetDefaultMovementType(IDLE_MOTION_TYPE)` per tick.
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.default_movement_type = crate::motion::IDLE_MOTION_TYPE;
        }
        let due = {
            let Some(s) = self.ward_zumrah_state_mut(guid) else {
                return;
            };
            if s.skeleton_timer_ms < diff_ms {
                true
            } else {
                s.skeleton_timer_ms -= diff_ms;
                false
            }
        };
        // Triggered cast ; the integrator threads the flag.
        if due
            && self.do_cast_spell_if_can(guid, ZUMRAH_WARD_SPELL_SKELETON, CastTarget::SelfCast)
            && let Some(s) = self.ward_zumrah_state_mut(guid)
        {
            s.skeleton_timer_ms = 5000;
        }
    }

    /// `evolving_ectoplasm_reset`.
    pub(super) fn evolving_ectoplasm_reset(&mut self, guid: ObjectGuid) {
        self.remove_all_auras(guid);
        if let Some(s) = self.evolving_ectoplasm_state_mut(guid) {
            s.immune_timer_ms = 0;
            s.is_immune = false;
        }
    }

    /// `evolving_ectoplasm_spell_hit`: the schools the
    /// hitting spell; the school comes from the spell store (existing
    /// `SpellStore::get` API, no new helper).
    pub(super) fn evolving_ectoplasm_spell_hit(
        &mut self,
        guid: ObjectGuid,
        _caster: ObjectGuid,
        spell_id: u32,
    ) {
        let immune = self.ai.get(&guid).is_some_and(
            |ai| matches!(&ai.script, Some(CreatureScriptAi::EvolvingEctoplasm(s)) if s.is_immune),
        );
        if immune {
            return;
        }
        let school = self.stores.spells.get(spell_id).map(|entry| entry.school);
        // `CF_TRIGGERED | CF_AURA_NOT_PRESENT` : threaded by
        // the integrator (naxx convention).
        let (transform, immune_spell) = match school {
            Some(s) if s == mangos_spells::defines::school::FROST => {
                (ECTO_SPELL_TRANSFORM_BLUE, ECTO_SPELL_IMMUNE_FROST)
            }
            Some(s) if s == mangos_spells::defines::school::FIRE => {
                (ECTO_SPELL_TRANSFORM_RED, ECTO_SPELL_IMMUNE_FIRE)
            }
            Some(s) if s == mangos_spells::defines::school::NATURE => {
                (ECTO_SPELL_TRANSFORM_GREEN, ECTO_SPELL_IMMUNE_NATURE)
            }
            Some(s) if s == mangos_spells::defines::school::SHADOW => {
                (ECTO_SPELL_TRANSFORM_BLACK, ECTO_SPELL_IMMUNE_SHADOW)
            }
            _ => return,
        };
        self.do_cast_spell_if_can(guid, transform, CastTarget::SelfCast);
        self.do_cast_spell_if_can(guid, immune_spell, CastTarget::SelfCast);
        if let Some(s) = self.evolving_ectoplasm_state_mut(guid) {
            s.immune_timer_ms = 10_000;
            s.is_immune = true;
        }
    }

    /// `evolving_ectoplasm_update` (`<` semantics kept).
    pub(super) fn evolving_ectoplasm_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let expired = {
            let Some(s) = self.evolving_ectoplasm_state_mut(guid) else {
                return;
            };
            if s.immune_timer_ms < diff_ms {
                true
            } else {
                s.immune_timer_ms -= diff_ms;
                false
            }
        };
        if expired {
            self.remove_auras_due_to_spell(guid, ECTO_SPELL_TRANSFORM_RED);
            self.remove_auras_due_to_spell(guid, ECTO_SPELL_TRANSFORM_BLUE);
            self.remove_auras_due_to_spell(guid, ECTO_SPELL_TRANSFORM_GREEN);
            self.remove_auras_due_to_spell(guid, ECTO_SPELL_TRANSFORM_BLACK);
            self.remove_auras_due_to_spell(guid, ECTO_SPELL_IMMUNE_SHADOW);
            self.remove_auras_due_to_spell(guid, ECTO_SPELL_IMMUNE_FROST);
            self.remove_auras_due_to_spell(guid, ECTO_SPELL_IMMUNE_FIRE);
            self.remove_auras_due_to_spell(guid, ECTO_SPELL_IMMUNE_NATURE);
            if let Some(s) = self.evolving_ectoplasm_state_mut(guid) {
                s.is_immune = false;
            }
        }
        let Some(_victim) = self.script_combat_drive(guid, true) else {
            return;
        };
    }

    fn celebras_spirit_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut CelebrasSpiritAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::CelebrasSpirit(s)) => Some(s),
            _ => None,
        }
    }

    /// `celebrasSpiritAI::Reset` (`:137-143`).
    pub(crate) fn celebras_spirit_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.celebras_spirit_state_mut(guid) {
            s.phase = 0;
            s.event_timer_ms = 0;
            s.aura_guid = ObjectGuid::EMPTY;
            s.book_read = false;
        }
    }

    /// `celebrasSpiritAI::JustStartedEscort` (`:210-215`).
    pub(crate) fn celebras_spirit_just_started_escort(&mut self, guid: ObjectGuid) {
        self.escort_set_paused(guid, true);
        if let Some(s) = self.celebras_spirit_state_mut(guid) {
            s.event_timer_ms = 5000;
            s.phase = 1;
        }
    }

    /// `celebrasSpiritAI::WaypointReached` (`:145-201`).
    pub(crate) fn celebras_spirit_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        match point {
            0 => {
                self.set_orientation(guid, 5.342_044);
                if let Some(mut pos) = self.unit_position(guid) {
                    pos.o = 5.342_044;
                    self.creature_set_home_position(guid, pos);
                }
            }
            1 => {
                self.do_script_text(CELEB_SAY_WP_1, guid, None, -1);
                self.escort_set_run(guid, false);
            }
            3 => {
                let player = self.escort_player(guid);
                self.do_script_text(CELEB_SAY_WP_3, guid, player, -1);
                if let Some(s) = self.celebras_spirit_state_mut(guid) {
                    s.event_timer_ms = 4000;
                }
            }
            4 => {
                self.set_orientation(guid, 3.009_412);
                self.escort_set_paused(guid, true);
            }
            5 => {
                if let Some(aura) = self.nearest_gameobject_with_entry(guid, CELEB_GO_AURA, 250.0) {
                    self.set_gameobject_respawn_time(aura, 6 * CELEB_MINUTE_SECS);
                }
                self.do_script_text(CELEB_SAY_WP_5, guid, None, -1);
                if let Some(aura) = self.summon_gameobject(
                    guid,
                    CELEB_GO_AURA,
                    Position::new(652.463, 74.085_1, -85.335_3, 3.054_616),
                    [0.0; 4],
                    u32::MAX,
                    false,
                ) {
                    if let Some(s) = self.celebras_spirit_state_mut(guid) {
                        s.aura_guid = aura;
                    }
                }
            }
            6 => {
                self.do_script_text(CELEB_SAY_WP_6, guid, None, -1);
                let scepters = self.gameobjects_with_entry_in_radius(guid, CELEB_GO_CREATOR, 40.0);
                for go in scepters {
                    let _ = self.object_set_field(
                        go,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        mangos_entities::gameobject::GO_STATE_ACTIVE,
                    );
                }
            }
            9 => {
                let aura = self
                    .celebras_spirit_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.aura_guid);
                if !aura.is_empty() {
                    // `pAura->Delete()` (dynamic summon; no DB cycle).
                    self.despawn_gameobject_now(aura);
                    if let Some(s) = self.celebras_spirit_state_mut(guid) {
                        s.aura_guid = ObjectGuid::EMPTY;
                    }
                }
            }
            13 => {
                self.escort_stop(guid);
                if let Some(s) = self.celebras_spirit_state_mut(guid) {
                    s.event_timer_ms = 3000;
                }
            }
            _ => {}
        }
    }

    /// `celebrasSpiritAI::BookRead` (`:217-222`, via `go_book_celebras`).
    pub(crate) fn celebras_spirit_book_read(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.celebras_spirit_state_mut(guid) {
            s.book_read = true;
            if s.event_timer_ms > 1000 {
                s.event_timer_ms = 1000;
            }
        }
    }

    /// `celebrasSpiritAI::UpdateEscortAI` (`:224-289`): the book-read
    /// pause machine. `SPELL_CHANNEL` stays uncast (commented `:246`);
    /// melee rides the generic AI.
    pub(crate) fn celebras_spirit_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.current_victim(guid).is_some() {
            return;
        }
        let timer = self
            .celebras_spirit_state_mut(guid)
            .map_or(0, |s| s.event_timer_ms);
        if timer == 0 {
            return;
        }
        if timer > diff_ms {
            if let Some(s) = self.celebras_spirit_state_mut(guid) {
                s.event_timer_ms -= diff_ms;
            }
            return;
        }
        if let Some(s) = self.celebras_spirit_state_mut(guid) {
            s.event_timer_ms = 0;
        }
        let phase = self.celebras_spirit_state_mut(guid).map_or(0, |s| s.phase);
        match phase {
            // Oracle phases 1/6 share the unpause body; merged.
            1 | 6 => {
                self.escort_set_paused(guid, false);
            }
            2 => {
                self.do_script_text(CELEB_SAY_PRE_READ, guid, None, -1);
                if let Some(s) = self.celebras_spirit_state_mut(guid) {
                    s.event_timer_ms = 1000;
                }
            }
            3 => {
                self.summon_gameobject(
                    guid,
                    CELEB_GO_TOME,
                    Position::new(652.431, 74.708_7, -85.335_5, 6.161_01),
                    [0.0, 0.0, -0.061_048_5, 0.998_135],
                    u32::MAX,
                    false,
                );
                if let Some(s) = self.celebras_spirit_state_mut(guid) {
                    s.event_timer_ms = 1000;
                }
            }
            4 => {
                // `CastSpell(SPELL_CHANNEL)` commented out; the emote
                // text still fires.
                self.do_script_text(CELEB_EMOTE_CHANNEL, guid, None, -1);
                self.escort_set_paused(guid, true);
                let wait = self
                    .celebras_spirit_state_mut(guid)
                    .is_some_and(|s| s.book_read);
                if let Some(s) = self.celebras_spirit_state_mut(guid) {
                    s.event_timer_ms = if wait { 1000 } else { 30_000 };
                }
            }
            5 => {
                let read = self
                    .celebras_spirit_state_mut(guid)
                    .is_some_and(|s| s.book_read);
                if !read {
                    self.escort_reset_escort(guid);
                    return;
                }
                self.do_script_text(CELEB_SAY_POST_READ, guid, None, -1);
                if let Some(s) = self.celebras_spirit_state_mut(guid) {
                    s.event_timer_ms = 1000;
                }
            }
            7 => {
                self.object_add_flag(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    CELEB_NPC_FLAGS_END,
                );
                if let Some(player) = self.escort_player(guid) {
                    self.area_explored_or_event_happens(player, CELEB_QUEST_SCEPTER);
                    // `PrepareGossipMenu + SendPreparedGossip`: no
                    // forced-menu helper; the flags above let the
                    // player open the menu (recorded deviation).
                }
            }
            _ => {}
        }
        if let Some(s) = self.celebras_spirit_state_mut(guid) {
            s.phase = s.phase.saturating_add(1);
        }
    }

    fn belnistrasz_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut BelnistraszAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::Belnistrasz(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_belnistraszAI::Reset` (`:87-92`).
    pub(crate) fn belnistrasz_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.belnistrasz_state_mut(guid) {
            s.fireball_timer_ms = 1000;
            s.frost_nova_timer_ms = 6000;
        }
    }

    /// `npc_belnistraszAI::JustDied` (`:99-105`): ritual vars reset;
    /// the framework fails/removes the escort (matches the
    /// `npc_escortAI::JustDied` base call).
    pub(crate) fn belnistrasz_just_died(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.belnistrasz_state_mut(guid) {
            s.ritual_phase = 0;
            s.ritual_timer_ms = 1000;
            s.aggro_said = false;
        }
    }

    /// `npc_belnistraszAI::AttackedBy` (`:107-115`).
    pub(crate) fn belnistrasz_attacked_by(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_PAUSED) {
            return;
        }
        let fire = match self.belnistrasz_state_mut(guid) {
            Some(s) => {
                if s.aggro_said {
                    false
                } else {
                    s.aggro_said = true;
                    true
                }
            }
            None => return,
        };
        if fire {
            let text = if self.rng.urand(0, 1) == 0 {
                BELN_SAY_AGGRO_1
            } else {
                BELN_SAY_AGGRO_2
            };
            self.do_script_text(text, guid, Some(who), -1);
        }
    }

    /// `npc_belnistraszAI::AttackStart` (`:117-123`): suppressed while
    /// the ritual runs paused.
    pub(crate) fn belnistrasz_attack_start(&mut self, guid: ObjectGuid) -> bool {
        self.escort_has_state(guid, crate::escort::STATE_ESCORT_PAUSED)
            && self
                .belnistrasz_state_mut(guid)
                .is_some_and(|s| s.ritual_phase > 0)
    }

    /// `SpawnerSummon` (`:125-155`).
    fn belnistrasz_spawner_summon(&mut self, guid: ObjectGuid, spawner: ObjectGuid) {
        let phase = self
            .belnistrasz_state_mut(guid)
            .map_or(0, |s| s.ritual_phase);
        let Some(spos) = self.unit_position(spawner) else {
            return;
        };
        if phase > 7 {
            self.summon_creature(
                BELN_NPC_PLAGUEMAW,
                Position::new(spos.x, spos.y, spos.z, spos.o),
                spawner,
                BELN_TEMPSUMMON_TIMED_OR_DEAD,
                60_000,
            );
            return;
        }
        for i in 0..4 {
            let entry = match i {
                0 | 1 => BELN_NPC_BOAR,
                2 => BELN_NPC_QUILGUARD,
                _ => BELN_NPC_GEOMANCER,
            };
            // `GetClosePoint(..., 2.0, angle)` around the spawner.
            let angle = self.rng.frand(0.0, 2.0 * core::f32::consts::PI);
            self.summon_creature(
                entry,
                Position::new(
                    spos.x + 2.0 * angle.cos(),
                    spos.y + 2.0 * angle.sin(),
                    spos.z,
                    0.0,
                ),
                spawner,
                BELN_TEMPSUMMON_TIMED_OR_DEAD,
                60_000,
            );
        }
    }

    /// `npc_belnistraszAI::JustSummoned` (`:157`).
    pub(crate) fn belnistrasz_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        self.belnistrasz_spawner_summon(summoner, created);
    }

    /// `DoSummonRandom` (`:159-163`).
    fn belnistrasz_summon_random(&mut self, guid: ObjectGuid) {
        // `TEMPSUMMON_TIMED_COMBAT_OR_DEAD_DESPAWN` (= 9).
        const TIMED_COMBAT_OR_DEAD: u32 = 9;
        let pick = self.rng.urand(0, 2) as usize;
        let c = BELN_SPAWNER_COORDS[pick.min(2)];
        self.summon_creature(
            BELN_NPC_SPAWNER,
            Position::new(c[0], c[1], c[2], c[3]),
            guid,
            TIMED_COMBAT_OR_DEAD,
            10_000,
        );
    }

    /// `npc_belnistraszAI::WaypointReached` (`:165-172`).
    pub(crate) fn belnistrasz_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        if point == 24 {
            self.do_script_text(BELN_SAY_START_RIT, guid, None, -1);
            self.escort_set_paused(guid, true);
        }
    }

    /// `npc_belnistraszAI::UpdateEscortAI` (`:174-270`): the ritual
    /// phase machine while paused, else fireball/frost-nova combat
    /// (melee rides the generic AI).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(crate) fn belnistrasz_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        if self.escort_has_state(guid, crate::escort::STATE_ESCORT_PAUSED) {
            let timer = self
                .belnistrasz_state_mut(guid)
                .map_or(0, |s| s.ritual_timer_ms);
            if timer > diff_ms {
                if let Some(s) = self.belnistrasz_state_mut(guid) {
                    s.ritual_timer_ms -= diff_ms;
                }
                return;
            }
            let phase = self
                .belnistrasz_state_mut(guid)
                .map_or(0, |s| s.ritual_phase);
            match phase {
                0 => {
                    if let Some(ai) = self.ai.get_mut(&guid) {
                        ai.combat_movement = false;
                    }
                    self.do_cast_spell_if_can(guid, BELN_SPELL_IDOL_SHUTDOWN, CastTarget::SelfCast);
                    if let Some(s) = self.belnistrasz_state_mut(guid) {
                        s.ritual_timer_ms = 1000;
                    }
                }
                1 => {
                    self.belnistrasz_summon_random(guid);
                    if let Some(s) = self.belnistrasz_state_mut(guid) {
                        s.ritual_timer_ms = 39_000;
                    }
                }
                // Oracle phases 2/6/8 share the summon body; merged.
                2 | 6 | 8 => {
                    self.belnistrasz_summon_random(guid);
                    if let Some(s) = self.belnistrasz_state_mut(guid) {
                        s.ritual_timer_ms = 20_000;
                    }
                }
                3 => {
                    self.do_script_text(BELN_SAY_3_MIN, guid, Some(guid), -1);
                    if let Some(s) = self.belnistrasz_state_mut(guid) {
                        s.ritual_timer_ms = 20_000;
                    }
                }
                4 => {
                    self.belnistrasz_summon_random(guid);
                    if let Some(s) = self.belnistrasz_state_mut(guid) {
                        s.ritual_timer_ms = 40_000;
                    }
                }
                5 => {
                    self.belnistrasz_summon_random(guid);
                    self.do_script_text(BELN_SAY_2_MIN, guid, Some(guid), -1);
                    if let Some(s) = self.belnistrasz_state_mut(guid) {
                        s.ritual_timer_ms = 40_000;
                    }
                }
                7 => {
                    self.do_script_text(BELN_SAY_1_MIN, guid, Some(guid), -1);
                    if let Some(s) = self.belnistrasz_state_mut(guid) {
                        s.ritual_timer_ms = 40_000;
                    }
                }
                9 => {
                    self.do_script_text(BELN_SAY_FINISH, guid, Some(guid), -1);
                    if let Some(s) = self.belnistrasz_state_mut(guid) {
                        s.ritual_timer_ms = 3000;
                    }
                }
                10 => {
                    if let Some(player) = self.escort_player(guid) {
                        let pos = self.unit_position(guid).unwrap_or_default();
                        self.group_event_happens(player, BELN_QUEST_EXTINGUISHING, pos);
                    }
                    self.remove_auras_due_to_spell(guid, BELN_SPELL_IDOL_SHUTDOWN);
                    self.summon_gameobject(
                        guid,
                        BELN_GO_BRAZIER,
                        Position::new(
                            BELN_BRAZIER_POS[0],
                            BELN_BRAZIER_POS[1],
                            BELN_BRAZIER_POS[2],
                            BELN_BRAZIER_POS[3],
                        ),
                        [0.0, 0.0, 0.923_879_6, 0.382_683_2],
                        3600,
                        false,
                    );
                    if let Some(fire) =
                        self.nearest_gameobject_with_entry(guid, BELN_GO_OVEN_FIRE, 50.0)
                    {
                        self.go_set_just_deactivated(fire);
                    }
                    if let Some(fire) =
                        self.nearest_gameobject_with_entry(guid, BELN_GO_MOUTH_FIRE, 50.0)
                    {
                        self.go_set_just_deactivated(fire);
                    }
                    self.instance_set_data(RFD_EXTINGUISH_FIRES, 0);
                    self.escort_set_paused(guid, false);
                }
                _ => {}
            }
            if let Some(s) = self.belnistrasz_state_mut(guid) {
                s.ritual_phase = s.ritual_phase.saturating_add(1);
            }
            return;
        }
        let Some(victim) = self.current_victim(guid) else {
            return;
        };
        let fireball_roll = self.rng.urand(2000, 3000);
        let fireball_due = match self.belnistrasz_state_mut(guid) {
            Some(s) => {
                if s.fireball_timer_ms < diff_ms {
                    s.fireball_timer_ms = fireball_roll;
                    true
                } else {
                    s.fireball_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if fireball_due {
            self.do_cast_spell_if_can(guid, BELN_SPELL_FIREBALL, CastTarget::Unit(victim));
        }
        let nova_roll = self.rng.urand(10_000, 15_000);
        let nova_due = match self.belnistrasz_state_mut(guid) {
            Some(s) => {
                if s.frost_nova_timer_ms < diff_ms {
                    s.frost_nova_timer_ms = nova_roll;
                    true
                } else {
                    s.frost_nova_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if nova_due {
            self.do_cast_spell_if_can(guid, BELN_SPELL_FROST_NOVA, CastTarget::Unit(victim));
        }
    }

    fn disciple_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DiscipleOfNaralexAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::DiscipleOfNaralex(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_disciple_of_naralexAI::Reset` (`:96-110` in spirit; timers
    /// and gates; the player guid and summon list survive).
    pub(crate) fn disciple_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.disciple_state_mut(guid) {
            s.event_timer_ms = 0;
            s.sleep_timer_ms = 5000;
            s.potion_timer_ms = 5000;
            s.cleansing_timer_ms = 0;
            s.point = 0;
            s.subevent_phase = 0;
            s.yelled = false;
            s.is_aggro = false;
        }
    }

    /// `OnScriptEventHappened` (`:587-601`): `TYPE_DISCIPLE == SPECIAL`
    /// starts the escort with a null player guid (no range check) and
    /// faction 250.
    pub(crate) fn disciple_on_script_event(&mut self, guid: ObjectGuid, player: ObjectGuid) {
        if self.instance_get_data(DISC_TYPE_DISCIPLE) != Some(DISC_SPECIAL) {
            return;
        }
        if !player.is_empty() {
            self.escort_start(guid, false, None, 0, false, false);
            if let Some(s) = self.disciple_state_mut(guid) {
                s.player_guid = player;
            }
            self.set_faction_template_id(guid, DISC_FACTION_ACTIVE);
        }
    }

    /// `EnterEvadeMode` (`:112-125`): threat/combat stop, return home
    /// when aggroed, cast/fight waypoints stay paused, else resume.
    pub(crate) fn disciple_enter_evade(&mut self, guid: ObjectGuid) -> bool {
        self.delete_threat_list(guid);
        self.combat_stop(guid, true);
        let is_aggro = self.disciple_state_mut(guid).is_some_and(|s| s.is_aggro);
        if is_aggro {
            self.creature_move_home(guid);
            if let Some(s) = self.disciple_state_mut(guid) {
                s.is_aggro = false;
                s.yelled = false;
            }
        }
        let gated = self
            .disciple_state_mut(guid)
            .is_some_and(|s| s.on_cast_waypoint() || s.on_fight_waypoint());
        if gated {
            return true;
        }
        self.escort_set_paused(guid, false);
        true
    }

    /// `Aggro` (`:127-134`).
    pub(crate) fn disciple_aggro(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.disciple_state_mut(guid) {
            s.is_aggro = true;
            if s.on_cast_waypoint() || s.on_fight_waypoint() {
                return;
            }
        }
        self.escort_set_paused(guid, true);
    }

    /// `WaypointReached` (`:147-201`).
    pub(crate) fn disciple_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        // `EMOTE_ONESHOT_TALK` = 53 (`SharedDefines.h`).
        const EMOTE_ONESHOT_TALK: u32 = 53;
        match point {
            0 => {
                self.do_script_text(DISC_SAY_CAST_MARK, guid, None, -1);
                self.handle_emote_command(guid, EMOTE_ONESHOT_TALK);
                self.escort_set_paused(guid, true);
                if let Some(s) = self.disciple_state_mut(guid) {
                    s.event_timer_ms = 5000;
                    s.point = 0;
                }
            }
            7 => {
                self.do_script_text(DISC_SAY_1ST_WP, guid, None, -1);
                self.handle_emote_command(guid, EMOTE_ONESHOT_TALK);
                if let Some(s) = self.disciple_state_mut(guid) {
                    s.event_timer_ms = 6000;
                    s.point = 7;
                    s.subevent_phase = 0;
                }
                self.escort_set_paused(guid, true);
            }
            15 => {
                if let Some(s) = self.disciple_state_mut(guid) {
                    s.subevent_phase = 0;
                    s.event_timer_ms = 2000;
                    s.point = 15;
                }
                self.escort_set_paused(guid, true);
            }
            26 => {
                if let Some(s) = self.disciple_state_mut(guid) {
                    s.event_timer_ms = 2000;
                    s.point = 26;
                }
                self.escort_set_paused(guid, true);
                self.set_orientation(guid, 6.24);
                self.do_script_text(DISC_SAY_BEFORE_CHAMBER, guid, None, -1);
                // `EMOTE_ONESHOT_POINT` = 25.
                self.handle_emote_command(guid, 25);
            }
            30 => {
                if let Some(naralex) = self.instance_get_data64(DISC_DATA_NARALEX) {
                    self.set_facing_to_object(guid, naralex);
                }
                self.instance_set_data(DISC_TYPE_DISCIPLE, IN_PROGRESS);
                if let Some(s) = self.disciple_state_mut(guid) {
                    s.event_timer_ms = 1000;
                    s.subevent_phase = 0;
                    s.point = 30;
                }
                self.escort_set_paused(guid, true);
            }
            _ => {
                if let Some(s) = self.disciple_state_mut(guid) {
                    s.point = point;
                }
            }
        }
    }

    /// `MovementInform` fly chain (`:202-244`): points 34-38 move the
    /// disciple and Naralex together; 38 despawns both (12h respawn +
    /// invisibility narrow to plain despawn).
    pub(crate) fn disciple_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        let Some(naralex) = self.instance_get_data64(DISC_DATA_NARALEX) else {
            return;
        };
        let legs: [(u32, [f32; 3], [f32; 3]); 5] = [
            (34, [91.9, 233.6, -88.7], [91.9, 233.6, -85.2]),
            (35, [84.4, 218.1, -85.3], [84.4, 218.1, -80.8]),
            (36, [77.4, 208.2, -83.1], [77.4, 208.2, -77.6]),
            (37, [63.3, 205.4, -79.9], [63.3, 205.4, -74.4]),
            (38, [33.3, 201.4, -70.3], [33.3, 201.4, -65.8]),
        ];
        for (id, mine, theirs) in legs {
            if point_id + 1 != id {
                continue;
            }
            self.creature_move_point(
                guid,
                id,
                Position::new(mine[0], mine[1], mine[2], 0.0),
                MOVE_FLY_MODE,
                DISC_FLY_SPEED,
                3.5,
            );
            self.creature_move_point(
                naralex,
                id,
                Position::new(theirs[0], theirs[1], theirs[2], 0.0),
                MOVE_FLY_MODE,
                DISC_FLY_SPEED,
                3.5,
            );
        }
        if point_id == 38 {
            // `SetRespawnTime(12 * HOUR)` + `SetVisibility(VISIBILITY_OFF)`
            // have no helpers; the despawn is the modeled half.
            self.despawn_creature_now(guid, 0);
            self.despawn_creature_now(naralex, 0);
        }
    }

    /// `JustSummoned` (`:247-253`): idle + track.
    pub(crate) fn disciple_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        self.creature_move_idle(created);
        if let Some(s) = self.disciple_state_mut(summoner) {
            s.summoned.push(created);
        }
    }

    /// `JustDied` (`:256-266`): despawn live summons (no
    /// `npc_escortAI::JustDied` base call, so no quest fail; the
    /// quest-id-0 escort entry is already removed by the framework).
    pub(crate) fn disciple_just_died(&mut self, guid: ObjectGuid) {
        let summoned = self
            .disciple_state_mut(guid)
            .map_or(Vec::new(), |s| s.summoned.clone());
        for g in summoned {
            if self.creatures.get(&g).is_some_and(|c| c.unit.is_alive()) {
                self.despawn_creature_now(g, 0);
            }
            if let Some(s) = self.disciple_state_mut(guid) {
                s.summoned.retain(|x| *x != g);
            }
        }
    }

    /// `SummonedCreatureJustDied` (`:269-276`).
    pub(crate) fn disciple_summoned_creature_just_died(
        &mut self,
        summoner: ObjectGuid,
        victim: ObjectGuid,
    ) {
        if let Some(s) = self.disciple_state_mut(summoner) {
            s.summoned.retain(|g| *g != victim);
        }
    }

    /// `AttackedBy` (`:295-309`): no reaction while casting the
    /// cleansing spell; no aggro past point 30; yell once.
    pub(crate) fn disciple_attacked_by(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        if self.bot_casting_spell(guid) == Some(DISC_SPELL_CLEANSING) {
            return;
        }
        let point = self.disciple_state_mut(guid).map_or(0, |s| s.point);
        if point == 30 {
            return;
        }
        let fire = match self.disciple_state_mut(guid) {
            Some(s) => {
                if s.yelled {
                    false
                } else {
                    s.yelled = true;
                    true
                }
            }
            None => return,
        };
        if fire {
            self.do_script_text(DISC_SAY_ATTACKED, guid, Some(who), -1);
        }
    }

    /// `SummonAttacker` (`:278`) / `SendAttackerToMe` (`:280-293`).
    fn disciple_summon_attacker(&mut self, guid: ObjectGuid, entry: u32, x: f32, y: f32, z: f32) {
        self.summon_creature(
            entry,
            Position::new(x, y, z, 0.0),
            guid,
            DISC_TEMPSUMMON_DEAD_DESPAWN,
            0,
        );
    }

    /// ` npc` escort shepherding (`:320-334`): live summons with no
    /// victim close on the disciple (attack) or get sent to him.
    fn disciple_shepherd_summons(&mut self, guid: ObjectGuid) {
        // `ATTACK_DISTANCE` (8.0, `CreatureDefines`).
        const ATTACK_DISTANCE: f32 = 8.0;
        let summoned = self
            .disciple_state_mut(guid)
            .map_or(Vec::new(), |s| s.summoned.clone());
        let me = self.unit_position(guid);
        for g in summoned {
            let victim = self.current_victim(g);
            let alive = self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive());
            if victim.is_some() || !alive {
                continue;
            }
            let close = match (me, self.unit_position(g)) {
                (Some(m), Some(p)) => {
                    let dx = m.x - p.x;
                    let dy = m.y - p.y;
                    (dx * dx + dy * dy).sqrt() < ATTACK_DISTANCE
                }
                _ => false,
            };
            if close {
                self.attack_start(g, guid);
            } else {
                // `HasUnitMovementFlag(MASK_MOVING_OR_TURN)` has no
                // helper; send idle summons over (the moving ones
                // re-path harmlessly).
                if let Some(m) = me {
                    let run = if self.creature(g).map_or(0, |c| c.info.entry) == DISC_NPC_RAPTOR
                        || self.creature(g).map_or(0, |c| c.info.entry) == DISC_NPC_VIPER
                    {
                        MOVE_RUN_MODE
                    } else {
                        MOVE_WALK_MODE
                    };
                    self.creature_move_point(
                        g,
                        0,
                        Position::new(m.x, m.y, m.z, 0.0),
                        MOVE_PATHFINDING | run,
                        0.0,
                        0.0,
                    );
                }
            }
        }
    }

    /// `UpdateEscortAI` (`:311-585`): shepherding + event machine +
    /// potion + sleep (melee rides the generic AI; cast/fight waypoint
    /// gates suppress combat).
    pub(crate) fn disciple_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        // `EMOTE_ONESHOT_TALK` = 53, `EMOTE_ONESHOT_POINT` = 25.
        const EMOTE_ONESHOT_TALK: u32 = 53;
        const EMOTE_ONESHOT_POINT: u32 = 25;
        let Some(naralex) = self.instance_get_data64(DISC_DATA_NARALEX) else {
            return;
        };
        self.disciple_shepherd_summons(guid);
        let timer = self
            .disciple_state_mut(guid)
            .map_or(0, |s| s.event_timer_ms);
        if timer != 0 {
            if timer > diff_ms {
                if let Some(s) = self.disciple_state_mut(guid) {
                    s.event_timer_ms -= diff_ms;
                }
            } else {
                // `!IsWalking` gate has no helper; the escort walks
                // throughout (`Start` run=false), so re-assert walk.
                self.set_walk(guid, true);
                if let Some(s) = self.disciple_state_mut(guid) {
                    s.event_timer_ms = 0;
                }
                self.disciple_fire_event(guid, naralex, EMOTE_ONESHOT_TALK, EMOTE_ONESHOT_POINT);
            }
        }
        let potion_due = match self.disciple_state_mut(guid) {
            Some(s) => {
                if s.potion_timer_ms < diff_ms {
                    s.potion_timer_ms = 45_000;
                    true
                } else {
                    s.potion_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if potion_due && self.creature_health_percent(guid) < 0.8 {
            self.do_cast_spell_if_can(guid, DISC_SPELL_POTION, CastTarget::SelfCast);
        }
        let gated = self
            .disciple_state_mut(guid)
            .is_some_and(|s| s.on_cast_waypoint());
        if gated {
            return;
        }
        if self.current_victim(guid).is_none() {
            return;
        }
        let sleep_due = match self.disciple_state_mut(guid) {
            Some(s) => {
                if s.sleep_timer_ms < diff_ms {
                    s.sleep_timer_ms = 30_000;
                    true
                } else {
                    s.sleep_timer_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if sleep_due && let Some(target) = self.select_attacking_target(guid, 0, 1, 0) {
            self.do_cast_spell_if_can(guid, DISC_SPELL_SLEEP, CastTarget::Unit(target));
        }
    }

    /// Event-machine body for `disciple_escort_update` (oracle
    /// `switch (Point)` arms).
    #[allow(clippy::too_many_lines)]
    fn disciple_fire_event(
        &mut self,
        guid: ObjectGuid,
        naralex: ObjectGuid,
        emote_talk: u32,
        emote_point: u32,
    ) {
        // `STAND_SIT` (== 1) / `STAND_STAND` (== 0).
        const STAND_SIT: u8 = 1;
        const STAND_STAND: u8 = 0;
        let (point, sub) = self
            .disciple_state_mut(guid)
            .map_or((0, 0), |s| (s.point, s.subevent_phase));
        let set = |this: &mut Self, ms: u32, next: i8| {
            if let Some(s) = this.disciple_state_mut(guid) {
                s.event_timer_ms = ms;
                s.subevent_phase = next;
            }
        };
        match (point, sub) {
            (0, _) => {
                // `Map::IsDungeon` + 30yd alive-player MARK sweep.
                if self.creatures.contains_key(&guid) {
                    let me = self.unit_position(guid);
                    let targets: Vec<ObjectGuid> = self
                        .players
                        .iter()
                        .filter(|(_, p)| p.player.unit.is_alive())
                        .filter(|(_, p)| {
                            me.is_some_and(|m| {
                                self.unit_position(p.player.unit.guid()).is_some_and(|q| {
                                    let dx = m.x - q.x;
                                    let dy = m.y - q.y;
                                    let dz = m.z - q.z;
                                    (dx * dx + dy * dy + dz * dz).sqrt() < 30.0
                                })
                            })
                        })
                        .map(|(g, _)| *g)
                        .collect();
                    for t in targets {
                        self.do_cast_spell_if_can(guid, DISC_SPELL_MARK, CastTarget::Unit(t));
                    }
                }
                self.escort_set_paused(guid, false);
            }
            (7, 0) => {
                self.set_orientation(guid, 5.86);
                self.disciple_summon_attacker(guid, DISC_NPC_RAPTOR, -67.851_2, 214.383_1, -93.499);
                self.disciple_summon_attacker(
                    guid,
                    DISC_NPC_RAPTOR,
                    -69.769_71,
                    211.342_8,
                    -93.450_74,
                );
                set(self, 2000, 1);
            }
            (7, 1) => {
                let empty = self
                    .disciple_state_mut(guid)
                    .is_some_and(|s| s.summoned.is_empty());
                if empty {
                    self.do_script_text(DISC_SAY_AFTER_1ST_TRASH, guid, None, -1);
                    self.handle_emote_command(guid, emote_point);
                    set(self, 5000, 2);
                } else {
                    set(self, 1000, 1);
                }
            }
            // Oracle sub-steps (7,2)/(15,5)/(26,*) share the
            // unpause body; merged.
            (7, 2) | (15, 5) | (26, _) => {
                self.escort_set_paused(guid, false);
            }
            (15, 0) => {
                self.do_script_text(DISC_SAY_BEFORE_CIRCLE, guid, None, -1);
                self.handle_emote_command(guid, emote_talk);
                set(self, 2000, 1);
            }
            (15, 1) => {
                self.do_cast_spell_if_can(guid, DISC_SPELL_CLEANSING, CastTarget::SelfCast);
                if let Some(u) = self.unit_base_mut(guid) {
                    u.add_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
                }
                set(self, 15_000, 2);
            }
            (15, 2) => {
                for p in DISC_SUMMON_POS.iter().take(3) {
                    self.disciple_summon_attacker(guid, DISC_NPC_VIPER, p[0], p[1], p[2]);
                }
                set(self, 1000, 3);
            }
            (15, 3) => {
                if self.bot_casting_spell(guid).is_none() {
                    if let Some(u) = self.unit_base_mut(guid) {
                        u.clear_unit_state(mangos_entities::unit::UNIT_STATE_ROOT);
                    }
                    set(self, 1000, 4);
                } else {
                    set(self, 1000, 3);
                }
            }
            (15, 4) => {
                let starter = self
                    .disciple_state_mut(guid)
                    .map_or(ObjectGuid::EMPTY, |s| s.player_guid);
                let starter_in_combat = self.current_victim(starter).is_some();
                if self.current_victim(guid).is_none() && !starter_in_combat {
                    self.do_script_text(DISC_SAY_AFTER_CIRCLE, guid, None, -1);
                    self.handle_emote_command(guid, emote_talk);
                    set(self, 2000, 5);
                } else {
                    set(self, 2000, 4);
                }
            }
            (30, 0) => {
                self.set_facing_to_object(guid, naralex);
                self.do_script_text(DISC_SAY_BEFORE_RITUAL, guid, None, -1);
                self.handle_emote_command(guid, emote_talk);
                set(self, 2000, 1);
            }
            (30, 1) => {
                self.do_cast_spell_if_can(guid, DISC_SPELL_AWAKENING, CastTarget::SelfCast);
                self.do_script_text(DISC_EMOTE_1, guid, None, -1);
                self.handle_emote_command(guid, emote_talk);
                set(self, 4000, 2);
            }
            (30, 2) => {
                self.do_script_text(DISC_EMOTE_NARALEX_1, naralex, None, -1);
                self.handle_emote_command(naralex, emote_talk);
                set(self, 5000, 3);
            }
            (30, 3) => {
                for p in DISC_SUMMON_POS.iter().skip(7).take(3) {
                    self.disciple_summon_attacker(guid, DISC_NPC_MOCCASIN, p[0], p[1], p[2]);
                }
                set(self, 40_000, 4);
            }
            (30, 4) => {
                for p in DISC_SUMMON_POS.iter().skip(3).take(7) {
                    self.disciple_summon_attacker(guid, DISC_NPC_ECTOPLASM, p[0], p[1], p[2]);
                }
                set(self, 40_000, 5);
            }
            (30, 5) => {
                self.do_script_text(DISC_EMOTE_NARALEX_2, naralex, None, -1);
                self.handle_emote_command(naralex, emote_talk);
                self.handle_emote_command(guid, emote_talk);
                set(self, 10_000, 6);
            }
            (30, 6) => {
                let p = DISC_SUMMON_POS[3];
                self.disciple_summon_attacker(guid, DISC_NPC_MUTANUS, p[0], p[1], p[2]);
                set(self, 2000, 7);
            }
            (30, 7) => {
                set(self, 2000, 8);
                if let Some(mutanus) =
                    self.nearest_creature_with_entry(naralex, DISC_NPC_MUTANUS, 100.0)
                {
                    self.do_script_text(DISC_SAY_MUTANUS_SPAWNED, guid, Some(mutanus), -1);
                }
            }
            (30, 8) => {
                if self.instance_get_data(DISC_TYPE_MUTANUS) == Some(DONE) {
                    self.set_stand_state(naralex, STAND_SIT);
                    self.do_script_text(DISC_SAY_NARALEX_AWAKEN, naralex, None, -1);
                    self.handle_emote_command(naralex, emote_talk);
                    self.combat_stop(guid, false);
                    self.remove_auras_due_to_spell(guid, DISC_SPELL_AWAKENING);
                    self.instance_set_data(DISC_TYPE_DISCIPLE, DONE);
                    set(self, 2000, 9);
                } else {
                    set(self, 2000, 8);
                }
            }
            (30, 9) => {
                if self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive())
                    && self.current_victim(guid).is_none()
                {
                    self.delete_threat_list(guid);
                    self.combat_stop(guid, true);
                    self.do_script_text(DISC_SAY_DISCIPLE_FINAL, guid, None, -1);
                    self.handle_emote_command(guid, emote_talk);
                    set(self, 5000, 10);
                } else {
                    set(self, 2000, 9);
                }
            }
            (30, 10) => {
                self.do_script_text(DISC_SAY_NARALEX_FINAL1, naralex, None, -1);
                self.handle_emote_command(naralex, emote_talk);
                self.set_stand_state(naralex, STAND_STAND);
                set(self, 8000, 11);
            }
            (30, 11) => {
                self.do_script_text(DISC_SAY_NARALEX_FINAL2, naralex, None, -1);
                self.handle_emote_command(naralex, emote_talk);
                self.do_cast_spell_if_can(guid, DISC_SPELL_SHAPESHIFT, CastTarget::SelfCast);
                self.do_cast_spell_if_can(naralex, DISC_SPELL_SHAPESHIFT, CastTarget::SelfCast);
                set(self, 8000, 12);
            }
            (30, 12) => {
                self.unit_set_fly(guid, true);
                self.unit_set_fly(naralex, true);
                self.creature_move_point(
                    guid,
                    33,
                    Position::new(101.0, 239.2, -91.2, 0.0),
                    MOVE_FLY_MODE,
                    DISC_FLY_SPEED,
                    3.5,
                );
                self.creature_move_point(
                    naralex,
                    0,
                    Position::new(101.0, 239.2, -90.7, 0.0),
                    MOVE_FLY_MODE,
                    DISC_FLY_SPEED,
                    3.5,
                );
                self.escort_stop(guid);
            }
            _ => {}
        }
    }
}
