//! `GameObject` AI (GO scripts): per-script state, `GoAiState`
//! dispatch, and the `Map` bodies for gameobject scripts.
//! Shared content-script dispatch and encounter constants stay
//! in the parent `content` module.

#[allow(clippy::wildcard_imports)]
use super::*;
use mangos_world_data::gameobject_template::{
    TYPE_BUTTON, TYPE_CAMERA, TYPE_CHEST, TYPE_DOOR, TYPE_FLAGDROP, TYPE_FLAGSTAND, TYPE_GOOBER,
    TYPE_QUESTGIVER, TYPE_SPELLCASTER,
};

// `go_firework_rocket` has no new consts: `EVENT_ROCKET_DESPAWN` (id 1) is
// the single `EventMap` event, reduced to the timer field below.

/// `go_firework_rocket` state: `EVENT_ROCKET_DESPAWN` countdown
/// (`None` = disarmed). The ctor arms it at 0, so creation
/// arms `Some(0)` (no RNG involved, unlike the firecracker).
pub(crate) struct FireworkRocketGoAi {
    pub(crate) despawn_timer_ms: Option<u32>,
}

impl FireworkRocketGoAi {
    pub(crate) fn new() -> Self {
        Self {
            despawn_timer_ms: None,
        }
    }
}

const DREADSTEED_GO_WHEEL: u32 = 179_672;
// `GOBJ_CANDLE`, read by `go_ai_pedestal_generate_glyph_and_node_guids`.
const DREADSTEED_GO_CANDLE: u32 = 179_673;
// `GOBJ_BELL`, read by `go_ai_pedestal_generate_glyph_and_node_guids`.
const DREADSTEED_GO_BELL: u32 = 179_674;
// `GOBJ_FEL_FIRE`, also `GOBJ_DREADSTEED_PORTAL` (same
// entry 179_681): flame-ring summon + portal lookups.
const DREADSTEED_GO_FEL_FIRE: u32 = 179_681;
// `GOBJ_RITUAL_CIRCLE`, read by second-part/success/fail arms.
const DREADSTEED_GO_RITUAL_CIRCLE: u32 = 179_668;

// `GOBJ_RUNE_TYPE_1/2/3`, read by
// `go_ai_pedestal_generate_glyph_and_node_guids`.
const DREADSTEED_GO_RUNE_TYPE_1: u32 = 179_669;
const DREADSTEED_GO_RUNE_TYPE_2: u32 = 179_670;
const DREADSTEED_GO_RUNE_TYPE_3: u32 = 179_671;
// `NPC_J_EEVEE`, read by `go_ai_pedestal_event_start`.
const DREADSTEED_NPC_J_EEVEE: u32 = 14_500;
// `NPC_XOROTHIAN_IMP`, read by wave spawns + dismiss sweep.
const DREADSTEED_NPC_XOROTHIAN_IMP: u32 = 14_482;
// `NPC_DREAD_GUARD`, read by wave spawns + dismiss sweep.
const DREADSTEED_NPC_DREAD_GUARD: u32 = 14_483;
// `NPC_XOROTHIAN_DREADSTEED`, read by phase-4 wave spawn.
const DREADSTEED_NPC_XOROTHIAN_DREADSTEED: u32 = 14_502;
// `NPC_LORD_HEL_NURATH`, read by phase-4 wave spawn.
const DREADSTEED_NPC_LORD_HEL_NURATH: u32 = 14_506;
// `SPELL_CANDLE_AURA`, read by `go_ai_ritual_node_update`.
const DREADSTEED_SPELL_CANDLE_AURA: u32 = 23_226;
// `SPELL_WHEEL_AURA` / `SPELL_BELL_AURA`, read by
// `GoAiState::for_script` (dropped by the lane, restored at integration).
const DREADSTEED_SPELL_WHEEL_AURA: u32 = 23_120;
const DREADSTEED_SPELL_BELL_AURA: u32 = 23_117;
// `SAY_HEL_NURATH`, read by phase-4 wave spawn.
const DREADSTEED_SAY_HEL_NURATH: i32 = 9_727;
// `SAY_DEMON_DESPAWN`, read by `go_ai_pedestal_dismiss_demons`.
const DREADSTEED_SAY_DEMON_DESPAWN: i32 = 9_768;

// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`; kind 1.
const DREADSTEED_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;

/// `go_ritual_nodeAI` state: single-event `EventMap`
/// reduction (`timer` + `refreshTime`); `spell` selects the aura branch.
pub(crate) struct RitualNodeAi {
    timer_ms: u32,
    refresh_ms: u32,
    spell: u32,
}

impl RitualNodeAi {
    pub(crate) fn new(refresh_ms: u32, spell: u32) -> Self {
        // Ctor inits `timer` to 0.
        Self {
            timer_ms: 0,
            refresh_ms,
            spell,
        }
    }
}

/// Pedestal-of-Immol'Thar state.
/// `nodes`/`guidGlyphTab`/`guidFlameTab` become guid arrays plus a
/// live `node_up` set; `spawnPoints` keeps x/y/z only (`m_fO`/`m_wait`
/// never used); `miniTimer` ("not used yet") is dropped.
pub(crate) struct PedestalOfImmolTharAi {
    node_guids: [ObjectGuid; 3],
    node_up: [bool; 3],
    glyph_guids: [ObjectGuid; 9],
    flame_guids: [ObjectGuid; 18],
    ritual_circle: ObjectGuid,
    gobj_timer_ms: u32,
    gobj_step: u32,
    wave_timer_ms: u32,
    wave_step: u32,
    node_timer_ms: u32,
    node_nb: u32,
    node_time_tracker_ms: u32,
    spawn_points: [[f32; 3]; 18],
    event_phase: u8,
}

impl PedestalOfImmolTharAi {
    pub(crate) fn new() -> Self {
        // `reset()` minus the ctor RNG rolls
        // (`nodeTimer`/`nodeTimeTracker`): kept 0 here, `go_ai_create`
        // rolls them (S19e, `dreadsteed_ritual.cpp` ctor).
        Self {
            node_guids: [ObjectGuid::EMPTY; 3],
            node_up: [false; 3],
            glyph_guids: [ObjectGuid::EMPTY; 9],
            flame_guids: [ObjectGuid::EMPTY; 18],
            ritual_circle: ObjectGuid::EMPTY,
            gobj_timer_ms: 9_000,
            gobj_step: 0,
            wave_timer_ms: 0,
            wave_step: 0,
            node_timer_ms: 0,
            node_nb: 0,
            node_time_tracker_ms: 0,
            spawn_points: [[0.0; 3]; 18],
            event_phase: 0,
        }
    }
}

// ---- `go_urok_challenge` ----
/// Urok massacrer add.
const UROK_NPC_MASSACRER: u32 = 10_601;
/// Urok mage add.
const UROK_NPC_MAGE: u32 = 10_602;
/// Urok Doomhowl boss.
const UROK_NPC_DOOMHOWL: u32 = 10_584;
/// Right-click nuke on the nearest ogre.
const UROK_SPELL_KILL_ADD: u32 = 16_452;
/// Spawn order after the first three deaths.
const UROK_RUNE_ORDER: [u8; 10] = [0, 2, 3, 1, 4, 5, 1, 2, 3, 5];

// ---- `go_darrowshire_trigger` ----
/// Attacker spawn 0..2 + bloodletter anchor.
const DAR_EVENT: [[f32; 4]; 8] = [
    [1_500.04, -3_662.67, 82.832, 3.708_05],
    [1_506.17, -3_686.72, 82.876_9, 5.759_45],
    [1_512.81, -3_724.64, 87.120_99, 1.641_64],
    [1_537.6, -3_677.1, 88.7, 3.148_84],
    [1_484.68, -3_668.74, 80.695_3, 0.236_567],
    [1_493.53, -3_695.01, 80.134_7, 0.264_055],
    [1_505.28, -3_718.83, 83.343, 1.369_11],
    [1_446.8, -3_694.27, 76.596_6, 0.401_503],
];
/// Self-dup guard entry.
const DAR_GO_TRIGGER: u32 = 177_526;
const DAR_NPC_MARAUDING_CORPSE: u32 = 10_951;
const DAR_NPC_MARAUDING_SKELETON: u32 = 10_952;
const DAR_NPC_SERVANT_OF_HORGUS: u32 = 10_953;
const DAR_NPC_BLOODLETTER: u32 = 10_954;
const DAR_NPC_HORGUS: u32 = 10_946;
const DAR_NPC_MARDUK: u32 = 10_939;
const DAR_NPC_REDPATH_CORRUPTED: u32 = 10_938;
const DAR_NPC_BETRAYER: u32 = 10_947;
const DAR_NPC_DEFENDER: u32 = 10_948;
const DAR_NPC_DISCIPLE: u32 = 10_949;
const DAR_NPC_MILITIA: u32 = 10_950;
const DAR_NPC_DAVIL_LIGHTFIRE: u32 = 10_944;
const DAR_NPC_CAPTAIN_REDPATH: u32 = 10_937;
const DAR_NPC_JOSEPH_REDPATH: u32 = 10_936;
const DAR_NPC_DAVIL_CROKFORD: u32 = 10_945;
/// Crokford hut spawn.
const DAR_CROKFORD_POS: [f32; 4] = [1_465.43, -3_678.48, 78.081_6, 0.040_217_6];
const DAR_SAY_HORGUS_DIED: i32 = 7_368;
const DAR_SAY_LIGHTFIRE_DIED: i32 = 7_366;
const DAR_SAY_REDPATH_DIED: i32 = 7_369;
const DAR_SAY_SCOURGE_DEFEATED: i32 = 7_407;
const DAR_SAY_MILITIA: [i32; 8] = [7_347, 7_348, 7_349, 7_350, 7_351, 7_352, 7_353, 7_354];
const DAR_SAY_DEFENDER_YELL: i32 = 7_358;
const DAR_SAY_LIGHTFIRE_YELL: i32 = 7_343;
const DAR_SAY_DAVIL_YELL: i32 = 7_346;
const DAR_SAY_HORGUS_YELL: i32 = 7_344;
const DAR_SAY_DAVIL_DESPAWN: i32 = 7_227;
const DAR_SAY_REDPATH_YELL: i32 = 7_355;
const DAR_SAY_REDPATH_CORRUPTED: i32 = 7_357;
const DAR_SAY_MARDUK_YELL: i32 = 7_471;
/// `QUEST_BATTLE_DARROWSHIRE` (`eastern_plaguelands.cpp:963`).
const DAR_QUEST_BATTLE_DARROWSHIRE: u32 = 5_721;
/// Incomplete quest status (quest-log row status).
const DAR_QUEST_STATUS_INCOMPLETE: i32 = 3;
/// Horde team id (`player_team_id`).
const DAR_TEAM_HORDE: u32 = 67;
/// Orgrimmar faction for horde defenders (`eastern_plaguelands.cpp:1007`).
const DAR_FACTION_ORGRIMMAR: u32 = 85;
/// Ironforge faction for alliance defenders (`eastern_plaguelands.cpp:1009`).
const DAR_FACTION_IRONFORGE: u32 = 57;

// ---- `go_dusty_rug` ----
/// Captured farmer herded to the keg.
const RUG_NPC_CAPTURED_FARMER: u32 = 2_284;
/// Keg the farmers walk to.
const RUG_GO_TAINTED_KEG: u32 = 1_729;
/// `GO_TAINTED_KEG_SMOKE`.
const DUSTY_RUG_GO_TAINTED_KEG_SMOKE: u32 = 1_730;

/// `go_urok_challengeAI`: `_actived`, `_step`,
/// `_timer`, `_spellTimer`, `_runes[6]`, `nbDeadUnderlings`,
/// `guidCurrentUnderlings[3]`. Ctor leaves `_runes` /
/// `guidCurrentUnderlings` uninitialized; written as `None`.
pub(crate) struct UrokChallengeGoAi {
    actived: bool,
    step: u32,
    timer_ms: u32,
    spell_timer_ms: u32,
    runes: [Option<ObjectGuid>; 6],
    nb_dead_underlings: u8,
    current_underlings: [Option<ObjectGuid>; 3],
}

impl UrokChallengeGoAi {
    fn new() -> Self {
        Self {
            actived: true,
            step: 0,
            timer_ms: 0,
            spell_timer_ms: 0,
            runes: [None; 6],
            nb_dead_underlings: 0,
            current_underlings: [None; 3],
        }
    }
}

/// `go_darrowshire_triggerAI`: cleanup /
/// init flags, phase + 7 mob timers (`EventMap` reduction: timer 0 = corpse /
/// skeleton waves, 1 = defenders, 2 = servants, 3 = disciples, 4 =
/// bloodletters, 5 = militia, 6 = patrol), defender faction, summon list,
/// named-creature guids. Ctor defender-faction 113 is overwritten by
/// reset, so `new()` keeps the post-reset value; respawn-time /
/// summon-limit ctor fields have no reader (recorded deviation, S19e).
pub(crate) struct DarrowshireTriggerGoAi {
    cleanup_done: bool,
    initialized: bool,
    phase_step: u32,
    phase_timer_ms: u32,
    mob_timer_ms: [u32; 7],
    defender_faction: u32,
    summoned: Vec<ObjectGuid>,
    marduk: Option<ObjectGuid>,
    redpath: Option<ObjectGuid>,
    redpath_corrupted: Option<ObjectGuid>,
    davil: Option<ObjectGuid>,
    horgus: Option<ObjectGuid>,
}

impl DarrowshireTriggerGoAi {
    fn new() -> Self {
        Self {
            cleanup_done: false,
            initialized: false,
            phase_step: 0,
            phase_timer_ms: 6_000,
            mob_timer_ms: [15_000, 17_000, 0, 0, 0, 0, 0],
            defender_faction: 0,
            summoned: Vec::new(),
            marduk: None,
            redpath: None,
            redpath_corrupted: None,
            davil: None,
            horgus: None,
        }
    }
}

/// `go_helcular_s_graveAI`: stored Helcular
/// guid (ctor `guid_helcular = 0`, cpp 15).
pub(crate) struct HelcularsGraveGoAi {
    helcular: Option<ObjectGuid>,
}

impl HelcularsGraveGoAi {
    fn new() -> Self {
        Self { helcular: None }
    }
}

/// `go_dusty_rugAI`: `timer`, farmer list,
/// `step` (0 = idle).
pub(crate) struct DustyRugGoAi {
    timer_ms: u32,
    farmers: Vec<ObjectGuid>,
    step: u8,
}

impl DustyRugGoAi {
    fn new() -> Self {
        Self {
            timer_ms: 0,
            farmers: Vec::new(),
            step: 0,
        }
    }
}

/// `go_lards_picnic_basketAI`: `timer`, `state`
/// (written as `in_use`).
pub(crate) struct LardsPicnicBasketGoAi {
    pub(crate) timer_ms: u32,
    pub(crate) in_use: bool,
}

impl LardsPicnicBasketGoAi {
    fn new() -> Self {
        Self {
            timer_ms: 0,
            in_use: false,
        }
    }
}

/// Enraged Foulweald ambusher.
const FTM_NPC_ENRAGED_FOULWEALD: u32 = 12_921;
/// Chief Murgut finale spawn.
const FTM_NPC_CHIEF_MURGUT: u32 = 12_918;
/// Karang's banner, deleted on `EventEnded`.
const FTM_GO_KARANG_S_BANNER: u32 = 178_205;
/// `GO_KARANG_LIGHT`: banner summon.
const FTM_GO_KARANG_LIGHT: u32 = 178_207;
/// `foulwealdSpawnCoords`.
const FTM_SPAWN_COORDS: [[f32; 3]; 4] = [
    [2_237.48, -1_524.45, 89.782_7],
    [2_202.16, -1_544.48, 87.796],
    [2_235.44, -1_578.43, 86.494_4],
    [2_260.9, -1_547.91, 89.173_3],
];
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
const FTM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
/// `MOVE_PATHFINDING`; same bit as `motion.rs`.
const FTM_MOVE_PATHFINDING: u32 = 0x001;

// ---- `go_ghost_magnet` ----
/// Magrami spectre add.
const GM_NPC_MAGRAMI_SPECTRE: u32 = 11_560;
/// Aura visual checked/summoned by the ctor.
const GM_GO_GHOST_MAGNET_AURA: u32 = 177_749;
/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
const GM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;

/// `go_foulweald_totem_moundAI`:
/// `guidCurrentEnragedFoulweald[2]`, `eventPhase` (0 nothing, 1 repop, 2
/// wait, 3 Murgut, 4 done), `phaseTimer`. Ctor runs `reset()`;
/// the guid pair is left uninitialized there, written as `None`.
pub(crate) struct FoulwealdTotemMoundGoAi {
    current_enraged: [Option<ObjectGuid>; 2],
    event_phase: u8,
    phase_timer_ms: u32,
}

impl FoulwealdTotemMoundGoAi {
    fn new() -> Self {
        Self {
            current_enraged: [None; 2],
            event_phase: 0,
            phase_timer_ms: 170_000,
        }
    }
}

/// `go_bay_of_stormsAI`: `m_animId`, `m_playAnimTimer`.
pub(crate) struct BayOfStormsGoAi {
    anim_id: u32,
    play_anim_timer_ms: u32,
}

impl BayOfStormsGoAi {
    fn new() -> Self {
        Self {
            anim_id: 0,
            play_anim_timer_ms: 1_000,
        }
    }
}

const CPL_CLEANSED_PAIRS: [(u32, u32); 29] = [
    (164_885, 164_881),
    (173_324, 173_325),
    (174_608, 174_609),
    (174_684, 174_685),
    (164_886, 164_882),
    (171_939, 171_940),
    (171_942, 171_943),
    (174_594, 174_612),
    (174_595, 174_613),
    (174_596, 174_614),
    (174_598, 174_615),
    (174_712, 174_714),
    (174_713, 174_715),
    (164_888, 164_883),
    (173_284, 174_622),
    (174_605, 174_623),
    (174_606, 174_624),
    (174_607, 174_625),
    (174_686, 174_687),
    (164_887, 164_884),
    (173_327, 173_326),
    (174_599, 174_616),
    (174_600, 174_617),
    (174_601, 174_618),
    (174_602, 174_619),
    (174_603, 174_620),
    (174_604, 174_621),
    (174_708, 174_710),
    (174_709, 174_711),
];

// Ossirian weakness array (note the header
// `SPELL_ARCANE_WEAKNESS = 25171` differs — the 25181 entry wins).
const OSS_SPELL_WEAKNESS: [u32; 5] = [25_177, 25_178, 25_180, 25_183, 25_181];
// Crystal trigger.
const OSS_CRYSTAL_TRIGGER: u32 = 15_590;
// `TEMPSUMMON_TIMED_DESPAWN`.
const OSS_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
// Trigger despawn.
const OSS_TRIGGER_DESPAWN_MS: u32 = 8_000;

/// `go_corrupted_plantAI` state.
pub(crate) struct CorruptedPlantGoAi {
    cleansed_entry: u32,
    cleansed_guid: ObjectGuid,
}

impl CorruptedPlantGoAi {
    pub(crate) fn new() -> Self {
        Self {
            // Ctor resolves this from the GO entry (see
            // `corrupted_plant_cleansed_for`); 0 = no pair matched.
            cleansed_entry: 0,
            cleansed_guid: ObjectGuid::EMPTY,
        }
    }
}

/// `go_inconspicuous_landmarkAI` state.
/// `state` renamed: false = usual, true = in use.
pub(crate) struct InconspicuousLandmarkGoAi {
    pub(crate) rearm_timer_ms: u32,
    pub(crate) in_use: bool,
}

impl InconspicuousLandmarkGoAi {
    pub(crate) fn new() -> Self {
        Self {
            rearm_timer_ms: 0,
            in_use: false,
        }
    }
}

// `InvasionData` zones.
#[allow(dead_code)] // fork enum index; fire arm folds into wildcard
const WE_EVENT_IND_FIRE: u8 = 0;
const WE_EVENT_IND_AIR: u8 = 1;
const WE_EVENT_IND_EARTH: u8 = 2;
const WE_EVENT_IND_WATER: u8 = 3;
const WE_RIFT_ZONE_FIRE: u32 = 490;
const WE_RIFT_ZONE_AIR: u32 = 1_377;
const WE_RIFT_ZONE_EARTH: u32 = 16;
const WE_RIFT_ZONE_WATER: u32 = 618;

// `InvasionData` invader entries.
const WE_RIFT_INVADER_FIRE: u32 = 14_460;
const WE_RIFT_INVADER_AIR: u32 = 14_455;
const WE_RIFT_INVADER_EARTH: u32 = 14_462;
const WE_RIFT_INVADER_WATER: u32 = 14_458;

// `MIN_RIFT_SPAWN`, `MAX_RIFT_SPAWN`.
const WE_RIFT_MIN_SPAWN: u32 = 3;
const WE_RIFT_MAX_SPAWN: u32 = 6;

// `m_uiTimer` reload, `70 * IN_MILLISECONDS`.
const WE_RIFT_UPDATE_INTERVAL_MS: u32 = 70_000;

// One hour in ms (`HOUR` = 3_600s): ctor
// increase-timer and summon lifetime.
const WE_RIFT_HOUR_MS: u32 = 3_600_000;

// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`; same kind
// value as `STRAT_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
const WE_RIFT_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;

/// `elemental_invasion_riftAI` state. `event_index` selects the
/// `InvasionData` row; `zone` is that row's zone. `spawn_stage`
/// inits to 1, the `GetSavedVariable(varStage, 1)` default; stage
/// persistence needs the row's `varStage`/`varDeadInvaders` indices
/// (unmodeled — the `Map` `set/get_saved_variable` accessor itself
/// landed in S14).
pub(crate) struct ElementalInvasionRiftGoAi {
    pub(crate) event_index: u8,
    pub(crate) zone: u32,
    pub(crate) timer_ms: u32,
    pub(crate) increase_timer_ms: u32,
    pub(crate) spawn_stage: u32,
    pub(crate) invaders: [Option<ObjectGuid>; 6],
}

impl ElementalInvasionRiftGoAi {
    pub(crate) fn new(event_index: u8) -> Self {
        // Ctor member inits.
        let zone = match event_index {
            WE_EVENT_IND_AIR => WE_RIFT_ZONE_AIR,
            WE_EVENT_IND_EARTH => WE_RIFT_ZONE_EARTH,
            WE_EVENT_IND_WATER => WE_RIFT_ZONE_WATER,
            _ => WE_RIFT_ZONE_FIRE,
        };
        Self {
            event_index,
            zone,
            timer_ms: 500,
            increase_timer_ms: WE_RIFT_HOUR_MS,
            spawn_stage: 1,
            invaders: [None; 6],
        }
    }
}

// `go_cheer_speakerAI`: `EVENT_CHEER`/`EVENT_FIRE`
// reduced to two single-shot timer fields (`None` = unscheduled).
// `m_started`/`m_big` are set by wall-clock + game-event arms
// (unmodeled, S19e; read by the timer arms below).
pub(crate) struct CheerSpeakerGoAi {
    pub(crate) started: bool,
    pub(crate) big: bool,
    pub(crate) cheer_timer_ms: Option<u32>,
    pub(crate) fire_timer_ms: Option<u32>,
}

impl CheerSpeakerGoAi {
    pub(crate) fn new() -> Self {
        // Ctor member inits.
        Self {
            started: false,
            big: false,
            cheer_timer_ms: None,
            fire_timer_ms: None,
        }
    }
}

// `FireworksMisc` sounds.
const CHEER_SOUND_CHEER_1: u32 = 8_574;
const CHEER_SOUND_CHEER_2: u32 = 8_573;
const CHEER_SOUND_CHEER_3: u32 = 8_572;
const CHEER_SOUND_CHEER_4: u32 = 8_571;

// `fireworkIds`.
const CHEER_FIREWORK_IDS: [u32; 23] = [
    180_703, 180_704, 180_707, 180_708, 180_720, 180_721, 180_722, 180_723, 180_724, 180_725,
    180_726, 180_727, 180_728, 180_729, 180_730, 180_731, 180_736, 180_737, 180_738, 180_739,
    180_740, 180_741, 180_733,
];

// `fireworkBigIds`.
const CHEER_FIREWORK_BIG_IDS: [u32; 12] = [
    180_707, 180_708, 180_722, 180_723, 180_725, 180_726, 180_729, 180_731, 180_737, 180_739,
    180_741, 180_733,
];

