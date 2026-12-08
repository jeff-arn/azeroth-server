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

// ===== lane cai_kal_instances (consts + state) =====
// Integration landed: `CreatureScriptAi` variants + `for_script` arms +
// local `*_state_mut` accessors + `creature_script_*` dispatcher arms all
// present (parent routes here).
//
// Per script {script_name, variant, state struct, hooks}:
// - celebras_the_cursed -> CelebrasTheCursed, CelebrasTheCursedAi,
// reset/just_died/update.
// - celebras_spirit -> follow-up escort-content slice (GO
//   summon/state/delete + home-position + gossip-credit arms; quest-accept
//   Start already wired in `script_hooks`).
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
// - npc_belnistrasz -> follow-up escort-content slice (ritual phase
//   machine + spawner/GO-loot arms); go_gong -> GO kind (not implemented).
// - npc_willix_the_importer -> WillixImporter, WillixImporterAi,
//   aggro/waypoint_reached/just_summoned/just_respawned;
//   npc_snufflenose_gopher -> FollowerAI-derived (`SnufflenoseGopherAi`,
//   S12 GO entity; converted from the S8b narrow): `DoFindNewTuber` +
//   `MovementInform` tuber-complete + `UpdateAI` pause timer +
//   follow-pause toggle + found-tuber list, on the GO grid-list scan
//   (`gameobjects_with_entry_in_radius`), `contact_point`,
//   `set_gameobject_respawn_time` (Refresh arm) and
//   `object_remove_flag(INTERACT_COND)`.
// - npc_disciple_of_naralex -> follow-up escort-content slice
//   (encounter-scale event machine + custom evade/aggro gating).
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
// consts: display writes are NEEDS-MAP-HELPERs, so no method reads them
// (vael `MODEL_INVISIBLE` precedent). Faction literals 14/35 stay inline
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
/// ground z). Floats truncated to f32-stable digits (see unresolved
/// NOTE-2); values kept otherwise.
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
        // NEEDS-MAP-HELPER: `DeMorph`: no display helper.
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
                // NEEDS-MAP-HELPER: `InterruptNonMeleeSpells(false)` is
                // commented out here ; `Clear(false)` + `MoveIdle`
                // fold into the idle call below.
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
        if !regen
            && self.zf_get_data(ZF_EVENT_PYRAMID) == Some(ZF_PYRAMID_KILLED_ALL_TROLLS)
            && let Some(s) = self.weegli_blastfuse_state_mut(guid)
        {
            s.regen = true;
        }
        // NEEDS-MAP-HELPER: `SetHealthPercent(100.0f)` on Oro, Murta,
        // Bly, Raven and self : no health-percent write
        // helper on `Map` (creature guids come from
        // `zf_get_data64(ZF_ENTRY_ORO/MURTA/BLY/RAVEN)`).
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
        // Shoot-vs-melee : no `IsAttackReady` helper, so range
        // decides here (see unresolved NOTE-3).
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
                // NEEDS-MAP-HELPER: barrel `SetSpellId` + `UseDoorOrButton`
                // ; `DoUseDoorOrButton(EndDoor)`.
                let end_door = self.zf_get_data64(ZF_GO_END_DOOR);
                let _ = end_door;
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
}