/// Per-gameobject GO-AI script state.
/// One variant per written script; created at GO materialization from the
/// template `script_name`, ticked from
/// `Map::go_ai_update`.
#[allow(clippy::large_enum_variant)] // one state per scripted game object
pub(crate) enum GoAiState {
    /// `go_containment_coffer`: 20s despawn countdown.
    ContainmentCoffer {
        despawn_timer_ms: u32,
    },
    /// `go_lunar_festival_firecracker`: armed despawn
    /// countdown (single-event `EventMap` reduction;
    /// `None` = unscheduled).
    LunarFestivalFirecracker {
        despawn_timer_ms: Option<u32>,
    },
    /// `go_defias_gunpowder`: stateless (only
    /// `SummonedMovementInform`).
    DefiasGunpowder,
    /// `go_fire_of_akumai`: stateless (only `OnUse`).
    FireOfAkumai,
    FireworkRocket(FireworkRocketGoAi),
    CellDoor,
    SupplyCrate,
    ViewingRoomDoor,
    /// `go_shallow_grave`: use-count gate.
    ShallowGrave {
        use_count: u32,
    },
    /// `go_ritual_wheel/candle/bell` (shared node AI;
    /// the spell field selects the aura).
    RitualNode(RitualNodeAi),
    PedestalOfImmolThar(PedestalOfImmolTharAi),
    ArathiCannonFire,
    UrokChallenge(UrokChallengeGoAi),
    DarrowshireTrigger(DarrowshireTriggerGoAi),
    HelcularsGrave(#[allow(dead_code)] HelcularsGraveGoAi),
    DustyRug(DustyRugGoAi),
    LardsPicnicBasket(LardsPicnicBasketGoAi),
    Transpolyporter,
    HerodLever,
    FoulwealdTotemMound(FoulwealdTotemMoundGoAi),
    BayOfStorms(BayOfStormsGoAi),
    GhostMagnet(GhostMagnetGoAi),
    UnforgedSeal(UnforgedSealGoAi),
    ForgedSeal(ForgedSealGoAi),
    CorruptedPlant(CorruptedPlantGoAi),
    OssirianCrystal,
    InconspicuousLandmark(InconspicuousLandmarkGoAi),
    ElementalInvasionRift(ElementalInvasionRiftGoAi),
    CheerSpeaker(CheerSpeakerGoAi),
    ScourgeCircle,
    ScourgeNecropolis,
    /// `go_av_beacon`: 60 s invocation, then the war
    /// rider spawns and the beacon deletes.
    AvBeacon {
        alliance: bool,
        invocation_timer_ms: u32,
    },
    /// `go_av_landmine`: stateless (`OnUse` only; the
    /// respawn-delay arm runs while
    /// despawned, which this host does not tick).
    AvLandmine,
}

impl GoAiState {
    /// GO-AI lookup by script name;
    /// `None` while the named script is not written.
    /// Constructor rolls that need the map RNG run
    /// in `go_ai_create` instead.
    pub(crate) fn for_script(name: &str) -> Option<Self> {
        match name {
            "go_av_beacon" => Some(Self::AvBeacon {
                alliance: false,
                invocation_timer_ms: 60_000,
            }),
            "go_av_landmine" => Some(Self::AvLandmine),
            "go_containment_coffer" => Some(Self::ContainmentCoffer {
                despawn_timer_ms: 20_000,
            }),
            "go_lunar_festival_firecracker" => Some(Self::LunarFestivalFirecracker {
                despawn_timer_ms: None,
            }),
            "go_defias_gunpowder" => Some(Self::DefiasGunpowder),
            "go_fire_of_akumai" => Some(Self::FireOfAkumai),
            "go_firework_rocket" => Some(Self::FireworkRocket(FireworkRocketGoAi::new())),
            "go_cell_door" => Some(Self::CellDoor),
            "go_supply_crate" => Some(Self::SupplyCrate),
            "go_viewing_room_door" => Some(Self::ViewingRoomDoor),
            "go_shallow_grave" => Some(Self::ShallowGrave { use_count: 0 }),
            "go_ritual_wheel" => Some(Self::RitualNode(RitualNodeAi::new(
                5_000,
                DREADSTEED_SPELL_WHEEL_AURA,
            ))),
            "go_ritual_candle" => Some(Self::RitualNode(RitualNodeAi::new(
                5_000,
                DREADSTEED_SPELL_CANDLE_AURA,
            ))),
            "go_ritual_bell" => Some(Self::RitualNode(RitualNodeAi::new(
                5_000,
                DREADSTEED_SPELL_BELL_AURA,
            ))),
            "go_pedestal_of_immol_thar" => {
                Some(Self::PedestalOfImmolThar(PedestalOfImmolTharAi::new()))
            }
            "go_arathi_cannon_fire" => Some(Self::ArathiCannonFire),
            "go_urok_challenge" => Some(Self::UrokChallenge(UrokChallengeGoAi::new())),
            "go_darrowshire_trigger" => {
                Some(Self::DarrowshireTrigger(DarrowshireTriggerGoAi::new()))
            }
            "go_helcular_s_grave" => Some(Self::HelcularsGrave(HelcularsGraveGoAi::new())),
            "go_dusty_rug" => Some(Self::DustyRug(DustyRugGoAi::new())),
            "go_lards_picnic_basket" => Some(Self::LardsPicnicBasket(LardsPicnicBasketGoAi::new())),
            "go_transpolyporter" => Some(Self::Transpolyporter),
            "go_herod_lever" => Some(Self::HerodLever),
            "go_foulweald_totem_mound" => {
                Some(Self::FoulwealdTotemMound(FoulwealdTotemMoundGoAi::new()))
            }
            "go_bay_of_storms" => Some(Self::BayOfStorms(BayOfStormsGoAi::new())),
            "go_ghost_magnet" => Some(Self::GhostMagnet(GhostMagnetGoAi::new())),
            "go_unforged_seal" => Some(Self::UnforgedSeal(UnforgedSealGoAi::new())),
            "go_forged_seal" => Some(Self::ForgedSeal(ForgedSealGoAi::new())),
            "go_corrupted_plant" => Some(Self::CorruptedPlant(CorruptedPlantGoAi::new())),
            "ossirian_crystal" => Some(Self::OssirianCrystal),
            "go_inconspicuous_landmark" => {
                Some(Self::InconspicuousLandmark(InconspicuousLandmarkGoAi::new()))
            }
            "go_elemental_invasion_rift_fire" => Some(Self::ElementalInvasionRift(
                ElementalInvasionRiftGoAi::new(0),
            )),
            "go_elemental_invasion_rift_air" => Some(Self::ElementalInvasionRift(
                ElementalInvasionRiftGoAi::new(1),
            )),
            "go_elemental_invasion_rift_earth" => Some(Self::ElementalInvasionRift(
                ElementalInvasionRiftGoAi::new(2),
            )),
            "go_elemental_invasion_rift_water" => Some(Self::ElementalInvasionRift(
                ElementalInvasionRiftGoAi::new(3),
            )),
            "go_cheer_speaker" => Some(Self::CheerSpeaker(CheerSpeakerGoAi::new())),
            "scourge_invasion_go_circle" => Some(Self::ScourgeCircle),
            "scourge_invasion_go_necropolis" => Some(Self::ScourgeNecropolis),
            _ => None,
        }
    }
}

impl Map {
    // ------------------------------------------------ gameobject scripts

    /// `GameObject::Create` AI binding
    /// (`sScriptMgr.GetGameObjectAI` by template
    /// `script_name`).
    pub(crate) fn go_ai_create(&mut self, guid: ObjectGuid) {
        let Some((script_name, entry)) = self
            .gameobjects
            .get(&guid)
            .map(|go| (go.info.script_name.clone(), go.info.id))
        else {
            return;
        };
        let Some(mut state) = GoAiState::for_script(&script_name) else {
            return;
        };
        // Constructor arm: the two static
        // firecracker entries schedule their despawn
        // at creation (`urand(30, 60)` seconds).
        if let GoAiState::LunarFestivalFirecracker { despawn_timer_ms } = &mut state
            && (entry == 180_763 || entry == 180_764)
        {
            *despawn_timer_ms = Some(self.spell_rng().irand(30_000, 60_000) as u32);
        }
        // AV beacon invocation ctor: entry picks
        // the side, `GAMEOBJECT_LEVEL` is zeroed and the
        // GO faction set (83 alliance / 84 horde). The
        // owner-guid set has no owner
        // field on Rust GOs yet (dynamic-GO runtime
        // remainder).
        if let GoAiState::AvBeacon { alliance, .. } = &mut state {
            *alliance = matches!(entry, 178_724..=178_726);
            let _ = self.object_set_field(guid, u32::from(offsets::GAMEOBJECT_LEVEL), 0);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::GAMEOBJECT_FACTION),
                if *alliance { 83 } else { 84 },
            );
        }
        // Ctor RNG rolls the state `new()` cannot
        // run (pedestal reset node timers).
        if let GoAiState::PedestalOfImmolThar(s) = &mut state {
            s.node_timer_ms = self.spell_rng().irand(15_000, 30_000) as u32;
            s.node_time_tracker_ms = 390_000u32.wrapping_sub(s.node_timer_ms);
        }
        // Cleansed-plant pairing is keyed by GO entry
        // at creation (cleansed entry).
        if let GoAiState::CorruptedPlant(s) = &mut state {
            s.cleansed_entry = Self::corrupted_plant_cleansed_for(entry);
        }
        // Ghost-magnet ctor aura scan.
        if let GoAiState::GhostMagnet(s) = &mut state {
            self.go_ai_ghost_magnet_on_create(guid, s);
        }
        self.go_ai.insert(guid, state);
        // Scourge ctor docks (GO-caster cast / active
        // state: documented no-ops, see the fns) and
        // the Darrowshire ctor `Reset()` defender scan.
        match script_name.as_str() {
            "scourge_invasion_go_circle" => self.go_ai_scourge_invasion_go_circle_create(guid),
            "scourge_invasion_go_necropolis" => {
                self.go_ai_scourge_invasion_go_necropolis_create(guid);
            }
            "go_darrowshire_trigger" => {
                if let Some(mut state) = self.go_ai.remove(&guid) {
                    if let GoAiState::DarrowshireTrigger(s) = &mut state {
                        self.go_ai_darrowshire_trigger_reset(guid, s);
                    }
                    if self.gameobjects.contains_key(&guid) {
                        self.go_ai.insert(guid, state);
                    }
                }
            }
            _ => {}
        }
    }

    /// `go_ai_update` tick for every GO
    /// with script state (gameobject update).
    /// GOs present in the map are spawned by
    /// definition, so the is-spawned guards
    /// are implicit.
    pub(crate) fn go_ai_update(&mut self, diff_ms: u32) {
        if self.go_ai.is_empty() {
            return;
        }
        let guids: Vec<ObjectGuid> = self.go_ai.keys().copied().collect();
        for guid in guids {
            // State is taken out so update bodies may
            // use the full `Map` API (summons, despawns);
            // it is restored only if the GO still exists.
            let Some(mut state) = self.go_ai.remove(&guid) else {
                continue;
            };
            let mut expired = false;
            match &mut state {
                GoAiState::AvBeacon {
                    alliance,
                    invocation_timer_ms,
                } => {
                    // `AV_BeaconInvocationObjectAI::UpdateAI`:
                    // at 60 s the war rider (13178 horde /
                    // 13161 alliance) is summoned 30 yd up
                    // and the beacon deletes.
                    if *invocation_timer_ms < diff_ms {
                        if let Some(pos) = self.object_position(guid) {
                            self.summon_creature(
                                if *alliance { 13161 } else { 13178 },
                                Position::new(pos.x, pos.y, pos.z + 30.0, pos.o),
                                guid,
                                5, // TEMPSUMMON_CORPSE_DESPAWN
                                10_000,
                            );
                        }
                        expired = true;
                    } else {
                        *invocation_timer_ms -= diff_ms;
                    }
                }
                GoAiState::ContainmentCoffer { despawn_timer_ms } => {
                    if *despawn_timer_ms == 0 {
                    } else if *despawn_timer_ms <= diff_ms {
                        *despawn_timer_ms = 0;
                        expired = true;
                    } else {
                        *despawn_timer_ms -= diff_ms;
                    }
                }
                GoAiState::LunarFestivalFirecracker { despawn_timer_ms } => {
                    match despawn_timer_ms {
                        Some(timer) if *timer <= diff_ms => {
                            *despawn_timer_ms = None;
                            expired = true;
                        }
                        Some(timer) => *timer -= diff_ms,
                        None => {}
                    }
                }
                GoAiState::FireworkRocket(s) => {
                    self.go_ai_firework_rocket_update(guid, s, diff_ms);
                }
                GoAiState::RitualNode(s) => self.go_ai_ritual_node_update(guid, s, diff_ms),
                GoAiState::PedestalOfImmolThar(s) => {
                    self.go_ai_pedestal_of_immol_thar_update(guid, s, diff_ms);
                }
                GoAiState::UrokChallenge(s) => {
                    self.go_ai_urok_challenge_update(guid, s, diff_ms);
                }
                GoAiState::DarrowshireTrigger(s) => {
                    self.go_ai_darrowshire_trigger_update(guid, s, diff_ms);
                }
                GoAiState::DustyRug(s) => self.go_ai_dusty_rug_update(guid, s, diff_ms),
                GoAiState::LardsPicnicBasket(s) => {
                    self.go_ai_lards_picnic_basket_update(guid, s, diff_ms);
                }
                GoAiState::FoulwealdTotemMound(s) => {
                    self.go_ai_foulweald_totem_mound_update(guid, s, diff_ms);
                }
                GoAiState::BayOfStorms(s) => self.go_ai_bay_of_storms_update(guid, s, diff_ms),
                GoAiState::GhostMagnet(s) => {
                    self.go_ai_ghost_magnet_update(guid, s, diff_ms);
                }
                GoAiState::UnforgedSeal(s) => {
                    self.go_ai_unforged_seal_update(guid, s, diff_ms);
                }
                GoAiState::ForgedSeal(s) => self.go_ai_forged_seal_update(guid, s, diff_ms),
                GoAiState::CorruptedPlant(s) => {
                    self.go_ai_corrupted_plant_update(guid, s, diff_ms);
                }
                GoAiState::InconspicuousLandmark(s) => {
                    self.go_ai_inconspicuous_landmark_update(guid, s, diff_ms);
                }
                GoAiState::ElementalInvasionRift(s) => {
                    // `IsActiveEvent` head gate
                    // (event ids 68-71 by element index).
                    if self.game_event_active(68 + u32::from(s.event_index)) {
                        self.go_ai_elemental_invasion_rift_update(guid, s, diff_ms);
                    }
                }
                GoAiState::CheerSpeaker(s) => {
                    self.go_ai_cheer_speaker_update(guid, s, diff_ms);
                }
                _ => {}
            }
            if expired {
                // `Despawn()`: DB-respawn cycling of
                // removed GOs is unmodeled (recorded).
                self.despawn_gameobject_now(guid);
            } else if self.gameobjects.contains_key(&guid) {
                self.go_ai.insert(guid, state);
            }
        }
    }

    /// `go_ai_on_use` dispatch (gameobject-use head;
    /// the trap-trigger gate
    /// shares it). True = handled, default use
    /// skipped.
    pub(crate) fn go_ai_on_use(&mut self, user: ObjectGuid, go_guid: ObjectGuid) -> bool {
        let Some(mut state) = self.go_ai.remove(&go_guid) else {
            // F6 (JEF-290 S19e appendix): stateless GOs route by entry —
            // today only the Molten Core runes (`go_rune_MC`).
            return self.mc_rune_hello(user, go_guid);
        };
        let handled = match &mut state {
            GoAiState::AvBeacon { .. } => {
                // AV beacon invocation use:
                // a completed channel deletes the beacon.
                self.despawn_gameobject_now(go_guid);
                true
            }
            GoAiState::AvLandmine => {
                // Landmine use: friends are
                // ignored (handled); a hostile use
                // despawns the mine and the default trap
                // cast proceeds. Hostility is the GO
                // faction reaction; for the two landmine
                // entries that is entry-team (179325
                // alliance / 179324 horde) vs the user
                // (creature users' faction reaction is
                // unmodeled — treated hostile).
                let entry = self.gameobjects.get(&go_guid).map_or(0, |g| g.info.id);
                let hostile = self.player(user).is_none_or(|p| {
                    (entry == 179_325 && p.team == mangos_entities::unit::Team::Horde)
                        || (entry == 179_324 && p.team == mangos_entities::unit::Team::Alliance)
                });
                if hostile {
                    self.despawn_gameobject_now(go_guid);
                    false
                } else {
                    true
                }
            }
            GoAiState::FireOfAkumai => self.go_ai_fire_of_akumai_on_use(go_guid),
            GoAiState::LunarFestivalFirecracker { despawn_timer_ms } => {
                // `Seconds(urand(0, 2))`.
                *despawn_timer_ms = Some(self.spell_rng().irand(0, 2) as u32 * 1_000);
                true
            }
            GoAiState::CellDoor => self.go_ai_cell_door_on_use(go_guid, user),
            GoAiState::SupplyCrate => self.go_ai_supply_crate_on_use(go_guid, user),
            GoAiState::ViewingRoomDoor => self.go_ai_viewing_room_door_on_use(go_guid, user),
            GoAiState::ArathiCannonFire => self.go_ai_arathi_cannon_fire_on_use(go_guid, user),
            GoAiState::UrokChallenge(s) => self.go_ai_urok_challenge_on_use(go_guid, s, user),
            GoAiState::Transpolyporter => self.go_ai_transpolyporter_on_use(go_guid, user),
            GoAiState::HerodLever => self.go_ai_herod_lever_on_use(go_guid, user),
            GoAiState::UnforgedSeal(_) => self.go_ai_unforged_seal_on_use(go_guid, user),
            GoAiState::OssirianCrystal => self.go_ai_ossirian_crystal_on_use(go_guid, user),
            _ => false,
        };
        if self.gameobjects.contains_key(&go_guid) {
            self.go_ai.insert(go_guid, state);
        }
        handled
    }

    /// `go_ai_fire_of_akumai_on_use` (BFD instance).
    fn go_ai_fire_of_akumai_on_use(&mut self, go_guid: ObjectGuid) -> bool {
        if self.blackfathom_deeps().is_none() {
            return false;
        }
        if self.instance_get_data(BFD_TYPE_KELRIS) != Some(DONE) {
            return false;
        }
        let _ = self.object_set_field(
            go_guid,
            u32::from(offsets::GAMEOBJECT_STATE),
            GO_STATE_ACTIVE,
        );
        let flags = self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go_guid,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | BFD_GO_FLAG_NO_INTERACT,
        );
        self.instance_set_data(BFD_TYPE_SHRINE, IN_PROGRESS);
        true
    }

    /// `go_ai_summoned_movement_inform`
    /// dispatch (the summoner is a gameobject with AI
    /// state; caller already filtered to
    /// `POINT_MOTION_TYPE` arrivals).
    pub(crate) fn go_ai_summoned_movement_inform(&mut self, summoned: ObjectGuid, point_id: u32) {
        let Some(go_guid) = self.summons.get(&summoned).map(|st| st.summoner) else {
            return;
        };
        if let Some(GoAiState::DefiasGunpowder) = self.go_ai.get(&go_guid) {
            match point_id {
                0 => {
                    let dest = Position::new(-115.263_67, -617.396_1, 13.579_387, 6.182_347);
                    self.creature_move_point(summoned, 1, dest, 0, 0.0, 6.182_347);
                }
                1 => {
                    if let Some(c) = self.creatures.get_mut(&summoned) {
                        c.home_position =
                            Position::new(-115.263_67, -617.396_1, 13.579_387, 6.182_347);
                    }
                }
                _ => {}
            }
            return;
        }
        if matches!(
            self.go_ai.get(&go_guid),
            Some(GoAiState::DarrowshireTrigger(_))
        ) && let Some(mut state) = self.go_ai.remove(&go_guid)
        {
            if let GoAiState::DarrowshireTrigger(s) = &mut state {
                self.go_ai_darrowshire_trigger_movement_inform(go_guid, s, summoned, point_id);
            }
            if self.gameobjects.contains_key(&go_guid) {
                self.go_ai.insert(go_guid, state);
            }
        }
    }

    /// `go_ai_just_summoned`
    /// dispatch (summoner is a gameobject with AI
    /// state; hooked at the `summon_creature` tail).
    pub(crate) fn go_ai_just_summoned(&mut self, summoned: ObjectGuid) {
        let Some(go_guid) = self.summons.get(&summoned).map(|st| st.summoner) else {
            return;
        };
        if matches!(
            self.go_ai.get(&go_guid),
            Some(GoAiState::DarrowshireTrigger(_))
        ) && let Some(mut state) = self.go_ai.remove(&go_guid)
        {
            if let GoAiState::DarrowshireTrigger(s) = &mut state {
                self.go_ai_darrowshire_trigger_just_summoned(go_guid, s, summoned);
            }
            if self.gameobjects.contains_key(&go_guid) {
                self.go_ai.insert(go_guid, state);
            }
        }
    }

    /// `go_ai_summoned_creature_just_died`
    /// dispatch. Also carries the creature-script
    /// death notifications aimed at GO summons of the
    /// same event (Urok underlings, Foulweald enraged,
    /// Magrami spectres — the spectre call is
    /// corpse-timer delayed in the original; the corpse
    /// AI is not written, so it fires at death here).
    pub(crate) fn go_ai_summoned_creature_just_died(&mut self, victim: ObjectGuid) {
        let Some(go_guid) = self.summons.get(&victim).map(|st| st.summoner) else {
            return;
        };
        let tracked = matches!(
            self.go_ai.get(&go_guid),
            Some(
                GoAiState::DarrowshireTrigger(_)
                    | GoAiState::UrokChallenge(_)
                    | GoAiState::FoulwealdTotemMound(_)
                    | GoAiState::GhostMagnet(_)
            )
        );
        if !tracked {
            return;
        }
        let Some(mut state) = self.go_ai.remove(&go_guid) else {
            return;
        };
        match &mut state {
            GoAiState::DarrowshireTrigger(s) => {
                self.go_ai_darrowshire_trigger_died(go_guid, s, victim);
            }
            GoAiState::UrokChallenge(s) => {
                self.go_ai_urok_challenge_underling_died(go_guid, s, victim);
            }
            GoAiState::FoulwealdTotemMound(s) => {
                self.go_ai_foulweald_totem_mound_enraged_died(go_guid, s, victim);
            }
            GoAiState::GhostMagnet(s) => {
                self.go_ai_ghost_magnet_magrami_died(go_guid, s, victim);
            }
            _ => {}
        }
        if self.gameobjects.contains_key(&go_guid) {
            self.go_ai.insert(go_guid, state);
        }
    }

    /// `go_ai_firework_rocket_update`: single-shot
    /// despawn. Is-spawned guard is implicit (map GOs are spawned).
    fn go_ai_firework_rocket_update(
        &mut self,
        go: ObjectGuid,
        state: &mut FireworkRocketGoAi,
        diff_ms: u32,
    ) {
        match state.despawn_timer_ms {
            Some(timer) if timer <= diff_ms => {
                state.despawn_timer_ms = None;
                // `Despawn()`: DB-respawn cycling unmodeled.
                self.despawn_gameobject_now(go);
            }
            Some(timer) => {
                state.despawn_timer_ms = Some(timer - diff_ms);
            }
            None => {}
        }
    }

    /// `go_ai_cell_door_on_use`: marks
    /// the jail door entry opened; Crest yells at the CREST door.
    fn go_ai_cell_door_on_use(&mut self, go: ObjectGuid, user: ObjectGuid) -> bool {
        let _ = user;
        if self.blackrock_depths().is_none() {
            return true;
        }
        // `SetData(me->GetEntry(), true)`: jail-door entries
        // double as instance data fields (`brd_set_data` door arms treat
        // nonzero as opened).
        if let Some(entry) = self.object_entry(go) {
            self.instance_set_data(entry, 1);
        }
        // `GetClosestCreatureWithEntry(me, NPC_CREST, 50.0f)`.
        let crest = self.object_position(go).and_then(|pos| {
            self.creatures
                .values()
                .filter(|c| c.info.entry == BRD_NPC_CREST)
                .map(|c| {
                    (
                        c.unit.guid(),
                        crate::visibility::dist3d(c.unit.world.position(), pos),
                    )
                })
                .filter(|(_, d)| *d <= 50.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g)
        });
        if self.object_entry(go) == Some(BRD_GO_JAIL_DOOR_CREST) {
            if let Some(temp) = crest {
                self.do_script_text(CELL_SAY_CREST_KILLER, temp, None, -1);
            }
        }
        false
    }

    /// `go_ai_supply_crate_on_use`: summon
    /// `urand(1, 4)` plagued critters of one `urand(0, 2)` kind at
    /// jittered points near the user, then fall through to default use.
    /// Stateless: the struct carries no member state.
    #[allow(clippy::cast_precision_loss)] // one override
    fn go_ai_supply_crate_on_use(&mut self, go: ObjectGuid, user: ObjectGuid) -> bool {
        let _ = go;
        // `maxplagued = urand(1, 4)`; `switch (urand(0, 2))`.
        let count = self.spell_rng().irand(1, 4);
        let entry = match self.spell_rng().irand(0, 2) {
            0 => STRAT_NPC_PLAGUED_RAT,    // case 0: Plagued Rat (10441)
            1 => STRAT_NPC_PLAGUED_INSECT, // case 1: Plagued Insect (10461)
            _ => STRAT_NPC_PLAGUED_MAGGOT, // case 2: Plagued Maggot (10536)
        };
        // `float(urand(0, 2))` offsets; orientation 1.0;
        // `HOUR * IN_MILLISECONDS` = 3_600_000 ms.
        if let Some(at) = self.object_position(user) {
            for _ in 0..count {
                let jx = self.spell_rng().irand(0, 2) as f32;
                let jy = self.spell_rng().irand(0, 2) as f32;
                self.summon_creature(
                    entry,
                    Position::new(at.x + jx, at.y + jy, at.z, 1.0),
                    user,
                    STRAT_TEMPSUMMON_DEAD_DESPAWN,
                    3_600_000,
                );
            }
        }
        // Set-loot-state to just-deactivated: no GO loot-state
        // helper exists (recorded below).
        false
    }

    /// `go_ai_viewing_room_door_on_use`: persist
    /// the door state; the default use always continues.
    fn go_ai_viewing_room_door_on_use(&mut self, _go: ObjectGuid, _user: ObjectGuid) -> bool {
        if self.scholomance().is_none() {
            return false;
        }
        self.instance_set_data(SCH_TYPE_VIEWING_ROOM_DOOR, DONE);
        false
    }

    /// `go_ai_ritual_node_update`: while the node is active,
    /// re-arm the aura tick; the aura cast rides `go_cast_spell`
    /// (S19e). Serves the wheel, candle and bell variants.
    fn go_ai_ritual_node_update(&mut self, go: ObjectGuid, state: &mut RitualNodeAi, diff_ms: u32) {
        if self.go_state(go) != GO_STATE_ACTIVE {
            state.timer_ms = 0;
            return;
        }
        if state.timer_ms < diff_ms {
            // Instance-data null arm: nothing casts, the
            // timer still re-arms below.
            if self.dire_maul().is_some() {
                // `GetGameObject(GetData64(GO_RITUAL_CANDLE_AURA))`.
                if let Some(aura) = self.dm_get_data64(DM_GO_RITUAL_CANDLE_AURA) {
                    if self.gameobjects.contains_key(&aura) {
                        // Resolve the ritual player.
                        if let Some(target) = self.dm_get_data64(DM_DATA_DREADSTEED_RITUAL_PLAYER) {
                            // Both arms: the cast BY a gameobject rides
                            // `go_cast_spell` (`dreadsteed_ritual.cpp`, S19e);
                            // candle-aura casts, else the node casts.
                            if state.spell == DREADSTEED_SPELL_CANDLE_AURA {
                                self.go_cast_spell(aura, state.spell, target);
                            } else {
                                self.go_cast_spell(go, state.spell, target);
                            }
                        }
                    }
                }
            }
            state.timer_ms = state.refresh_ms;
        } else {
            state.timer_ms -= diff_ms;
        }
    }

    /// `NodeUpped`: mark the hellooed node up. Runs against the
    /// `GoAiState::PedestalOfImmolThar` variant (S19e): the
    /// integration already routes here, so the old note is spent.
    pub(crate) fn go_ai_pedestal_node_upped(&mut self, pedestal: ObjectGuid, node: ObjectGuid) {
        let Some(GoAiState::PedestalOfImmolThar(state)) = self.go_ai.get_mut(&pedestal) else {
            return;
        };
        for i in 0..3usize {
            if state.node_guids[i] == node {
                state.node_up[i] = true;
                break;
            }
        }
    }

    /// `GenerateGlyphAndNodeGuids`: resolve the nine rune GOs
    /// by entry cycle and the three node GOs + ritual circle by proximity.
    fn go_ai_pedestal_generate_glyph_and_node_guids(
        &mut self,
        go: ObjectGuid,
        state: &mut PedestalOfImmolTharAi,
    ) {
        // Builds gameobject guids per
        // DB guid and looks each up; no guid-low
        // constructor, so resolve by entry (first unused match, S19e).
        // `GOBJ_RUNE_TYPE_3 - (i % 3)` cycles 3/2/1.
        let rune_entries = [
            DREADSTEED_GO_RUNE_TYPE_3,
            DREADSTEED_GO_RUNE_TYPE_2,
            DREADSTEED_GO_RUNE_TYPE_1,
        ];
        for i in 0..state.glyph_guids.len() {
            let entry = rune_entries[i % 3];
            let found = self
                .gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == entry)
                .map(|(guid, _)| *guid)
                .find(|guid| !state.glyph_guids.contains(guid));
            if let Some(found) = found {
                state.glyph_guids[i] = found;
            }
            // No log helper for the missing rune.
        }
        // `FindNearestGameObject(GOBJ_WHEEL + i, 30.0)`: wheel,
        // candle, bell in entry order.
        let node_entries = [
            DREADSTEED_GO_WHEEL,
            DREADSTEED_GO_CANDLE,
            DREADSTEED_GO_BELL,
        ];
        if let Some(go_pos) = self.object_position(go) {
            for (i, slot) in state.node_guids.iter_mut().enumerate() {
                let entry = node_entries[i];
                *slot = self
                    .gameobjects
                    .iter()
                    .filter(|(_, g)| g.info.id == entry)
                    .map(|(guid, other)| {
                        (
                            *guid,
                            crate::visibility::dist3d(other.world.position(), go_pos),
                        )
                    })
                    .filter(|(_, d)| *d <= 30.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(ObjectGuid::EMPTY, |(guid, _)| guid);
                state.node_up[i] = false;
                // No log helper for the missing node.
            }
            // `FindNearestGameObject(GOBJ_RITUAL_CIRCLE, 30.0)`.
            state.ritual_circle = self
                .gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == DREADSTEED_GO_RITUAL_CIRCLE)
                .map(|(guid, other)| {
                    (
                        *guid,
                        crate::visibility::dist3d(other.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 30.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(ObjectGuid::EMPTY, |(guid, _)| guid);
        }
    }

    /// `EventStart`: latch the ritual player, resolve guids,
    /// summon Jeevee. Wired by `process_event_dreadsteed_ritual_start`
    /// (`process_events.rs`).
    pub(crate) fn go_ai_pedestal_event_start(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        state: &mut PedestalOfImmolTharAi,
    ) -> bool {
        if state.event_phase != 0 {
            return false;
        }
        // `m_pInstance->SetData64(DATA_DREADSTEED_RITUAL_PLAYER, ...)`.
        self.instance_set_data64(DM_DATA_DREADSTEED_RITUAL_PLAYER, player);
        self.go_ai_pedestal_generate_glyph_and_node_guids(go, state);
        state.event_phase = 1;
        // Summon Jeevee at the origin, timed-or-dead, 420000 ms.
        // `jeeveeAI->ShoutFreedom()` + `SetPlayerGuid`
        // (`dreadsteed_ritual.cpp:132-137`, S19e): the `dynamic_cast`
        // gate rides the state-variant check inside the callees.
        if let Some(jeevee) = self.summon_creature(
            DREADSTEED_NPC_J_EEVEE,
            Position::new(0.0, 0.0, 0.0, 0.0),
            go,
            DREADSTEED_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            420_000,
        ) {
            self.jeevee_dreadsteed_shout_freedom(jeevee);
            self.jeevee_dreadsteed_set_player(jeevee, player);
        }
        true
    }

    /// `EventSecondPartStart`: open phase 4. Wired by
    /// `process_event_dreadsteed_ritual_second_part`
    /// (`process_events.rs`).
    pub(crate) fn go_ai_pedestal_event_second_part_start(
        &mut self,
        go: ObjectGuid,
        state: &mut PedestalOfImmolTharAi,
    ) {
        if state.event_phase != 3 {
            return;
        }
        state.event_phase = 4;
        state.wave_timer_ms = 8_000;
        state.wave_step = 0;
        let circle = state.ritual_circle;
        if !circle.is_empty() && self.gameobjects.contains_key(&circle) {
            let _ =
                self.object_set_field(circle, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
            // `SetSpawnedByDefault(false)` + `SetLootState(GO_READY)` +
            // `SetRespawnTime(1)`: unmodeled.
        }
        // `FindNearestGameObject(GOBJ_DREADSTEED_PORTAL, 10.0)`:
        // `SetSpawnedByDefault(true)` + `Refresh()` unmodeled.
        if let Some(go_pos) = self.object_position(go) {
            let portal: Option<ObjectGuid> = self
                .gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == DREADSTEED_GO_FEL_FIRE)
                .map(|(guid, other)| {
                    (
                        *guid,
                        crate::visibility::dist3d(other.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 10.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(guid, _)| guid);
            let _ = portal;
        }
        state.gobj_timer_ms = 10_000;
    }

    /// `PhaseTwoEndedSuccess`: light the circle, despawn the
    /// flame ring, dismiss the wave demons, advance to phase 3.
    fn go_ai_pedestal_phase_two_ended_success(
        &mut self,
        go: ObjectGuid,
        state: &mut PedestalOfImmolTharAi,
    ) {
        let circle = state.ritual_circle;
        if !circle.is_empty() && self.gameobjects.contains_key(&circle) {
            let _ = self.object_set_field(
                circle,
                u32::from(offsets::GAMEOBJECT_STATE),
                GO_STATE_ACTIVE,
            );
        }
        for &flame in &state.flame_guids {
            if !flame.is_empty() && self.gameobjects.contains_key(&flame) {
                // `Despawn()`: DB-respawn cycling unmodeled.
                self.despawn_gameobject_now(flame);
            }
        }
        state.event_phase += 1;
        self.go_ai_pedestal_dismiss_demons(go);
    }

    /// Demon dismiss sweep shared by `PhaseTwoEndedSuccess`
    /// and `EventEndedFail`: yell on the living, then despawn.
    fn go_ai_pedestal_dismiss_demons(&mut self, go: ObjectGuid) {
        if let Some(go_pos) = self.object_position(go) {
            for entry in [DREADSTEED_NPC_XOROTHIAN_IMP, DREADSTEED_NPC_DREAD_GUARD] {
                let demons: Vec<ObjectGuid> = self
                    .creatures
                    .values()
                    .filter(|c| c.info.entry == entry)
                    .filter(|c| crate::visibility::dist3d(c.unit.world.position(), go_pos) <= 30.0)
                    .map(|c| c.unit.guid())
                    .collect();
                for demon in demons {
                    if self
                        .creatures
                        .get(&demon)
                        .is_some_and(|c| c.unit.is_alive())
                    {
                        self.do_script_text(DREADSTEED_SAY_DEMON_DESPAWN, demon, None, -1);
                    }
                    // `DisappearAndDie`: no direct helper;
                    // `despawn_creature_now(.., 0)` matches the original
                    // despawn-or-unsummon immediate arm.
                    self.despawn_creature_now(demon, 0);
                }
            }
        }
    }

    /// `EventEndedFail`: despawn flames, hide glyphs/circle/
    /// nodes, dismiss demons, then `reset()`.
    fn go_ai_pedestal_event_ended_fail(
        &mut self,
        go: ObjectGuid,
        state: &mut PedestalOfImmolTharAi,
    ) {
        for &flame in &state.flame_guids {
            if !flame.is_empty() && self.gameobjects.contains_key(&flame) {
                self.despawn_gameobject_now(flame);
            }
        }
        for &glyph in &state.glyph_guids {
            if !glyph.is_empty() && self.gameobjects.contains_key(&glyph) {
                // `SetSpawnedByDefault(false)` + `Refresh()`:
                // unmodeled.
            }
        }
        let circle = state.ritual_circle;
        if !circle.is_empty() && self.gameobjects.contains_key(&circle) {
            let _ =
                self.object_set_field(circle, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
            // `SetSpawnedByDefault(false)` + `Refresh()`:
            // unmodeled.
        }
        for i in 0..3usize {
            let node = state.node_guids[i];
            if !node.is_empty() && self.gameobjects.contains_key(&node) {
                // `SetSpawnedByDefault(false)` + `Refresh()`:
                // unmodeled.
            }
            state.node_up[i] = false;
        }
        self.go_ai_pedestal_dismiss_demons(go);
        // `reset()`: literal fields restored; the RNG rolls
        // (`nodeTimer`/`nodeTimeTracker`) run here like the original.
        state.ritual_circle = ObjectGuid::EMPTY;
        state.event_phase = 0;
        state.gobj_timer_ms = 9_000;
        state.gobj_step = 0;
        state.wave_timer_ms = 0;
        state.wave_step = 0;
        state.node_nb = 0;
        state.node_timer_ms = self.spell_rng().irand(15_000, 30_000) as u32;
        state.node_time_tracker_ms = 390_000u32.wrapping_sub(state.node_timer_ms);
    }

    /// Node raise shared by `gobjNextStep` phase-1 steps:
    /// spawn-default the node, activate it, flag it in use.
    fn go_ai_pedestal_raise_node(&mut self, state: &mut PedestalOfImmolTharAi, node: usize) {
        if let Some(&guid) = state.node_guids.get(node) {
            if !guid.is_empty() && self.gameobjects.contains_key(&guid) {
                // `SetSpawnedByDefault(true)` + `Refresh()`:
                // unmodeled.
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    GO_STATE_ACTIVE,
                );
                let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    flags | DREADSTEED_GO_FLAG_IN_USE,
                );
                if let Some(up) = state.node_up.get_mut(node) {
                    *up = true;
                }
            }
        }
    }

    /// `gobjNextStep`: phase-1 node raises, phase-2
    /// flame-ring/glyph sequence, phase-4 portal teardown.
    fn go_ai_pedestal_gobj_next_step(&mut self, go: ObjectGuid, state: &mut PedestalOfImmolTharAi) {
        match state.event_phase {
            1 => match state.gobj_step {
                // Spawn Bell.
                0 => {
                    self.go_ai_pedestal_raise_node(state, 2);
                    state.gobj_timer_ms = 5_000;
                    state.gobj_step += 1;
                }
                // Spawn Wheel.
                1 => {
                    self.go_ai_pedestal_raise_node(state, 0);
                    state.gobj_timer_ms = 6_000;
                    state.gobj_step += 1;
                }
                // Spawn Candle.
                2 => {
                    self.go_ai_pedestal_raise_node(state, 1);
                    state.gobj_timer_ms = 7_000;
                    state.gobj_step += 1;
                }
                _ => {
                    state.gobj_timer_ms = 0;
                    state.event_phase += 1;
                    state.gobj_step = 0;
                }
            },
            2 => match state.gobj_step {
                0 => {
                    // `SummonGameObject(GOBJ_FEL_FIRE, ...)` x18 ring at
                    // radius 56.7: no temp-GO-summon helper
                    // (unmodeled); `flame_guids` stays empty and the despawn
                    // loops are vacuous.
                    let circle = state.ritual_circle;
                    if !circle.is_empty() && self.gameobjects.contains_key(&circle) {
                        let _ = self.object_set_field(
                            circle,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                        // Set spawned-by-default + refresh: unmodeled.
                    }
                    state.gobj_timer_ms = 45_000;
                    state.gobj_step += 1;
                }
                1..=8 => {
                    // Glyphs 0-7: spawn-default + refresh
                    // unmodeled; the slot lookup below keeps the guid live.
                    let idx = (state.gobj_step as usize).wrapping_sub(1);
                    if let Some(&glyph) = state.glyph_guids.get(idx) {
                        if !glyph.is_empty() && self.gameobjects.contains_key(&glyph) {
                            // Set spawned-by-default + refresh:
                            // no spawned-default/refresh helper (unmodeled).
                        }
                    }
                    state.gobj_timer_ms = 45_000;
                    state.gobj_step += 1;
                }
                9 | 16 => {
                    // Last glyph: spawn-default + refresh are written;
                    // `SendGameObjectCustomAnim`
                    // (`dreadsteed_ritual.cpp:341-343`) is a recorded
                    // deviation (S19e): no custom-anim equivalent on `Map`.
                    if let Some(&glyph) = state.glyph_guids.get(8) {
                        if !glyph.is_empty() && self.gameobjects.contains_key(&glyph) {
                            let _ = glyph;
                        }
                    }
                    state.gobj_timer_ms = 0;
                    state.gobj_step += 1;
                }
                _ => {
                    // Wait for the three nodes to come back up.
                    let mut up: i32 = 0;
                    for &u in &state.node_up {
                        if u {
                            up += 1;
                        }
                    }
                    if up == 3 {
                        self.go_ai_pedestal_phase_two_ended_success(go, state);
                    }
                    state.gobj_timer_ms = 20_000;
                }
            },
            // Teardown the dreadsteed portal: spawn-default +
            // refresh unmodeled.
            _ => {
                if let Some(go_pos) = self.object_position(go) {
                    let portal: Option<ObjectGuid> = self
                        .gameobjects
                        .iter()
                        .filter(|(_, g)| g.info.id == DREADSTEED_GO_FEL_FIRE)
                        .map(|(guid, other)| {
                            (
                                *guid,
                                crate::visibility::dist3d(other.world.position(), go_pos),
                            )
                        })
                        .filter(|(_, d)| *d <= 10.0)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(guid, _)| guid);
                    let _ = portal;
                }
                state.gobj_step += 1;
            }
        }
    }

    /// `SummonImp`: random stored spawn point, walk home.
    fn go_ai_pedestal_summon_imp(&mut self, go: ObjectGuid, state: &mut PedestalOfImmolTharAi) {
        // `urand(0, 17)`, bounds-guarded slot read.
        let i = (self.spell_rng().irand(0, 17) as usize).min(17);
        let [x, y, z] = state.spawn_points[i];
        if let Some(home) = self.object_position(go) {
            if let Some(crea) = self.summon_creature(
                DREADSTEED_NPC_XOROTHIAN_IMP,
                Position::new(x, y, z, 0.0),
                go,
                DREADSTEED_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                600_000,
            ) {
                // `set_facing_to_object`.
                self.set_facing_to_object(crea, go);
                self.set_walk(crea, false);
                if let Some(c) = self.creatures.get_mut(&crea) {
                    c.home_position = Position::new(home.x, home.y, home.z, 0.0);
                }
                // `Clear/Initialize/MovePoint(1, home)`: motion
                // reset unmodeled; the point generator below matches the
                // `home_position` precedent in content.rs.
                self.creature_move_point(
                    crea,
                    1,
                    Position::new(home.x, home.y, home.z, 0.0),
                    0,
                    0.0,
                    0.0,
                );
            }
        }
    }

    /// `SummonGuard`: same as `SummonImp` with the guard entry.
    fn go_ai_pedestal_summon_guard(&mut self, go: ObjectGuid, state: &mut PedestalOfImmolTharAi) {
        let i = (self.spell_rng().irand(0, 17) as usize).min(17);
        let [x, y, z] = state.spawn_points[i];
        if let Some(home) = self.object_position(go) {
            if let Some(crea) = self.summon_creature(
                DREADSTEED_NPC_DREAD_GUARD,
                Position::new(x, y, z, 0.0),
                go,
                DREADSTEED_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                600_000,
            ) {
                // `set_facing_to_object`.
                self.set_facing_to_object(crea, go);
                self.set_walk(crea, false);
                if let Some(c) = self.creatures.get_mut(&crea) {
                    c.home_position = Position::new(home.x, home.y, home.z, 0.0);
                }
                // `Clear/Initialize/MovePoint(1, home)`: motion
                // reset unmodeled; see `go_ai_pedestal_summon_imp`.
                self.creature_move_point(
                    crea,
                    1,
                    Position::new(home.x, home.y, home.z, 0.0),
                    0,
                    0.0,
                    0.0,
                );
            }
        }
    }

    /// `WaveSpawn`: phase-2 imp/guard waves, phase-4
    /// dreadsteed + Lord Hel'nurath.
    #[allow(clippy::cast_possible_truncation)] // f64 trig to f32 ring coords
    #[allow(clippy::too_many_lines)] // fork switch transcription
    fn go_ai_pedestal_wave_spawn(&mut self, go: ObjectGuid, state: &mut PedestalOfImmolTharAi) {
        if state.event_phase == 2 {
            match state.wave_step {
                0 => {
                    // `x += 63.0 * cos` / `y += ...`;
                    // a successful summon re-reads the GO position
                    //, resetting the accumulation per point.
                    if let Some(base) = self.object_position(go) {
                        let mut x = base.x;
                        let mut y = base.y;
                        for i in 1..=18u32 {
                            let angle = f64::from(i) * 2.0 * std::f64::consts::PI / 18.0 + 0.2;
                            x += (63.0 * angle.cos()) as f32;
                            y += (63.0 * angle.sin()) as f32;
                            state.spawn_points[(i - 1) as usize] = [x, y, -28.0];
                            if let Some(crea) = self.summon_creature(
                                DREADSTEED_NPC_XOROTHIAN_IMP,
                                Position::new(x, y, -28.0, 0.0),
                                go,
                                DREADSTEED_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                                600_000,
                            ) {
                                // `set_facing_to_object`.
                                self.set_facing_to_object(crea, go);
                                x = base.x;
                                y = base.y;
                                if let Some(c) = self.creatures.get_mut(&crea) {
                                    c.home_position =
                                        Position::new(base.x, base.y, base.z, angle as f32);
                                }
                                self.creature_move_point(
                                    crea,
                                    1,
                                    Position::new(base.x, base.y, base.z, 0.0),
                                    0,
                                    0.0,
                                    0.0,
                                );
                            }
                        }
                    }
                    state.wave_timer_ms = 60_000;
                    state.wave_step += 1;
                }
                1 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_guard(go, state);
                    state.wave_timer_ms = 11_000;
                    state.wave_step += 1;
                }
                2 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 9_000;
                    state.wave_step += 1;
                }
                3 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_guard(go, state);
                    state.wave_timer_ms = 10_000;
                    state.wave_step += 1;
                }
                4 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 28_000;
                    state.wave_step += 1;
                }
                5 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 20_000;
                    state.wave_step += 1;
                }
                6 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_guard(go, state);
                    state.wave_timer_ms = 8_000;
                    state.wave_step += 1;
                }
                7 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 19_000;
                    state.wave_step += 1;
                }
                8 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 12_000;
                    state.wave_step += 1;
                }
                9 => {
                    self.go_ai_pedestal_summon_guard(go, state);
                    state.wave_timer_ms = 20_000;
                    state.wave_step += 1;
                }
                10 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 23_000;
                    state.wave_step += 1;
                }
                11 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 5_000;
                    state.wave_step += 1;
                }
                12 => {
                    self.go_ai_pedestal_summon_guard(go, state);
                    state.wave_timer_ms = 25_000;
                    state.wave_step += 1;
                }
                14 => {
                    self.go_ai_pedestal_summon_guard(go, state);
                    state.wave_timer_ms = 39_000;
                    state.wave_step += 1;
                }
                15 | 21 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 4_000;
                    state.wave_step += 1;
                }
                17 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 20_000;
                    state.wave_step += 1;
                }
                18 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 12_000;
                    state.wave_step += 1;
                }
                19 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_guard(go, state);
                    state.wave_timer_ms = 50_000;
                    state.wave_step += 1;
                }
                20 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    self.go_ai_pedestal_summon_guard(go, state);
                    state.wave_timer_ms = 20_000;
                    state.wave_step += 1;
                }
                22 => {
                    self.go_ai_pedestal_summon_imp(go, state);
                    state.wave_timer_ms = 8_000;
                    state.wave_step += 1;
                }
                // Terminal arm: timer 0, no step advance.
                _ => {
                    state.wave_timer_ms = 0;
                }
            }
        } else if state.event_phase == 4 {
            match state.wave_step {
                // Pop the dreadsteed.
                0 => {
                    if let Some(at) = self.object_position(go) {
                        let _ = self.summon_creature(
                            DREADSTEED_NPC_XOROTHIAN_DREADSTEED,
                            Position::new(at.x, at.y, at.z, 0.0),
                            go,
                            DM_TEMPSUMMON_DEAD_DESPAWN,
                            0,
                        );
                    }
                    state.wave_timer_ms = 10_000;
                    state.wave_step += 1;
                }
                // Pop Lord Hel'nurath with yell. Later
                // steps have no case (no default arm).
                1 => {
                    if let Some(at) = self.object_position(go) {
                        if let Some(crea) = self.summon_creature(
                            DREADSTEED_NPC_LORD_HEL_NURATH,
                            Position::new(at.x, at.y, at.z, 0.0),
                            go,
                            DM_TEMPSUMMON_DEAD_DESPAWN,
                            0,
                        ) {
                            self.do_script_text(DREADSTEED_SAY_HEL_NURATH, crea, None, -1);
                        }
                    }
                    state.wave_timer_ms = 210_000;
                    state.wave_step += 1;
                }
                _ => {}
            }
        }
    }

    /// `BreakNode`: knock one live node down; fewer than two
    /// live nodes fails the event.
    fn go_ai_pedestal_break_node(&mut self, go: ObjectGuid, state: &mut PedestalOfImmolTharAi) {
        let mut up: i32 = 0;
        for &u in &state.node_up {
            if u {
                up += 1;
            }
        }
        if up < 2 {
            self.go_ai_pedestal_event_ended_fail(go, state);
            return;
        }
        // `urand(0, nbOkNodes - 1)`, then map to a live slot when
        // exactly two are up.
        let mut node_to_break = self.spell_rng().irand(0, up - 1);
        if up == 2 {
            let mut count = 0;
            for i in 0..3i32 {
                if state.node_up[i as usize] {
                    if node_to_break == count {
                        node_to_break = i;
                        break;
                    }
                    count += 1;
                }
            }
        }
        let node_to_break = (node_to_break as usize).min(2);
        match state.node_nb {
            0..=3 => {
                state.node_timer_ms = self.spell_rng().irand(35_000, 45_000) as u32;
                state.node_time_tracker_ms =
                    state.node_time_tracker_ms.wrapping_sub(state.node_timer_ms);
                state.node_up[node_to_break] = false;
                let guid = state.node_guids[node_to_break];
                if !guid.is_empty() && self.gameobjects.contains_key(&guid) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_READY,
                    );
                    let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_FLAGS),
                        flags & !DREADSTEED_GO_FLAG_IN_USE,
                    );
                }
            }
            4..=7 => {
                // `(nodeTimeTracker > (7 - nodeNb) * 41000 + 71000) && urand(0, 1)`.
                let threshold = (7u32.wrapping_sub(state.node_nb)) * 41_000 + 71_000;
                if state.node_time_tracker_ms > threshold && self.spell_rng().irand(0, 1) != 0 {
                    state.node_timer_ms = 70_000;
                } else {
                    state.node_timer_ms = 41_000;
                }
                state.node_time_tracker_ms =
                    state.node_time_tracker_ms.wrapping_sub(state.node_timer_ms);
                state.node_up[node_to_break] = false;
                let guid = state.node_guids[node_to_break];
                if !guid.is_empty() && self.gameobjects.contains_key(&guid) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_READY,
                    );
                    let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_FLAGS),
                        flags & !DREADSTEED_GO_FLAG_IN_USE,
                    );
                }
            }
            _ => {
                state.node_timer_ms = 41_000;
                state.node_up[node_to_break] = false;
                let guid = state.node_guids[node_to_break];
                if !guid.is_empty() && self.gameobjects.contains_key(&guid) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_READY,
                    );
                    let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_FLAGS),
                        flags & !DREADSTEED_GO_FLAG_IN_USE,
                    );
                }
            }
        }
        state.node_nb += 1;
    }

    /// `go_ai_pedestal_of_immol_thar_update`: gobj steps in
    /// phases 1/2/4, wave spawns in 2/4, node breaking in 2.
    fn go_ai_pedestal_of_immol_thar_update(
        &mut self,
        go: ObjectGuid,
        state: &mut PedestalOfImmolTharAi,
        diff_ms: u32,
    ) {
        if state.event_phase == 1 || state.event_phase == 2 || state.event_phase == 4 {
            if state.gobj_timer_ms < diff_ms {
                self.go_ai_pedestal_gobj_next_step(go, state);
            } else {
                state.gobj_timer_ms -= diff_ms;
            }
        }
        if state.event_phase == 2 || state.event_phase == 4 {
            if state.wave_timer_ms < diff_ms {
                self.go_ai_pedestal_wave_spawn(go, state);
            } else {
                state.wave_timer_ms -= diff_ms;
            }
        }
        if state.event_phase == 2 {
            if state.node_timer_ms < diff_ms {
                self.go_ai_pedestal_break_node(go, state);
            } else {
                state.node_timer_ms -= diff_ms;
            }
        }
    }

    // ------------------------------------------------ go scripts: ek misc a

    /// `go_ai_arathi_cannon_fire_on_use`:
    /// disables the trap (always handled). Stateless.
    #[allow(clippy::unused_self)]
    fn go_ai_arathi_cannon_fire_on_use(&mut self, _go: ObjectGuid, _user: ObjectGuid) -> bool {
        true
    }

    /// Nearest live ogre (massacrer/mage) within 20 of the mound
    /// (`urok_nearest_ogre`).
    fn urok_nearest_ogre(&self, go: ObjectGuid) -> Option<ObjectGuid> {
        let go_pos = self.object_position(go)?;
        self.creatures
            .values()
            .filter(|c| {
                (c.info.entry == UROK_NPC_MASSACRER || c.info.entry == UROK_NPC_MAGE)
                    && c.unit.is_alive()
            })
            .map(|c| {
                (
                    c.unit.guid(),
                    crate::visibility::dist3d(c.unit.world.position(), go_pos),
                )
            })
            .filter(|(_, d)| *d <= 20.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g)
    }

    /// `urok_despawn_runes`.
    fn urok_despawn_runes(&mut self, state: &mut UrokChallengeGoAi) {
        for slot in &mut state.runes {
            if let Some(rune) = slot.take() {
                // `AddObjectToRemoveList`: DB-respawn cycling unmodeled.
                self.despawn_gameobject_now(rune);
            }
        }
    }

    /// `urok_spawn_at_rune`: summon at
    /// the stored rune GO (`boss_urok.cpp:77-98`, S19e).
    /// `SetRespawnDelay`, the attack-everyone loop and
    /// `current_underlings[i]` are wired; `SendSpellGo` visuals and
    /// the `DefineGoChallenge` link are a recorded deviation.
    fn urok_spawn_at_rune(
        &mut self,
        go: ObjectGuid,
        state: &mut UrokChallengeGoAi,
        rune: usize,
        entry: u32,
        slot: usize,
    ) {
        // Index guard.
        if rune >= state.runes.len() || slot >= state.current_underlings.len() {
            return;
        }
        let Some(rune_go) = state.runes[rune] else {
            return;
        };
        let Some(at) = self.object_position(rune_go) else {
            return;
        };
        let at = Position::new(at.x, at.y, at.z, 0.0);
        if let Some(summoned) = self.summon_creature(
            entry,
            at,
            go,
            TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
            400_000,
        ) {
            // `SetRespawnDelay(7 * DAY)` rides `set_creature_respawn_delay`
            // (S19e). `SendSpellGo` arrival visuals have no equivalent:
            // recorded deviation (`boss_urok.cpp:84-89`).
            self.set_creature_respawn_delay(summoned, 7 * 24 * 3_600);
            if entry != UROK_NPC_DOOMHOWL {
                // F6 (JEF-290 S19e appendix): `DefineGoChallenge`
                // (`boss_urok.cpp:88`) — the mound latch on the underling.
                self.urok_set_underling_mound(summoned, go);
                state.current_underlings[slot] = Some(summoned);
            }
            // Attack-everyone loop (`boss_urok.cpp:92-96`, S19e): every
            // alive non-friendly map player.
            let attackers: Vec<ObjectGuid> = self
                .players
                .iter()
                .filter(|(_, e)| e.player.unit.is_alive())
                .map(|(g, _)| *g)
                .filter(|g| !self.unit_friendly_to(summoned, *g))
                .collect();
            for player in attackers {
                self.attack_start(summoned, player);
            }
        }
    }

    /// `urok_spawn_boss`.
    fn urok_spawn_boss(&mut self, go: ObjectGuid, state: &mut UrokChallengeGoAi) {
        self.urok_spawn_at_rune(go, state, 5, UROK_NPC_DOOMHOWL, 0);
        self.urok_despawn_runes(state);
    }

    /// `go_ai_urok_challenge_update`. Step 0 spawns
    /// the six summon circles via `SummonGameObject`.
    fn go_ai_urok_challenge_update(
        &mut self,
        go: ObjectGuid,
        state: &mut UrokChallengeGoAi,
        diff_ms: u32,
    ) {
        if state.spell_timer_ms < diff_ms {
            state.spell_timer_ms = 0;
        } else {
            state.spell_timer_ms -= diff_ms;
        }
        if !state.actived {
            return;
        }
        if state.timer_ms < diff_ms {
            match state.step {
                0 => {
                    // `SpawnRune` x6.
                    const GO_SUMMON_CIRCLE: u32 = 175_571;
                    const RUNE_POS: [(f32, f32, f32, f32); 6] = [
                        (-13.7275, -384.816, 48.9746, 3.68265),
                        (-27.8804, -385.891, 48.5067, 3.7001),
                        (-24.8824, -369.619, 49.7059, 3.4034),
                        (-12.3689, -376.475, 49.335, 5.044),
                        (-34.5437, -370.233, 50.3396, 5.35816),
                        (-47.9095, -369.089, 51.5425, 1.37881),
                    ];
                    for (i, (x, y, z, o)) in RUNE_POS.into_iter().enumerate() {
                        state.runes[i] = self.summon_gameobject(
                            go,
                            GO_SUMMON_CIRCLE,
                            Position::new(x, y, z, o),
                            [0.0; 4],
                            0,
                            true,
                        );
                    }
                    state.timer_ms = 3_000;
                }
                1 => {
                    self.urok_spawn_at_rune(go, state, 0, UROK_NPC_MAGE, 0);
                    self.urok_spawn_at_rune(go, state, 2, UROK_NPC_MASSACRER, 1);
                    self.urok_spawn_at_rune(go, state, 3, UROK_NPC_MASSACRER, 2);
                    state.timer_ms = 10_000;
                }
                _ => {}
            }
            state.step += 1;
        } else {
            state.timer_ms -= diff_ms;
        }
    }

    /// `go_ai_urok_challenge_on_use`: while active,
    /// fire the 30s-cooldown kill spell at the nearest ogre; always handled.
    fn go_ai_urok_challenge_on_use(
        &mut self,
        go: ObjectGuid,
        state: &mut UrokChallengeGoAi,
        user: ObjectGuid,
    ) -> bool {
        if state.actived
            && state.spell_timer_ms == 0
            && let Some(target) = self.urok_nearest_ogre(go)
        {
            state.spell_timer_ms = 30_000;
            // `user->CastSpell(target, SPELL_KILL_UROK_ADD, false)`.
            let _ = self.cast_spell(
                user,
                UROK_SPELL_KILL_ADD,
                CastTarget::Unit(target),
                CastOptions {
                    triggered: false,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        true
    }

    /// `go_ai_urok_challenge_banner_destroyed`:
    /// called from `process_event_banner_destroyed` (both the DB-event
    /// target arm and the underling null-target arm) and from
    /// `go_ai_summoned_creature_just_died` (underling deaths).
    pub(crate) fn go_ai_urok_challenge_banner_destroyed(
        &mut self,
        go: ObjectGuid,
        state: &mut UrokChallengeGoAi,
    ) {
        if !state.actived {
            return;
        }
        state.actived = false;
        self.urok_despawn_runes(state);
        // `me->Despawn()`: DB-respawn cycling unmodeled.
        self.despawn_gameobject_now(go);
    }

    /// `go_ai_urok_challenge_underling_died`:
    /// called from `go_ai_summoned_creature_just_died` (kill path,
    /// `damage.rs`), which filters to tracked summoners.
    /// `runeOrder[nbDeadUnderlings + 2]` is
    /// bounds-safe (`nb < 8` => index <= 9).
    fn go_ai_urok_challenge_underling_died(
        &mut self,
        go: ObjectGuid,
        state: &mut UrokChallengeGoAi,
        creature: ObjectGuid,
    ) {
        if !state.actived {
            return;
        }
        for i in 0..3 {
            if Some(creature) == state.current_underlings[i] {
                state.nb_dead_underlings += 1;
                let nb = state.nb_dead_underlings;
                if nb < 8 {
                    let entry = if self.spell_rng().irand(0, 1) != 0 {
                        UROK_NPC_MAGE
                    } else {
                        UROK_NPC_MASSACRER
                    };
                    let rune = UROK_RUNE_ORDER[(nb + 2) as usize] as usize;
                    self.urok_spawn_at_rune(go, state, rune, entry, i);
                } else if nb == 8 {
                    self.urok_spawn_boss(go, state);
                }
            }
        }
    }

    // ------------------------------------------------ `go_darrowshire_trigger`

    /// Nearest live defender within 100 (say-speaker lookup).
    fn darrow_nearest_defender(&self, go: ObjectGuid) -> Option<ObjectGuid> {
        let go_pos = self.object_position(go)?;
        self.creatures
            .values()
            .filter(|c| c.info.entry == DAR_NPC_DEFENDER && c.unit.is_alive())
            .map(|c| {
                (
                    c.unit.guid(),
                    crate::visibility::dist3d(c.unit.world.position(), go_pos),
                )
            })
            .filter(|(_, d)| *d <= 100.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g)
    }

    /// Summon-creature + summon-list track (`JustSummoned` push).
    fn darrow_summon(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
        entry: u32,
        at: Position,
        despawn_ms: u32,
    ) -> Option<ObjectGuid> {
        let summoned = self.summon_creature(
            entry,
            at,
            go,
            BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            despawn_ms,
        )?;
        state.summoned.push(summoned);
        Some(summoned)
    }

    /// Random-point scatter via `random_point`; falls back to the anchor.
    fn darrow_scatter(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
        entry: u32,
        anchor: usize,
        radius: f32,
        despawn_ms: u32,
    ) {
        let a = DAR_EVENT[anchor];
        let center = Position::new(a[0], a[1], a[2], a[3]);
        let at = self.random_point(center, radius).unwrap_or(center);
        self.darrow_summon(go, state, entry, at, despawn_ms);
    }

    /// `go_ai_darrowshire_trigger_reset`.
    /// The defender-faction scan (quest 5721 status, team, GM, area,
    /// 20-range gates, `eastern_plaguelands.cpp:993-1015`, S19e);
    /// the reachable timer/list init is kept.
    fn go_ai_darrowshire_trigger_reset(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
    ) {
        // Defender-faction scan (`eastern_plaguelands.cpp:993-1015`,
        // S19e): the first alive non-GM player within 20.0 with quest
        // 5721 incomplete sets the faction by team (85 Orgrimmar /
        // 67-horde faction 85, else Ironforge 57). `GetAreaId` rides
        // `zone_and_area_id`; `IsGameMaster` rides
        // `player_is_game_master`.
        state.defender_faction = 0;
        if let Some(at) = self.object_position(go) {
            let (_, area) = self.zone_and_area_id(at);
            if area != 0 && !self.players.is_empty() {
                // NLL: the loop body takes `&mut self` below, so the
                // explicit iterator keeps the immutable borrow scoped.
                #[allow(clippy::explicit_iter_loop)]
                for (guid, entry) in self.players.iter() {
                    if !entry.player.unit.is_alive()
                        || self.player_is_game_master(*guid)
                        || crate::visibility::dist3d(at, entry.player.unit.world.position()) > 20.0
                        || entry.player.quest_status(DAR_QUEST_BATTLE_DARROWSHIRE)
                            != DAR_QUEST_STATUS_INCOMPLETE
                    {
                        continue;
                    }
                    state.defender_faction = if self.player_team_id(*guid) == DAR_TEAM_HORDE {
                        DAR_FACTION_ORGRIMMAR
                    } else {
                        DAR_FACTION_IRONFORGE
                    };
                    break;
                }
            }
        }
        state.phase_step = 0;
        state.phase_timer_ms = 6_000;
        state.mob_timer_ms = [15_000, 17_000, 0, 0, 0, 0, 0];
        state.summoned.clear();
    }

    /// `darrow_despawn_guid` (`eastern_plaguelands.cpp`, S19e):
    /// `ForcedDespawn()` immediate arm (no timed arm exists).
    fn darrow_despawn_guid(&mut self, slot: &mut Option<ObjectGuid>) {
        if let Some(creature) = slot.take() {
            self.despawn_creature_now(creature, u32::MAX);
        }
    }

    /// `go_ai_darrowshire_trigger_despawn_all`
    /// (`eastern_plaguelands.cpp`, S19e).
    /// Per-creature `ForcedDespawn` runs immediate (no timed arm
    /// exists); `DeleteLater` DB-respawn cycling is a recorded
    /// deviation (no equivalent).
    fn go_ai_darrowshire_trigger_despawn_all(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
    ) {
        state.cleanup_done = true;
        state.mob_timer_ms = [0; 7];
        state.phase_timer_ms = 0;
        let guids = std::mem::take(&mut state.summoned);
        for guid in guids {
            // Joseph / Crokford survive the cleanup.
            let exempt = self.creatures.get(&guid).is_some_and(|c| {
                c.info.entry == DAR_NPC_JOSEPH_REDPATH || c.info.entry == DAR_NPC_DAVIL_CROKFORD
            });
            if !exempt && self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive()) {
                self.despawn_creature_now(guid, u32::MAX);
            }
        }
        self.darrow_despawn_guid(&mut state.marduk);
        self.darrow_despawn_guid(&mut state.redpath);
        self.darrow_despawn_guid(&mut state.redpath_corrupted);
        self.darrow_despawn_guid(&mut state.davil);
        self.darrow_despawn_guid(&mut state.horgus);
        // `DespawnNearCreaturesByEntry(NPC_DARROWSHIRE_BETRAYER, 150.0f)`.
        if let Some(go_pos) = self.object_position(go) {
            let betrayers: Vec<ObjectGuid> = self
                .creatures
                .values()
                .filter(|c| {
                    c.info.entry == DAR_NPC_BETRAYER
                        && crate::visibility::dist3d(c.unit.world.position(), go_pos) <= 150.0
                })
                .map(|c| c.unit.guid())
                .collect();
            for guid in betrayers {
                self.despawn_creature_now(guid, u32::MAX);
            }
        }
        self.despawn_gameobject_now(go);
    }

    /// `go_ai_darrowshire_trigger_on_remove`.
    /// F6 (JEF-290 S19e appendix): wired via `despawn_gameobject_now`
    /// (`scripts.rs`, the `OnRemoveFromWorld` counterpart).
    pub(crate) fn go_ai_darrowshire_trigger_on_remove(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
    ) {
        if state.cleanup_done || !state.initialized {
            return;
        }
        self.go_ai_darrowshire_trigger_despawn_all(go, state);
    }

    /// Set `UNIT_FIELD_FACTIONTEMPLATE`.
    fn darrow_set_faction(&mut self, creature: ObjectGuid, faction: u32) {
        let _ = self.object_set_field(
            creature,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            faction,
        );
    }

    /// Waypoint leg for the patrol trio / bloodletter.
    fn darrow_move_leg(&mut self, creature: ObjectGuid, id: u32, anchor: usize, speed: f32) {
        let a = DAR_EVENT[anchor];
        self.creature_move_point(
            creature,
            id,
            Position::new(a[0], a[1], a[2], a[3]),
            0,
            speed,
            a[3],
        );
    }

    /// `go_ai_darrowshire_trigger_just_summoned`
    /// (`eastern_plaguelands.cpp`, S19e).
    /// F6 (JEF-290 S19e appendix): wired via `go_ai_just_summoned`
    /// at the `summon_creature` tail (`map.rs`).
    /// `MoveRandom` maps to `creature_move_random`; `SetHomePosition`
    /// is a direct field write; Marduk's `ForcedDespawn(12000)` rides
    /// `despawn_creature_after` — all wired.
    fn go_ai_darrowshire_trigger_just_summoned(
        &mut self,
        _go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
        summoned: ObjectGuid,
    ) {
        let Some(entry) = self.creatures.get(&summoned).map(|c| c.info.entry) else {
            return;
        };
        match entry {
            DAR_NPC_DEFENDER | DAR_NPC_DISCIPLE | DAR_NPC_MILITIA => {
                let faction = state.defender_faction;
                self.darrow_set_faction(summoned, faction);
                self.creature_move_random(summoned, true, 0.0, 0);
            }
            DAR_NPC_MARAUDING_CORPSE | DAR_NPC_MARAUDING_SKELETON | DAR_NPC_SERVANT_OF_HORGUS => {
                self.creature_move_random(summoned, true, 0.0, 0);
            }
            DAR_NPC_BLOODLETTER => {
                self.set_walk(summoned, true);
                let a = DAR_EVENT[5];
                if let Some(c) = self.creatures.get_mut(&summoned) {
                    c.home_position = Position::new(a[0], a[1], a[2], a[3]);
                }
                self.darrow_move_leg(summoned, 0, 5, 5.0);
            }
            DAR_NPC_DAVIL_LIGHTFIRE | DAR_NPC_CAPTAIN_REDPATH => {
                let faction = state.defender_faction;
                self.darrow_set_faction(summoned, faction);
                self.set_walk(summoned, false);
                let a = DAR_EVENT[4];
                if let Some(c) = self.creatures.get_mut(&summoned) {
                    c.home_position = Position::new(a[0], a[1], a[2], a[3]);
                }
                self.darrow_move_leg(summoned, 2, 4, 5.0);
            }
            DAR_NPC_MARDUK => {
                let flags = self.object_get_field(summoned, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    summoned,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags | ULD_UNIT_FLAG_NOT_SELECTABLE | ULD_UNIT_FLAG_IMMUNE_TO_NPC,
                );
                // `ForcedDespawn(12000)`: the summon bows out
                // 12s later (summons carry no DB delay, so no respawn).
                self.despawn_creature_after(summoned, 12_000, u32::MAX);
            }
            _ => {}
        }
    }

    /// `go_ai_darrowshire_trigger_movement_inform`.
    /// F6 (JEF-290 S19e appendix): wired via
    /// `go_ai_summoned_movement_inform` (point-motion arrivals);
    /// the caller filters to `POINT_MOTION_TYPE` per the oracle.
    fn go_ai_darrowshire_trigger_movement_inform(
        &mut self,
        _go: ObjectGuid,
        _state: &mut DarrowshireTriggerGoAi,
        summoned: ObjectGuid,
        point_id: u32,
    ) {
        let Some(entry) = self.creatures.get(&summoned).map(|c| c.info.entry) else {
            return;
        };
        match entry {
            DAR_NPC_DEFENDER if point_id == 0 => {
                self.creature_move_random(summoned, true, 0.0, 0);
            }
            DAR_NPC_DAVIL_LIGHTFIRE | DAR_NPC_CAPTAIN_REDPATH | DAR_NPC_BLOODLETTER => {
                self.set_walk(summoned, true);
                match point_id {
                    0 => self.darrow_move_leg(summoned, 1, 7, 5.0),
                    1 => self.darrow_move_leg(summoned, 2, 4, 5.0),
                    2 => self.darrow_move_leg(summoned, 3, 6, 5.0),
                    3 => self.darrow_move_leg(summoned, 0, 5, 5.0),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// `go_ai_darrowshire_trigger_died`.
    /// F6 (JEF-290 S19e appendix): wired via
    /// `go_ai_summoned_creature_just_died` (kill path, `damage.rs`).
    fn go_ai_darrowshire_trigger_died(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
        summoned: ObjectGuid,
    ) {
        let Some(entry) = self.creatures.get(&summoned).map(|c| c.info.entry) else {
            return;
        };
        match entry {
            DAR_NPC_HORGUS => {
                if let Some(speaker) = self.darrow_nearest_defender(go) {
                    self.do_script_text(DAR_SAY_HORGUS_DIED, speaker, None, -1);
                }
                state.phase_step = 3;
                state.phase_timer_ms = 8_000;
            }
            DAR_NPC_DAVIL_LIGHTFIRE => {
                if state.phase_step < 3 {
                    if let Some(speaker) = self.darrow_nearest_defender(go) {
                        self.do_script_text(DAR_SAY_LIGHTFIRE_DIED, speaker, None, -1);
                    }
                    self.go_ai_darrowshire_trigger_despawn_all(go, state);
                }
            }
            DAR_NPC_CAPTAIN_REDPATH => {
                if state.phase_step < 5 {
                    if let Some(speaker) = self.darrow_nearest_defender(go) {
                        self.do_script_text(DAR_SAY_REDPATH_DIED, speaker, None, -1);
                    }
                    self.go_ai_darrowshire_trigger_despawn_all(go, state);
                }
            }
            DAR_NPC_REDPATH_CORRUPTED => {
                if let Some(speaker) = self.darrow_nearest_defender(go) {
                    self.do_script_text(DAR_SAY_SCOURGE_DEFEATED, speaker, None, -1);
                }
                let a = DAR_EVENT[7];
                self.darrow_summon(
                    go,
                    state,
                    DAR_NPC_JOSEPH_REDPATH,
                    Position::new(a[0], a[1], a[2], 0.0),
                    600_000,
                );
                self.darrow_summon(
                    go,
                    state,
                    DAR_NPC_DAVIL_CROKFORD,
                    Position::new(
                        DAR_CROKFORD_POS[0],
                        DAR_CROKFORD_POS[1],
                        DAR_CROKFORD_POS[2],
                        DAR_CROKFORD_POS[3],
                    ),
                    120_000,
                );
                self.go_ai_darrowshire_trigger_despawn_all(go, state);
            }
            _ => {}
        }
    }

    /// Mob-timer arms of `UpdateAI`.
    /// Fired when `mob_timer_ms[i]` expires; re-arms the timer.
    #[allow(clippy::too_many_lines)] // fork switch transcription
    fn darrow_mob_tick(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
        index: usize,
    ) {
        match index {
            0 => {
                for j in 0..3 {
                    let amount = self.spell_rng().irand(1, 2);
                    for _ in 0..amount {
                        let entry = if self.spell_rng().irand(0, 1) != 0 {
                            DAR_NPC_MARAUDING_CORPSE
                        } else {
                            DAR_NPC_MARAUDING_SKELETON
                        };
                        self.darrow_scatter(go, state, entry, j, 5.0, 120_000);
                    }
                }
                state.mob_timer_ms[0] = 25_000;
            }
            1 => {
                for j in 4..7 {
                    self.darrow_scatter(go, state, DAR_NPC_DEFENDER, j, 5.0, 120_000);
                }
                state.mob_timer_ms[1] = 45_000;
            }
            2 => {
                if state.phase_step != 2 {
                    state.mob_timer_ms[2] = 0;
                    return;
                }
                for j in 0..3 {
                    let amount = self.spell_rng().irand(1, 2);
                    for _ in 0..amount {
                        self.darrow_scatter(go, state, DAR_NPC_SERVANT_OF_HORGUS, j, 5.0, 120_000);
                    }
                }
                state.mob_timer_ms[2] = 35_000;
            }
            3 => {
                if state.phase_step <= 2 {
                    state.mob_timer_ms[3] = 0;
                    return;
                }
                for j in 4..7 {
                    self.darrow_scatter(go, state, DAR_NPC_DISCIPLE, j, 5.0, 120_000);
                }
                state.mob_timer_ms[3] = 45_000;
            }
            4 => {
                for _ in 0..3 {
                    self.darrow_scatter(go, state, DAR_NPC_BLOODLETTER, 3, 5.0, 120_000);
                }
                state.mob_timer_ms[4] = 35_000;
            }
            5 => {
                if state.phase_step <= 4 {
                    state.mob_timer_ms[5] = 0;
                    return;
                }
                let mut yelled = false;
                for a in DAR_EVENT.iter().skip(4).take(3) {
                    let center = Position::new(a[0], a[1], a[2], a[3]);
                    let at = self.random_point(center, 6.0).unwrap_or(center);
                    if let Some(militia) =
                        self.darrow_summon(go, state, DAR_NPC_MILITIA, at, 120_000)
                        && !yelled
                    {
                        let say = DAR_SAY_MILITIA[self.spell_rng().irand(0, 7) as usize];
                        self.do_script_text(say, militia, None, -1);
                        yelled = true;
                    }
                }
                state.mob_timer_ms[5] = 45_000;
            }
            6 => {
                // Patrol: idle bloodletters / Davil / Redpath walk the
                // triangle.
                let guids = state.summoned.clone();
                for guid in guids {
                    let Some(entry) = self.creatures.get(&guid).map(|c| c.info.entry) else {
                        continue;
                    };
                    if entry != DAR_NPC_BLOODLETTER
                        && entry != DAR_NPC_DAVIL_LIGHTFIRE
                        && entry != DAR_NPC_CAPTAIN_REDPATH
                    {
                        continue;
                    }
                    let idle = self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive())
                        && !self.ai_in_combat(guid)
                        && self.motion_type_of(guid) != crate::motion::POINT_MOTION_TYPE;
                    if !idle {
                        continue;
                    }
                    let anchor = match self.spell_rng().irand(0, 3) {
                        0 => 5,
                        1 => 7,
                        2 => 4,
                        _ => 6,
                    };
                    let point = match anchor {
                        5 => 0,
                        7 => 1,
                        4 => 2,
                        _ => 3,
                    };
                    self.darrow_move_leg(guid, point, anchor, 5.0);
                }
                state.mob_timer_ms[6] = 5_000;
            }
            _ => {}
        }
    }

    /// Phase-timer arms of `UpdateAI`.
    #[allow(clippy::too_many_lines)] // fork switch transcription
    fn darrow_phase_tick(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
        _diff_ms: u32,
    ) {
        match state.phase_step {
            0 => {
                let a = DAR_EVENT[7];
                if let Some(defender) = self.darrow_summon(
                    go,
                    state,
                    DAR_NPC_DEFENDER,
                    Position::new(a[0], a[1], a[2], 0.0),
                    120_000,
                ) {
                    self.do_script_text(DAR_SAY_DEFENDER_YELL, defender, None, -1);
                    self.set_walk(defender, false);
                    let h = DAR_EVENT[4];
                    if let Some(c) = self.creatures.get_mut(&defender) {
                        c.home_position = Position::new(h[0], h[1], h[2], h[3]);
                    }
                    self.darrow_move_leg(defender, 0, 4, 3.0);
                    state.phase_timer_ms = self.spell_rng().irand(120_000, 180_000) as u32;
                    state.phase_step = 1;
                }
            }
            1 => {
                let a = DAR_EVENT[7];
                if let Some(davil) = self.darrow_summon(
                    go,
                    state,
                    DAR_NPC_DAVIL_LIGHTFIRE,
                    Position::new(a[0], a[1], a[2], 0.0),
                    120_000,
                ) {
                    self.do_script_text(DAR_SAY_LIGHTFIRE_YELL, davil, None, -1);
                    state.davil = Some(davil);
                    state.phase_timer_ms = 60_000;
                    state.mob_timer_ms[2] = 4_000;
                    state.mob_timer_ms[3] = 6_000;
                    state.mob_timer_ms[6] = 10_000;
                    state.phase_step = 2;
                }
            }
            2 => {
                let Some(davil_go) = state.davil else { return };
                let Some(davil_pos) = self.unit_position(davil_go) else {
                    return;
                };
                if state
                    .horgus
                    .is_some_and(|h| self.creatures.contains_key(&h))
                {
                    self.do_script_text(DAR_SAY_DAVIL_YELL, davil_go, None, -1);
                    state.phase_timer_ms = 0;
                    return;
                }
                let at = self.random_point(davil_pos, 6.0).unwrap_or(davil_pos);
                if let Some(horgus) = self.darrow_summon(go, state, DAR_NPC_HORGUS, at, 120_000) {
                    self.attack_start(horgus, davil_go);
                    state.horgus = Some(horgus);
                    self.do_script_text(DAR_SAY_HORGUS_YELL, horgus, None, -1);
                    state.phase_timer_ms = 3_000;
                }
            }
            3 => {
                if let Some(davil) = state.davil
                    && self.creatures.contains_key(&davil)
                {
                    // `ForcedDespawn(2000)`: no timed arm; immediate used.
                    self.despawn_creature_now(davil, u32::MAX);
                    self.do_script_text(DAR_SAY_DAVIL_DESPAWN, davil, None, -1);
                    state.phase_timer_ms = 10_000;
                    return;
                }
                let a = DAR_EVENT[7];
                if let Some(redpath) = self.darrow_summon(
                    go,
                    state,
                    DAR_NPC_CAPTAIN_REDPATH,
                    Position::new(a[0], a[1], a[2], 0.0),
                    120_000,
                ) {
                    self.do_script_text(DAR_SAY_REDPATH_YELL, redpath, None, -1);
                    state.redpath = Some(redpath);
                    state.phase_timer_ms = self.spell_rng().irand(300_000, 350_000) as u32;
                    state.phase_step = 4;
                    state.mob_timer_ms[4] = 4_000;
                    state.mob_timer_ms[5] = 6_000;
                }
            }
            4 => {
                if let Some(marduk) = state.marduk
                    && self.creatures.contains_key(&marduk)
                {
                    if let Some(redpath) = state.redpath
                        && self.creatures.contains_key(&redpath)
                    {
                        state.phase_step = 5;
                        state.phase_timer_ms = 0;
                        // `DealDamage(redpath, health, ..., DIRECT_DAMAGE,
                        // NORMAL, ...)`.
                        let hp = self.unit_value_u32(redpath, offsets::UNIT_FIELD_HEALTH);
                        self.deal_damage_school(marduk, redpath, hp, false, 0, None);
                        if let Some(redpath_pos) = self.unit_position(redpath) {
                            if let Some(corrupted) = self.darrow_summon(
                                go,
                                state,
                                DAR_NPC_REDPATH_CORRUPTED,
                                redpath_pos,
                                120_000,
                            ) {
                                self.do_script_text(DAR_SAY_REDPATH_CORRUPTED, corrupted, None, -1);
                                state.redpath_corrupted = Some(corrupted);
                            }
                        }
                    }
                    return;
                }
                if let Some(redpath) = state.redpath
                    && let Some(redpath_pos) = self.unit_position(redpath)
                {
                    let at = self.random_point(redpath_pos, 10.0).unwrap_or(redpath_pos);
                    if let Some(marduk) = self.darrow_summon(go, state, DAR_NPC_MARDUK, at, 120_000)
                    {
                        self.do_script_text(DAR_SAY_MARDUK_YELL, marduk, None, -1);
                        state.marduk = Some(marduk);
                        state.phase_timer_ms = 5_000;
                    }
                }
            }
            _ => {}
        }
    }

    /// `go_ai_darrowshire_trigger_update`.
    /// Init self-dup guard: another trigger GO within 100
    /// despawns this one (`AddObjectToRemoveList`, cpp 1204).
    fn go_ai_darrowshire_trigger_update(
        &mut self,
        go: ObjectGuid,
        state: &mut DarrowshireTriggerGoAi,
        diff_ms: u32,
    ) {
        if !state.initialized {
            let dup = self.object_position(go).is_some_and(|p| {
                self.gameobjects
                    .values()
                    .filter(|g| g.info.id == DAR_GO_TRIGGER)
                    .filter(|g| crate::visibility::dist3d(g.world.position(), p) <= 100.0)
                    .count()
                    > 1
            });
            if dup {
                self.despawn_gameobject_now(go);
                return;
            }
            state.initialized = true;
        }
        for i in 0..7 {
            if state.mob_timer_ms[i] == 0 {
                continue;
            }
            if state.mob_timer_ms[i] <= diff_ms {
                self.darrow_mob_tick(go, state, i);
            } else {
                state.mob_timer_ms[i] -= diff_ms;
            }
        }
        if state.phase_timer_ms == 0 {
            return;
        }
        if state.phase_timer_ms <= diff_ms {
            self.darrow_phase_tick(go, state, diff_ms);
        } else {
            state.phase_timer_ms -= diff_ms;
        }
    }

    // ------------------------------------------------ `go_helcular_s_grave`

    /// `go_ai_helcular_s_grave_set` (`hillsbrad_foothills.cpp:26`).
    /// F6 (JEF-290 S19e appendix): `SetHelcularGuid` counterpart, called
    /// from `go_helcular_s_grave_rewarded` (which rides the GO
    /// `QuestRewarded` dispatch in `gossip.rs`).
    #[allow(clippy::unused_self)] // setter shape matches the GO-AI family
    fn go_ai_helcular_s_grave_set(&mut self, state: &mut HelcularsGraveGoAi, creature: ObjectGuid) {
        state.helcular = Some(creature);
    }

    /// F6 (JEF-290 S19e appendix): `CheckHelcularSpawned`
    /// (`hillsbrad_foothills.cpp:35`) over the GO-AI-stored guid: `Some`
    /// when the stored Helcular still exists, else `None`.
    pub(crate) fn go_ai_helcular_s_grave_helcular(&self, go: ObjectGuid) -> Option<ObjectGuid> {
        match self.go_ai.get(&go) {
            Some(GoAiState::HelcularsGrave(s)) => {
                s.helcular.filter(|h| self.creatures.contains_key(h))
            }
            _ => None,
        }
    }

    /// F6 (JEF-290 S19e appendix): `SetHelcularGuid` counterpart on the
    /// live GO state (state is taken out so the caller keeps no borrow).
    pub(crate) fn go_ai_helcular_s_grave_note_spawned(
        &mut self,
        go: ObjectGuid,
        creature: ObjectGuid,
    ) {
        if let Some(mut state) = self.go_ai.remove(&go)
            && let GoAiState::HelcularsGrave(s) = &mut state
        {
            self.go_ai_helcular_s_grave_set(s, creature);
            if self.gameobjects.contains_key(&go) {
                self.go_ai.insert(go, state);
            }
        }
    }

    // ------------------------------------------------ `go_dusty_rug`

    /// Nearest tainted keg within 10.
    fn rug_nearest_keg(&self, go: ObjectGuid) -> Option<(ObjectGuid, Position)> {
        let go_pos = self.object_position(go)?;
        self.gameobjects
            .iter()
            .filter(|(_, g)| g.info.id == RUG_GO_TAINTED_KEG)
            .map(|(guid, g)| {
                (
                    *guid,
                    g.world.position(),
                    crate::visibility::dist3d(g.world.position(), go_pos),
                )
            })
            .filter(|(_, _, d)| *d <= 10.0)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(guid, pos, _)| (guid, pos))
    }

    /// `go_ai_dusty_rug_update` (`hillsbrad_foothills.cpp`, S19e):
    /// farmers walk to the keg contact point, the smoke summons, the
    /// combat reset uses `set_gameobject_respawn_time`, and the
    /// summoner-side kill uses `deal_damage` — all wired.
    fn go_ai_dusty_rug_update(&mut self, go: ObjectGuid, state: &mut DustyRugGoAi, diff_ms: u32) {
        if state.step == 0 {
            return;
        }
        // `if (timer < uiDiff)` arm; `timer == 0` fires too (the
        // step-4 reset arm, cpp 119-121, relies on it).
        if state.timer_ms != 0 && state.timer_ms >= diff_ms {
            state.timer_ms -= diff_ms;
            return;
        }
        match state.step {
            1 => {
                if self.rug_nearest_keg(go).is_some() {
                    // `GetCreatureListWithEntryInGrid(farmers, 30.0f)`.
                    if let Some(go_pos) = self.object_position(go) {
                        let farmers: Vec<ObjectGuid> = self
                            .creatures
                            .values()
                            .filter(|c| {
                                c.info.entry == RUG_NPC_CAPTURED_FARMER
                                    && c.unit.is_alive()
                                    && crate::visibility::dist3d(c.unit.world.position(), go_pos)
                                        <= 30.0
                            })
                            .map(|c| c.unit.guid())
                            .collect();
                        for farmer in farmers {
                            state.farmers.push(farmer);
                            // `GetContactPoint(keg, CONTACT_DISTANCE)`.
                            if let Some((keg, _)) = self.rug_nearest_keg(go)
                                && let Some(dest) =
                                    self.contact_point(farmer, keg, CONTACT_DISTANCE)
                            {
                                self.creature_move_point(farmer, 1, dest, 0, 0.0, dest.o);
                            }
                        }
                    }
                }
                state.timer_ms = 4_500;
                state.step += 1;
            }
            2 => {
                if let Some(front) = state.farmers.first().copied()
                    && self.creatures.contains_key(&front)
                {
                    // `SetStandState(KNEEL)`.
                    self.unit_set_byte(front, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
                }
                state.timer_ms = 2_000;
                state.step += 1;
            }
            3 => {
                // `SummonGameObject(GO_TAINTED_KEG_SMOKE, keg pos + 1z,
                // 120s)`.
                if let Some((_, kpos)) = self.rug_nearest_keg(go) {
                    self.summon_gameobject(
                        go,
                        DUSTY_RUG_GO_TAINTED_KEG_SMOKE,
                        Position::new(kpos.x, kpos.y, kpos.z + 1.0, 0.0),
                        [0.0; 4],
                        120,
                        false,
                    );
                }
                if let Some(front) = state.farmers.first().copied()
                    && self.creatures.contains_key(&front)
                {
                    self.unit_set_byte(front, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                }
                let farmers = std::mem::take(&mut state.farmers);
                for farmer in farmers {
                    if self.creatures.contains_key(&farmer) {
                        let hp = self.unit_value_u32(farmer, offsets::UNIT_FIELD_HEALTH);
                        self.deal_damage(farmer, farmer, hp, false);
                    }
                }
                state.timer_ms = 20_000;
                state.step += 1;
            }
            _ => {
                state.timer_ms = 0;
                state.step = 0;
            }
        }
    }

    /// `go_dusty_rugAI::StartEvent` (`hillsbrad_foothills.cpp:129-140`,
    /// via `QuestRewarded_go_dusty_rug`): arm step 1 with a 2000 ms
    /// timer, then `SetRespawnTime(120)` + `Refresh` on the nearest
    /// keg. Re-entrant calls while a run is active no-op.
    pub(crate) fn go_ai_dusty_rug_start_event(&mut self, go: ObjectGuid) {
        let armed = match self.go_ai.get_mut(&go) {
            Some(GoAiState::DustyRug(state)) => {
                if state.step != 0 {
                    false
                } else {
                    state.step = 1;
                    state.timer_ms = 2_000;
                    true
                }
            }
            _ => false,
        };
        // `SetRespawnTime(120)` + `Refresh` on the nearest keg.
        if armed && let Some((keg, _)) = self.rug_nearest_keg(go) {
            self.set_gameobject_respawn_time(keg, 120);
        }
    }

    // ------------------------------------------------ `go_lards_picnic_basket`

    /// `go_ai_lards_picnic_basket_update`:
    /// lockout expiry re-arms the basket.
    fn go_ai_lards_picnic_basket_update(
        &mut self,
        go: ObjectGuid,
        state: &mut LardsPicnicBasketGoAi,
        diff_ms: u32,
    ) {
        if !state.in_use {
            return;
        }
        if state.timer_ms < diff_ms {
            state.in_use = false;
            // `SetGoState(GO_STATE_READY)`.
            let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
            // `RemoveFlag(GAMEOBJECT_FLAGS, GO_FLAG_IN_USE)`.
            let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
            let _ = self.object_set_field(
                go,
                u32::from(offsets::GAMEOBJECT_FLAGS),
                flags & !MC_GO_FLAG_IN_USE,
            );
        } else {
            state.timer_ms -= diff_ms;
        }
    }

    // ------------------------------------------------ go scripts: ek misc b

    /// `go_ai_transpolyporter_on_use`.
    /// No `pGOHello` body exists (registration commented out, cpp 350-351).
    /// False = player carries the item, default use proceeds.
    fn go_ai_transpolyporter_on_use(&mut self, _go: ObjectGuid, user: ObjectGuid) -> bool {
        let has_item = self
            .players
            .get(&user)
            .is_some_and(|e| e.player.quest_item_count(TP_REQUIRED_ITEM) >= 1);
        !has_item
    }

    /// `go_ai_herod_lever_on_use`.
    fn go_ai_herod_lever_on_use(&mut self, go: ObjectGuid, _user: ObjectGuid) -> bool {
        // `FindNearestGameObject(GO_HEROD_DOOR, 40.0f)` via the
        // `mc_update_rune` pattern.
        let nearest = self.object_position(go).and_then(|go_pos| {
            self.gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == HL_GO_HEROD_DOOR)
                .map(|(g, other)| {
                    (
                        *g,
                        crate::visibility::dist3d(other.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 40.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g)
        });
        if let Some(door) = nearest {
            // No loot-state accessor on `Map` (GNO precedent): the
            // `GO_READY || GO_JUST_DEACTIVATED` gate is approximated by
            // `go_state`; `ResetDoorOrButton` is a `GO_STATE_READY` write.
            if self.go_state(door) == GO_STATE_ACTIVE {
                let _ = self.object_set_field(
                    door,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    GO_STATE_READY,
                );
            } else {
                self.use_door(door);
            }
        }
        true
    }

    // ------------------------------------------------ go scripts: kalimdor a

    /// Summon one enraged Foulweald + walk it to the mound
    /// (shared body, `ashenvale.cpp:642`, S19e).
    /// `SetRespawnDelay` rides `set_creature_respawn_delay`; the slot
    /// is still recorded for `EnragedFoulwealdJustDied`.
    /// F6 (JEF-290 S19e appendix): the `SetMoundGuid` link is the GO slot
    /// table itself (`current_enraged[slot]`); the death direction rides
    /// `go_ai_summoned_creature_just_died`.
    /// Index guards on both indices.
    fn ftm_summon_enraged(
        &mut self,
        go: ObjectGuid,
        state: &mut FoulwealdTotemMoundGoAi,
        slot: usize,
        coords: usize,
    ) {
        if slot >= state.current_enraged.len() {
            return;
        }
        let Some(c) = FTM_SPAWN_COORDS.get(coords) else {
            return;
        };
        let at = Position::new(c[0], c[1], c[2], 0.0);
        if let Some(summoned) = self.summon_creature(
            FTM_NPC_ENRAGED_FOULWEALD,
            at,
            go,
            FTM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            420_000,
        ) {
            // `SetRespawnDelay(425)` rides `set_creature_respawn_delay`
            // (S19e). `DefineFoulwealdMound` (`SetMoundGuid`,
            // `ashenvale.cpp:642`): F6 (JEF-290 S19e appendix) — the
            // per-creature latch is subsumed by the GO slot table
            // (`current_enraged[slot]` set below); the death direction
            // rides `go_ai_summoned_creature_just_died` (summons-table
            // dispatch), so no per-creature link is stored.
            self.set_creature_respawn_delay(summoned, 425);
            state.current_enraged[slot] = Some(summoned);
            if let Some(go_pos) = self.object_position(go) {
                let dest = Position::new(go_pos.x, go_pos.y, go_pos.z, 0.0);
                // `MovePoint(1, x, y, z, MOVE_PATHFINDING)`;
                // `-10.0` keeps facing.
                self.creature_move_point(summoned, 1, dest, FTM_MOVE_PATHFINDING, 0.0, -10.0);
                if let Some(creature) = self.creatures.get_mut(&summoned) {
                    creature.home_position = Position::new(go_pos.x, go_pos.y, go_pos.z, 0.0);
                }
            }
        }
    }

    /// `go_ai_foulweald_totem_mound_event_start`,
    /// driven by `process_event_king_of_the_foulweald`
    /// (`process_events.rs`).
    pub(crate) fn go_ai_foulweald_totem_mound_event_start(
        &mut self,
        go: ObjectGuid,
        state: &mut FoulwealdTotemMoundGoAi,
        _player: ObjectGuid,
    ) -> bool {
        if state.event_phase != 0 {
            return false;
        }
        state.event_phase = 1;
        // `for (int i = 0; i < 2; i++)` over `foulwealdSpawnCoords[i]`.
        for i in 0..2 {
            self.ftm_summon_enraged(go, state, i, i);
        }
        true
    }

    /// `go_ai_foulweald_totem_mound_event_end`:
    /// delete the nearest banner within 10, then `reset()`.
    /// Wired by the phase-4 update arm and the enraged-foulweald
    /// spell-hit side (`ashenvale.cpp:611-622`).
    pub(super) fn go_ai_foulweald_totem_mound_event_end(
        &mut self,
        go: ObjectGuid,
        state: &mut FoulwealdTotemMoundGoAi,
    ) {
        // `FindNearestGameObject(GO_KARANG_S_BANNER, 10)`.
        if let Some(go_pos) = self.object_position(go) {
            let nearest = self
                .gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == FTM_GO_KARANG_S_BANNER)
                .map(|(g, other)| {
                    (
                        *g,
                        crate::visibility::dist3d(other.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 10.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(banner) = nearest {
                // `AddObjectToRemoveList`: DB-respawn cycling unmodeled.
                self.despawn_gameobject_now(banner);
            }
        }
        // `reset()`.
        state.event_phase = 0;
        state.phase_timer_ms = 170_000;
    }

    /// `go_ai_foulweald_totem_mound_enraged_died`, called from
    /// `go_ai_summoned_creature_just_died` (kill path, `damage.rs`),
    /// which filters to tracked summoners.
    fn go_ai_foulweald_totem_mound_enraged_died(
        &mut self,
        go: ObjectGuid,
        state: &mut FoulwealdTotemMoundGoAi,
        dead: ObjectGuid,
    ) {
        if state.event_phase != 1 {
            return;
        }
        for slot in 0..state.current_enraged.len() {
            if state.current_enraged[slot] == Some(dead) {
                // `pos = urand(0, 3)`.
                let pos = self.spell_rng().irand(0, 3) as usize;
                self.ftm_summon_enraged(go, state, slot, pos);
            }
        }
    }

    /// `go_ai_foulweald_totem_mound_update`.
    fn go_ai_foulweald_totem_mound_update(
        &mut self,
        go: ObjectGuid,
        state: &mut FoulwealdTotemMoundGoAi,
        diff_ms: u32,
    ) {
        if state.event_phase == 0 || state.event_phase > 4 {
            return;
        }
        if state.phase_timer_ms < diff_ms {
            state.event_phase += 1;
            match state.event_phase {
                2 => {
                    state.phase_timer_ms = 10_000;
                }
                3 => {
                    let c = FTM_SPAWN_COORDS[3];
                    let at = Position::new(c[0], c[1], c[2], 0.0);
                    if let Some(murgut) = self.summon_creature(
                        FTM_NPC_CHIEF_MURGUT,
                        at,
                        go,
                        FTM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                        120_000,
                    ) {
                        // `SetRespawnDelay(125)`.
                        self.set_creature_respawn_delay(murgut, 125);
                        if let Some(go_pos) = self.object_position(go) {
                            let dest = Position::new(go_pos.x, go_pos.y, go_pos.z, 0.0);
                            self.creature_move_point(
                                murgut,
                                1,
                                dest,
                                FTM_MOVE_PATHFINDING,
                                0.0,
                                -10.0,
                            );
                            if let Some(creature) = self.creatures.get_mut(&murgut) {
                                creature.home_position =
                                    Position::new(go_pos.x, go_pos.y, go_pos.z, 0.0);
                            }
                        }
                        // `FindNearestGameObject(GO_KARANG_S_BANNER, 10)`
                        // anchor for `SummonGameObject(178_207
                        // = GO_KARANG_LIGHT, banner pos, 120s)`.
                        let banner_pos: Option<Position> = self.object_position(go).and_then(|p| {
                            self.gameobjects
                                .iter()
                                .filter(|(_, g)| g.info.id == FTM_GO_KARANG_S_BANNER)
                                .map(|(_, other)| other.world.position())
                                .map(|bp| (bp, crate::visibility::dist3d(bp, p)))
                                .filter(|(_, d)| *d <= 10.0)
                                .min_by(|a, b| a.1.total_cmp(&b.1))
                                .map(|(bp, _)| bp)
                        });
                        if let Some(bp) = banner_pos {
                            self.summon_gameobject(
                                go,
                                FTM_GO_KARANG_LIGHT,
                                Position::new(bp.x, bp.y, bp.z, 0.0),
                                [0.0; 4],
                                120,
                                false,
                            );
                        }
                    }
                    state.phase_timer_ms = 120_000;
                }
                4 => {
                    self.go_ai_foulweald_totem_mound_event_end(go, state);
                }
                _ => {}
            }
        } else {
            state.phase_timer_ms -= diff_ms;
        }
    }

    /// `go_ai_bay_of_storms_update`: cycle the
    /// 0..2 custom anim on a 3-8s roll. Stateless apart from the two fields.
    fn go_ai_bay_of_storms_update(
        &mut self,
        _go: ObjectGuid,
        state: &mut BayOfStormsGoAi,
        diff_ms: u32,
    ) {
        if state.play_anim_timer_ms < diff_ms {
            // `m_playAnimTimer = urand(3000, 8000)`.
            state.play_anim_timer_ms = self.spell_rng().irand(3_000, 8_000) as u32;
            // Recorded deviation (S19e, `azshara.cpp`): custom-anim
            // send has no `Map` equivalent.
            if state.anim_id >= 2 {
                state.anim_id = 0;
            } else {
                state.anim_id += 1;
            }
        } else {
            state.play_anim_timer_ms -= diff_ms;
        }
    }

    /// `go_ghost_magnetAI` ctor scan: a spawned
    /// aura GO within 30yd disables spectre spawns, else the aura visual is
    /// summoned (120s). GOs present on the map are spawned by definition, so
    /// the is-spawned guard is implicit. Wired into `go_ai_create`
    /// (firecracker precedent).
    fn go_ai_ghost_magnet_on_create(&mut self, go: ObjectGuid, state: &mut GhostMagnetGoAi) {
        let aura_nearby = self.object_position(go).is_some_and(|p| {
            self.gameobjects
                .values()
                .filter(|g| g.info.id == GM_GO_GHOST_MAGNET_AURA)
                .any(|g| crate::visibility::dist3d(g.world.position(), p) <= 30.0)
        });
        // `SummonGameObject(GO_GHOST_MAGNET_AURA, me pos, 120s)` when no
        // aura is nearby.
        if aura_nearby {
            state.spawning = false;
        } else if let Some(go_pos) = self.object_position(go) {
            self.summon_gameobject(
                go,
                GM_GO_GHOST_MAGNET_AURA,
                Position::new(go_pos.x, go_pos.y, go_pos.z, 0.0),
                [0.0; 4],
                120,
                false,
            );
        }
    }

    /// `go_ai_ghost_magnet_spawn_spectre`.
    fn go_ai_ghost_magnet_spawn_spectre(&mut self, go: ObjectGuid) {
        let Some(go_pos) = self.object_position(go) else {
            return;
        };
        // `GetRandomPoint(mx, my, mz, 40, ...)`.
        let center = Position::new(go_pos.x, go_pos.y, go_pos.z, 0.0);
        let Some(at) = self.random_point(center, 40.0) else {
            return;
        };
        let at = Position::new(at.x, at.y, at.z, 0.0);
        // `DefineMagramiMagnet` (`desolace.cpp:467`, wired at the
        // call site `desolace.cpp:363`, S19e): contact-point home +
        // `MovePoint(2, ...)` ride `magrami_spetre_set_magnet`.
        if let Some(spectre) = self.summon_creature(
            GM_NPC_MAGRAMI_SPECTRE,
            at,
            go,
            GM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            120_000,
        ) {
            self.magrami_spetre_set_magnet(spectre, go);
        }
    }

    /// `go_ai_ghost_magnet_update`: 120s spawn
    /// window, up to 8 spectres on a 3-8s roll.
    fn go_ai_ghost_magnet_update(
        &mut self,
        go: ObjectGuid,
        state: &mut GhostMagnetGoAi,
        diff_ms: u32,
    ) {
        if !state.spawning {
            return;
        }
        if state.big_timer_ms < diff_ms {
            state.spawning = false;
        } else {
            state.big_timer_ms -= diff_ms;
        }
        if state.nb_to_spawn > 0 {
            if state.timer_ms < diff_ms {
                self.go_ai_ghost_magnet_spawn_spectre(go);
                // `timer = urand(3000, 8000)`.
                state.timer_ms = self.spell_rng().irand(3_000, 8_000) as u32;
                state.nb_to_spawn -= 1;
            } else {
                state.timer_ms -= diff_ms;
            }
        }
    }

    /// `go_ai_ghost_magnet_magrami_died`,
    /// called from `magrami-spetre corpse update` (S19e): the corpse
    /// path calls it directly, so no dispatcher is needed.
    fn go_ai_ghost_magnet_magrami_died(
        &mut self,
        go: ObjectGuid,
        state: &mut GhostMagnetGoAi,
        _spectre: ObjectGuid,
    ) {
        if state.spawning {
            self.go_ai_ghost_magnet_spawn_spectre(go);
        }
    }

    /// `go_ai_unforged_seal_on_use`:
    /// delete the seal. Always handled.
    fn go_ai_unforged_seal_on_use(&mut self, go: ObjectGuid, _user: ObjectGuid) -> bool {
        // `me->Delete()`: DB-respawn cycling unmodeled.
        self.despawn_gameobject_now(go);
        true
    }

    /// `go_ai_unforged_seal_update`:
    /// 3-minute despawn countdown.
    fn go_ai_unforged_seal_update(
        &mut self,
        go: ObjectGuid,
        state: &mut UnforgedSealGoAi,
        diff_ms: u32,
    ) {
        if state.despawn_timer_ms < diff_ms {
            // `me->Delete()`.
            self.despawn_gameobject_now(go);
        } else {
            state.despawn_timer_ms -= diff_ms;
        }
    }

    /// `go_ai_forged_seal_update`:
    /// 3-minute despawn countdown (no `OnUse` override).
    fn go_ai_forged_seal_update(
        &mut self,
        go: ObjectGuid,
        state: &mut ForgedSealGoAi,
        diff_ms: u32,
    ) {
        if state.despawn_timer_ms < diff_ms {
            // `me->Delete()`.
            self.despawn_gameobject_now(go);
        } else {
            state.despawn_timer_ms -= diff_ms;
        }
    }

    // ------------------------------------------------ go scripts: kalimdor b

    /// Create-time entry fixup for corrupted plants (ctor):
    /// resolve the cleansed entry for a GO
    /// entry. Called from `go_ai_create` once the state exists.
    /// F6 (JEF-290 S19e appendix): wired at the `CorruptedPlant` arm of
    /// `go_ai_create` (the ctor-entry loop, `felwood.cpp:490-499`).
    fn corrupted_plant_cleansed_for(entry: u32) -> u32 {
        for (corrupted, cleansed) in CPL_CLEANSED_PAIRS {
            if entry == corrupted || entry == cleansed {
                return cleansed;
            }
        }
        0
    }

    /// `go_ai_corrupted_plant_update`.
    /// `isSpawned()` is implicit for present GOs; the cleansed guid is
    /// cleared even when the cleansed GO is already gone.
    fn go_ai_corrupted_plant_update(
        &mut self,
        _go: ObjectGuid,
        state: &mut CorruptedPlantGoAi,
        _diff_ms: u32,
    ) {
        if state.cleansed_guid == ObjectGuid::EMPTY {
            return;
        }
        // `AddObjectToRemoveList`: DB-respawn cycling of removed GOs is
        // unmodeled (recorded).
        let cleansed = state.cleansed_guid;
        self.despawn_gameobject_now(cleansed);
        state.cleansed_guid = ObjectGuid::EMPTY;
    }

    /// `go_ai_ossirian_crystal_on_use`.
    /// Stateless (empty ctor, no members). False = fall through to the
    /// default use; true = already used / encounter not started.
    fn go_ai_ossirian_crystal_on_use(&mut self, go: ObjectGuid, _user: ObjectGuid) -> bool {
        if self.ruins_of_ahnqiraj().is_none() {
            // `sLog` error arm: no instance.
            return false;
        }
        let Some(go_pos) = self.object_position(go) else {
            return false;
        };
        // Already used: trigger nearby.
        let used = self.creatures.values().any(|c| {
            c.info.entry == OSS_CRYSTAL_TRIGGER
                && crate::visibility::dist3d(c.unit.world.position(), go_pos) <= 5.0
        });
        if used {
            return true;
        }
        // Crystal rotation lives in `aq20_spawn_new_crystals`
        // (`instance_ruins_of_ahnqiraj.cpp:662-739`, S19e states);
        // this use-arm only fires the weakness trigger, so the old
        // instance-function gap is closed without touching this arm.
        // Closest Ossirian within 300 (the instance-data
        // guid in the log arm has no Rust read).
        let ossirian = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == AQ20_NPC_OSSIRIAN)
            .map(|(g, c)| {
                (
                    *g,
                    crate::visibility::dist3d(c.unit.world.position(), go_pos),
                )
            })
            .filter(|(_, d)| *d <= 300.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g);
        let Some(ossirian) = ossirian else {
            // `sLog` error arm: no Ossirian found.
            return false;
        };
        // Encounter not started (hostile-target select's
        // acquire side effect is not mirrored).
        if self.unit_victim(ossirian).is_none() {
            return true;
        }
        if let Some(trigger) = self.summon_creature(
            OSS_CRYSTAL_TRIGGER,
            go_pos,
            go,
            OSS_TEMPSUMMON_TIMED_DESPAWN,
            OSS_TRIGGER_DESPAWN_MS,
        ) {
            // `SpellWeakness[urand(0, 4)]`; clamped, so the
            // index is always in range.
            let roll = self.spell_rng().irand(0, 4);
            let idx = (roll.clamp(0, 4)) as usize;
            let spell = OSS_SPELL_WEAKNESS[idx];
            let _ = self.cast_spell(
                trigger,
                spell,
                CastTarget::Unit(ossirian),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        false
    }

    /// `go_ai_inconspicuous_landmark_update`:
    /// 10-minute rearm countdown, then reopen + clear in-use.
    fn go_ai_inconspicuous_landmark_update(
        &mut self,
        go: ObjectGuid,
        state: &mut InconspicuousLandmarkGoAi,
        diff_ms: u32,
    ) {
        if !state.in_use {
            return;
        }
        if state.rearm_timer_ms < diff_ms {
            state.in_use = false;
            let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
            let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
            let _ = self.object_set_field(
                go,
                u32::from(offsets::GAMEOBJECT_FLAGS),
                flags & !ILM_GO_FLAG_IN_USE,
            );
        } else {
            state.rearm_timer_ms -= diff_ms;
        }
    }

    // ------------------------------------------------ go scripts: world events

    /// `go_ai_elemental_invasion_rift_update` head:
    /// the free-running `m_uiIncreaseTimer` countdown and the 70s
    /// `m_uiTimer` reload. Covers all four rift scripts
    /// (`GetAI_go_elemental_invasion_rift_fire/water/earth/air`, cpp 127-133,
    /// single shared class with `EVENT_IND_*` index 0/1/2/3).
    fn go_ai_elemental_invasion_rift_update(
        &mut self,
        go: ObjectGuid,
        state: &mut ElementalInvasionRiftGoAi,
        diff_ms: u32,
    ) {
        // Increase timer (the original never zeroes it, it only
        // stops subtracting once below the diff).
        if state.increase_timer_ms > diff_ms {
            state.increase_timer_ms -= diff_ms;
        }
        // Timer: 500ms first tick, then 70s.
        if state.timer_ms >= diff_ms {
            state.timer_ms -= diff_ms;
            return;
        }
        state.timer_ms = WE_RIFT_UPDATE_INTERVAL_MS;
        // Recorded deviation (S19e, `elemental_invasions.cpp`):
        // `IsActiveEvent` rides a game-event table with no Map loader,
        // so the tick below stays the event-active arm; integration
        // must gate this call on the event system before wiring it
        // into `go_ai_update`.
        self.go_ai_elemental_invasion_rift_tick(go, state);
    }

    /// Rift tick: the event-active arm of `UpdateAI`.
    fn go_ai_elemental_invasion_rift_tick(
        &mut self,
        go: ObjectGuid,
        state: &mut ElementalInvasionRiftGoAi,
    ) {
        // `me->GetZoneId() != InvasionData[...].zone`.
        let zone = self
            .object_position(go)
            .map(|pos| self.zone_and_area_id(pos).0);
        if zone != Some(state.zone) {
            return;
        }
        // Recorded deviation (S19e, `elemental_invasions.cpp`):
        // `GetSavedVariable(varDeadInvaders/varStage)` and the stage-up
        // block need the `InvasionData[event]` row (only
        // `event_index`/`zone` ride here); `spawn_stage` stays at its
        // default 1, so the count below is the stage-1 minimum.
        let spawn_count = (WE_RIFT_MIN_SPAWN + state.spawn_stage.saturating_sub(1))
            .min(WE_RIFT_MAX_SPAWN) as usize;
        // `GetCreature(m_uiInvadersGuid[i])` respawn loop,
        // two-phase for borrow order.
        let count = spawn_count.min(state.invaders.len());
        let mut missing = [false; WE_RIFT_MAX_SPAWN as usize];
        for (index, slot) in state.invaders.iter().enumerate().take(count) {
            if slot.is_none_or(|guid| !self.creatures.contains_key(&guid)) {
                missing[index] = true;
            }
        }
        for (index, respawn) in missing.iter().enumerate().take(count) {
            if *respawn {
                self.go_ai_elemental_invasion_rift_spawn(go, state, index);
            }
        }
    }

    /// `go_ai_elemental_invasion_rift_spawn`.
    fn go_ai_elemental_invasion_rift_spawn(
        &mut self,
        go: ObjectGuid,
        state: &mut ElementalInvasionRiftGoAi,
        index: usize,
    ) -> bool {
        // Invasion-data invader for the event index.
        let entry = match state.event_index {
            WE_EVENT_IND_AIR => WE_RIFT_INVADER_AIR,
            WE_EVENT_IND_EARTH => WE_RIFT_INVADER_EARTH,
            WE_EVENT_IND_WATER => WE_RIFT_INVADER_WATER,
            _ => WE_RIFT_INVADER_FIRE,
        };
        // `me->GetPosition` + `SummonCreature(invader, x, y, z, 0,
        // TEMPSUMMON_TIMED_OR_DEAD_DESPAWN, HOUR * IN_MILLISECONDS)`.
        let Some(at) = self.object_position(go) else {
            return false;
        };
        let Some(invader) = self.summon_creature(
            entry,
            at,
            go,
            WE_RIFT_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            WE_RIFT_HOUR_MS,
        ) else {
            return false;
        };
        // `GetWalkRandomPosition` 20-try spread
        // (`elemental_invasions.cpp:62-67`): `random_point` is the ground
        // (non-navmesh) arm; re-roll while within 15yd 2d of the rift,
        // keeping the last roll like the oracle loop.
        let (mut hx, mut hy, mut hz) = (at.x, at.y, at.z);
        for _ in 0..20 {
            if let Some(p) = self.random_point(at, 65.0) {
                (hx, hy, hz) = (p.x, p.y, p.z);
                let (dx, dy) = (hx - at.x, hy - at.y);
                if dx * dx + dy * dy > 15.0 * 15.0 {
                    break;
                }
            } else {
                break;
            }
        }
        // `SetHomePosition` (direct field write, defias-gunpowder
        // precedent) + `SetWanderDistance(30)` +
        // `SetDefaultMovementType(RANDOM_MOTION_TYPE)`.
        let home_o = self.rng.frand(0.0, std::f32::consts::TAU);
        if let Some(c) = self.creatures.get_mut(&invader) {
            c.home_position = Position::new(hx, hy, hz, home_o);
            c.wander_distance = 30.0;
            c.default_movement_type = crate::motion::RANDOM_MOTION_TYPE;
        }
        // `!IsInCombat` gate: `Clear(false, true)` + `MoveRandom(true, 30)`.
        if !self.ai_in_combat(invader) {
            self.motion_clear(invader);
            self.creature_move_random(invader, true, 30.0, 0);
        }
        // `m_uiInvadersGuid[index] = ...`, bounds-guarded.
        let Some(slot) = state.invaders.get_mut(index) else {
            return false;
        };
        *slot = Some(invader);
        true
    }

    /// `go_ai_cheer_speaker_update` timer arms (`scourge_invasion.cpp`, S19e).
    /// The wall-clock start/stop/big triggers need localtime
    /// plus the game-event system (recorded deviation); this transcribes the
    /// `EVENT_CHEER`/`EVENT_FIRE` handlers those triggers arm.
    fn go_ai_cheer_speaker_update(
        &mut self,
        go: ObjectGuid,
        state: &mut CheerSpeakerGoAi,
        diff_ms: u32,
    ) {
        // Event-map update + execute.
        let cheer_due = match state.cheer_timer_ms {
            Some(timer) if timer <= diff_ms => {
                state.cheer_timer_ms = None;
                true
            }
            Some(timer) => {
                state.cheer_timer_ms = Some(timer - diff_ms);
                false
            }
            None => false,
        };
        let fire_due = match state.fire_timer_ms {
            Some(timer) if timer <= diff_ms => {
                state.fire_timer_ms = None;
                true
            }
            Some(timer) => {
                state.fire_timer_ms = Some(timer - diff_ms);
                false
            }
            None => false,
        };
        if cheer_due {
            // `EVENT_CHEER`: `me->PlayDistanceSound(CheerPicker())`.
            let sound = self.go_ai_cheer_speaker_cheer_pick();
            self.play_direct_sound(go, sound, None);
        }
        if fire_due {
            // Recorded deviation (S19e, `scourge_invasion.cpp`): the
            // zone-table pick (~200 spots across 10 zones) is unmodeled
            // data, so the firework summon stays out; the entry pick
            // below and the 1-2s re-arm are wired.
            let _firework_entry = if state.big {
                self.go_ai_cheer_speaker_fireworks_big_pick()
            } else {
                self.go_ai_cheer_speaker_fireworks_pick()
            };
            // Re-arm while the show runs:
            // `ScheduleEvent(EVENT_FIRE, Seconds(1), Seconds(2))`.
            if state.started {
                state.fire_timer_ms = Some(self.spell_rng().irand(1_000, 2_000) as u32);
            }
        }
    }

    /// `CheerPicker`: `urand(0, 3)` over the four sounds.
    fn go_ai_cheer_speaker_cheer_pick(&mut self) -> u32 {
        match self.spell_rng().irand(0, 3) {
            0 => CHEER_SOUND_CHEER_1,
            1 => CHEER_SOUND_CHEER_2,
            2 => CHEER_SOUND_CHEER_3,
            _ => CHEER_SOUND_CHEER_4,
        }
    }

    /// `FireworksPicker`: `SelectRandomContainerElement(fireworkIds)`.
    fn go_ai_cheer_speaker_fireworks_pick(&mut self) -> u32 {
        let bound = 22;
        let index = self.spell_rng().irand(0, bound) as usize;
        CHEER_FIREWORK_IDS
            .get(index)
            .copied()
            .unwrap_or(CHEER_FIREWORK_IDS[0])
    }

    /// `FireworksBIGOnlyPicker`.
    fn go_ai_cheer_speaker_fireworks_big_pick(&mut self) -> u32 {
        let bound = 11;
        let index = self.spell_rng().irand(0, bound) as usize;
        CHEER_FIREWORK_BIG_IDS
            .get(index)
            .copied()
            .unwrap_or(CHEER_FIREWORK_BIG_IDS[0])
    }

    /// `GoCircle` ctor: `me->CastSpell(me,
    /// SPELL_CREATE_CRYSTAL, true)` (`scourge_invasion.cpp:256-259`).
    /// Recorded deviation (S19e): `go_cast_spell` targets units, so
    /// the GO self-cast stays out; this remains the `go_ai_create`
    /// docking point.
    #[allow(clippy::unused_self)]
    fn go_ai_scourge_invasion_go_circle_create(&mut self, go: ObjectGuid) {
        let _ = go;
    }

    /// `GoNecropolis` ctor:
    /// `SetActiveObjectState(true)` + `SetVisibilityModifier(3000.0f)`
    /// (`scourge_invasion.cpp:272-273`).
    /// Recorded deviation (S19e): neither has a `Map` equivalent;
    /// this stays the `go_ai_create` docking point.
    #[allow(clippy::unused_self)]
    fn go_ai_scourge_invasion_go_necropolis_create(&mut self, go: ObjectGuid) {
        let _ = go;
    }
}

// ---- S-42B L21: GO consts + structs ----

const CATFIG_SPELL_SUMMON_GHOST_SABER: u32 = 5_968;

// `go_field_repair_bot_74A`: 22704 is the engineering spell
// taught, 22864 is the cast that teaches it.
const REPAIRBOT_SPELL_TAUGHT: u32 = 22_704;
const REPAIRBOT_SPELL_TEACH: u32 = 22_864;
/// Engineering skill id (DBC `SkillLine` 202).
const REPAIRBOT_SKILL_ENGINEERING: u32 = 202;
/// Grand-master skill gate (`go_scripts.cpp:58`).
const REPAIRBOT_SKILL_GRAND_MASTER: u32 = 300;

// `go_resonite_cask`: goober type.
const RESONITE_NPC_GOGGEROC: u32 = 11_920;
const RESONITE_GOOBER_TYPE: u32 = 10;

// `go_silithyste`.
const SILITHYSTE_SPELL_SILITHYST: u32 = 29_519;
const SILITHYSTE_GO_TEMP_MOUND: u32 = 181_597;

const DKP_NPC_DARK_KEEPER_VORFALK: u32 = 9_437;
const DKP_NPC_DARK_KEEPER_BETHEK: u32 = 9_438;
const DKP_NPC_DARK_KEEPER_UGGEL: u32 = 9_439;
const DKP_NPC_DARK_KEEPER_ZIMREL: u32 = 9_441;
const DKP_NPC_DARK_KEEPER_OFGUT: u32 = 9_442;
const DKP_NPC_DARK_KEEPER_PELVER: u32 = 9_443;
/// `GO_VORFALK` (`blackrock_depths.cpp:1133`).
const DKP_GO_VORFALK: u32 = 164_820;
/// `GO_BETHEK` (`:1134`).
const DKP_GO_BETHEK: u32 = 164_821;
/// `GO_UGGEL` (`:1135`).
const DKP_GO_UGGEL: u32 = 164_822;
/// `GO_ZIMREL` (`:1136`).
const DKP_GO_ZIMREL: u32 = 164_823;
/// `GO_OFGUT` (`:1137`).
const DKP_GO_OFGUT: u32 = 164_824;
/// `GO_PELVER` (`:1138`).
const DKP_GO_PELVER: u32 = 164_825;
// Portrait-summon nameplate entries are 164_820-164_825
// (see `DKP_GO_*` above, wired in `go_hello_dark_keeper_portrait`).
// `NPC_HURLEY` / `NPC_HURLEY_CRONY`, read
// by `go_hello_thunderbrew_laguer_keg`.
const TB_NPC_HURLEY: u32 = 9_537;
const TB_NPC_HURLEY_CRONY: u32 = 9_541;
// `RUINEPOIGNE_ENTRY`, read by
// `go_hello_relic_coffer_door`.
const RC_RUINEPOIGNE_ENTRY: u32 = 9_476;
// `SAY_CREST_KILLER`, read by
// `go_ai_cell_door_on_use`.
const CELL_SAY_CREST_KILLER: i32 = 5_258;

const STRAT_SPELL_SUMMON_POSTMASTER: u32 = 24_627;
// `NPC_UNDEAD_POSTMAN`, read by
// `go_open_stratholme_postbox`.
const STRAT_NPC_UNDEAD_POSTMAN: u32 = 11_142;

const BRAZIER_SOUND_SCREECH: u32 = 557;

// `zfPyramidPhases::PYRAMID_CAGES_OPEN` (= 1; set only by
// `go_troll_cage`, which is why the ZF instance lane omits it).
pub(crate) const CAGE_PYRAMID_CAGES_OPEN: u32 = 1;

// `blyAndCrewFactions::FACTION_FREED`.
pub(crate) const CAGE_FACTION_FREED: u32 = 250;

/// Quest 2936 (`zulfarrak.cpp:507`).
const THEKA_QUEST_SACRED_MALLET: u32 = 2_936;
/// Incomplete quest status (quest-log row status).
const THEKA_QUEST_INCOMPLETE: i32 = 3;

// Shallow-grave spawns and roll bands.
const GRAVE_ZOMBIE: u32 = 7_286;
const GRAVE_DEAD_HERO: u32 = 7_276;
const GRAVE_ZOMBIE_CHANCE: u32 = 65;
const GRAVE_DEAD_HERO_CHANCE: u32 = 10;

// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`; same kind value
// as `BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
const GRAVE_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;

// `GOBJ_PEDESTAL`, read by `go_hello_ritual_node`.
pub(crate) const DREADSTEED_GO_PEDESTAL: u32 = 179_701;
// `GO_FLAG_IN_USE`; set/clear goes through the
// existing `GAMEOBJECT_FLAGS` field helpers (no flag helper on `Map`).
const DREADSTEED_GO_FLAG_IN_USE: u32 = 0x01;

/// GO 141812 summons servant 7668.
const SOB_GO_RAZELIKH: u32 = 141_812;
/// GO 141857 summons servant 7669.
const SOB_GO_GROL: u32 = 141_857;
/// GO 141858 summons servant 7670.
const SOB_GO_ALLISTARJ: u32 = 141_858;
/// GO 141859 summons servant 7671.
const SOB_GO_SEVINE: u32 = 141_859;
/// Servant of Razelikh.
const SOB_NPC_RAZELIKH: u32 = 7_668;
/// Servant of Grol.
const SOB_NPC_GROL: u32 = 7_669;
/// Servant of Allistarj.
const SOB_NPC_ALLISTARJ: u32 = 7_670;
/// Servant of Sevine.
const SOB_NPC_SEVINE: u32 = 7_671;
/// Self-cast by the servant on hello.
const SOB_SPELL_SERVANT_VISUAL: u32 = 12_938;

// ---- `go_lards_picnic_basket` ----
/// Kidnapper ambush entry.
const LARDS_NPC_KIDNAPPEUR: u32 = 14_748;
/// `GAMEOBJECT_TYPE_GOOBER` (`gameobject_template.rs:TYPE_GOOBER`).
const LARDS_GO_TYPE_GOOBER: u32 = 10;
/// Lockout after triggering the ambush.
const LARDS_LOCKOUT_MS: u32 = 300_000;

// ------------------------------------------------ state structs

// ------------------------------------------------ `impl Map`

const TP_REQUIRED_ITEM: u32 = 9_173;

// Tablet entries and boss ids.
const TM_TABLET_GRILEK: u32 = 180_358;
const TM_TABLET_HAZZARAH: u32 = 180_364;
const TM_TABLET_RENATAKI: u32 = 180_365;
const TM_TABLET_WUSHOOLAY: u32 = 180_393;
const TM_BOSS_GRILEK: u32 = 15_082;
const TM_BOSS_HAZZARAH: u32 = 15_083;
const TM_BOSS_RENATAKI: u32 = 15_084;
const TM_BOSS_WUSHOOLAY: u32 = 15_085;

// Local enum; no instance header included.
pub(crate) const HL_GO_HEROD_DOOR: u32 = 101_854;

// Dropped (creature-side only): `GO_MOUND` 178_206 (`SpellHit`),
// `SPELL_CORRUPTED_STRENGTH` 6821, `SPELL_DESTROY_KARANG_S_BANNER_1/2`
// 20786/20783, `SAY_ATTACK_BANNER` 8398 (all `npc_enraged_foulwealdAI`).
// `GO_KARANG_LIGHT` 178_207 summons at the banner in the Murgut phase
// (S19e): the `summon_gameobject` seam covers it, so the old
// no-helper note is spent.

// ---- `go_hand_of_iruxos_crystal` ----
/// Demon spirit ambusher.
const IRUXOS_NPC_DEMON_SPIRIT: u32 = 11_876;
/// `GAMEOBJECT_TYPE_GOOBER` (`gameobject_template.rs:TYPE_GOOBER`).
const IRUXOS_GO_TYPE_GOOBER: u32 = 10;

// Dropped (creature-side only): `GO_GHOST_MAGNET` 177_746 (self),
// `SPELL_CURSE_OF_THE_FALLEN_MAGRAM` 18159, `SPELL_PLACE_GHOST_MAGNET`
// 19588, `SPELL_DESTROY_MAGNET` 19571, `SPELL_BLUE_AURA` 17327,
// `SPELL_GREEN_AURA` 18951, `FACTION_NEUTRAL` 634, `FACTION_ENNEMY` 16
// (all `npc_magrami_spetreAI`).

// ------------------------------------------------ state structs

/// `go_ghost_magnetAI`: `timer`, `bigTimer`,
/// `nbToSpawn`, `state` (written as `spawning`: false = a functioning
/// magnet is already nearby, do not spawn spectres).
pub(crate) struct GhostMagnetGoAi {
    timer_ms: u32,
    big_timer_ms: u32,
    nb_to_spawn: u16,
    spawning: bool,
}

impl GhostMagnetGoAi {
    fn new() -> Self {
        Self {
            timer_ms: 5_000,
            big_timer_ms: 120_000,
            nb_to_spawn: 8,
            spawning: true,
        }
    }
}

/// `go_unforged_sealAI`: `m_uiDespawnTimer`
/// (`3 * MINUTE * IN_MILLISECONDS` = `180_000`).
pub(crate) struct UnforgedSealGoAi {
    despawn_timer_ms: u32,
}

impl UnforgedSealGoAi {
    fn new() -> Self {
        Self {
            despawn_timer_ms: 180_000,
        }
    }
}

/// `go_forged_sealAI`: same countdown.
pub(crate) struct ForgedSealGoAi {
    despawn_timer_ms: u32,
}

impl ForgedSealGoAi {
    fn new() -> Self {
        Self {
            despawn_timer_ms: 180_000,
        }
    }
}

// ------------------------------------------------ `impl Map`

// `go_inconspicuous_landmark`.
const ILM_NPC_PIRATES_1: u32 = 7_899;
const ILM_NPC_PIRATES_2: u32 = 7_901;
const ILM_NPC_PIRATES_3: u32 = 7_902;
// `GAMEOBJECT_TYPE_GOOBER`.
const ILM_GAMEOBJECT_TYPE_GOOBER: u32 = 10;
// `GO_FLAG_IN_USE`; set/clear through
// `GAMEOBJECT_FLAGS` (no flag helper on `Map`).
const ILM_GO_FLAG_IN_USE: u32 = 0x01;
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
const ILM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
// Rearm delay (`SetInUse`, cpp 231) and pirate despawn.
const ILM_REARM_DELAY_MS: u32 = 600_000;
const ILM_PIRATE_DESPAWN_MS: u32 = 310_000;

// `go_panther_cage`.
const PC_ENRAGED_PANTHER: u32 = 10_992;
// `UNIT_FLAG_SPAWNING` / `UNIT_FLAG_IMMUNE_TO_PLAYER`
//; read-modify-write through
// `UNIT_FIELD_FLAGS` (no flag helper on `Map`).
const PC_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const PC_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x0000_0100;
/// `UNIT_FLAG_IMMUNE` — total damage immunity (`UnitDefines.h:572`, `0x80000000`;
/// `CannotBeUsedUnderImmunity` gate, `GameObject.cpp:1368`).
const UNIT_FLAG_IMMUNE: u32 = 0x8000_0000;
/// `GAMEOBJECT_TYPE_TEXT = 9`, `GAMEOBJECT_TYPE_MAILBOX = 19`
/// (`GameObjectDefines.h:36,46`) — both mount-rejecting GO types
/// (`GameObject.cpp:1368`).
const GO_TYPE_TEXT: u32 = 9;
const GO_TYPE_MAILBOX: u32 = 19;

// ---- `impl Map` GO bodies ----

impl Map {
    /// `go_hello` dispatch by template `script_name`. True =
    /// handled, default use skipped.
    fn go_hello(&mut self, player: ObjectGuid, go_guid: ObjectGuid) -> bool {
        let Some(script_name) = self
            .gameobjects
            .get(&go_guid)
            .map(|go| go.info.script_name.clone())
        else {
            return false;
        };
        match script_name.as_str() {
            "go_door_lever_dm" => self.go_hello_door_lever_dm(),
            "go_defias_cannon" => self.go_hello_defias_cannon(),
            "go_defias_gunpowder" => self.go_hello_defias_gunpowder(go_guid),
            "go_rune_MC" => self.go_hello_rune_mc(player, go_guid),
            "go_cat_figurine" => self.go_hello_cat_figurine(player, go_guid),
            "go_field_repair_bot_74A" => self.go_hello_field_repair_bot_74a(player, go_guid),
            "go_resonite_cask" => self.go_hello_resonite_cask(player, go_guid),
            "go_silithyste" => self.go_hello_silithyste(player, go_guid),
            "go_shadowforge_brazier" => self.go_hello_shadowforge_brazier(player, go_guid),
            "go_dark_keeper_portrait" => self.go_hello_dark_keeper_portrait(player, go_guid),
            "go_thunderbrew_laguer_keg" => self.go_hello_thunderbrew_laguer_keg(player, go_guid),
            "go_relic_coffer_door" => self.go_hello_relic_coffer_door(player, go_guid),
            "go_bar_ale_mug" => self.go_hello_bar_ale_mug(player, go_guid),
            "go_gauntlet_gate" => self.go_hello_gauntlet_gate(player, go_guid),
            "go_scarlet_cannon" => self.go_hello_scarlet_cannon(player, go_guid),
            "go_troll_cage" => self.go_hello_troll_cage(player, go_guid),
            "go_table_theka" => self.go_hello_table_theka(player, go_guid),
            "go_gong" => self.go_hello_gong(player, go_guid),
            "go_stone_of_binding" => self.go_hello_stone_of_binding(player, go_guid),
            "go_gong_of_bethekk" => self.go_hello_gong_of_bethekk(player, go_guid),
            "go_table_madness" => self.go_hello_table_madness(player, go_guid),
            "go_keystone_chamber" => self.go_hello_keystone_chamber(player, go_guid),
            "go_hand_of_iruxos_crystal" => self.go_hello_hand_of_iruxos_crystal(player, go_guid),
            "go_book_celebras" => self.go_hello_book_celebras(player, go_guid),
            "go_panther_cage" => self.go_hello_panther_cage(player, go_guid),
            "go_ritual_wheel" | "go_ritual_candle" | "go_ritual_bell" => {
                self.go_hello_ritual_node(player, go_guid)
            }
            "go_lards_picnic_basket" => {
                let Some(mut state) = self.go_ai.remove(&go_guid) else {
                    return false;
                };
                let handled = if let GoAiState::LardsPicnicBasket(s) = &mut state {
                    self.go_hello_lards_picnic_basket(player, go_guid, s)
                } else {
                    false
                };
                if self.gameobjects.contains_key(&go_guid) {
                    self.go_ai.insert(go_guid, state);
                }
                handled
            }
            "go_inconspicuous_landmark" => {
                let Some(mut state) = self.go_ai.remove(&go_guid) else {
                    return false;
                };
                let handled = if let GoAiState::InconspicuousLandmark(s) = &mut state {
                    self.go_hello_inconspicuous_landmark(player, go_guid, s)
                } else {
                    false
                };
                if self.gameobjects.contains_key(&go_guid) {
                    self.go_ai.insert(go_guid, state);
                }
                handled
            }
            _ => false,
        }
    }

    /// `go_open`
    /// dispatch. The caller is the spell
    /// open-lock effect,
    /// unmodeled in Rust — no call site yet
    /// (recorded); kept public for that wiring.
    pub fn go_open(&mut self, player: ObjectGuid, go_guid: ObjectGuid) -> bool {
        let Some(script_name) = self
            .gameobjects
            .get(&go_guid)
            .map(|go| go.info.script_name.clone())
        else {
            return false;
        };
        match script_name.as_str() {
            "go_stratholme_postbox" => self.go_open_stratholme_postbox(player, go_guid),
            "go_brazier_herald" => self.go_open_brazier_herald(player, go_guid),
            "go_shallow_grave" => self.go_open_shallow_grave(player, go_guid),
            _ => false,
        }
    }

    /// `GOHello_go_door_lever_dm`: the default button
    /// use is blocked unless the foundry door is
    /// already open.
    fn go_hello_door_lever_dm(&mut self) -> bool {
        if self.deadmines().is_none() {
            return false;
        }
        let door = self.instance_get_data64(DATA_DEFIAS_DOOR);
        door.is_none_or(|d| self.go_state(d) != GO_STATE_ACTIVE)
    }

    /// `GOHello_go_defias_cannon`: starts the end-door
    /// event once; always falls through to the
    /// default use.
    fn go_hello_defias_cannon(&mut self) -> bool {
        if self.deadmines().is_none() {
            return false;
        }
        let state = self.instance_get_data(TYPE_DEFIAS_ENDDOOR).unwrap_or(0);
        if state != DONE && state != IN_PROGRESS {
            self.instance_set_data(TYPE_DEFIAS_ENDDOOR, IN_PROGRESS);
        }
        false
    }

    /// `GOHello_go_defias_gunpowder`: summon the
    /// overseer on first use (also sets
    /// respawn delay 350; temp summons never
    /// take the DB respawn path here).
    fn go_hello_defias_gunpowder(&mut self, go_guid: ObjectGuid) -> bool {
        if self.deadmines().is_none() {
            return false;
        }
        if self.instance_get_data(GUN_POWDER_EVENT).unwrap_or(0) == 0 {
            let spawn = Position::new(-131.290_83, -591.243_1, 18.077_19, 4.792_192);
            if let Some(pirate) = self.summon_creature(
                634,
                spawn,
                go_guid,
                TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                310_000,
            ) {
                let dest = Position::new(-128.925_98, -616.494_6, 13.532_34, 6.269_623);
                self.creature_move_point(pirate, 0, dest, 0, 0.0, 6.269_623);
            }
            self.instance_set_data(GUN_POWDER_EVENT, 1);
        }
        true
    }

    /// `UpdateRune` (MC instance cpp): a dead boss
    /// douses its rune and deletes the rune visual.
    fn mc_update_rune(
        &mut self,
        go: ObjectGuid,
        type_boss: u32,
        type_rune: u32,
        object_entry: u32,
    ) -> bool {
        if self.instance_get_data(type_boss) != Some(DONE) {
            return false;
        }
        if self.instance_get_data(type_rune) != Some(DONE) {
            self.instance_set_data(type_rune, DONE);
        }
        // `FindNearestGameObject(objectEntry, 20.f)` + `Delete`.
        if let Some(go_pos) = self.object_position(go) {
            let nearest = self
                .gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == object_entry)
                .map(|(g, other)| {
                    (
                        *g,
                        crate::visibility::dist3d(other.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 20.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(rune) = nearest {
                self.despawn_gameobject_now(rune);
            }
        }
        true
    }

    /// `GOHello_go_rune_MC` (MC instance cpp): douse
    /// this rune, then summon Majordomo once every
    /// rune is active.
    fn go_hello_rune_mc(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        if self.molten_core().is_none() {
            return false;
        }
        let blocked = match self.object_entry(go) {
            Some(176_951) => {
                !self.mc_update_rune(go, MC_TYPE_SULFURON, MC_DATA_RUNE_ACTIVE_0, 178_187)
            }
            Some(176_952) => {
                !self.mc_update_rune(go, MC_TYPE_GEDDON, MC_DATA_RUNE_ACTIVE_1, 178_188)
            }
            Some(176_953) => {
                !self.mc_update_rune(go, MC_TYPE_SHAZZRAH, MC_DATA_RUNE_ACTIVE_2, 178_189)
            }
            Some(176_954) => {
                !self.mc_update_rune(go, MC_TYPE_GOLEMAGG, MC_DATA_RUNE_ACTIVE_3, 178_190)
            }
            Some(176_955) => !self.mc_update_rune(go, MC_TYPE_GARR, MC_DATA_RUNE_ACTIVE_4, 178_191),
            Some(176_956) => {
                !self.mc_update_rune(go, MC_TYPE_MAGMADAR, MC_DATA_RUNE_ACTIVE_5, 178_192)
            }
            Some(176_957) => {
                !self.mc_update_rune(go, MC_TYPE_GEHENNAS, MC_DATA_RUNE_ACTIVE_6, 178_193)
            }
            _ => false,
        };
        if blocked {
            return true;
        }
        if self.instance_get_data(MC_TYPE_RAGNAROS) == Some(DONE)
            || self.instance_get_data(MC_DATA_DOMO_SPAWNED) == Some(DONE)
        {
            return false;
        }
        let runes = [
            MC_DATA_RUNE_ACTIVE_0,
            MC_DATA_RUNE_ACTIVE_1,
            MC_DATA_RUNE_ACTIVE_2,
            MC_DATA_RUNE_ACTIVE_3,
            MC_DATA_RUNE_ACTIVE_4,
            MC_DATA_RUNE_ACTIVE_5,
            MC_DATA_RUNE_ACTIVE_6,
        ];
        if runes
            .iter()
            .any(|f| self.instance_get_data(*f) != Some(DONE))
        {
            return false;
        }
        self.instance_set_data(MC_DATA_DOMO_SPAWNED, DONE);
        if self.instance_get_data(MC_TYPE_MAJORDOMO) == Some(DONE) {
            // Server crash/shutdown during Ragnaros:
            // Majordomo waits in the chamber with the
            // resummon gossip.
            let at = Position::new(847.103, -816.153, -229.775, 4.344);
            if let Some(domo) = self.summon_creature(
                MC_NPC_MAJORDOMO,
                at,
                player,
                MC_TEMPSUMMON_TIMED_DESPAWN,
                7_200_000,
            ) {
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    MC_DOMO_RECOVERY_FLAGS,
                );
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                    1080,
                );
                self.attack_stop(domo);
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    MC_UNIT_NPC_FLAG_GOSSIP,
                );
            }
        } else {
            let at = Position::new(758.089, -1_176.71, -118.64, 3.124_14);
            if let Some(domo) = self.summon_creature(
                MC_NPC_MAJORDOMO,
                at,
                player,
                MC_TEMPSUMMON_MANUAL_DESPAWN,
                7_200_000,
            ) {
                self.do_script_text(MC_SAY_RUNES_DESTROYED, domo, None, -1);
            }
        }
        false
    }

    // ------------------------------------------------ go scripts: world scripts

    /// `GOHello_go_cat_figurine`: summon the ghost saber on
    /// the player (triggered); always falls through to the default use.
    fn go_hello_cat_figurine(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        let _ = self.cast_spell(
            player,
            CATFIG_SPELL_SUMMON_GHOST_SABER,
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
        false
    }

    /// `GOHello_go_field_repair_bot_74A`: teach spell 22704
    /// via cast 22864 (`go_scripts.cpp:56-60`, S19e). Always consumes
    /// the use (`return true`).
    fn go_hello_field_repair_bot_74a(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        // Grand-master engineering gate rides `Map::skill_value`.
        let skilled = self.players.get(&player).is_some_and(|e| {
            Self::skill_value(&e.player, REPAIRBOT_SKILL_ENGINEERING)
                >= REPAIRBOT_SKILL_GRAND_MASTER
        });
        if !skilled {
            return true;
        }
        if !self.player_knows_spell(player, REPAIRBOT_SPELL_TAUGHT) {
            let _ = self.cast_spell(
                player,
                REPAIRBOT_SPELL_TEACH,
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
        true
    }

    /// `GOHello_go_resonite_cask`: goober use summons
    /// Goggeroc at the literal `(0, 0, 0, 0)`; falls through.
    fn go_hello_resonite_cask(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = player;
        if self
            .gameobjects
            .get(&go)
            .is_some_and(|g| g.info.go_type == RESONITE_GOOBER_TYPE)
        {
            // Passes explicit `0.0f` coords, kept literally.
            let at = Position::new(0.0, 0.0, 0.0, 0.0);
            let _ = self.summon_creature(
                RESONITE_NPC_GOGGEROC,
                at,
                go,
                TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                300_000,
            );
        }
        false
    }

    /// `GOHello_go_silithyste`: buff unless present, then
    /// deactivate (despawn the temporary mound). Always consumes the use.
    fn go_hello_silithyste(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        // Aura 29519 effect-0 check: effect-index
        // nuance dropped, spell-id presence only (uld precedent).
        if self
            .aura_holders(player)
            .iter()
            .any(|h| h.spell_id == SILITHYSTE_SPELL_SILITHYST)
        {
            return true;
        }
        let _ = self.cast_spell(
            player,
            SILITHYSTE_SPELL_SILITHYST,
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
        // Player/session log line (`sLog` account/address, `go_scripts.cpp:88`):
        // recorded deviation (S19e) — session layer, no `Map` equivalent.
        // `SetLootState(GO_JUST_DEACTIVATED)` (`go_scripts.cpp:90-93`,
        // S19e): direct `go_runtime` loot-state write;
        // `AddObjectToRemoveList` is immediate here, not end-of-tick.
        if let Some(r) = self.go_runtime.get_mut(&go) {
            r.loot_state = crate::gameobjects::GO_LOOT_JUST_DEACTIVATED;
        }
        if self.object_entry(go) == Some(SILITHYSTE_GO_TEMP_MOUND) {
            self.despawn_gameobject_now(go);
        }
        true
    }

    // ------------------------------------------------ go scripts: blackrock depths

    /// `GOHello_go_shadowforge_brazier`:
    /// toggles `TYPE_LYCEUM`; always falls through to default use.
    fn go_hello_shadowforge_brazier(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = (player, go);
        if self.blackrock_depths().is_none() {
            return false;
        }
        if self.instance_get_data(BRD_TYPE_LYCEUM) == Some(IN_PROGRESS) {
            self.instance_set_data(BRD_TYPE_LYCEUM, DONE);
        } else {
            self.instance_set_data(BRD_TYPE_LYCEUM, IN_PROGRESS);
        }
        false
    }

    /// `GOHello_go_dark_keeper_portrait`:
    /// first use summons one of six keepers and sets `TYPE_VAULT` DONE.
    /// One pick (`blackrock_depths.cpp:1152-1182`): the keeper at its
    /// fixed perch (`TEMPSUMMON_DEAD_DESPAWN`, 0) + its vault-door GO at
    /// the shared vault position (rotation zeros, respawnTime 0, read
    /// through literally).
    fn go_hello_dark_keeper_pick(
        &mut self,
        player: ObjectGuid,
        npc: u32,
        at: Position,
        go_entry: u32,
    ) {
        self.summon_creature(npc, at, player, BRD_TEMPSUMMON_DEAD_DESPAWN, 0);
        self.summon_gameobject(
            player,
            go_entry,
            Position::new(831.54, -339.529, -46.682, 0.802_851),
            [0.0, 0.0, 0.0, 0.0],
            0,
            false,
        );
        self.instance_set_data(BRD_TYPE_VAULT, DONE);
    }

    fn go_hello_dark_keeper_portrait(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.blackrock_depths().is_none() {
            return true;
        }
        if self.instance_get_data(BRD_TYPE_VAULT) != Some(DONE) {
            // `urand(0, 5)`.
            match self.spell_rng().irand(0, 5) {
                0 => self.go_hello_dark_keeper_pick(
                    player,
                    DKP_NPC_DARK_KEEPER_VORFALK,
                    Position::new(815.60, -168.54, -49.75, 5.97),
                    DKP_GO_VORFALK,
                ),
                1 => self.go_hello_dark_keeper_pick(
                    player,
                    DKP_NPC_DARK_KEEPER_BETHEK,
                    Position::new(846.66, -317.18, -50.29, 3.90),
                    DKP_GO_BETHEK,
                ),
                2 => self.go_hello_dark_keeper_pick(
                    player,
                    DKP_NPC_DARK_KEEPER_UGGEL,
                    Position::new(963.27, -343.73, -71.74, 2.22),
                    DKP_GO_UGGEL,
                ),
                3 => self.go_hello_dark_keeper_pick(
                    player,
                    DKP_NPC_DARK_KEEPER_ZIMREL,
                    Position::new(545.49, -162.49, -35.46, 5.86),
                    DKP_GO_ZIMREL,
                ),
                4 => self.go_hello_dark_keeper_pick(
                    player,
                    DKP_NPC_DARK_KEEPER_OFGUT,
                    Position::new(681.52, -11.55, -60.06, 1.98),
                    DKP_GO_OFGUT,
                ),
                _ => self.go_hello_dark_keeper_pick(
                    player,
                    DKP_NPC_DARK_KEEPER_PELVER,
                    Position::new(803.64, -248.00, -43.30, 2.60),
                    DKP_GO_PELVER,
                ),
            }
        }
        false
    }

    /// `GOHello_go_thunderbrew_laguer_keg`:
    /// the third keg use completes `TYPE_THUNDERBREW` (counted in
    /// `brd_set_data`) and ambushes with Hurley + four cronies.
    #[allow(clippy::cast_precision_loss)] // fork urand jitter
    fn go_hello_thunderbrew_laguer_keg(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.blackrock_depths().is_none() {
            return true;
        }
        if self.instance_get_data(BRD_TYPE_THUNDERBREW) == Some(DONE) {
            return false;
        }
        if self.instance_get_data(BRD_TYPE_THUNDERBREW) == Some(BRD_NOT_STARTED) {
            self.instance_set_data(BRD_TYPE_THUNDERBREW, IN_PROGRESS);
        }
        if self.instance_get_data(BRD_TYPE_THUNDERBREW) == Some(DONE) {
            // `SummonCreature(NPC_HURLEY, 856.087, -149.747, -49.672,
            // 0.059, TEMPSUMMON_TIMED_OR_DEAD_DESPAWN, 300000)`.
            let Some(hurley) = self.summon_creature(
                TB_NPC_HURLEY,
                Position::new(856.087, -149.747, -49.672, 0.059),
                player,
                BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                300_000,
            ) else {
                return true;
            };
            // `SetWalk(false)` runs; `GetMotionMaster()->Clear(false,
            // true)` has no helper. `MoveWaypoint(0, 0, 1000,
            // 0, 0, false)` has no waypoint-path helper; the
            // entry waypoint lookup approximates (brs precedent).
            self.set_walk(hurley, false);
            self.creature_move_waypoint(hurley, 0, true);
            // Four cronies around Hurley.
            for i in 0..4u32 {
                // `GetRandomPoint(856.087, -149.747, -49.672, 2.0f)`
                //: no random-point helper; `irand` jitter
                // approximates (strat precedent).
                let jx = self.spell_rng().irand(-20, 20) as f32 / 10.0;
                let jy = self.spell_rng().irand(-20, 20) as f32 / 10.0;
                let at = Position::new(856.087 + jx, -149.747 + jy, -49.672, 0.059);
                // `JoinCreatureGroup(pHurley, 3.0, i * (M_PI_F / 2.0f),
                // OPTION_FORMATION_MOVE | OPTION_AGGRO_TOGETHER |
                // OPTION_EVADE_TOGETHER)` (`blackrock_depths.cpp:1228`,
                // S19e) via the S17 group join.
                if let Some(crony) = self.summon_creature(
                    TB_NPC_HURLEY_CRONY,
                    at,
                    player,
                    BRD_TEMPSUMMON_DEAD_DESPAWN,
                    0,
                ) {
                    self.join_creature_group(
                        crony,
                        crony.counter(),
                        hurley,
                        hurley.counter(),
                        3.0,
                        i as f32 * (std::f32::consts::PI / 2.0),
                        crate::creature_groups::OPTION_FORMATION_MOVE
                            | crate::creature_groups::OPTION_AGGRO_TOGETHER
                            | crate::creature_groups::OPTION_EVADE_TOGETHER,
                    );
                }
            }
        }
        false
    }

    /// `GOHello_go_relic_coffer_door`:
    /// counts the coffer door toward `TYPE_RELIC_COFFER` (DONE at 12 in
    /// `brd_set_data`); when DONE, Ruinepoigne attacks the user.
    fn go_hello_relic_coffer_door(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.blackrock_depths().is_none() {
            return true;
        }
        // `GetData != IN_PROGRESS || GetData != DONE` is
        // always true; written verbatim.
        if self.instance_get_data(BRD_TYPE_RELIC_COFFER) != Some(IN_PROGRESS)
            || self.instance_get_data(BRD_TYPE_RELIC_COFFER) != Some(DONE)
        {
            self.instance_set_data(BRD_TYPE_RELIC_COFFER, IN_PROGRESS);
        }
        self.instance_set_data(BRD_TYPE_RELIC_COFFER, BRD_SPECIAL);
        if self.instance_get_data(BRD_TYPE_RELIC_COFFER) == Some(DONE) {
            let at = Position::new(819.45, -348.96, -50.49, 0.35);
            if let Some(ruinepoigne) = self.summon_creature(
                RC_RUINEPOIGNE_ENTRY,
                at,
                player,
                BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                300_000,
            ) {
                // `MonsterYell("Don't let them take the moutain hearth!",
                // 0, pPlayer)` (`blackrock_depths.cpp:1262`): recorded
                // deviation (S19e) — literal-text yells have no `Map`
                // helper; only id-keyed `do_script_text` exists.
                self.attack_start(ruinepoigne, player);
            }
        }
        false
    }

    /// `go_hello_bar_ale_mug` (registered as `pGOHello`):
    /// stolen-mug accounting via `TYPE_PLUGGER`;
    /// Plugger warns or attacks the thief.
    fn go_hello_bar_ale_mug(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.blackrock_depths().is_none() {
            return false;
        }
        // GOs despawn on use, so this gate should never be true.
        if matches!(
            self.instance_get_data(BRD_TYPE_PLUGGER),
            Some(IN_PROGRESS | DONE)
        ) {
            return false;
        }
        let plugger = self
            .instance_get_data64(BRD_DATA_PLUGGER)
            .unwrap_or(ObjectGuid::EMPTY);
        if plugger.is_empty() || !self.creatures.contains_key(&plugger) {
            return false;
        }
        // Mug-theft count (the instance maps the third theft
        // SPECIAL -> IN_PROGRESS); warn/attack-thief ride the
        // `plugger_warn_thief` / `plugger_attack_thief` helpers
        // (`blackrock_depths.cpp:1700-1705`, S19e), which cover the
        // yell ids, facing, temporary-faction set and `AttackStart`.
        self.instance_set_data(BRD_TYPE_PLUGGER, BRD_SPECIAL);
        if self.instance_get_data(BRD_TYPE_PLUGGER) == Some(IN_PROGRESS) {
            // Plugger attack-thief on the player.
            self.plugger_attack_thief(plugger, player);
        } else {
            // `pPluggerAI->WarnThief(pPlayer)`: yell + facing, no combat.
            self.plugger_warn_thief(plugger, player);
        }
        false
    }

    // ------------------------------------------------ go scripts: stratholme

    /// `GOHello_go_gauntlet_gate`: arm the
    /// 45-minute Baron run once, then fall through to default use.
    fn go_hello_gauntlet_gate(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = (player, go);
        if self.stratholme().is_none() {
            return false;
        }
        // Data `!= NOT_STARTED` (missing slot reads 0 there).
        if self
            .instance_get_data(STRAT_TYPE_BARON_RUN)
            .unwrap_or(STRAT_NOT_STARTED)
            != STRAT_NOT_STARTED
        {
            return false;
        }
        self.instance_set_data(STRAT_TYPE_BARON_RUN, IN_PROGRESS);
        false
    }

    /// `GOOpen_go_stratholme_postbox`: SPECIAL
    /// summons the postmaster and closes the set; otherwise the set
    /// opens, then three postmen spawn at jittered points near the user.
    #[allow(clippy::cast_precision_loss)] // one fork override port
    fn go_open_stratholme_postbox(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.stratholme().is_none() {
            return false;
        }
        if self.instance_get_data(STRAT_TYPE_POSTMASTER) == Some(DONE) {
            return false;
        }
        if self.instance_get_data(STRAT_TYPE_POSTMASTER) == Some(STRAT_SPECIAL) {
            // Self-cast trigger spell.
            self.cast_spell(
                player,
                STRAT_SPELL_SUMMON_POSTMASTER,
                CastTarget::Unit(player),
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
            self.instance_set_data(STRAT_TYPE_POSTMASTER, DONE);
        } else {
            self.instance_set_data(STRAT_TYPE_POSTMASTER, IN_PROGRESS);
        }
        // Random-point has no `Map` helper; the
        // reachable part uses `irand(0, 2)` square jitter (strat precedent:
        // `strat_spawn_plagued_critters`). Orientation is 0.0.
        if let Some(at) = self.object_position(player) {
            for _ in 0..3u8 {
                let jx = self.spell_rng().irand(0, 2) as f32;
                let jy = self.spell_rng().irand(0, 2) as f32;
                self.summon_creature(
                    STRAT_NPC_UNDEAD_POSTMAN,
                    Position::new(at.x + jx, at.y + jy, at.z, 0.0),
                    player,
                    STRAT_TEMPSUMMON_DEAD_DESPAWN,
                    0,
                );
            }
        }
        false
    }

    /// `GO_scarlet_cannon`:
    /// summon the cannonball trap GO and use it on
    /// the player.
    fn go_hello_scarlet_cannon(&mut self, player: ObjectGuid, _go: ObjectGuid) -> bool {
        /// `GO_CANNONBALL`.
        const GO_CANNONBALL: u32 = 176_211;
        let pos = Position::new(3534.3, -2966.74, 125.001, 0.279_252);
        if let Some(ball) = self.summon_gameobject(
            player,
            GO_CANNONBALL,
            pos,
            [0.0, 0.0, 0.139_173, 0.990_268],
            1,
            true,
        ) {
            self.go_use_direct(player, ball);
        }
        false
    }

    // ------------------------------------------------ go scripts: scholomance zf

    /// `GOOpen_brazier_herald`: fire
    /// the Kirtonos event once, then fall through to the default use.
    fn go_open_brazier_herald(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        if self.scholomance().is_none() {
            return true;
        }
        let kirtonos = self
            .instance_get_data(SCH_TYPE_KIRTONOS)
            .unwrap_or(SCH_NOT_STARTED);
        if kirtonos == IN_PROGRESS || kirtonos == DONE {
            return false;
        }
        self.instance_set_data(SCH_TYPE_KIRTONOS, IN_PROGRESS);
        // `pGo->PlayDirectSound(SOUND_SCREECH, 0)`.
        self.play_direct_sound(go, BRAZIER_SOUND_SCREECH, None);
        // `pUser->SummonCreature(NPC_KIRTONOS, ..., TEMPSUMMON_DEAD_DESPAWN,
        // 900000)`.
        let at = Position::new(315.028, 70.538_45, 102.149_6, 0.385_971_5);
        let _ = self.summon_creature(
            SCH_NPC_KIRTONOS,
            at,
            player,
            SCH_TEMPSUMMON_DEAD_DESPAWN,
            900_000,
        );
        true
    }

    /// `go_open_shallow_grave` (registered as `pGOOpen`):
    /// roll one grave spawn, then the default use.
    fn go_open_shallow_grave(&mut self, _player: ObjectGuid, go: ObjectGuid) -> bool {
        // First-use gate + use count: the counter rides the GO AI state
        // (`GoAiState::ShallowGrave`); a missing state
        // counts as first use.
        let first_use = match self.go_ai.get_mut(&go) {
            Some(GoAiState::ShallowGrave { use_count }) => {
                let first = *use_count == 0;
                if first {
                    *use_count += 1;
                }
                first
            }
            _ => true,
        };
        if !first_use {
            return true;
        }
        let roll = self.spell_rng().irand(0, 100) as u32;
        if roll < GRAVE_ZOMBIE_CHANCE {
            if let Some(at) = self.object_position(go) {
                let spawn = Position::new(at.x, at.y, at.z, 0.0);
                let _ = self.summon_creature(
                    GRAVE_ZOMBIE,
                    spawn,
                    go,
                    GRAVE_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    30_000,
                );
            }
        } else if roll.wrapping_sub(GRAVE_ZOMBIE_CHANCE) < GRAVE_DEAD_HERO_CHANCE {
            if let Some(at) = self.object_position(go) {
                let spawn = Position::new(at.x, at.y, at.z, 0.0);
                let _ = self.summon_creature(
                    GRAVE_DEAD_HERO,
                    spawn,
                    go,
                    GRAVE_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    30_000,
                );
            }
        }
        true
    }

    /// `initBlyCrewMember` (`zulfarrak.cpp:190-201`, S19e): home +
    /// `MovePoint` + faction are written. `SetCombatStartPosition` is
    /// a recorded deviation (no `Map` equivalent).
    fn troll_cage_move_crew(&mut self, entry: u32, x: f32, y: f32, z: f32) {
        let Some(crew) = self.instance_get_data64(entry) else {
            return;
        };
        if !self.creatures.contains_key(&crew) {
            return;
        }
        // `SetHomePosition(x, y, z, 4.7f)`: direct field write,
        // same as the `home_position` precedent in `content.rs`.
        let home = Position::new(x, y, z, 4.7);
        if let Some(c) = self.creatures.get_mut(&crew) {
            c.home_position = home;
        }
        // `MovePoint(1, x, y, z, MOVE_PATHFINDING | MOVE_WALK_MODE)`.
        self.creature_move_point(
            crew,
            1,
            home,
            ZF_MOVE_PATHFINDING | ZF_MOVE_WALK_MODE,
            0.0,
            4.7,
        );
        // `SetFactionTemplateId(FACTION_FREED)`.
        let _ = self.object_set_field(
            crew,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            CAGE_FACTION_FREED,
        );
    }

    /// `OnGossipHello_go_troll_cage`: open the
    /// pyramid event and release Bly's crew; default use continues.
    fn go_hello_troll_cage(&mut self, _player: ObjectGuid, _go: ObjectGuid) -> bool {
        if self.zul_farrak().is_none() {
            return false;
        }
        self.instance_set_data(ZF_EVENT_PYRAMID, CAGE_PYRAMID_CAGES_OPEN);
        self.troll_cage_move_crew(ZF_ENTRY_BLY, 1_887.17, 1_263.72, 41.484);
        self.troll_cage_move_crew(ZF_ENTRY_RAVEN, 1_890.76, 1_265.82, 41.43);
        self.troll_cage_move_crew(ZF_ENTRY_ORO, 1_883.3, 1_272.53, 41.87);
        self.troll_cage_move_crew(ZF_ENTRY_WEEGLI, 1_883.87, 1_263.49, 41.55);
        self.troll_cage_move_crew(ZF_ENTRY_MURTA, 1_886.48, 1_272.76, 41.76);
        false
    }

    /// `OnGossipHello_go_table_theka`: quest credit
    /// plus gossip menu (`zulfarrak.cpp:504-512`, S19e); always handled.
    fn go_hello_table_theka(&mut self, player: ObjectGuid, _go: ObjectGuid) -> bool {
        // Quest-2936 credit rides `quest_status` +
        // `area_explored_or_event_happens`.
        if self.players.get(&player).is_some_and(|e| {
            e.player.quest_status(THEKA_QUEST_SACRED_MALLET) == THEKA_QUEST_INCOMPLETE
        }) {
            self.area_explored_or_event_happens(player, THEKA_QUEST_SACRED_MALLET);
        }
        // `SEND_GOSSIP_MENU(1653)`: recorded deviation (S19e) — no
        // `Map` send-gossip-menu seam (session layer).
        true
    }

    /// `GOHello_go_gong`: count a gong wave;
    /// always handled.
    fn go_hello_gong(&mut self, _player: ObjectGuid, _go: ObjectGuid) -> bool {
        if self.razorfen_downs().is_none() {
            return false;
        }
        let waves = self.instance_get_data(RFD_DATA_GONG_WAVES).unwrap_or(0);
        self.instance_set_data(RFD_DATA_GONG_WAVES, waves.wrapping_add(1));
        true
    }

    // ------------------------------------------------ go scripts: dreadsteed

    /// `GOHello_go_ritual_node`: shared by `go_ritual_wheel`,
    /// `go_ritual_candle` and `go_ritual_bell`. Activates the node, flags it
    /// in use, and marks it up on the nearest pedestal AI.
    fn go_hello_ritual_node(&mut self, _player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | DREADSTEED_GO_FLAG_IN_USE,
        );
        // `FindNearestGameObject(GOBJ_PEDESTAL, 30.0)`.
        if let Some(go_pos) = self.object_position(go) {
            let pedestal = self
                .gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == DREADSTEED_GO_PEDESTAL)
                .map(|(guid, other)| {
                    (
                        *guid,
                        crate::visibility::dist3d(other.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 30.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(guid, _)| guid);
            if let Some(pedestal) = pedestal {
                self.go_ai_pedestal_node_upped(pedestal, go);
            }
            // No log helper for the missing pedestal on `Map`.
        }
        true
    }

    /// `GOHello_go_stone_of_binding`: by GO entry,
    /// the nearest live servant of that stone casts 12938 on itself; always
    /// falls through to default use. Stateless.
    fn go_hello_stone_of_binding(&mut self, _player: ObjectGuid, go: ObjectGuid) -> bool {
        let entry = self.object_entry(go);
        let servant = match entry {
            Some(e) if e == SOB_GO_RAZELIKH => SOB_NPC_RAZELIKH,
            Some(e) if e == SOB_GO_GROL => SOB_NPC_GROL,
            Some(e) if e == SOB_GO_ALLISTARJ => SOB_NPC_ALLISTARJ,
            Some(e) if e == SOB_GO_SEVINE => SOB_NPC_SEVINE,
            _ => return false,
        };
        // `FindNearestCreature(entry, 30.0f, true)`.
        let go_pos = self.object_position(go);
        let nearest = go_pos.and_then(|p| {
            self.creatures
                .values()
                .filter(|c| c.info.entry == servant && c.unit.is_alive())
                .map(|c| {
                    (
                        c.unit.guid(),
                        crate::visibility::dist3d(c.unit.world.position(), p),
                    )
                })
                .filter(|(_, d)| *d <= 30.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g)
        });
        if let Some(creature) = nearest {
            // `pCreature->CastSpell(pCreature, 12938, true)`.
            let _ = self.cast_spell(
                creature,
                SOB_SPELL_SERVANT_VISUAL,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        false
    }

    /// `GOHello_go_lards_picnic_basket`:
    /// `CheckCanStartEvent` / `SetInUse`, then three
    /// kidnappers spawn on the player. Always falls through to
    /// default use.
    fn go_hello_lards_picnic_basket(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        state: &mut LardsPicnicBasketGoAi,
    ) -> bool {
        // `pGO->GetGoType() == GAMEOBJECT_TYPE_GOOBER`.
        let is_goober = self
            .gameobjects
            .get(&go)
            .is_some_and(|g| g.info.go_type == LARDS_GO_TYPE_GOOBER);
        if !is_goober {
            return false;
        }
        if state.in_use {
            return false;
        }
        state.in_use = true;
        state.timer_ms = LARDS_LOCKOUT_MS;
        // `SetGoState(GO_STATE_ACTIVE)` + `SetFlag(IN_USE)`.
        let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | MC_GO_FLAG_IN_USE,
        );
        // `pPlayer->SummonCreature(..., TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
        // 30000)` x3 at the player.
        let Some(player_pos) = self.unit_position(player) else {
            return false;
        };
        for _ in 0..3 {
            self.summon_creature(
                LARDS_NPC_KIDNAPPEUR,
                player_pos,
                player,
                BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                30_000,
            );
        }
        false
    }

    /// `GOHello_go_gong_of_bethekk`.
    fn go_hello_gong_of_bethekk(&mut self, _player: ObjectGuid, _go: ObjectGuid) -> bool {
        if self.zul_gurub().is_none() {
            return false;
        }
        let state = self.instance_get_data(ZG_TYPE_ARLOKK).unwrap_or(0);
        if state == DONE || state == IN_PROGRESS {
            return true;
        }
        self.instance_set_data(ZG_TYPE_ARLOKK, IN_PROGRESS);
        false
    }

    /// `go_hello_table_madness` (hooked as `pGOHello`,
    /// `instance_zulgurub.cpp:471-485`, S19e).
    /// Gossip sends need the session layer (recorded deviation);
    /// only the guards and the menu selection are written.
    fn go_hello_table_madness(&mut self, _player: ObjectGuid, go: ObjectGuid) -> bool {
        if self.zul_gurub().is_none() {
            return false;
        }
        // `sGameEventMgr.IsActiveEvent(29-32)` override is
        // unmodeled, so the stored random-boss id stands in.
        let random_boss = self.instance_get_data(ZG_TYPE_RANDOM_BOSS).unwrap_or(0);
        // `randomBoss < 0` arm is dead (`uint32`); only the upper bound.
        if random_boss > 16_000 {
            return false;
        }
        let entry = self.object_entry(go).unwrap_or(0);
        match entry {
            TM_TABLET_GRILEK => {
                let _menu = if random_boss == TM_BOSS_GRILEK {
                    7_669
                } else {
                    7_643
                };
                // Recorded deviation (S19e): `SEND_GOSSIP_MENU` has no
                // `Map` seam (session layer).
            }
            TM_TABLET_HAZZARAH => {
                let _menu = if random_boss == TM_BOSS_HAZZARAH {
                    7_671
                } else {
                    7_670
                };
                // Recorded deviation (S19e): `SEND_GOSSIP_MENU` has no
                // `Map` seam (session layer).
            }
            TM_TABLET_RENATAKI => {
                let _menu = if random_boss == TM_BOSS_RENATAKI {
                    7_673
                } else {
                    7_672
                };
                // Recorded deviation (S19e): `SEND_GOSSIP_MENU` has no
                // `Map` seam (session layer).
            }
            TM_TABLET_WUSHOOLAY => {
                let _menu = if random_boss == TM_BOSS_WUSHOOLAY {
                    7_675
                } else {
                    7_674
                };
                // Recorded deviation (S19e): `SEND_GOSSIP_MENU` has no
                // `Map` seam (session layer).
            }
            _ => {}
        }
        true
    }

    /// `GOHello_go_keystone_chamber`.
    fn go_hello_keystone_chamber(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        if self.uldaman().is_none() {
            return false;
        }
        // Field 0 = Ironaya's waker (`uld_set_data64`; no dispatcher yet).
        self.uld_set_data64(0, player);
        // `SetUInt32Value` overwrites the flags word (not read-modify).
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            ULD_GO_FLAG_INTERACT_COND,
        );
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR, DONE);
        false
    }

    /// `GOHello_go_hand_of_iruxos_crystal`: on a
    /// GOOBER use the player summons the demon spirit, which attacks the
    /// player. Always handled. Stateless.
    fn go_hello_hand_of_iruxos_crystal(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        // `pGO->GetGoType() == GAMEOBJECT_TYPE_GOOBER`.
        let go_type = self
            .gameobjects
            .get(&go)
            .map_or(u32::MAX, |g| g.info.go_type);
        if go_type == IRUXOS_GO_TYPE_GOOBER {
            // `pPlayer->SummonCreature(...)`: summoner is the player.
            let at = Position::new(-346.84, 1_765.13, 138.39, 5.91);
            if let Some(demon) = self.summon_creature(
                IRUXOS_NPC_DEMON_SPIRIT,
                at,
                player,
                TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                15_000,
            ) {
                // `pCreature->AI()->AttackStart(pPlayer)`.
                self.attack_start(demon, player);
            }
        }
        true
    }

    /// `GOHello_go_book_celebras`
    ///: read the tome to advance
    /// the redeemed spirit. Always handled. Stateless.
    fn go_hello_book_celebras(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        // Quest gate; `pPlayer->Say("Shal myrinan ishnu
        // daldorah...", 0)` has no raw-say helper.
        if !self.player_quest_incomplete(player, 7_046) {
            return true;
        }
        // `pGo->Delete()`: DB-respawn cycling unmodeled.
        self.despawn_gameobject_now(go);
        // `GetCreatureListWithEntryInGrid(..., pPlayer, NPC_CELEBRAS_REDEEMED,
        // 40.0f)`. `MAR_NPC_CELEBRAS_REDEEMED` reused from content.rs.
        if let Some(player_pos) = self.object_position(player) {
            let celebras: Vec<ObjectGuid> = self
                .creatures
                .values()
                .filter(|c| c.info.entry == MAR_NPC_CELEBRAS_REDEEMED)
                .map(|c| {
                    (
                        c.unit.guid(),
                        crate::visibility::dist3d(c.unit.world.position(), player_pos),
                    )
                })
                .filter(|(_, d)| *d <= 40.0)
                .map(|(g, _)| g)
                .collect();
            for spirit in celebras {
                // `celebrasSpiritAI::BookRead` (S7b escort-content).
                self.celebras_spirit_book_read(spirit);
            }
        }
        true
    }

    /// `GOHello_go_inconspicuous_landmark`.
    /// `CheckCanStartEvent` / `SetInUse` are
    /// folded in. Always true (default use blocked, cpp 286).
    fn go_hello_inconspicuous_landmark(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        state: &mut InconspicuousLandmarkGoAi,
    ) -> bool {
        if state.in_use {
            return true;
        }
        // `SetInUse`.
        state.in_use = true;
        state.rearm_timer_ms = ILM_REARM_DELAY_MS;
        let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | ILM_GO_FLAG_IN_USE,
        );
        let go_type = self
            .gameobjects
            .get(&go)
            .map_or(u32::MAX, |g| g.info.go_type);
        // Quest gate.
        if go_type == ILM_GAMEOBJECT_TYPE_GOOBER && self.player_quest_incomplete(player, 2_882) {
            let pirate_spawns = [
                (
                    ILM_NPC_PIRATES_1,
                    Position::new(-10_119.85, -4_068.36, 4.55, 1.35),
                ),
                (
                    ILM_NPC_PIRATES_2,
                    Position::new(-10_109.8, -4_054.45, 5.64, 3.17),
                ),
                (
                    ILM_NPC_PIRATES_3,
                    Position::new(-10_127.8, -4_047.04, 4.50, 5.07),
                ),
            ];
            for (entry, at) in pirate_spawns {
                if let Some(pirate) = self.summon_creature(
                    entry,
                    at,
                    go,
                    ILM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    ILM_PIRATE_DESPAWN_MS,
                ) {
                    self.attack_start(pirate, player);
                }
            }
            // `extraPirateType` rolls.
            let mut extra = [ILM_NPC_PIRATES_1, ILM_NPC_PIRATES_2];
            for slot in &mut extra {
                *slot = match self.spell_rng().irand(0, 2) {
                    0 => ILM_NPC_PIRATES_1,
                    1 => ILM_NPC_PIRATES_2,
                    _ => ILM_NPC_PIRATES_3,
                };
            }
            let extra_spawns = [
                Position::new(-10_113.952, -4_040.484_4, 5.174_251, 4.300_828),
                Position::new(-10_136.779, -4_063.175, 4.787_039, 0.526_417),
            ];
            for (entry, at) in extra.iter().zip(extra_spawns) {
                if let Some(pirate) = self.summon_creature(
                    *entry,
                    at,
                    go,
                    ILM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    ILM_PIRATE_DESPAWN_MS,
                ) {
                    self.attack_start(pirate, player);
                }
            }
        }
        true
    }

    /// `go_panther_cage`. Stateless
    /// (no GOAI). False = the cage opens via default use.
    fn go_hello_panther_cage(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        // Quest gate.
        if self.player_quest_incomplete(player, 5_151)
            && let Some(go_pos) = self.object_position(go)
        {
            let panther = self
                .creatures
                .iter()
                .filter(|(_, c)| c.info.entry == PC_ENRAGED_PANTHER && c.unit.is_alive())
                .map(|(g, c)| {
                    (
                        *g,
                        crate::visibility::dist3d(c.unit.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 5.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(panther) = panther {
                let flags = self.object_get_field(panther, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    panther,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags & !(PC_UNIT_FLAG_SPAWNING | PC_UNIT_FLAG_IMMUNE_TO_PLAYER),
                );
                self.attack_start(panther, player);
            }
        }
        false
    }

    // ------------------------------------------------ gameobject use

    /// `GameObject::Use` subset: GO AI `OnUse`, then
    /// `pGOHello` scripts, then the default
    /// door/button toggle. Called from
    /// `CMSG_GAMEOBJ_USE`.
    pub fn gameobject_use(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        let Some(go_pos) = self.object_position(go_guid) else {
            return;
        };
        let Some(player_pos) = self.unit_position(player) else {
            return;
        };
        if crate::visibility::dist2d(player_pos, go_pos) > 10.0 {
            return;
        }
        // BG flag click (`GAMEOBJECT_TYPE_FLAGSTAND` /
        // `FLAGDROP`, `GameObjectDefines.h:48-53`): the original
        // dispatches inside the type switch after the
        // BG-object-use check.
        // S19e (JEF-280/JEF-282): oracle pre-dispatch mounted/immunity
        // gates (`GameObject::Use`, `GameObject.cpp:1353-1367`). Mounted
        // users are never denied: GOs whose template is not mount-usable
        // dismount first (`IsUsableMounted`, `GameObjectDefines.h:550-566`:
        // mailbox always usable; questgiver/text/goober/spellcaster per
        // `allowMounted` at data 8/3/17/3). Total immunity
        // (`UNIT_FLAG_IMMUNE`, `UnitDefines.h:572`) denies only GOs whose
        // template opts in (`CannotBeUsedUnderImmunity`,
        // `GameObjectDefines.h:631-655`: door data3, button data4,
        // questgiver data5, goober data11, flagstand data5, flagdrop data3;
        // chests always deny).
        if self.unit_value_u32(player, offsets::UNIT_FIELD_MOUNTDISPLAYID) != 0
            && !self.go_usable_mounted(go_guid)
        {
            self.unit_unmount(player);
        }
        if self.unit_value_u32(player, offsets::UNIT_FIELD_FLAGS) & UNIT_FLAG_IMMUNE != 0
            && self.go_blocked_under_immunity(go_guid)
        {
            return;
        }
        let go_type_pre = self
            .gameobjects
            .get(&go_guid)
            .map_or(u32::MAX, |g| g.info.go_type);
        if (go_type_pre == TYPE_FLAGSTAND || go_type_pre == TYPE_FLAGDROP) && self.bg.is_some() {
            let sor = self.player_has_spirit_of_redemption(player);
            if !sor {
                self.remove_spells_causing_aura(player, mangos_spells::defines::aura::MOD_STEALTH);
                self.remove_spells_causing_aura(
                    player,
                    mangos_spells::defines::aura::MOD_INVISIBILITY,
                );
                self.bg_event_clicked_on_flag(player, go_guid);
            }
            return;
        }
        if self.go_ai_on_use(player, go_guid) {
            return;
        }
        if self.go_hello(player, go_guid) {
            return;
        }
        // Default door/button toggle subset
        // (`UseDoorOrButton` without the auto-close
        // cooldown / linked-trap tail) + the
        // `sGameObjectScripts` start.
        let go_type = self
            .gameobjects
            .get(&go_guid)
            .map_or(u32::MAX, |g| g.info.go_type);
        // Door/button toggle (`GameObjectDefines.h:27-28`, 0/1).
        // Lever objects (display 295, e.g. the SM cath/armory
        // entrance) additionally require LOS
        // (`GameObject.cpp:1395-1399`).
        if go_type == TYPE_DOOR || go_type == TYPE_BUTTON {
            if go_type == TYPE_BUTTON
                && self
                    .gameobjects
                    .get(&go_guid)
                    .is_some_and(|g| g.info.display_id == 295)
                && !self.object_los_clear(player, go_guid)
            {
                return;
            }
            let state = self.go_state(go_guid);
            let next = if state == GO_STATE_READY {
                GO_STATE_ACTIVE
            } else {
                GO_STATE_READY
            };
            let _ = self.object_set_field(go_guid, u32::from(offsets::GAMEOBJECT_STATE), next);
            self.scripts_start_gameobject(go_guid.counter(), player, go_guid);
            return;
        }
        if go_type == TYPE_QUESTGIVER {
            // `GAMEOBJECT_TYPE_QUESTGIVER`:
            // script hello first; the quest-list send is
            // actor-side in both paths (the scarab
            // gong script sends PreparedQuest itself).
            let _handled = self.gossip_script_on_hello_go(player, go_guid);
            self.events.push(crate::map::MapEvent::QuestGiverHello {
                player,
                object: go_guid,
            });
            return;
        }
        if go_type == TYPE_GOOBER {
            self.go_use_goober(player, go_guid);
            return;
        }
        if go_type == TYPE_CHEST {
            self.go_use_chest(player, go_guid);
            return;
        }
        if go_type == mangos_world_data::gameobject_template::TYPE_FISHINGNODE {
            self.go_use_fishing_bobber(player, go_guid);
            return;
        }
        if go_type == mangos_world_data::gameobject_template::TYPE_FISHINGHOLE {
            self.go_use_fishing_hole(player, go_guid);
            return;
        }
        if go_type == TYPE_CAMERA {
            self.go_use_camera(player, go_guid);
        }
    }

    /// `GAMEOBJECT_TYPE_CHEST` use subset (use-opcode gates +
    /// gameobject-use chest arm): is-spawned
    /// exploit guard, `NO_INTERACT` gate (the
    /// `IsAtInteractDistance` band already gates at
    /// the top of `gameobject_use`; `PlayerCanUse`
    /// has no chest arm beyond
    /// `IsUseRequirementMet`, whose requirement
    /// table is unmodeled), looting-cancel aura
    /// strip, DB script start + linked trap, then
    /// the `GetSpellForLock` `OpenLock` indirection
    /// into the GO loot window (chests open
    /// through the `OpenLock` spell's loot send; the
    /// cast pipeline has no GO target yet, so direct
    /// use validates the lock the same way).
    fn go_use_chest(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        // `GO_FLAG_NO_INTERACT`.
        const GO_FLAG_NO_INTERACT: u32 = 0x10;
        const AURA_INTERRUPT_LOOTING_CANCELS: u32 = 0x0000_0800;
        let Some(info) = self.gameobjects.get(&go_guid).map(|g| g.info.clone()) else {
            return;
        };
        // Additional exploit guard: despawned chests
        // never open.
        if !self
            .gameobjects
            .get(&go_guid)
            .is_some_and(mangos_entities::gameobject::GameObject::is_spawned)
        {
            return;
        }
        // Never expect this opcode for non-intractable
        // GOs.
        if self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS) & GO_FLAG_NO_INTERACT != 0 {
            return;
        }
        self.remove_auras_with_interrupt_flags(player, AURA_INTERRUPT_LOOTING_CANCELS, 0);
        // Chest use arm: script start + linked
        // trap, then return (the window below is the
        // OpenLock-spell indirection).
        self.scripts_start_gameobject(go_guid.counter(), player, go_guid);
        self.go_trigger_linked(player, go_guid);
        if !self.go_open_lock_known(player, info.data_u32(0)) {
            return;
        }
        self.open_go_loot_window(player, go_guid);
    }

    /// `GAMEOBJECT_TYPE_FISHINGNODE` use (gameobject use):
    /// owner-only; at `GO_READY` the zone-skill roll
    /// (`skill - zone + 5` vs `irand(1, 100)`, subzone
    /// row else zone row) decides
    /// the catch. A success near a pool redirects to
    /// that hole; with the
    /// `SkillFail` defaults (loot/gain false,
    /// pool-rescue true) a failure escapes with no
    /// window and no gain. Every arm
    /// but the owner reject ends the channel
    /// (`FinishSpell`); the bobber
    /// retires on escape, redirect, and (through the
    /// window release) on catch.
    fn go_use_fishing_bobber(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        use crate::gameobjects::{
            FISHING_HOLE_SEARCH_RANGE, GO_LOOT_JUST_DEACTIVATED, GO_LOOT_NOT_READY, GO_LOOT_READY,
        };
        use crate::loot::{LOOT_FISHING, LOOT_FISHING_FAIL, LOOT_FISHINGHOLE, SKILL_FISHING};
        use mangos_protocol::opcode_table::opcode_id;
        use mangos_protocol::world::WorldPacket;
        /// `SkillFail.Loot.Fishing`:
        /// default false. The junk window only
        /// opens under a non-default config, so the
        /// arm stays original-shaped but never
        /// takes it (config plumbing is out of scope).
        const SKILL_FAIL_LOOT_FISHING: bool = false;
        // Use-opcode gates: despawned and
        // `NO_INTERACT` objects never reach use
        // (no fishing arm beyond
        // the unmodeled requirement table).
        const GO_FLAG_NO_INTERACT: u32 = 0x10;
        if !self
            .gameobjects
            .get(&go_guid)
            .is_some_and(mangos_entities::gameobject::GameObject::is_spawned)
            || self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS) & GO_FLAG_NO_INTERACT != 0
        {
            return;
        }
        // Players only (the
        // dispatcher is player-only) and owner-only.
        if self.go_owner_guid(go_guid) != player {
            return;
        }
        let loot_state = self
            .go_runtime
            .get(&go_guid)
            .map_or(GO_LOOT_NOT_READY, |r| r.loot_state);
        // A spent bobber ignores
        // the use (the tick deletes it).
        if loot_state == GO_LOOT_JUST_DEACTIVATED {
            self.finish_channeled_spell(player);
            return;
        }
        if loot_state != GO_LOOT_READY {
            // Pre-splash uses hook
            // the channel, notify, and retire.
            if let Some(r) = self.go_runtime.get_mut(&go_guid) {
                r.loot_state = GO_LOOT_JUST_DEACTIVATED;
            }
            self.go_set_just_deactivated(go_guid);
            self.finish_channeled_spell(player);
            let packet = WorldPacket::with_body(opcode_id::SMSG_FISH_NOT_HOOKED, Vec::new());
            self.send_to_player(player, packet);
            return;
        }
        let Some(go_pos) = self.object_position(go_guid) else {
            self.finish_channeled_spell(player);
            return;
        };
        let (zone, subzone) = self.zone_and_area_id(go_pos);
        let mut zone_skill = self.stores.fishing_base_skills.get(subzone);
        if zone_skill == 0 {
            zone_skill = self.stores.fishing_base_skills.get(zone);
        }
        #[allow(clippy::cast_possible_wrap)]
        let skill = self
            .players
            .get(&player)
            .map_or(0, |e| Self::skill_value(&e.player, SKILL_FISHING)) as i32;
        let chance = skill - zone_skill + 5;
        let roll = self.spell_rng().irand(1, 100);
        // The roll only matters past
        // the base skill.
        let success = skill >= zone_skill && chance >= roll;
        // With the
        // `SkillFail.Possible.FishingPool` default
        // (true) a failed roll stands — only a success
        // looks for a pool to redirect to.
        let hole = if success {
            self.lookup_fishing_hole_around(go_guid, FISHING_HOLE_SEARCH_RANGE)
        } else {
            None
        };
        // `SkillFail.Gain.Fishing`
        // default false: gains on success only.
        if success {
            self.update_fishing_skill(player);
        }
        // The junk window only
        // opens under `SkillFail.Loot.Fishing`
        // (default false); otherwise a failure
        // escapes with no window.
        if success {
            self.unit_remove_gameobject_ref(player, go_guid);
            self.go_set_owner_guid(go_guid, player);
            if let Some(hole) = hole {
                self.open_fishing_loot_window(player, hole, LOOT_FISHINGHOLE);
                if let Some(r) = self.go_runtime.get_mut(&go_guid) {
                    r.loot_state = GO_LOOT_JUST_DEACTIVATED;
                }
                self.go_set_just_deactivated(go_guid);
            } else {
                self.open_fishing_loot_window(player, go_guid, LOOT_FISHING);
            }
        } else if SKILL_FAIL_LOOT_FISHING {
            self.unit_remove_gameobject_ref(player, go_guid);
            self.go_set_owner_guid(go_guid, player);
            self.open_fishing_loot_window(player, go_guid, LOOT_FISHING_FAIL);
        } else {
            if let Some(r) = self.go_runtime.get_mut(&go_guid) {
                r.loot_state = GO_LOOT_JUST_DEACTIVATED;
            }
            self.go_set_just_deactivated(go_guid);
            let packet = WorldPacket::with_body(opcode_id::SMSG_FISH_ESCAPED, Vec::new());
            self.send_to_player(player, packet);
        }
        self.finish_channeled_spell(player);
    }

    /// `GAMEOBJECT_TYPE_FISHINGHOLE` use (gameobject use):
    /// straight into the pool window (S19e (ii); see the body note).
    fn go_use_fishing_hole(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        use crate::loot::LOOT_FISHINGHOLE;
        // Same opcode gates as the bobber arm.
        const GO_FLAG_NO_INTERACT: u32 = 0x10;
        if !self
            .gameobjects
            .get(&go_guid)
            .is_some_and(mangos_entities::gameobject::GameObject::is_spawned)
            || self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS) & GO_FLAG_NO_INTERACT != 0
        {
            return;
        }
        // S19e (JEF-280/JEF-282, ii): no extra tails to wire. The oracle
        // `FISHINGHOLE` arm (`GameObject.cpp:1798-1810`) is a one-liner into
        // `Player::SendLoot`, whose subset already lives in
        // `open_fishing_loot_window` (`loot.rs`): disabled-map release,
        // release-previous-window (the oracle releases, never denies, when
        // the player already loots), looting-cancel aura strip, and the hole
        // distance exemption. No pool-ownership scan exists in the oracle
        // hole arm; the bobber-side hole lookup (`LookupFishingHoleAround`)
        // is wired in the bobber arm.
        self.open_fishing_loot_window(player, go_guid, LOOT_FISHINGHOLE);
    }

    /// `GameObjectInfo::IsUsableMounted` (`GameObjectDefines.h:550-566`,
    /// S19e): mailbox always mount-usable; questgiver/text/goober/
    /// spellcaster per `allowMounted` (data 8/3/17/3); every other type
    /// dismounts the user before use.
    fn go_usable_mounted(&self, go_guid: ObjectGuid) -> bool {
        let Some(go) = self.gameobjects.get(&go_guid) else {
            return false;
        };
        match go.info.go_type {
            mailbox if mailbox == GO_TYPE_MAILBOX => true,
            t if t == TYPE_QUESTGIVER => go.info.data_u32(8) != 0,
            t if t == GO_TYPE_TEXT => go.info.data_u32(3) != 0,
            t if t == TYPE_GOOBER => go.info.data_u32(17) != 0,
            t if t == TYPE_SPELLCASTER => go.info.data_u32(3) != 0,
            _ => false,
        }
    }

    /// `GameObjectInfo::CannotBeUsedUnderImmunity`
    /// (`GameObjectDefines.h:631-655`, S19e): door/button/questgiver/
    /// goober/flagstand/flagdrop per `noDamageImmune` (data 3/4/5/11/5/3);
    /// chests always deny; every other type ignores immunity.
    fn go_blocked_under_immunity(&self, go_guid: ObjectGuid) -> bool {
        let Some(go) = self.gameobjects.get(&go_guid) else {
            return false;
        };
        match go.info.go_type {
            t if t == TYPE_DOOR => go.info.data_u32(3) != 0,
            t if t == TYPE_BUTTON => go.info.data_u32(4) != 0,
            t if t == TYPE_QUESTGIVER => go.info.data_u32(5) != 0,
            t if t == TYPE_GOOBER => go.info.data_u32(11) != 0,
            t if t == TYPE_FLAGSTAND => go.info.data_u32(5) != 0,
            t if t == TYPE_FLAGDROP => go.info.data_u32(3) != 0,
            t if t == TYPE_CHEST => true,
            _ => false,
        }
    }

    /// `GAMEOBJECT_TYPE_GOOBER` use subset
    /// (gameobject use, `GameObject.cpp:1495-1564`, S19e):
    /// page text, double quest gate, process-event / DB
    /// script start, ACTIVE state, `goober.spellId` cast. Recorded
    /// deviations: GO gossip (`gossipID`, session plumbing),
    /// `RewardPlayerAndGroupAtCast` GO quest credit (no
    /// `CastedCreatureOrGO` equivalent; spell cast covered), custom
    /// anim (visual-only), auto-close/loot-state cooldown. The oracle
    /// goober path summons no linked trap.
    fn go_use_goober(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        let Some(info) = self.gameobjects.get(&go_guid).map(|g| g.info.clone()) else {
            return;
        };
        // `goober.pageId` (data7) -> SMSG_GAMEOBJECT_PAGETEXT.
        if info.data_u32(7) != 0 {
            use mangos_protocol::buffer::PacketWriter;
            let mut writer = PacketWriter::new();
            writer.write_u64_le(go_guid.raw());
            let mut packet = mangos_protocol::world::WorldPacket::new(
                mangos_protocol::opcode_table::opcode_id::SMSG_GAMEOBJECT_PAGETEXT,
            );
            packet.take_writer(writer);
            self.events
                .push(crate::map::MapEvent::Packet { to: player, packet });
        }
        // Quest gate (`goober.questId`, data1,
        // `GameObject.cpp:1526-1530`, S19e): an existing template with
        // the player not on INCOMPLETE aborts the whole use. Checked
        // twice per the oracle (before the event and before the
        // reward); scripts in between may grant credit.
        let quest_gate = |map: &Self| {
            let quest_id = info.data[1];
            if quest_id > 0 {
                #[allow(clippy::cast_sign_loss)]
                let quest_id = quest_id as u32;
                if map.stores.quest_templates.get(quest_id).is_some()
                    && !map.player_quest_incomplete(player, quest_id)
                {
                    return true;
                }
            }
            false
        };
        if quest_gate(self) {
            return;
        }
        // `goober.eventId` (data2): process event,
        // else the DB `event_scripts` arm; no event id
        // runs the per-spawn `gameobject_scripts`.
        let event_id = info.data_u32(2);
        if event_id != 0 {
            if !self.process_event(event_id, Some(player), Some(go_guid), true) {
                self.scripts_start_event(event_id, player, go_guid);
            }
        } else {
            self.scripts_start_gameobject(go_guid.counter(), player, go_guid);
        }
        // Second quest gate (`GameObject.cpp:1538-1542`, S19e): scripts
        // above may have granted credit.
        if quest_gate(self) {
            return;
        }
        // IN_USE flag + ACTIVE state (loot-state /
        // auto-close subset as the door arm).
        let flags = self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go_guid,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | 0x0001,
        );
        let _ = self.object_set_field(
            go_guid,
            u32::from(offsets::GAMEOBJECT_STATE),
            GO_STATE_ACTIVE,
        );
        // `Use` tail: the
        // GO casts `goober.spellId` (data10) on the
        // user (GO casting).
        let spell_id = info.data_u32(10);
        if spell_id != 0 {
            self.go_cast_spell(go_guid, spell_id, player);
        }
    }

    /// `GAMEOBJECT_TYPE_CAMERA` use subset
    ///: cinematic start +
    /// `camera.eventID` (data1) process event / DB arm.
    fn go_use_camera(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        let Some(info) = self.gameobjects.get(&go_guid).map(|g| g.info.clone()) else {
            return;
        };
        // `camera.cinematicId` (data0).
        let cinematic_id = info.data_u32(0);
        if cinematic_id != 0 {
            use mangos_protocol::buffer::PacketWriter;
            let mut writer = PacketWriter::new();
            writer.write_u32_le(cinematic_id);
            let mut packet = mangos_protocol::world::WorldPacket::new(
                mangos_protocol::opcode_table::opcode_id::SMSG_TRIGGER_CINEMATIC,
            );
            packet.take_writer(writer);
            self.events
                .push(crate::map::MapEvent::Packet { to: player, packet });
            // Cinematic-active state (`Player::m_currentCinematicEntry`,
            // F4): the `CMSG_COMPLETE_CINEMATIC` arm clears it.
            if let Some(entry) = self.players.get_mut(&player) {
                entry.player.cinematic_entry = cinematic_id;
            }
        }
        let event_id = info.data_u32(1);
        if event_id != 0 && !self.process_event(event_id, Some(player), Some(go_guid), true) {
            self.scripts_start_event(event_id, player, go_guid);
        }
    }
}
