//! Lane `cai_states`: shared instance-state structs + independent state fns.
//! (Save strings verbatim; `instance_*` dispatchent.rs live here with their
//! arms.)

#[allow(clippy::wildcard_imports)]
use super::*;

/// One `StomachTimers` row (constructor defaults live in the
/// `TempleOfAhnqirajState::new` call sites).
#[derive(Clone, Copy, Debug)]
struct Aq40StomachTimers {
    acid_debuff_ms: u32,
    since_ported_from_ms: u32,
    since_ported_to_ms: u32,
    did_knockback: bool,
}

/// `instance_deadmines` state.
pub(crate) struct DeadminesState {
    encounter_enddoor: u32,
    gunpowder_done: u32,
    rhahk_dead: bool,
    rhahk_patrol_ms: u32,
    rhahk_death_pos: Position,
    gilnid_dead: bool,
    gilnid_patrol_ms: u32,
    gilnid_death_pos: Position,
    iron_door_timer_ms: u32,
    iron_door_step: u32,
}

impl DeadminesState {
    pub(crate) fn new() -> Self {
        Self {
            encounter_enddoor: 0,
            gunpowder_done: 0,
            rhahk_dead: false,
            rhahk_patrol_ms: 30_000,
            rhahk_death_pos: Position::default(),
            gilnid_dead: false,
            gilnid_patrol_ms: 30_000,
            gilnid_death_pos: Position::default(),
            iron_door_timer_ms: 0,
            iron_door_step: 0,
        }
    }
}

/// `instance_shadowfang_keep` state (encounter array + GUID registry).
pub(crate) struct ShadowfangKeepState {
    encounter: [u32; 6],
    ash: ObjectGuid,
    ada: ObjectGuid,
    door_courtyard: ObjectGuid,
    door_sorcerer: ObjectGuid,
    door_arugal: ObjectGuid,
    baron_silverlaine: ObjectGuid,
    cmd_springvale: ObjectGuid,
    fenrus: ObjectGuid,
    vincent: ObjectGuid,
    nandos: ObjectGuid,
    show_silverlaine_patrol: bool,
    show_springvale_patrol: bool,
    patrol_on_baron_death_ms: u32,
    patrol_on_cmd_death_ms: u32,
    save_string: String,
}

impl ShadowfangKeepState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; 6],
            ash: ObjectGuid::EMPTY,
            ada: ObjectGuid::EMPTY,
            door_courtyard: ObjectGuid::EMPTY,
            door_sorcerer: ObjectGuid::EMPTY,
            door_arugal: ObjectGuid::EMPTY,
            baron_silverlaine: ObjectGuid::EMPTY,
            cmd_springvale: ObjectGuid::EMPTY,
            fenrus: ObjectGuid::EMPTY,
            vincent: ObjectGuid::EMPTY,
            nandos: ObjectGuid::EMPTY,
            show_silverlaine_patrol: false,
            show_springvale_patrol: false,
            patrol_on_baron_death_ms: 6000,
            patrol_on_cmd_death_ms: 6000,
            save_string: String::new(),
        }
    }
}

/// `instance_wailing_caverns` state
/// (`m_auiEncounter` + GUID registry).
pub(crate) struct WailingCavernsState {
    encounter: [u32; 6],
    disciple: ObjectGuid,
    naralex: ObjectGuid,
    anacondra: ObjectGuid,
    serpentis: ObjectGuid,
    assaulted: bool,
    nightmare_monsters: Vec<ObjectGuid>,
    save_string: String,
}

impl WailingCavernsState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; 6],
            disciple: ObjectGuid::EMPTY,
            naralex: ObjectGuid::EMPTY,
            anacondra: ObjectGuid::EMPTY,
            serpentis: ObjectGuid::EMPTY,
            assaulted: false,
            nightmare_monsters: Vec::new(),
            save_string: String::new(),
        }
    }
}

/// `instance_razorfen_kraul` state
/// (`m_auiEncounter` + GUID registry).
pub(crate) struct RazorfenKraulState {
    encounter: [u32; 1],
    ward_keepers_remaining: u32,
    agathelos_ward: ObjectGuid,
    agathelos: ObjectGuid,
}

impl RazorfenKraulState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; 1],
            ward_keepers_remaining: 0,
            agathelos_ward: ObjectGuid::EMPTY,
            agathelos: ObjectGuid::EMPTY,
        }
    }
}

/// `instance_razorfen_downs` state (`m_auiEncounter` + GUID registry).
pub(crate) struct RazorfenDownsState {
    encounter: [u32; 1],
    gong: ObjectGuid,
    cup_fire_1: ObjectGuid,
    cup_fire_2: ObjectGuid,
    gong_waves: u8,
    save_string: String,
}

impl RazorfenDownsState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; 1],
            gong: ObjectGuid::EMPTY,
            cup_fire_1: ObjectGuid::EMPTY,
            cup_fire_2: ObjectGuid::EMPTY,
            gong_waves: 0,
            save_string: String::new(),
        }
    }
}

/// `instance_onyxia_lair` state (`m_auiEncounter`).
/// No GUID registry: the C++ caches no creature or
/// object GUIDs.
pub(crate) struct OnyxiaLairState {
    encounter: [u32; 1],
}

impl OnyxiaLairState {
    pub(crate) fn new() -> Self {
        Self { encounter: [0; 1] }
    }
}

/// `instance_maraudon` state (`m_auiEncounter` + GUID registry).
pub(crate) struct MaraudonState {
    encounter: [u32; 2],
    celebras_redeemed: ObjectGuid,
    spewed_larva: ObjectGuid,
    vine: ObjectGuid,
    larva_spewer: ObjectGuid,
    respawn_spewed_larva: bool,
    spewed_larva_timer_ms: u32,
    save_string: String,
}

impl MaraudonState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; 2],
            celebras_redeemed: ObjectGuid::EMPTY,
            spewed_larva: ObjectGuid::EMPTY,
            vine: ObjectGuid::EMPTY,
            larva_spewer: ObjectGuid::EMPTY,
            respawn_spewed_larva: false,
            spewed_larva_timer_ms: 4000,
            save_string: String::new(),
        }
    }
}

/// `instance_scholomance` state (`m_auiEncounter` + GUID registry,
/// C++ lines 31-45). `m_uiGateGandlingGUID` (line 38) is stored by
/// the C++ but never read; it is still mirrored here for fidelity.
pub(crate) struct ScholomanceState {
    encounter: [u32; SCH_MAX_ENCOUNTER],
    vectus: ObjectGuid,
    marduke: ObjectGuid,
    gate_kirtonos: ObjectGuid,
    gate_gandling: ObjectGuid,
    gate_malicia: ObjectGuid,
    gate_theolen: ObjectGuid,
    gate_polkelt: ObjectGuid,
    gate_ravenian: ObjectGuid,
    gate_barov: ObjectGuid,
    gate_illucia: ObjectGuid,
    brazier_kirtonos: ObjectGuid,
    save_string: String,
}

impl ScholomanceState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; SCH_MAX_ENCOUNTER],
            vectus: ObjectGuid::EMPTY,
            marduke: ObjectGuid::EMPTY,
            gate_kirtonos: ObjectGuid::EMPTY,
            gate_gandling: ObjectGuid::EMPTY,
            gate_malicia: ObjectGuid::EMPTY,
            gate_theolen: ObjectGuid::EMPTY,
            gate_polkelt: ObjectGuid::EMPTY,
            gate_ravenian: ObjectGuid::EMPTY,
            gate_barov: ObjectGuid::EMPTY,
            gate_illucia: ObjectGuid::EMPTY,
            brazier_kirtonos: ObjectGuid::EMPTY,
            save_string: String::new(),
        }
    }
}

/// One `sBombFace` row (`m_bActivated`, `m_uiBombTimer`, face GUID).
#[derive(Clone, Copy, Debug)]
pub(crate) struct GnoBombFace {
    pub(crate) face: ObjectGuid,
    pub(crate) activated: bool,
    pub(crate) bomb_timer_ms: u32,
}

impl GnoBombFace {
    pub(crate) fn new() -> Self {
        Self {
            face: ObjectGuid::EMPTY,
            activated: false,
            bomb_timer_ms: 0,
        }
    }
}

/// `instance_gnomeregan` state (`m_auiEncounter` + GUID registry).
/// Has `save_string` because the C++ overrides `Save`.
pub(crate) struct GnomereganState {
    encounter: [u32; 2],
    pub(crate) bomb_faces: [GnoBombFace; GNO_MAX_GNOME_FACES],
    explosive_sorted: [[ObjectGuid; GNO_MAX_EXPLOSIVES_PER_SIDE]; GNO_MAX_EXPLOSIVES_PER_SIDE],
    blastmaster_shortfuse: ObjectGuid,
    alarm_a_bomb: ObjectGuid,
    cave_in_north: ObjectGuid,
    cave_in_south: ObjectGuid,
    door_final_chamber: ObjectGuid,
    /// Pre-sort `m_lExplosiveCharges` (C++ holds `GameObject*`; guids
    /// re-resolved via `object_position` at sort time).
    explosive_charges: Vec<ObjectGuid>,
    spawned_explosive_charges: Vec<ObjectGuid>,
    red_rockets: Vec<ObjectGuid>,
    save_string: String,
}

impl GnomereganState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; 2],
            bomb_faces: [GnoBombFace::new(); GNO_MAX_GNOME_FACES],
            explosive_sorted: [[ObjectGuid::EMPTY; GNO_MAX_EXPLOSIVES_PER_SIDE];
                GNO_MAX_EXPLOSIVES_PER_SIDE],
            blastmaster_shortfuse: ObjectGuid::EMPTY,
            alarm_a_bomb: ObjectGuid::EMPTY,
            cave_in_north: ObjectGuid::EMPTY,
            cave_in_south: ObjectGuid::EMPTY,
            door_final_chamber: ObjectGuid::EMPTY,
            explosive_charges: Vec::new(),
            spawned_explosive_charges: Vec::new(),
            red_rockets: Vec::new(),
            save_string: String::new(),
        }
    }
}

/// `instance_zulfarrak` state (+ `strInstData`).
pub(crate) struct ZulFarrakState {
    gahzrilla_encounter: u32,
    end_door_encounter: u32,
    zumrah_encounter: u32,
    antusul_encounter: u32,
    pyramid_phase: u32,
    major_wave_timer_ms: u32,
    minor_wave_timer_ms: u32,
    add_group_size: u32,
    ukorz: ObjectGuid,
    zumrah: ObjectGuid,
    bly: ObjectGuid,
    weegli: ObjectGuid,
    oro: ObjectGuid,
    raven: ObjectGuid,
    murta: ObjectGuid,
    end_door: ObjectGuid,
    adds_at_base: Vec<ObjectGuid>,
    movedadds: Vec<ObjectGuid>,
    save_string: String,
}

impl ZulFarrakState {
    pub(crate) fn new() -> Self {
        Self {
            // `Initialize`: every encounter `NOT_STARTED`.
            gahzrilla_encounter: ZF_NOT_STARTED,
            end_door_encounter: ZF_NOT_STARTED,
            zumrah_encounter: ZF_NOT_STARTED,
            antusul_encounter: ZF_NOT_STARTED,
            pyramid_phase: ZF_PYRAMID_NOT_STARTED,
            major_wave_timer_ms: 0,
            minor_wave_timer_ms: 0,
            add_group_size: 0,
            ukorz: ObjectGuid::EMPTY,
            zumrah: ObjectGuid::EMPTY,
            bly: ObjectGuid::EMPTY,
            weegli: ObjectGuid::EMPTY,
            oro: ObjectGuid::EMPTY,
            raven: ObjectGuid::EMPTY,
            murta: ObjectGuid::EMPTY,
            end_door: ObjectGuid::EMPTY,
            adds_at_base: Vec::new(),
            movedadds: Vec::new(),
            save_string: String::new(),
        }
    }
}

/// `instance_blackfathom_deeps` state
/// (`m_auiEncounter` + GUID registry).
/// Has `save_string` because the C++ overrides `Save`.
pub(crate) struct BlackfathomDeepsState {
    encounter: [u32; BFD_MAX_ENCOUNTER],
    twilight_lord_kelris: ObjectGuid,
    shrine_1: ObjectGuid,
    shrine_2: ObjectGuid,
    shrine_3: ObjectGuid,
    shrine_4: ObjectGuid,
    shrine_of_gelihast: ObjectGuid,
    altar_of_the_deeps: ObjectGuid,
    main_door: ObjectGuid,
    shrines_lit: u8,
    spawn_mobs_timer_ms: [u32; 4],
    wave_mobs: Vec<ObjectGuid>,
    check_event_end_ms: u32,
    save_string: String,
}

impl BlackfathomDeepsState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; BFD_MAX_ENCOUNTER],
            twilight_lord_kelris: ObjectGuid::EMPTY,
            shrine_1: ObjectGuid::EMPTY,
            shrine_2: ObjectGuid::EMPTY,
            shrine_3: ObjectGuid::EMPTY,
            shrine_4: ObjectGuid::EMPTY,
            shrine_of_gelihast: ObjectGuid::EMPTY,
            altar_of_the_deeps: ObjectGuid::EMPTY,
            main_door: ObjectGuid::EMPTY,
            shrines_lit: 0,
            spawn_mobs_timer_ms: [0; 4],
            wave_mobs: Vec::new(),
            check_event_end_ms: 1000,
            save_string: String::new(),
        }
    }
}

/// `instance_scarlet_monastery` state (`m_auiEncounter` + GUID registry +
/// Ashbringer `EventMap` queue as `(event id, remaining ms)` pairs).
pub(crate) struct ScarletMonasteryState {
    encounter: [u32; SM_MAX_ENCOUNTER],
    mograine: ObjectGuid,
    whitemane: ObjectGuid,
    vorrel: ObjectGuid,
    door_high_inquisitor: ObjectGuid,
    chapel_door: ObjectGuid,
    ashbringer_wielder: ObjectGuid,
    ashbringer_active: bool,
    ashbringer_reacted_npcs: Vec<ObjectGuid>,
    ashbringer_events: Vec<(u32, u32)>,
}

impl ScarletMonasteryState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; SM_MAX_ENCOUNTER],
            mograine: ObjectGuid::EMPTY,
            whitemane: ObjectGuid::EMPTY,
            vorrel: ObjectGuid::EMPTY,
            door_high_inquisitor: ObjectGuid::EMPTY,
            chapel_door: ObjectGuid::EMPTY,
            ashbringer_wielder: ObjectGuid::EMPTY,
            ashbringer_active: false,
            ashbringer_reacted_npcs: Vec::new(),
            ashbringer_events: Vec::new(),
        }
    }
}

/// `instance_zulgurub` state (`m_auiEncounter` + GUID registry).
/// Has `save_string` because the C++ overrides `Save`.
/// `randomBossEntry` (header line 86) is write-only and
/// is not mirrored.
pub(crate) struct ZulGurubState {
    encounter: [u32; ZG_MAX_ENCOUNTER],
    lorkhan: ObjectGuid,
    zath: ObjectGuid,
    thekal: ObjectGuid,
    jindo: ObjectGuid,
    hakkar: ObjectGuid,
    gahzranka: ObjectGuid,
    marli: ObjectGuid,
    marli_trash: Vec<ObjectGuid>,
    random_boss_spawned: bool,
    save_string: String,
}

impl ZulGurubState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; ZG_MAX_ENCOUNTER],
            lorkhan: ObjectGuid::EMPTY,
            zath: ObjectGuid::EMPTY,
            thekal: ObjectGuid::EMPTY,
            jindo: ObjectGuid::EMPTY,
            hakkar: ObjectGuid::EMPTY,
            gahzranka: ObjectGuid::EMPTY,
            marli: ObjectGuid::EMPTY,
            marli_trash: Vec::new(),
            random_boss_spawned: false,
            save_string: String::new(),
        }
    }
}

/// `instance_uldaman` state (`m_auiEncounter` + GUID registry).
/// `vAltarOfTheKeeperCount` is never read or written by the
///; omitted here. Has `save_string` because the C++ overrides `Save`.
pub(crate) struct UldamanState {
    encounter: [u32; ULD_ULDAMAN_MAX_ENCOUNTER as usize],
    archaedas: ObjectGuid,
    altar_of_archaedas: ObjectGuid,
    ironaya: ObjectGuid,
    who_woke_ironaya: ObjectGuid,
    altar_of_the_keeper: ObjectGuid,
    altar_of_the_keeper_temple_door: ObjectGuid,
    ancient_vault_door: ObjectGuid,
    ironaya_seal_door: ObjectGuid,
    archaedas_temple_door: ObjectGuid,
    ironaya_seal_door_timer_ms: u32,
    keystone_check: bool,
    stone_keeper: Vec<ObjectGuid>,
    vault_warder: Vec<ObjectGuid>,
    vault_warder_furniture: Vec<ObjectGuid>,
    earthen_guardian: Vec<ObjectGuid>,
    archaedas_wall_minions: Vec<ObjectGuid>,
    /// Minions force-respawned by `RespawnMinion`/FAIL that must get
    /// their frozen flags back on re-create (`false` = immune bits
    /// only, `true` = full `SetFrozenState`).
    minions_to_refreeze: Vec<(ObjectGuid, bool)>,
    save_string: String,
}

impl UldamanState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; ULD_ULDAMAN_MAX_ENCOUNTER as usize],
            archaedas: ObjectGuid::EMPTY,
            altar_of_archaedas: ObjectGuid::EMPTY,
            ironaya: ObjectGuid::EMPTY,
            who_woke_ironaya: ObjectGuid::EMPTY,
            altar_of_the_keeper: ObjectGuid::EMPTY,
            altar_of_the_keeper_temple_door: ObjectGuid::EMPTY,
            ancient_vault_door: ObjectGuid::EMPTY,
            ironaya_seal_door: ObjectGuid::EMPTY,
            archaedas_temple_door: ObjectGuid::EMPTY,
            ironaya_seal_door_timer_ms: 27000,
            keystone_check: false,
            stone_keeper: Vec::new(),
            vault_warder: Vec::new(),
            vault_warder_furniture: Vec::new(),
            earthen_guardian: Vec::new(),
            archaedas_wall_minions: Vec::new(),
            minions_to_refreeze: Vec::new(),
            save_string: String::new(),
        }
    }
}

// ------------------------------------------------ instance: uldaman

/// `instance_sunken_temple` state (`m_auiEncounter` + GUID registry,
/// C++ lines 49-70). `m_uiStatueCounter`/`m_uiFlameCounter` are `uint8`
///; `u32` here (counters are `u32` by convention).
pub(crate) struct SunkenTempleState {
    encounter: [u32; ST_MAX_ENCOUNTER],
    protectors: [ObjectGuid; 6],
    statue_guids: [ObjectGuid; 6],
    big_light_guids: [ObjectGuid; 6],
    statue_counter: u32,
    flame_counter: u32,
    shade_hakkar: ObjectGuid,
    atalarion: ObjectGuid,
    jammalan_barrier: ObjectGuid,
    idol_hakkar: ObjectGuid,
    shade_eranikus: ObjectGuid,
    jammalan: ObjectGuid,
    dreamscyth: ObjectGuid,
    weaver: ObjectGuid,
    avatar_hakkar: ObjectGuid,
    remove_timer_ms: u32,
    restore_circle_state: bool,
    save_string: String,
}

impl SunkenTempleState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; ST_MAX_ENCOUNTER],
            protectors: [ObjectGuid::EMPTY; 6],
            statue_guids: [ObjectGuid::EMPTY; 6],
            big_light_guids: [ObjectGuid::EMPTY; 6],
            statue_counter: 0,
            flame_counter: 0,
            shade_hakkar: ObjectGuid::EMPTY,
            atalarion: ObjectGuid::EMPTY,
            jammalan_barrier: ObjectGuid::EMPTY,
            idol_hakkar: ObjectGuid::EMPTY,
            shade_eranikus: ObjectGuid::EMPTY,
            jammalan: ObjectGuid::EMPTY,
            dreamscyth: ObjectGuid::EMPTY,
            weaver: ObjectGuid::EMPTY,
            avatar_hakkar: ObjectGuid::EMPTY,
            remove_timer_ms: 5000,
            restore_circle_state: true,
            save_string: String::new(),
        }
    }
}

/// `instance_ruins_of_ahnqiraj` state (`m_auiEncounter` + GUID registry).
/// Has `save_string` because the C++ overrides `Save`.
/// `m_lOssirianPylons` (`ruins_of_ahnqiraj.h:152`) is write-only in the
/// oracle (only pushed in `OnObjectCreate`, never read): dropped.
/// (ii, S19e).
pub(crate) struct RuinsOfAhnqirajState {
    encounter: [u32; AQ20_MAX_ENCOUNTER],
    kurinnaxx: ObjectGuid,
    buru: ObjectGuid,
    ayamiss: ObjectGuid,
    moam: ObjectGuid,
    ossirian: ObjectGuid,
    andorov: ObjectGuid,
    qeez: ObjectGuid,
    tuubid: ObjectGuid,
    drenn: ObjectGuid,
    xurrem: ObjectGuid,
    yeggeth: ObjectGuid,
    pakkon: ObjectGuid,
    zerran: ObjectGuid,
    rajaxx: ObjectGuid,
    kaldorei_elites: Vec<ObjectGuid>,
    /// Never populated: the enter-combat push needs a `CreatureGroup`
    /// leader check with no `Map` seam.
    /// Recorded deviation (S19e, `instance_ruins_of_ahnqiraj.cpp:138-141`):
    /// no `CreatureGroup`-leader reader exists, so the list stays empty
    /// and `GetData64(DATA_YEGGETH_SHIELD)` reads `None`.
    /// Kept so `GetData64(DATA_YEGGETH_SHIELD)` keeps the shape.
    yeggeth_shield: Vec<ObjectGuid>,
    /// Live crystals from `aq20_spawn_new_crystals`
    /// (`instance_ruins_of_ahnqiraj.cpp:662`, S19e); the OSSIRIAN
    /// FAIL/DONE cleanup and the `Update` prune below mirror the rest.
    crystal_guids: Vec<ObjectGuid>,
    crystal_indexes: Vec<(ObjectGuid, u32)>,
    /// Spawn-location history for `aq20_spawn_new_crystals`
    /// (`crystalIndexHistory`, `ruins_of_ahnqiraj.h:155`; S19e).
    crystal_index_history: Vec<u32>,
    door: ObjectGuid,
    gladiator_deaths: u32,
    rajaxx_reset_timer_ms: u32,
    rajaxx_reset_pending: bool,
    save_string: String,
}

impl RuinsOfAhnqirajState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; AQ20_MAX_ENCOUNTER],
            kurinnaxx: ObjectGuid::EMPTY,
            buru: ObjectGuid::EMPTY,
            ayamiss: ObjectGuid::EMPTY,
            moam: ObjectGuid::EMPTY,
            ossirian: ObjectGuid::EMPTY,
            andorov: ObjectGuid::EMPTY,
            qeez: ObjectGuid::EMPTY,
            tuubid: ObjectGuid::EMPTY,
            drenn: ObjectGuid::EMPTY,
            xurrem: ObjectGuid::EMPTY,
            yeggeth: ObjectGuid::EMPTY,
            pakkon: ObjectGuid::EMPTY,
            zerran: ObjectGuid::EMPTY,
            rajaxx: ObjectGuid::EMPTY,
            kaldorei_elites: Vec::new(),
            yeggeth_shield: Vec::new(),
            crystal_guids: Vec::new(),
            crystal_indexes: Vec::new(),
            crystal_index_history: Vec::new(),
            door: ObjectGuid::EMPTY,
            gladiator_deaths: 0,
            rajaxx_reset_timer_ms: 2000,
            rajaxx_reset_pending: false,
            save_string: String::new(),
        }
    }
}

// ------------------------------------------------ instance: ruins of ahnqiraj

/// `instance_molten_core` state (`m_auiEncounter` + GUID registry +
/// rune bookkeeping). Dropped members, all (ii, S19e): the Lucifron /
/// Magmadar / Gehennas / Geddon / Shazzrah / Ragnaros /
/// `FlamewakerPriest` / `HotCoals` / 7 rune GUIDs
/// (`instance_molten_core.cpp:26-27`) are written but never read;
/// `m_mNpcEntryGuidStore` (`:399`) is base-class state; and
/// `SAY_RUNES_DESTROYED` is only used by the rune GO hello
/// (`mc_rune_hello`, F6).
pub(crate) struct MoltenCoreState {
    encounter: [u32; MC_INSTANCE_MC_MAX_ENCOUNTER],
    sulfuron: ObjectGuid,
    golemagg: ObjectGuid,
    garr: ObjectGuid,
    majordomo: ObjectGuid,
    firelord_cache: ObjectGuid,
    rune_states: [u32; 7],
    go_use_guids: [ObjectGuid; 7],
    domo_spawned: u32,
    object_remove_timer_ms: u32,
}

impl MoltenCoreState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; MC_INSTANCE_MC_MAX_ENCOUNTER],
            sulfuron: ObjectGuid::EMPTY,
            golemagg: ObjectGuid::EMPTY,
            garr: ObjectGuid::EMPTY,
            majordomo: ObjectGuid::EMPTY,
            firelord_cache: ObjectGuid::EMPTY,
            rune_states: [0; 7],
            go_use_guids: [ObjectGuid::EMPTY; 7],
            domo_spawned: 0,
            object_remove_timer_ms: 5000,
        }
    }
}

/// `instance_blackrock_spire` state (`m_auiEncounter` + GUID registry).
/// Dropped members with no live reads: the Emberseer combat-door GUID
/// (stored, never read), the Emberseer exit-door GUID (stored
///, never read; its DONE-gate below needs no field), the Father
/// Flame GUID (stored, only read in commented-out code), the
/// incancerator list (only read by `GetIncanceratorGUIDList`, which has no
/// callers) and the rookery-egg list (only read by `GetRookeryEggGUIDList`,
/// which has no callers).
/// Has `save_string` because the C++ overrides `Save`.
pub(crate) struct BlackrockSpireState {
    encounter: [u32; BRS_MAX_ENCOUNTER],
    nefarius: ObjectGuid,
    rend: ObjectGuid,
    gyth: ObjectGuid,
    infiltrator: ObjectGuid,
    drakkisath: ObjectGuid,
    beast: ObjectGuid,
    emberseer_in_door: ObjectGuid,
    gyth_entry_door: ObjectGuid,
    gyth_combat_door: ObjectGuid,
    gyth_exit_door: ObjectGuid,
    drakkisath_door1: ObjectGuid,
    drakkisath_door2: ObjectGuid,
    ubrs_door: ObjectGuid,
    braziers: [ObjectGuid; 6],
    blackrock_altar: ObjectGuid,
    room_runes: [ObjectGuid; BRS_MAX_ROOMS],
    room_event_mobs: Vec<ObjectGuid>,
    room_mobs_sorted: Vec<Vec<ObjectGuid>>,
    stadium_spectators: Vec<ObjectGuid>,
    father_flame_timer: u32,
    father_flame_wave_count: u32,
    ubrs_door_timer: u32,
    ubrs_door_step: u32,
    stadium_event_timer: u32,
    stadium_waves: u32,
    stadium_mobs_alive: u32,
    bannok_spawned: bool,
    save_string: String,
    // F6 (JEF-290 S19e appendix): one-side `DialogueHelper` runner
    // (`ScriptedInstance.cpp:216-321`): `None` = idle.
    dialogue_pos: Option<usize>,
    dialogue_timer_ms: u32,
}

impl BlackrockSpireState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; BRS_MAX_ENCOUNTER],
            nefarius: ObjectGuid::EMPTY,
            rend: ObjectGuid::EMPTY,
            gyth: ObjectGuid::EMPTY,
            infiltrator: ObjectGuid::EMPTY,
            drakkisath: ObjectGuid::EMPTY,
            beast: ObjectGuid::EMPTY,
            emberseer_in_door: ObjectGuid::EMPTY,
            gyth_entry_door: ObjectGuid::EMPTY,
            gyth_combat_door: ObjectGuid::EMPTY,
            gyth_exit_door: ObjectGuid::EMPTY,
            drakkisath_door1: ObjectGuid::EMPTY,
            drakkisath_door2: ObjectGuid::EMPTY,
            ubrs_door: ObjectGuid::EMPTY,
            braziers: [ObjectGuid::EMPTY; 6],
            blackrock_altar: ObjectGuid::EMPTY,
            room_runes: [ObjectGuid::EMPTY; BRS_MAX_ROOMS],
            room_event_mobs: Vec::new(),
            room_mobs_sorted: vec![Vec::new(); BRS_MAX_ROOMS],
            stadium_spectators: Vec::new(),
            father_flame_timer: 0,
            father_flame_wave_count: 0,
            ubrs_door_timer: 0,
            ubrs_door_step: 0,
            stadium_event_timer: 0,
            stadium_waves: 0,
            stadium_mobs_alive: 0,
            bannok_spawned: false,
            save_string: String::new(),
            dialogue_pos: None,
            dialogue_timer_ms: 0,
        }
    }
}

/// `instance_temple_of_ahnqiraj` state (`m_auiEncounter` +
/// GUID registry + whisper/stomach/ouro timers).
/// Has `save_string` because the C++ overrides `Save`.
pub(crate) struct TempleOfAhnqirajState {
    encounter: [u32; AQ40_MAX_ENCOUNTER],
    bug_trio_death_count: u32,
    royal_guards: Vec<ObjectGuid>,
    grasps_of_cthun: Vec<ObjectGuid>,
    twins_intro_done: bool,
    restore_ouro_timer_ms: u32,
    cthun_whisper_timer_ms: u32,
    cthun_prev_whisper_timer_ms: u32,
    cthun_whisper_mutes: Vec<(ObjectGuid, u32)>,
    punt_creature: ObjectGuid,
    quake_timer_ms: u32,
    punt_countdown_ms: u32,
    players_in_stomach: Vec<(ObjectGuid, Aq40StomachTimers)>,
    save_string: String,
    // F6 (JEF-290 S19e appendix): one-side `DialogueHelper` runners for
    // the twins-death and twins-intro dialogues (`None` = idle).
    twins_dead_pos: Option<usize>,
    twins_dead_timer_ms: u32,
    twins_intro_pos: Option<usize>,
    twins_intro_timer_ms: u32,
}

impl TempleOfAhnqirajState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; AQ40_MAX_ENCOUNTER],
            bug_trio_death_count: 0,
            royal_guards: Vec::new(),
            grasps_of_cthun: Vec::new(),
            twins_intro_done: false,
            restore_ouro_timer_ms: 0,
            cthun_whisper_timer_ms: AQ40_CTHUN_FIRST_WHISPER,
            cthun_prev_whisper_timer_ms: AQ40_CTHUN_FIRST_WHISPER,
            cthun_whisper_mutes: Vec::new(),
            punt_creature: ObjectGuid::EMPTY,
            quake_timer_ms: 0,
            punt_countdown_ms: 0,
            players_in_stomach: Vec::new(),
            save_string: String::new(),
            twins_dead_pos: None,
            twins_dead_timer_ms: 0,
            twins_intro_pos: None,
            twins_intro_timer_ms: 0,
        }
    }
}

/// Hand-written `InstanceData`, one variant per implemented instance
/// script.
/// Dispatch lives in the `instance_*` methods
/// on `Map`; per-instance bodies are named
/// after the variant.
// Stratholme (+).
pub(crate) const STRAT_TYPE_BARON_RUN: u32 = 0;
pub(crate) const STRAT_TYPE_BARONESS: u32 = 1;
pub(crate) const STRAT_TYPE_NERUB: u32 = 2;
pub(crate) const STRAT_TYPE_PALLID: u32 = 3;
pub(crate) const STRAT_TYPE_RAMSTEIN: u32 = 4;
const STRAT_TYPE_BARON: u32 = 5;
pub(crate) const STRAT_TYPE_CRISTAL_ALL_DIE: u32 = 6;
const STRAT_TYPE_EVENT_AURIUS: u32 = 7;
const STRAT_TYPE_RAMSTEIN_EVENT: u32 = 8;
pub(crate) const STRAT_TYPE_POSTMASTER: u32 = 9;
const STRAT_TYPE_UNFORGIVEN: u32 = 10;
const STRAT_MAX_ENCOUNTER: usize = 11;
pub(crate) const STRAT_TYPE_CRISTAL_DIE: u32 = 12;
// `DATA_*` ids (note: they collide numerically with the
// `TYPE_*` range above but ride the separate `GetData64` dispatch).
const STRAT_DATA_BARON: u32 = 10;
const STRAT_DATA_YSIDA_TRIGGER: u32 = 11;
// Scarlet-Hand quest ids.
pub(crate) const STRAT_TYPE_SH_QUEST: u32 = 20;
pub(crate) const STRAT_TYPE_SH_CATHELA: u32 = 21;
pub(crate) const STRAT_TYPE_SH_GREGOR: u32 = 22;
pub(crate) const STRAT_TYPE_SH_NEMAS: u32 = 23;
pub(crate) const STRAT_TYPE_SH_VICAR: u32 = 24;
pub(crate) const STRAT_TYPE_SH_AELMAR: u32 = 25;
// `EncounterState` values with no `content.rs`
// home yet (`IN_PROGRESS`/`DONE` already exist there).
pub(crate) const STRAT_NOT_STARTED: u32 = 0;
pub(crate) const STRAT_FAIL: u32 = 2;
pub(crate) const STRAT_SPECIAL: u32 = 4;
// GameObject entries.
const STRAT_GO_SERVICE_ENTRANCE: u32 = 175_368;
const STRAT_GO_GAUNTLET_GATE1: u32 = 175_357;
const STRAT_GO_SLAUGHTER_SQUARE_GATE: u32 = 175_358;
const STRAT_GO_ZIGGURAT1: u32 = 175_380;
const STRAT_GO_ZIGGURAT2: u32 = 175_379;
const STRAT_GO_ZIGGURAT3: u32 = 175_381;
const STRAT_GO_ZIGGURAT4: u32 = 175_405;
const STRAT_GO_ZIGGURAT5: u32 = 175_796;
const STRAT_GO_PORT_GAUNTLET: u32 = 175_374;
const STRAT_GO_PORT_SLAUGTHER: u32 = 175_373;
const STRAT_GO_PORT_ELDERS: u32 = 175_377;
const STRAT_GO_PORT_TRAP_GATE_1: u32 = 175_351;
const STRAT_GO_PORT_TRAP_GATE_2: u32 = 175_350;
const STRAT_GO_PORT_TRAP_GATE_3: u32 = 175_355;
const STRAT_GO_PORT_TRAP_GATE_4: u32 = 175_354;
const STRAT_GO_CAGE_YSIDA: u32 = 181_071;
// Creature entries.
const STRAT_NPC_CRYSTAL: u32 = 10_415;
const STRAT_NPC_BARON: u32 = 10_440;
const STRAT_NPC_YSIDA_TRIGGER: u32 = 16_100;
const STRAT_NPC_YSIDA: u32 = 16_031;
// `QUEST_DEAD_MAN_PLEA` (`stratholme.h:31`).
const STRAT_QUEST_DEAD_MAN_PLEA: u32 = 8_945;
const STRAT_NPC_TIMMY: u32 = 10_808;
pub(crate) const STRAT_NPC_DATHROHAN: u32 = 10_812;
/// `NPC_BALNAZZAR` for the transform morph.
pub(crate) const DATHROHAN_NPC_BALNAZZAR: u32 = 10_813;
const STRAT_NPC_MAGISTRATE: u32 = 10_435;
const STRAT_NPC_RAMSTEIN: u32 = 10_439;
const STRAT_NPC_ABOM_BILE: u32 = 10_416;
const STRAT_NPC_ABOM_VENOM: u32 = 10_417;
const STRAT_NPC_BLACK_GUARD: u32 = 10_394;
pub(crate) const STRAT_NPC_PLAGUED_RAT: u32 = 10_441;
pub(crate) const STRAT_NPC_PLAGUED_INSECT: u32 = 10_461;
pub(crate) const STRAT_NPC_PLAGUED_MAGGOT: u32 = 10_536;
const STRAT_NPC_MINDLESS_UNDEAD: u32 = 11_030;
const STRAT_NPC_VENGEFUL_PHANTOM: u32 = 10_387;
const STRAT_NPC_THE_UNFORGIVEN: u32 = 10_516;
// Broadcast-text ids.
const STRAT_RIVENDARE_YELL_45MIN: i32 = 11_812;
const STRAT_RIVENDARE_YELL_10MIN: i32 = 11_813;
const STRAT_RIVENDARE_YELL_5MIN: i32 = 11_815;
const STRAT_YSIDA_YELL_5MIN: i32 = 11_816;
const STRAT_RIVENDARE_YELL_FAILED: i32 = 11_814;
const STRAT_RIVENDARE_YELL_RAMMSTEIN: i32 = 6398;
const STRAT_RAMMSTEIN_YELL_SPAWN: i32 = 6425;
const STRAT_BLACKGUARD_YELL_SPAWN: i32 = 6415;
const STRAT_RIVENDARE_YELL_READY: i32 = 6401;
const STRAT_YSIDA_YELL_FAILED: i32 = 11_817;
const STRAT_YSIDA_SAY_REWARD: i32 = 11_931;
// Baron-ultimatum aura spells.
const STRAT_SPELL_BARON_ULTIMATUM_45MIN: u32 = 27_861;
const STRAT_SPELL_BARON_ULTIMATUM_10MIN: u32 = 27_863;
const STRAT_SPELL_BARON_ULTIMATUM_5MIN: u32 = 27_864;
const STRAT_SPELL_BARON_ULTIMATUM_1MIN: u32 = 27_865;
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
pub(crate) const STRAT_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
// `TEMPSUMMON_DEAD_DESPAWN` ; same kind value as
// `RFD_TEMPSUMMON_DEAD_DESPAWN` / `SCH_TEMPSUMMON_DEAD_DESPAWN`.
pub(crate) const STRAT_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
/// `UNIT_FLAG_SPAWNING`.
pub(crate) const STRAT_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
/// `UNIT_FLAG_NOT_SELECTABLE`.
pub(crate) const STRAT_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
/// `UNIT_NPC_FLAG_GOSSIP` / `UNIT_NPC_FLAG_QUESTGIVER`
///.
const STRAT_UNIT_NPC_FLAG_GOSSIP: u32 = 0x0000_0001;
const STRAT_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
/// `GO_FLAG_LOCKED` ; same
/// set-through-`GAMEOBJECT_FLAGS` pattern as `RFD_GO_FLAG_NO_INTERACT`.
const STRAT_GO_FLAG_LOCKED: u32 = 0x02;
/// `MOVE_PATHFINDING` / `MOVE_FORCE_DESTINATION` / `MOVE_STRAIGHT_PATH`
/// ; same bits as `motion.rs`.
const STRAT_MOVE_PATHFINDING: u32 = 0x001;
const STRAT_MOVE_FORCE_DESTINATION: u32 = 0x040;
const STRAT_MOVE_STRAIGHT_PATH: u32 = 0x100;

/// `aGateTrap`: x, y, z, o of the two gate traps
/// (Scarlet side, Undead side).
#[allow(clippy::approx_constant)]
const STRAT_GATE_TRAP: [[f32; 4]; 2] = [
    [3_612.29, -3_335.39, 124.077, 3.141_59],
    [3_919.88, -3_547.34, 134.269, 2.949_61],
];

/// `aPlaguedCritters`.
const STRAT_PLAGUED_CRITTERS: [u32; 3] = [
    STRAT_NPC_PLAGUED_RAT,
    STRAT_NPC_PLAGUED_MAGGOT,
    STRAT_NPC_PLAGUED_INSECT,
];

/// `unforgivenTriggerSpot`: x, y, z (o is 0.0).
const STRAT_UNFORGIVEN_SPOT: [f32; 3] = [3_712.607, -3_429.338, 131.001];

/// `instance_stratholme` state (`m_auiEncounter` + GUID registry +
/// timers, C++ lines 71-110). `service_entrance`, `gauntlet_gate1`,
/// `port_elder`, `timmy`, and `scarlet_place` are stored by the C++
/// but never read; they are still mirrored here for fidelity.
pub(crate) struct StratholmeState {
    encounter: [u32; STRAT_MAX_ENCOUNTER],
    gate_trap_timers: [[u32; 3]; 2],
    silver_hand_dead: [bool; 5],
    phase_baron: u8,
    baron_run_timer_ms: u32,
    slaughter_square_timer_ms: u32,
    slaughter_abo_mob_timer_ms: u32,
    service_entrance: ObjectGuid,
    gauntlet_gate1: ObjectGuid,
    slaughter_square_gate: ObjectGuid,
    ziggurat1: ObjectGuid,
    ziggurat2: ObjectGuid,
    ziggurat3: ObjectGuid,
    ziggurat4: ObjectGuid,
    ziggurat5: ObjectGuid,
    port_gauntlet: ObjectGuid,
    port_slaughter: ObjectGuid,
    port_elder: ObjectGuid,
    cage_ysida: ObjectGuid,
    rat_trap_gates: [ObjectGuid; 4],
    baron: ObjectGuid,
    timmy: ObjectGuid,
    ysida_trigger: ObjectGuid,
    ysida: ObjectGuid,
    ramstein: ObjectGuid,
    dathrohan: ObjectGuid,
    crystals: Vec<ObjectGuid>,
    abomnations: Vec<ObjectGuid>,
    slaughter_abos: Vec<ObjectGuid>,
    scarlet_place: Vec<ObjectGuid>,
    summoning_ramstein: bool,
    blackguard_count: u8,
    ysida_reward_timer_ms: u32,
    postboxes_used: u32,
    save_string: String,
}

impl StratholmeState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; STRAT_MAX_ENCOUNTER],
            gate_trap_timers: [[0; 3]; 2],
            silver_hand_dead: [false; 5],
            phase_baron: 0,
            baron_run_timer_ms: 0,
            slaughter_square_timer_ms: 0,
            slaughter_abo_mob_timer_ms: 0,
            service_entrance: ObjectGuid::EMPTY,
            gauntlet_gate1: ObjectGuid::EMPTY,
            slaughter_square_gate: ObjectGuid::EMPTY,
            ziggurat1: ObjectGuid::EMPTY,
            ziggurat2: ObjectGuid::EMPTY,
            ziggurat3: ObjectGuid::EMPTY,
            ziggurat4: ObjectGuid::EMPTY,
            ziggurat5: ObjectGuid::EMPTY,
            port_gauntlet: ObjectGuid::EMPTY,
            port_slaughter: ObjectGuid::EMPTY,
            port_elder: ObjectGuid::EMPTY,
            cage_ysida: ObjectGuid::EMPTY,
            rat_trap_gates: [ObjectGuid::EMPTY; 4],
            baron: ObjectGuid::EMPTY,
            timmy: ObjectGuid::EMPTY,
            ysida_trigger: ObjectGuid::EMPTY,
            ysida: ObjectGuid::EMPTY,
            ramstein: ObjectGuid::EMPTY,
            dathrohan: ObjectGuid::EMPTY,
            crystals: Vec::new(),
            abomnations: Vec::new(),
            slaughter_abos: Vec::new(),
            scarlet_place: Vec::new(),
            summoning_ramstein: false,
            blackguard_count: 5,
            ysida_reward_timer_ms: 0,
            postboxes_used: 0,
            save_string: String::new(),
        }
    }
}

// Blackrock Depths (+).
const BRD_TYPE_RING_OF_LAW: u32 = 0;
pub(crate) const BRD_TYPE_VAULT: u32 = 1;
pub(crate) const BRD_TYPE_ROCKNOT: u32 = 2;
pub(crate) const BRD_TYPE_TOMB_OF_SEVEN: u32 = 3;
pub(crate) const BRD_TYPE_LYCEUM: u32 = 4;
pub(crate) const BRD_TYPE_IRON_HALL: u32 = 5;
pub(crate) const BRD_TYPE_THUNDERBREW: u32 = 6;
pub(crate) const BRD_TYPE_RELIC_COFFER: u32 = 7;
pub(crate) const BRD_TYPE_DOOMGRIP: u32 = 8;
const BRD_TYPE_RIBBLY: u32 = 9;
pub(crate) const BRD_DATA_ARGELMACH_AGGRO: u32 = 10;
pub(crate) const BRD_DATA_EMPEROR: u32 = 11;
pub(crate) const BRD_DATA_PRINCESS: u32 = 12;
pub(crate) const BRD_DATA_PHALANX: u32 = 13;
pub(crate) const BRD_DATA_HATEREL: u32 = 14;
pub(crate) const BRD_DATA_ANGERREL: u32 = 15;
pub(crate) const BRD_DATA_VILEREL: u32 = 16;
pub(crate) const BRD_DATA_GLOOMREL: u32 = 17;
pub(crate) const BRD_DATA_SEETHREL: u32 = 18;
pub(crate) const BRD_DATA_DOOMREL: u32 = 19;
pub(crate) const BRD_DATA_DOPEREL: u32 = 20;
const BRD_DATA_ARENA1: u32 = 21;
const BRD_DATA_ARENA2: u32 = 22;
const BRD_DATA_ARENA3: u32 = 23;
const BRD_DATA_ARENA4: u32 = 24;
const BRD_DATA_GO_BAR_KEG: u32 = 25;
const BRD_DATA_GO_BAR_KEG_TRAP: u32 = 26;
const BRD_DATA_GO_BAR_DOOR: u32 = 27;
const BRD_DATA_GO_CHALICE: u32 = 28;
const BRD_DATA_GO_TOMB_EXIT: u32 = 29;
const BRD_DATA_THELDREN: u32 = 30;
pub(crate) const BRD_TYPE_PATROL: u32 = 31;
pub(crate) const BRD_TYPE_NAGMARA: u32 = 32;
const BRD_TYPE_BRIDGE: u32 = 33;
pub(crate) const BRD_TYPE_PLUGGER: u32 = 34;
pub(crate) const BRD_DATA_ROCKNOT: u32 = 35;
const BRD_DATA_NAGMARA: u32 = 36;
pub(crate) const BRD_DATA_PLUGGER: u32 = 37;
pub(crate) const BRD_TYPE_QUEST_JAIL_BREAK: u32 = 38;
const BRD_TYPE_JAIL_DUGHAL: u32 = 39;
const BRD_TYPE_JAIL_SUPPLY_ROOM: u32 = 40;
const BRD_TYPE_JAIL_TOBIAS: u32 = 41;
const BRD_DATA_ARENA_CHALLENGER: u32 = 42;
const BRD_TYPE_FLAMELASH: u32 = 43;
const BRD_MAX_ENCOUNTER: usize = 21;
pub(crate) const BRD_EVENT_BAR_PATRONS: u32 = 100;
pub(crate) const BRD_FACTION_DARK_IRON: u32 = 54;
const BRD_FACTION_ARENA_NEUTRAL: u32 = 15;

// NPC entries (only those the implemented methods use).
const BRD_NPC_MAGMUS: u32 = 9938;
const BRD_NPC_EMPEROR: u32 = 9019;
const BRD_NPC_PRINCESS: u32 = 8929;
const BRD_NPC_PHALANX: u32 = 9502;
const BRD_NPC_HATEREL: u32 = 9034;
const BRD_NPC_ANGERREL: u32 = 9035;
const BRD_NPC_VILEREL: u32 = 9036;
const BRD_NPC_GLOOMREL: u32 = 9037;
const BRD_NPC_SEETHREL: u32 = 9038;
const BRD_NPC_DOOMREL: u32 = 9039;
const BRD_NPC_DOPEREL: u32 = 9040;
const BRD_NPC_RIBBLY_S_CRONY: u32 = 10_043;
const BRD_NPC_ARENA_SPECTATOR: u32 = 8916;
const BRD_NPC_GOLEM_RAVAGE: u32 = 8906;
const BRD_NPC_WRATH_HAMMER_CONSTRUCT: u32 = 8907;
const BRD_NPC_GOLEM_LORD_ARGELMACH: u32 = 8983;
const BRD_NPC_OGRABISI: u32 = 9677;
const BRD_NPC_SHILL: u32 = 9678;
pub(crate) const BRD_NPC_CREST: u32 = 9680;
const BRD_NPC_JAZ: u32 = 9681;
const BRD_NPC_FLAMELASH: u32 = 9156;
const BRD_NPC_BURNING_SPIRIT: u32 = 9178;
const BRD_NPC_PLUGGER_SPAZZRING: u32 = 9499;
const BRD_NPC_PRIVATE_ROCKNOT: u32 = 9503;
const BRD_NPC_MISTRESS_NAGMARA: u32 = 9500;
const BRD_NPC_GUZZLING_PATRON: u32 = 9547;
const BRD_NPC_GRIM_PATRON: u32 = 9545;
const BRD_NPC_HAMMERED_PATRON: u32 = 9554;
const BRD_NPC_FIREGUARD_DESTROYER: u32 = 8911;
const BRD_NPC_ANVILRAGE_OFFICER: u32 = 8895;
const BRD_NPC_ANVILRAGE_SOLDIER: u32 = 8893;
pub(crate) const BRD_NPC_ANVILRAGE_MEDIC: u32 = 8894;
const BRD_NPC_SHADOWFORGE_SENATOR: u32 = 8904;
const BRD_NPC_SHADOWFORGE_PEASANT: u32 = 8896;
const BRD_NPC_SHADOWFORGE_CITIZEN: u32 = 8902;
const BRD_NPC_GRIMSTONE: u32 = 10_096;
const BRD_NPC_THELDREN: u32 = 16_059;
// `NPC_THELDREN_KILL_CREDIT` (`blackrock_depths.h:146`).
const BRD_NPC_THELDREN_KILL_CREDIT: u32 = 16_166;

// GO entries (only those the implemented methods use).
const BRD_GO_ARENA1: u32 = 161_525;
const BRD_GO_ARENA2: u32 = 161_522;
const BRD_GO_ARENA3: u32 = 161_524;
const BRD_GO_ARENA4: u32 = 161_523;
const BRD_GO_SHADOW_LOCK: u32 = 161_460;
const BRD_GO_SHADOW_MECHANISM: u32 = 161_461;
const BRD_GO_SHADOW_GIANT_DOOR: u32 = 157_923;
const BRD_GO_SHADOW_DUMMY: u32 = 161_516;
const BRD_GO_BAR_KEG_SHOT: u32 = 170_607;
const BRD_GO_BAR_KEG_TRAP: u32 = 171_941;
const BRD_GO_BAR_DOOR: u32 = 170_571;
const BRD_GO_TOMB_ENTER: u32 = 170_576;
const BRD_GO_TOMB_EXIT: u32 = 170_577;
const BRD_GO_LYCEUM: u32 = 170_558;
const BRD_GO_GOLEM_ROOM_N: u32 = 170_573;
const BRD_GO_GOLEM_ROOM_S: u32 = 170_574;
const BRD_GO_THRONE_ROOM: u32 = 170_575;
const BRD_GO_SPECTRAL_CHALICE: u32 = 164_869;
const BRD_GO_CHEST_SEVEN: u32 = 169_243;
const BRD_GO_SECRET_DOOR: u32 = 174_553;
const BRD_GO_ARENA_SPOILS: u32 = 181_074;
const BRD_GO_JAIL_DOOR_SUPPLY: u32 = 170_561;
const BRD_GO_JAIL_SUPPLY_CRATE: u32 = 166_872;
const BRD_GO_JAIL_DOOR_DUGHAL: u32 = 170_562;
const BRD_GO_JAIL_DOOR_TOBIAS: u32 = 170_566;
pub(crate) const BRD_GO_JAIL_DOOR_CREST: u32 = 170_567;
const BRD_GO_JAIL_DOOR_JAZ: u32 = 170_568;
const BRD_GO_JAIL_DOOR_SHILL: u32 = 170_569;
const BRD_GO_DWARF_RUNE_A01: u32 = 170_578;
const BRD_GO_DWARF_RUNE_B01: u32 = 170_579;
const BRD_GO_DWARF_RUNE_C01: u32 = 170_580;
const BRD_GO_DWARF_RUNE_D01: u32 = 170_581;
const BRD_GO_DWARF_RUNE_E01: u32 = 170_582;
const BRD_GO_DWARF_RUNE_F01: u32 = 170_583;
const BRD_GO_DWARF_RUNE_G01: u32 = 170_584;
const BRD_DWARF_RUNES_MAX: usize = 7;
const BRD_BURNING_SPIRIT_MAX: usize = 30;

// Grim Guzzler bar-patron event ids.
const BRD_PATRON_EMOTE: u32 = 0;
const BRD_PATRON_PISSED: u32 = 1;
pub(crate) const BRD_PATRON_HOSTILE: u32 = 2;

// Broadcast texts used by the implemented methods.
const BRD_SAY_PISSED_PATRON_1: i32 = 5263;
const BRD_SAY_PISSED_PATRON_2: i32 = 5265;
const BRD_SAY_PISSED_PATRON_3: i32 = 5264;
const BRD_SAY_ROCKNOT_DESPAWN: i32 = 5281;
const BRD_YELL_PATROL_1: i32 = 5389;
const BRD_YELL_PATROL_2: i32 = 5390;
const BRD_YELL_MAGMUS: i32 = 5430;
const BRD_YELL_SENATOR_1: i32 = 5312;
const BRD_YELL_SENATOR_2: i32 = 5313;
const BRD_YELL_SENATOR_3: i32 = 5315;
const BRD_YELL_SENATOR_4: i32 = 5314;
const BRD_SPELL_NAGMARA_VANISH: u32 = 15_341;
/// Hardcoded in `HandleBarPatrons` (`HasAura(15064)`): the
/// Rocknot/Nagmara rendezvous aura; despawn is skipped while present.
pub(crate) const BRD_AURA_ROCKNOT_NAGMARA: u32 = 15_064;

// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS`/`DONE` already exist there).
pub(crate) const BRD_NOT_STARTED: u32 = 0;
pub(crate) const BRD_FAIL: u32 = 2;
pub(crate) const BRD_SPECIAL: u32 = 4;

/// `GOState(GO_STATE_ACTIVE_ALTERNATIVE)` written to the bar door
/// (`OnObjectCreate`); `content.rs` only defines
/// `GO_STATE_ACTIVE`/`GO_STATE_READY`.
const BRD_GO_STATE_ACTIVE_ALTERNATIVE: u32 = 2;

/// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` ; the dead-despawn
/// kind reuses the existing `RFD_TEMPSUMMON_DEAD_DESPAWN` value (7) but is
/// restated here so this transcription stands alone.
pub(crate) const BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
pub(crate) const BRD_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;

/// `aPatronsEmotes`: `EMOTE_ONESHOT_EXCLAMATION`:,
/// `EMOTE_ONESHOT_CHEER`: x2, `EMOTE_ONESHOT_LAUGH`: x3.
const BRD_PATRON_EMOTES: [u32; 6] = [5, 4, 4, 11, 11, 11];

/// `aBarPatrolId`.
const BRD_BAR_PATROL_IDS: [u32; 3] = [
    BRD_NPC_FIREGUARD_DESTROYER,
    BRD_NPC_ANVILRAGE_OFFICER,
    BRD_NPC_ANVILRAGE_OFFICER,
];

/// `aBarPatrolPositions[0]` (spawn, behind the bar door) as [x, y, z, o].
const BRD_BAR_PATROL_SPAWN: [f32; 4] = [872.705_9, -232.549_1, -43.752_5, 2.069_044];
/// `aBarPatrolPositions[1]` (march destination, Grim Guzzler) as [x, y, z, o].
const BRD_BAR_PATROL_DEST: [f32; 4] = [865.564_5, -219.747_1, -43.703_3, 2.033_881];

/// `aArenaCrowdVolume`.
const BRD_ARENA_CROWD_X: f32 = 595.78;
const BRD_ARENA_CROWD_Y: f32 = -188.65;
const BRD_ARENA_CROWD_Z: f32 = -38.63;
const BRD_ARENA_CROWD_RADIUS: f32 = 69.0;
const BRD_ARENA_CROWD_HEIGHT: f32 = 10.0;

/// `instance_blackrock_depths` state (`m_auiEncounter` + GUID registry +
/// bar/jail bookkeeping). Has `save_string` because the C++
/// overrides `Save`. `m_uiTheldrenGUID` is write-only (stored
/// on create, never read back) but is still mirrored for fidelity.
#[allow(clippy::struct_excessive_bools)] // Flag fields, 1:1
pub(crate) struct BlackrockDepthsState {
    encounter: [u32; BRD_MAX_ENCOUNTER],
    emperor: ObjectGuid,
    princess: ObjectGuid,
    phalanx: ObjectGuid,
    haterel: ObjectGuid,
    angerrel: ObjectGuid,
    vilerel: ObjectGuid,
    gloomrel: ObjectGuid,
    seethrel: ObjectGuid,
    doomrel: ObjectGuid,
    doperel: ObjectGuid,
    theldren: ObjectGuid,
    grimstone: ObjectGuid,
    challenger_player: ObjectGuid,
    arena_spoils: ObjectGuid,
    arena_door_1: ObjectGuid,
    arena_door_2: ObjectGuid,
    arena_door_3: ObjectGuid,
    arena_door_4: ObjectGuid,
    shadow_lock: ObjectGuid,
    shadow_mech: ObjectGuid,
    shadow_giant: ObjectGuid,
    shadow_dummy: ObjectGuid,
    bar_keg: ObjectGuid,
    bar_keg_trap: ObjectGuid,
    bar_door: ObjectGuid,
    tomb_enter: ObjectGuid,
    tomb_exit: ObjectGuid,
    lyceum: ObjectGuid,
    golem_n: ObjectGuid,
    golem_s: ObjectGuid,
    throne: ObjectGuid,
    dwarf_runes: [ObjectGuid; BRD_DWARF_RUNES_MAX],
    flamelash: ObjectGuid,
    spirit_timers: [u32; BRD_DWARF_RUNES_MAX],
    burning_spirits: Vec<ObjectGuid>,
    magmus: ObjectGuid,
    rocknot: ObjectGuid,
    nagmara: ObjectGuid,
    golem_lord_argelmach: ObjectGuid,
    plugger_spazzring: ObjectGuid,
    spectral_chalice: ObjectGuid,
    sevens_chest: ObjectGuid,
    secret_door: ObjectGuid,
    ograbisi: ObjectGuid,
    shill: ObjectGuid,
    crest: ObjectGuid,
    jaz: ObjectGuid,
    jail_supply_room: ObjectGuid,
    jail_supply_crate: ObjectGuid,
    ribbly_cronies: Vec<ObjectGuid>,
    arena_spectators: Vec<ObjectGuid>,
    argelmach_protectors: Vec<ObjectGuid>,
    bar_patrons: Vec<ObjectGuid>,
    bar_patrols: Vec<ObjectGuid>,
    bar_ale_count: u32,
    thunderbrew_count: u32,
    relic_coffer_door_count: u32,
    stolen_ales: u32,
    door_dughal_opened: bool,
    door_tobias_opened: bool,
    door_crest_opened: bool,
    door_jaz_opened: bool,
    door_shill_opened: bool,
    door_supply_opened: bool,
    pub(crate) is_theldren_invocated: bool,
    bar_hostile: bool,
    dagran_timer_ms: u32,
    patron_emote_timer_ms: u32,
    patrol_timer_ms: u32,
    save_string: String,
}

impl BlackrockDepthsState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; BRD_MAX_ENCOUNTER],
            emperor: ObjectGuid::EMPTY,
            princess: ObjectGuid::EMPTY,
            phalanx: ObjectGuid::EMPTY,
            haterel: ObjectGuid::EMPTY,
            angerrel: ObjectGuid::EMPTY,
            vilerel: ObjectGuid::EMPTY,
            gloomrel: ObjectGuid::EMPTY,
            seethrel: ObjectGuid::EMPTY,
            doomrel: ObjectGuid::EMPTY,
            doperel: ObjectGuid::EMPTY,
            theldren: ObjectGuid::EMPTY,
            grimstone: ObjectGuid::EMPTY,
            challenger_player: ObjectGuid::EMPTY,
            arena_spoils: ObjectGuid::EMPTY,
            arena_door_1: ObjectGuid::EMPTY,
            arena_door_2: ObjectGuid::EMPTY,
            arena_door_3: ObjectGuid::EMPTY,
            arena_door_4: ObjectGuid::EMPTY,
            shadow_lock: ObjectGuid::EMPTY,
            shadow_mech: ObjectGuid::EMPTY,
            shadow_giant: ObjectGuid::EMPTY,
            shadow_dummy: ObjectGuid::EMPTY,
            bar_keg: ObjectGuid::EMPTY,
            bar_keg_trap: ObjectGuid::EMPTY,
            bar_door: ObjectGuid::EMPTY,
            tomb_enter: ObjectGuid::EMPTY,
            tomb_exit: ObjectGuid::EMPTY,
            lyceum: ObjectGuid::EMPTY,
            golem_n: ObjectGuid::EMPTY,
            golem_s: ObjectGuid::EMPTY,
            throne: ObjectGuid::EMPTY,
            dwarf_runes: [ObjectGuid::EMPTY; BRD_DWARF_RUNES_MAX],
            flamelash: ObjectGuid::EMPTY,
            spirit_timers: [5_000; BRD_DWARF_RUNES_MAX],
            burning_spirits: Vec::new(),
            magmus: ObjectGuid::EMPTY,
            rocknot: ObjectGuid::EMPTY,
            nagmara: ObjectGuid::EMPTY,
            golem_lord_argelmach: ObjectGuid::EMPTY,
            plugger_spazzring: ObjectGuid::EMPTY,
            spectral_chalice: ObjectGuid::EMPTY,
            sevens_chest: ObjectGuid::EMPTY,
            secret_door: ObjectGuid::EMPTY,
            ograbisi: ObjectGuid::EMPTY,
            shill: ObjectGuid::EMPTY,
            crest: ObjectGuid::EMPTY,
            jaz: ObjectGuid::EMPTY,
            jail_supply_room: ObjectGuid::EMPTY,
            jail_supply_crate: ObjectGuid::EMPTY,
            ribbly_cronies: Vec::new(),
            arena_spectators: Vec::new(),
            argelmach_protectors: Vec::new(),
            bar_patrons: Vec::new(),
            bar_patrols: Vec::new(),
            bar_ale_count: 0,
            thunderbrew_count: 0,
            relic_coffer_door_count: 0,
            stolen_ales: 0,
            door_dughal_opened: false,
            door_tobias_opened: false,
            door_crest_opened: false,
            door_jaz_opened: false,
            door_shill_opened: false,
            door_supply_opened: false,
            is_theldren_invocated: false,
            bar_hostile: false,
            dagran_timer_ms: 0,
            patron_emote_timer_ms: 2000,
            patrol_timer_ms: 0,
            save_string: String::new(),
        }
    }
}

// Dire Maul (+).
const DM_MAX_CRISTALS: usize = 5;
const DM_MAX_ENCOUNTER: usize = 12;
pub(crate) const DM_TYPE_CRISTAL_EVENT: u32 = 1;
pub(crate) const DM_TYPE_IMMOL_THAR: u32 = 2;
pub(crate) const DM_DATA_TENDRIS_AGGRO: u32 = 3;
pub(crate) const DM_TYPE_BOSS_ZEVRIM: u32 = 4;
const DM_TYPE_SPEAK_ECORCEFER: u32 = 5;
pub(crate) const DM_TYPE_GORDOK_TRIBUTE: u32 = 6;
const DM_TYPE_BROKEN_TRAP: u32 = 7;
const DM_GO_BROKEN_TRAP: u32 = 179_485;
const DM_ITEM_GORDOK_INNER_DOOR_KEY: u32 = 18_268;
const DM_SPELL_KING_OF_GORDOK: u32 = 22_799;
pub(crate) const DM_TYPE_GORDOK_OGRE_SUIT: u32 = 8;
pub(crate) const DM_TYPE_CHORUSH_EQUIPMENT: u32 = 9;
const DM_TYPE_MOLDAR: u32 = 10;
pub(crate) const DM_TYPE_ALZZIN: u32 = 11;
const DM_DATA_TANNIN_LOOTED: u32 = 13;
pub(crate) const DM_DATA_DREADSTEED_RITUAL_PLAYER: u32 = 14;
// `EncounterState` values with no
// `content.rs` home yet (`IN_PROGRESS`/`DONE` already exist there).
pub(crate) const DM_NOT_STARTED: u32 = 0;
pub(crate) const DM_SPECIAL: u32 = 4;
// Creature entries used by.
const DM_NPC_ALZZIN: u32 = 11_492;
const DM_NPC_IMMOL_THAR: u32 = 11_496;
const DM_NPC_IMMOL_THAR_GARDIEN: u32 = 11_466;
const DM_NPC_TORTHELDRIN: u32 = 11_486;
const DM_NPC_RESTE_MANA: u32 = 11_483;
const DM_NPC_ARCANE_ABERRATION: u32 = 11_480;
const DM_NPC_GUARD_MOLDAR: u32 = 14_326;
const DM_NPC_GUARD_FENGUS: u32 = 14_321;
pub(crate) const DM_NPC_GUARD_SLIPKIK: u32 = 14_323;
const DM_NPC_CAPTAIN_KROMCRUSH: u32 = 14_325;
pub(crate) const DM_NPC_CHORUSH: u32 = 14_324;
pub(crate) const DM_NPC_KING_GORDOK: u32 = 11_501;
const DM_NPC_MIZZLE_THE_CRAFTY: u32 = 14_353;
// Gameobject entries used by.
const DM_GO_CRUMBLE_WALL: u32 = 177_220;
const DM_GO_FELVINE_SHARD: u32 = 179_559;
const DM_GO_CORRUPT_VINE: u32 = 179_502;
const DM_GO_DOOR_ALZZIN_IN: u32 = 181_496;
const DM_GO_CRISTAL_1_EVENT: u32 = 177_259;
const DM_GO_CRISTAL_2_EVENT: u32 = 177_257;
const DM_GO_CRISTAL_3_EVENT: u32 = 177_258;
const DM_GO_CRISTAL_4_EVENT: u32 = 179_504;
const DM_GO_CRISTAL_5_EVENT: u32 = 179_505;
const DM_GO_FORCE_FIELD: u32 = 179_503;
const DM_GO_MAGIC_VORTEX: u32 = 179_506;
const DM_GO_GORDOK_TRIBUTE_0: u32 = 179_564;
const DM_GO_GORDOK_TRIBUTE_1: u32 = 300_400;
const DM_GO_GORDOK_TRIBUTE_2: u32 = 300_401;
const DM_GO_GORDOK_TRIBUTE_3: u32 = 300_402;
const DM_GO_GORDOK_TRIBUTE_4: u32 = 300_403;
const DM_GO_GORDOK_TRIBUTE_5: u32 = 300_404;
const DM_GO_GORDOK_TRIBUTE_6: u32 = 300_405;
pub(crate) const DM_GO_RITUAL_CANDLE_AURA: u32 = 179_688;
// Text ids used by the instance script (`DoScriptText` /
// `MonsterYell`).
const DM_SAY_FREE_IMMOLTHAR: i32 = 9_364;
const DM_SAY_IMMOL_THAR_DEAD: i32 = 9_407;
// `UNIT_FLAG_*` ; set/clear goes through the
// existing field helpers (no flag helper exists on `Map`), same
// pattern as `ST_UNIT_FLAG_*` / `ULD_UNIT_FLAG_*`.
const DM_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const DM_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x0000_0100;
const DM_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
const DM_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
// `TEMPSUMMON_DEAD_DESPAWN` ; same kind value as
// `RFD_TEMPSUMMON_DEAD_DESPAWN` / `SCH_TEMPSUMMON_DEAD_DESPAWN`.
pub(crate) const DM_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;

/// `instance_dire_maul` state (`m_auiEncounter` + GUID registry +
/// `strInstData` + header 126-170).
/// `m_uiTendrisGUID` / `m_uiOldIronbarkGUID` /
/// `m_uiCaptainKromcrushGUID` / `m_lTendrisProtectorsMobGUIDList`
/// are cached by the but never read back (cpp only writes
/// them); `m_uiBrokenTrapGUID` is only read by `OnPlayerEnter`,
/// which has no Rust dispatcher. All five are dropped so no
/// never-read field trips `clippy -D warnings`.
pub(crate) struct DireMaulState {
    encounter: [u32; DM_MAX_ENCOUNTER],
    cristals: [ObjectGuid; DM_MAX_CRISTALS],
    cristals_sorted: [Vec<ObjectGuid>; DM_MAX_CRISTALS],
    cristal_mobs: Vec<ObjectGuid>,
    immol_thar_gardiens: Vec<ObjectGuid>,
    door_alzzin_in: ObjectGuid,
    crumble_wall: ObjectGuid,
    corrupt_vine: ObjectGuid,
    felvine_shards: Vec<ObjectGuid>,
    magic_vortex: ObjectGuid,
    force_field: ObjectGuid,
    immol_thar: ObjectGuid,
    tortheldrin: ObjectGuid,
    ritual_candle_aura: ObjectGuid,
    ritual_player: ObjectGuid,
    slipkik: ObjectGuid,
    king_gordok: ObjectGuid,
    chorush: ObjectGuid,
    tribute: [ObjectGuid; 7],
    guard_alive_count: u32,
    tribute_respawned: bool,
    tannin_looted: bool,
    broken_trap: ObjectGuid,
    save_string: String,
}

impl DireMaulState {
    pub(crate) fn new() -> Self {
        Self {
            // `Initialize` + ctor defaults.
            encounter: [0; DM_MAX_ENCOUNTER],
            cristals: [ObjectGuid::EMPTY; DM_MAX_CRISTALS],
            cristals_sorted: [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            cristal_mobs: Vec::new(),
            immol_thar_gardiens: Vec::new(),
            door_alzzin_in: ObjectGuid::EMPTY,
            crumble_wall: ObjectGuid::EMPTY,
            corrupt_vine: ObjectGuid::EMPTY,
            felvine_shards: Vec::new(),
            magic_vortex: ObjectGuid::EMPTY,
            force_field: ObjectGuid::EMPTY,
            immol_thar: ObjectGuid::EMPTY,
            tortheldrin: ObjectGuid::EMPTY,
            ritual_candle_aura: ObjectGuid::EMPTY,
            ritual_player: ObjectGuid::EMPTY,
            slipkik: ObjectGuid::EMPTY,
            king_gordok: ObjectGuid::EMPTY,
            chorush: ObjectGuid::EMPTY,
            tribute: [ObjectGuid::EMPTY; 7],
            guard_alive_count: 6,
            tribute_respawned: false,
            tannin_looted: false,
            broken_trap: ObjectGuid::EMPTY,
            save_string: String::new(),
        }
    }
}

// Blackwing Lair (+).
pub(crate) const BWL_TYPE_RAZORGORE: u32 = 0;
pub(crate) const BWL_TYPE_VAELASTRASZ: u32 = 1;
pub(crate) const BWL_TYPE_LASHLAYER: u32 = 2;
pub(crate) const BWL_TYPE_FIREMAW: u32 = 3;
pub(crate) const BWL_TYPE_EBONROC: u32 = 4;
pub(crate) const BWL_TYPE_FLAMEGOR: u32 = 5;
pub(crate) const BWL_TYPE_CHROMAGGUS: u32 = 6;
pub(crate) const BWL_TYPE_NEFARIAN: u32 = 7;
pub(crate) const BWL_TYPE_VAEL_EVENT: u32 = 8;
pub(crate) const BWL_TYPE_SCEPTER_RUN: u32 = 9;
const BWL_MAX_ENCOUNTER: usize = 10;
// Whelp evade immunities.
const BWL_SPELL_NATURE_IMMUNITY: u32 = 7_941;
const BWL_SPELL_FROST_IMMUNITY: u32 = 7_940;
const BWL_SPELL_FIRE_IMMUNITY: u32 = 7_942;
const BWL_SPELL_ARCANE_IMMUNITY: u32 = 33_020;

// `m_auiData` slots (ii, S19e). Slots 13 (`DATA_HOW_EGG`, a counter
// never addressed by index), 14 (`DATA_CHROM_BREATH`) and 15
// (`DATA_NEF_COLOR`) are load-order-only scalars with no index use below,
// so they have no const here; the values live in the struct fields.
pub(crate) const BWL_DATA_RAZORGORE_GUID: u32 = 0;
const BWL_DATA_VAELASTRASZ_GUID: u32 = 1;
const BWL_DATA_LASHLAYER_GUID: u32 = 2;
const BWL_DATA_FIREMAW_GUID: u32 = 3;
const BWL_DATA_EBONROC_GUID: u32 = 4;
const BWL_DATA_FLAMEGOR_GUID: u32 = 5;
const BWL_DATA_CHROMAGGUS_GUID: u32 = 6;
const BWL_DATA_NEFARIAN_GUID: u32 = 7;
pub(crate) const BWL_DATA_NEFARIUS_GUID: u32 = 8;
const BWL_DATA_GRETOK_GUID: u32 = 9;
pub(crate) const BWL_DATA_TRIGGER_GUID: u32 = 10;
pub(crate) const BWL_DATA_ORB_DOMINATION_GUID: u32 = 11;
const BWL_DATA_EGG: u32 = 12;
const BWL_DATA_DOOR_RAZORGORE_ENTER: u32 = 16;
const BWL_DATA_DOOR_RAZORGORE_EXIT: u32 = 17;
const BWL_DATA_DOOR_VAELASTRASZ: u32 = 18;
const BWL_DATA_DOOR_LASHLAYER: u32 = 19;
const BWL_DATA_DOOR_CHROMAGGUS_ENTER: u32 = 20;
const BWL_DATA_DOOR_CHROMAGGUS_EXIT: u32 = 21;
pub(crate) const BWL_DATA_DOOR_CHROMAGGUS_SIDE: u32 = 22;
const BWL_DATA_DOOR_NEFARIAN: u32 = 23;
pub(crate) const BWL_DATA_SCEPTER_CHAMPION: u32 = 24;
pub(crate) const BWL_DATA_SCEPTER_RUN_TIME: u32 = 25;

// gameobject entries.
const BWL_GO_DOOR_RAZORGORE_ENTER: u32 = 176_964;
const BWL_GO_DOOR_RAZORGORE_EXIT: u32 = 176_965;
const BWL_GO_DOOR_NEFARIAN: u32 = 176_966;
const BWL_GO_DOOR_CHROMAGGUS_ENTER: u32 = 179_115;
const BWL_GO_DOOR_CHROMAGGUS_SIDE: u32 = 179_116;
const BWL_GO_DOOR_CHROMAGGUS_EXIT: u32 = 179_117;
const BWL_GO_DOOR_VAELASTRASZ: u32 = 179_364;
const BWL_GO_DOOR_LASHLAYER: u32 = 179_365;
const BWL_GO_BLACK_DRAGON_EGG: u32 = 177_807;
// `EggSpawnCoords` (`instance_blackwing_lair.cpp:20-29`).
const BWL_EGG_SPAWN: [[f32; 4]; 30] = [
    [-7_579.49, -1_051.48, 408.157, core::f32::consts::FRAC_PI_6],
    [-7_563.15, -1_088.71, 413.381, -0.453_786],
    [-7_568.27, -1_097.68, 413.381, 2.792_53],
    [-7_578.64, -1_089.95, 413.381, 2.216_57],
    [-7_568.62, -1_086.58, 413.381, 0.855_211],
    [-7_572.49, -1_095.03, 413.381, -2.862_34],
    [-7_569.38, -1_079.73, 413.381, -2.687_81],
    [-7_576.92, -1_083.69, 413.381, -2.897_25],
    [-7_580.80, -1_067.29, 408.490, -2.984_51],
    [-7_592.38, -1_035.68, 408.157, 1.623_16],
    [-7_588.84, -1_053.79, 408.157, -1.727_88],
    [-7_597.53, -1_094.54, 408.490, 2.373_65],
    [-7_594.37, -1_102.90, 408.490, -0.907_571],
    [-7_584.68, -1_075.84, 408.490, 3.019_42],
    [-7_601.14, -1_077.11, 408.218, -1.274_09],
    [-7_599.00, -1_044.77, 408.157, -1.029_74],
    [-7_604.36, -1_060.25, 408.157, -2.775_07],
    [-7_618.10, -1_069.33, 408.490, -1.326_45],
    [-7_619.76, -1_058.94, 408.490, 1.815_14],
    [-7_586.36, -1_024.43, 408.490, -2.932_15],
    [-7_609.94, -1_035.11, 408.490, -1.937_31],
    [-7_628.32, -1_044.57, 408.490, -0.174_533],
    [-7_592.35, -1_010.84, 408.490, -2.548_18],
    [-7_611.60, -1_020.32, 413.381, 3.089_23],
    [-7_626.69, -1_011.71, 413.381, 0.226_893],
    [-7_577.84, -1_035.97, 408.490, -1.117_01],
    [-7_564.89, -1_058.87, 408.490, 2.286_38],
    [-7_566.00, -1_045.93, 408.490, 3.054_33],
    [-7_554.42, -1_061.50, 408.490, -2.286_38],
    [-7_549.48, -1_069.96, 408.490, -core::f32::consts::FRAC_PI_6],
];
const BWL_GO_ORB_OF_DOMINATION: u32 = 177_808;
const BWL_GO_SUPPRESSION_ENGINE: u32 = 179_784;

// creature entries referenced by the implemented overrides.
const BWL_NPC_RAZORGORE: u32 = 12_435;
const BWL_NPC_VAELASTRASZ: u32 = 13_020;
const BWL_NPC_LASHLAYER: u32 = 12_017;
const BWL_NPC_FIREMAW: u32 = 11_983;
const BWL_NPC_EBONROC: u32 = 14_601;
const BWL_NPC_FLAMEGOR: u32 = 11_981;
const BWL_NPC_CHROMAGGUS: u32 = 14_020;
pub(crate) const BWL_NPC_NEFARIAN: u32 = 11_583;
pub(crate) const BWL_NPC_LORD_NEFARIAN: u32 = 10_162;
pub(crate) const BWL_NPC_ORB_OF_DOMINATION: u32 = 14_453;
pub(crate) const BWL_NPC_GRETHOK_THE_CONTROLLER: u32 = 12_557;
pub(crate) const BWL_NPC_BLACKWING_GUARDSMAN: u32 = 14_456;
pub(crate) const BWL_NPC_BLACKWING_TECHNICIAN: u32 = 13_996;
pub(crate) const BWL_NPC_BLACKWING_WARLOCK: u32 = 12_459;
pub(crate) const BWL_NPC_BLACKWING_SPELLBINDER: u32 = 12_457;
const BWL_NPC_DEATH_TALON_WYRMGUARD: u32 = 12_460;
pub(crate) const BWL_NPC_DEATH_TALON_OVERSEER: u32 = 12_461;
const BWL_NPC_DEATH_TALON_HATCHER: u32 = 12_468;
const BWL_NPC_BLACKWING_TASKMASTER: u32 = 12_458;
pub(crate) const BWL_NPC_DEATH_TALON_SEETHER: u32 = 12_464;
pub(crate) const BWL_NPC_DEATH_TALON_WYRMKIN: u32 = 12_465;
pub(crate) const BWL_NPC_DEATH_TALON_FLAMESCALE: u32 = 12_463;
const BWL_NPC_DEATH_TALON_CAPTAIN: u32 = 12_467;
const BWL_NPC_CORRUPTED_GREEN_WHELP: u32 = 14_023;
const BWL_NPC_CORRUPTED_RED_WHELP: u32 = 14_022;
const BWL_NPC_CORRUPTED_BLUE_WHELP: u32 = 14_024;
const BWL_NPC_CORRUPTED_BRONZE_WHELP: u32 = 14_025;

// miscellany.
pub(crate) const BWL_EGGS_COUNT: u32 = 30;
const BWL_GOSSIP_OPTION_NEFARIUS: u32 = 6_045;
const BWL_CONDITION_SCEPTER_FAIL: u32 = 1;
// `CONDITION_SCEPTER_WIN`: has no arm: it needs the
// asking player's guid (recorded remainder).
const BWL_SAY_DEATH: i32 = 9_591;
/// `EncounterState::FAIL` ; `content.rs` only defines
/// `IN_PROGRESS`/`DONE`.
pub(crate) const BWL_FAIL: u32 = 2;
/// `MOVE_PATHFINDING` ; same bit as `motion.rs`.
pub(crate) const BWL_MOVE_PATHFINDING: u32 = 0x001;
/// `UNIT_FLAG_SPAWNING`.
pub(crate) const BWL_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
/// `UNIT_FLAG_IMMUNE_TO_NPC`.
pub(crate) const BWL_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
/// `UNIT_FLAG_NOT_SELECTABLE`.
pub(crate) const BWL_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;

/// `instance_blackwing_lair` state (`m_auiEncounter` + `m_auiData` GUID
/// registry + `m_lVaelGobs` + `strInstData`). `m_uiWyrmPackComposition`
/// (write-only) and `m_hBlackwingTechnicians` (threat-list helper, no `Map`
/// equivalent) are not mirrored. Has `save_string` because the C++ overrides
/// `Save` (cached string, recomputed in `bwl_set_data`).
pub(crate) struct BlackwingLairState {
    encounter: [u32; BWL_MAX_ENCOUNTER],
    razorgore: ObjectGuid,
    vaelastrasz: ObjectGuid,
    lashlayer: ObjectGuid,
    firemaw: ObjectGuid,
    ebonroc: ObjectGuid,
    flamegor: ObjectGuid,
    chromaggus: ObjectGuid,
    nefarian: ObjectGuid,
    nefarius: ObjectGuid,
    gretok: ObjectGuid,
    trigger: ObjectGuid,
    orb_of_domination: ObjectGuid,
    door_razorgore_enter: ObjectGuid,
    door_razorgore_exit: ObjectGuid,
    door_vaelastrasz: ObjectGuid,
    door_lashlayer: ObjectGuid,
    door_chromaggus_enter: ObjectGuid,
    door_chromaggus_exit: ObjectGuid,
    door_chromaggus_side: ObjectGuid,
    door_nefarian: ObjectGuid,
    scepter_champion: ObjectGuid,
    // No `DATA_EGG` state field (ii, S19e): the slot is only ever read
    // through `GetData64(DATA_EGG)`, which cannot ride
    // `Option<ObjectGuid>` by type, and it is not part of the save
    // stream. The scalar lives in `how_egg`.
    pub(crate) how_egg: u32,
    chrom_breath: u32,
    nef_color: u32,
    colors_rolled: bool,
    scepter_run_time: u32,
    vael_gobs: Vec<ObjectGuid>,
    save_string: String,
}

impl BlackwingLairState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; BWL_MAX_ENCOUNTER],
            razorgore: ObjectGuid::EMPTY,
            vaelastrasz: ObjectGuid::EMPTY,
            lashlayer: ObjectGuid::EMPTY,
            firemaw: ObjectGuid::EMPTY,
            ebonroc: ObjectGuid::EMPTY,
            flamegor: ObjectGuid::EMPTY,
            chromaggus: ObjectGuid::EMPTY,
            nefarian: ObjectGuid::EMPTY,
            nefarius: ObjectGuid::EMPTY,
            gretok: ObjectGuid::EMPTY,
            trigger: ObjectGuid::EMPTY,
            orb_of_domination: ObjectGuid::EMPTY,
            door_razorgore_enter: ObjectGuid::EMPTY,
            door_razorgore_exit: ObjectGuid::EMPTY,
            door_vaelastrasz: ObjectGuid::EMPTY,
            door_lashlayer: ObjectGuid::EMPTY,
            door_chromaggus_enter: ObjectGuid::EMPTY,
            door_chromaggus_exit: ObjectGuid::EMPTY,
            door_chromaggus_side: ObjectGuid::EMPTY,
            door_nefarian: ObjectGuid::EMPTY,
            scepter_champion: ObjectGuid::EMPTY,
            how_egg: 0,
            // `initialize` rolls `urand(0, 19)` for both;
            // `new` has no RNG, so the roll is lazy (first
            // creature create; skipped after `Load`).
            chrom_breath: 0,
            nef_color: 0,
            colors_rolled: false,
            scepter_run_time: 0,
            vael_gobs: Vec::new(),
            save_string: String::new(),
        }
    }
}

// Naxxramas (+).
pub(crate) const NAX_TYPE_ANUB_REKHAN: u32 = 0;
pub(crate) const NAX_TYPE_FAERLINA: u32 = 1;
pub(crate) const NAX_TYPE_MAEXXNA: u32 = 2;
pub(crate) const NAX_TYPE_NOTH: u32 = 3;
pub(crate) const NAX_TYPE_HEIGAN: u32 = 4;
pub(crate) const NAX_TYPE_LOATHEB: u32 = 5;
pub(crate) const NAX_TYPE_RAZUVIOUS: u32 = 6;
pub(crate) const NAX_TYPE_GOTHIK: u32 = 7;
pub(crate) const NAX_TYPE_FOUR_HORSEMEN: u32 = 8;
pub(crate) const NAX_TYPE_PATCHWERK: u32 = 9;
pub(crate) const NAX_TYPE_GROBBULUS: u32 = 10;
pub(crate) const NAX_TYPE_GLUTH: u32 = 11;
pub(crate) const NAX_TYPE_THADDIUS: u32 = 12;
pub(crate) const NAX_TYPE_SAPPHIRON: u32 = 13;
pub(crate) const NAX_TYPE_KELTHUZAD: u32 = 14;
const NAX_MAX_ENCOUNTER: usize = 15;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS`/`DONE` already exist there).
pub(crate) const NAX_NOT_STARTED: u32 = 0;
pub(crate) const NAX_FAIL: u32 = 2;
pub(crate) const NAX_SPECIAL: u32 = 4;

// `NaxxNPCs`: only entries referenced below.
pub(crate) const NAX_NPC_ANUB_REKHAN: u32 = 15_956;
pub(crate) const NAX_NPC_FAERLINA: u32 = 15_953;
const NAX_NPC_MAEXXNA: u32 = 15_952;
const NAX_NPC_PATCHWERK: u32 = 16_028;
pub(crate) const NAX_NPC_GROBBULUS: u32 = 15_931;
pub(crate) const NAX_NPC_GLUTH: u32 = 15_932;
const NAX_NPC_THADDIUS: u32 = 15_928;
pub(crate) const NAX_NPC_NOTH: u32 = 15_954;
pub(crate) const NAX_NPC_HEIGAN: u32 = 15_936;
pub(crate) const NAX_NPC_LOATHEB: u32 = 16_011;
pub(crate) const NAX_NPC_RAZUVIOUS: u32 = 16_061;
pub(crate) const NAX_NPC_GOTHIK: u32 = 16_060;
/// Gothik sub-boss trigger (`naxxramas.h:65`, summon locations).
pub(crate) const NAX_NPC_SUB_BOSS_TRIGGER: u32 = 16_137;
pub(crate) const NAX_NPC_MOGRAINE: u32 = 16_062;
pub(crate) const NAX_NPC_ZELIEK: u32 = 16_063;
pub(crate) const NAX_NPC_THANE: u32 = 16_064;
pub(crate) const NAX_NPC_BLAUMEUX: u32 = 16_065;
pub(crate) const NAX_NPC_SAPPHIRON: u32 = 15_989;
pub(crate) const NAX_NPC_BLIZZARD: u32 = 16_474;
pub(crate) const NAX_NPC_VOID_ZONE: u32 = 16_697;
pub(crate) const NAX_NPC_KELTHUZAD: u32 = 15_990;
const NAX_NPC_LICH_KING: u32 = 16_980;
const NAX_NPC_MR_BIGGLESWORTH: u32 = 16_998;
const NAX_NPC_SEWAGE_SLIME: u32 = 16_375;
const NAX_NPC_BILE_SLUDGE: u32 = 16_142;
const NAX_NPC_LIVING_POISON: u32 = 16_027;
const NAX_NPC_FRENZIED_BAT: u32 = 16_036;
const NAX_NPC_PLAGUED_BAT: u32 = 16_037;
const NAX_NPC_MUTATED_GRUB: u32 = 16_297;
const NAX_NPC_PLAGUE_BEAST: u32 = 16_034;
const NAX_NPC_EMBALMING_SLIME: u32 = 16_024;
const NAX_NPC_LIGHTNING_TOTEM: u32 = 16_385;
const NAX_NPC_UNHOLY_AXE: u32 = 16_194;
const NAX_NPC_UNHOLY_STAFF: u32 = 16_215;
const NAX_NPC_UNHOLY_SWORDS: u32 = 16_216;
const NAX_NPC_NECRO_KNIGHT: u32 = 16_165;
const NAX_NPC_DEATH_KNIGHT_CAPTAIN: u32 = 16_145;
const NAX_NPC_DEATH_KNIGHT_CAVALIER: u32 = 16_163;

// `NaxxGOs`.
const NAX_GO_ARAC_ANUB_DOOR: u32 = 181_126;
const NAX_GO_ARAC_ANUB_GATE: u32 = 181_195;
const NAX_GO_ARAC_FAER_WEB: u32 = 181_235;
const NAX_GO_ARAC_FAER_DOOR: u32 = 181_167;
const NAX_GO_ARAC_MAEX_INNER_DOOR: u32 = 181_197;
const NAX_GO_ARAC_MAEX_OUTER_DOOR: u32 = 181_209;
const NAX_GO_PLAG_NOTH_ENTRY_DOOR: u32 = 181_200;
const NAX_GO_PLAG_NOTH_EXIT_DOOR: u32 = 181_201;
const NAX_GO_PLAG_HEIG_ENTRY_DOOR: u32 = 181_202;
const NAX_GO_PLAG_HEIG_EXIT_DOOR: u32 = 181_203;
const NAX_GO_PLAG_HEIG_OLD_EXIT_DOOR: u32 = 181_496;
const NAX_GO_PLAG_LOAT_DOOR: u32 = 181_241;
const NAX_GO_MILI_GOTH_ENTRY_GATE: u32 = 181_124;
const NAX_GO_MILI_GOTH_EXIT_GATE: u32 = 181_125;
const NAX_GO_MILI_GOTH_COMBAT_GATE: u32 = 181_170;
const NAX_GO_MILI_HORSEMEN_DOOR: u32 = 181_119;
const NAX_GO_CONS_PATH_EXIT_DOOR: u32 = 181_123;
const NAX_GO_CONS_GLUT_EXIT_DOOR: u32 = 181_120;
const NAX_GO_CONS_THAD_DOOR: u32 = 181_121;
const NAX_GO_HUB_PORTAL: u32 = 181_229;
const NAX_GO_SAPPHIRON_SPAWN: u32 = 181_356;
// `GO_CHEST_HORSEMEN_NORM` (`naxxramas.h:189`).
const NAX_GO_CHEST_HORSEMEN: u32 = 181_366;
// Heigan trap entry range + extra (`instance_naxxramas.cpp:479`).
const NAX_GO_HEIGAN_TRAP_MIN: u32 = 181_517;
const NAX_GO_HEIGAN_TRAP_MAX: u32 = 181_524;
const NAX_GO_HEIGAN_TRAP_EXTRA: u32 = 181_678;
const NAX_GO_KELTHUZAD_WATERFALL_DOOR: u32 = 181_225;
const NAX_GO_KELTHUZAD_DOOR: u32 = 181_228;
const NAX_GO_MILI_EYE_RAMP: u32 = 181_210;
const NAX_GO_PLAG_EYE_RAMP: u32 = 181_211;
const NAX_GO_ARAC_EYE_RAMP: u32 = 181_212;
const NAX_GO_CONS_EYE_RAMP: u32 = 181_213;
const NAX_GO_ARAC_PORTAL: u32 = 181_575;
const NAX_GO_CONS_PORTAL: u32 = 181_576;
const NAX_GO_PLAG_PORTAL: u32 = 181_577;
const NAX_GO_MILI_PORTAL: u32 = 181_578;
const NAX_GO_MILI_EYE_BOSS: u32 = 181_230;
const NAX_GO_PLAG_EYE_BOSS: u32 = 181_231;
const NAX_GO_CONS_EYE_BOSS: u32 = 181_232;
const NAX_GO_ARAC_EYE_BOSS: u32 = 181_233;
const NAX_GO_KT_WINDOW_1: u32 = 181_402;
const NAX_GO_KT_WINDOW_2: u32 = 181_403;
const NAX_GO_KT_WINDOW_3: u32 = 181_404;
const NAX_GO_KT_WINDOW_4: u32 = 181_405;
const NAX_GO_CONS_NOX_TESLA_FEUGEN: u32 = 181_477;
const NAX_GO_CONS_NOX_TESLA_STALAGG: u32 = 181_478;

// `NaxxZoneScriptTexts`: only texts referenced below.
const NAX_KELTHUZAD_SAY_CAT_DIED: i32 = 13_150;
const NAX_THADDIUS_SAY_SCREAM1: i32 = 13_092;
const NAX_KELTHUZAD_SAY_TAUNT1: i32 = 12_984;
const NAX_SAY_SAPP_DIALOG1: i32 = 12_990;
const NAX_SAY_SAPP_DIALOG2_LICH: i32 = 12_988;
const NAX_SAY_SAPP_DIALOG3: i32 = 12_991;
const NAX_SAY_SAPP_DIALOG4_LICH: i32 = 12_989;
const NAX_SAY_SAPP_DIALOG5: i32 = 12_992;
const NAX_SAY_4HM_DIALOGUE_1: i32 = 13_101;
const NAX_SAY_4HM_DIALOGUE_2: i32 = 13_014;
const NAX_SAY_4HM_DIALOGUE_3: i32 = 13_058;
const NAX_SAY_4HM_DIALOGUE_4: i32 = 13_015;
const NAX_SAY_4HM_DIALOGUE_5: i32 = 13_102;
const NAX_SAY_4HM_DIALOGUE_6: i32 = 13_039;
const NAX_SAY_4HM_DIALOGUE_7: i32 = 13_059;
// DK-wing intro taunts (`naxxramas.h:260-263`, S19e).
pub(crate) const NAX_SAY_KORT_TAUNT1: i32 = 13_038;
const NAX_SAY_ZELI_TAUNT3: i32 = 13_103;
const NAX_SAY_MOG_TAUNT3: i32 = 13_060;
const NAX_SAY_BLAU_TAUNT3: i32 = 13_016;

// `GO_FLAG_NO_INTERACT` ; same
// set/clear-through-`GAMEOBJECT_FLAGS` pattern as
// `RFD_GO_FLAG_NO_INTERACT`.
const NAX_GO_FLAG_NO_INTERACT: u32 = 0x10;
// `GO_FLAG_LOCKED`.
const NAX_GO_FLAG_LOCKED: u32 = 0x02;
// `GO_FLAG_IN_USE`.
const NAX_GO_FLAG_IN_USE: u32 = 0x01;
// `TEMPSUMMON_TIMED_DESPAWN` ; same kind value
// as `SM_TEMPSUMMON_TIMED_DESPAWN`.
pub(crate) const NAX_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
// `TEMPSUMMON_DEAD_DESPAWN` ; same kind value as
// `RFD_TEMPSUMMON_DEAD_DESPAWN`.
const NAX_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
// `SPAWN_ANIM_TIMER`.
const NAX_SPAWN_ANIM_TIMER_MS: u32 = 22_000;
// `aSapphPositions`.
const NAX_SAPPHIRON_POS: [f32; 4] = [3_522.56, -5_236.76, 137.626, 4.485_5];
// Sewage-slime call-for-help spell.
const NAX_SPELL_SEWAGE_SLIME_AGGRO: u32 = 28_033;

// `NaxxEvents`: only events wired to implemented logic.
const NAX_EVENT_BIGGLESWORTH_DIED_YELL: u32 = 1;
const NAX_EVENT_THADDIUS_SCREAM: u32 = 2;
const NAX_EVENT_WINGBOSS_DEAD: u32 = 3;
const NAX_EVENT_KT_LK_DIALOGUE_1: u32 = 4;
const NAX_EVENT_KT_LK_DIALOGUE_2: u32 = 5;
const NAX_EVENT_KT_LK_DIALOGUE_3: u32 = 6;
const NAX_EVENT_KT_LK_DIALOGUE_4: u32 = 7;
const NAX_EVENT_KT_LK_DIALOGUE_5: u32 = 8;
const NAX_EVENT_KT_LK_DIALOGUE_GATE_OPEN: u32 = 9;
const NAX_EVENT_SUMMON_FROGGER_WAVE: u32 = 10;
const NAX_EVENT_4HM_DIALOGUE_1: u32 = 11;
const NAX_EVENT_4HM_DIALOGUE_2: u32 = 12;
const NAX_EVENT_4HM_DIALOGUE_3: u32 = 13;
const NAX_EVENT_4HM_DIALOGUE_4: u32 = 14;
const NAX_EVENT_4HM_DIALOGUE_5: u32 = 15;
const NAX_EVENT_4HM_DIALOGUE_6: u32 = 16;
const NAX_EVENT_4HM_DIALOGUE_7: u32 = 17;
const NAX_EVENT_SPAWN_SAPPHIRON: u32 = 21;
// `EVENT_DKWING_INTRO_2..4` (`instance_naxxramas.cpp:1343-1357`, S19e):
// DK-wing intro chain after `SAY_KORT_TAUNT1`.
pub(crate) const NAX_EVENT_DKWING_INTRO_2: u32 = 18;
pub(crate) const NAX_EVENT_DKWING_INTRO_3: u32 = 19;
pub(crate) const NAX_EVENT_DKWING_INTRO_4: u32 = 20;
// Areagreet once-flag slots for `naxx_claim_greet` (S19e).
pub(crate) const NAX_GREET_FAERLINA: u32 = 0;
pub(crate) const NAX_GREET_THADDIUS: u32 = 1;
pub(crate) const NAX_GREET_DK_WING_INTRO: u32 = 2;

/// `instance_naxxramas` state (`m_auiEncounter` + GUID registry +
/// event machine, 379-398). Only GUIDs read by the
/// implemented methods are stored (ii, S19e); the rest's
/// `m_mNpcEntryGuidStore` / `m_mGoEntryGuidStore` entries are
/// dropped. `m_faerlinaHaveGreeted`, `m_thaddiusHaveGreeted`,
/// `m_haveDoneDKWingIntro` live here (S19e), set from the
/// area-trigger dispatch (`at_naxxramas`).
/// One classified Gothik trigger (`GothTrigger`,
/// `naxxramas.h:274-278`): high anchors serve
/// `GetClosestAnchorForGoth`, low triggers serve
/// `GetGothSummonPointCreatures`, each gated by side.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct GothTriggerSpot {
    pub anchor_high: bool,
    pub right_side: bool,
}

/// Instance state mirrors oracle flag fields one-for-one; the bool
/// count follows `instance_naxxramas.h`, not a design choice.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct NaxxramasState {
    encounter: [u32; NAX_MAX_ENCOUNTER],
    /// Raw trigger list (`m_lGothTriggerList`, filled in
    /// `OnCreatureCreate` while Gothik is not `IN_PROGRESS`).
    pub(crate) goth_trigger_list: Vec<ObjectGuid>,
    /// Classified triggers (`m_mGothTriggerMap`, built by
    /// `SetGothTriggers` at Gothik aggro).
    pub(crate) goth_trigger_map: Vec<(ObjectGuid, GothTriggerSpot)>,
    thaddius: ObjectGuid,
    mograine: ObjectGuid,
    zeliek: ObjectGuid,
    thane: ObjectGuid,
    blaumeux: ObjectGuid,
    kelthuzad: ObjectGuid,
    anub_door: ObjectGuid,
    anub_gate: ObjectGuid,
    faer_web: ObjectGuid,
    faer_door: ObjectGuid,
    maex_inner_door: ObjectGuid,
    maex_outer_door: ObjectGuid,
    noth_entry_door: ObjectGuid,
    noth_exit_door: ObjectGuid,
    heig_entry_door: ObjectGuid,
    heig_old_exit_door: ObjectGuid,
    loat_door: ObjectGuid,
    goth_entry_gate: ObjectGuid,
    goth_exit_gate: ObjectGuid,
    goth_combat_gate: ObjectGuid,
    horsemen_door: ObjectGuid,
    cons_path_exit_door: ObjectGuid,
    cons_glut_exit_door: ObjectGuid,
    cons_thad_door: ObjectGuid,
    kel_waterfall_door: ObjectGuid,
    kel_door: ObjectGuid,
    arac_eye_ramp: ObjectGuid,
    arac_eye_boss: ObjectGuid,
    arac_portal: ObjectGuid,
    plag_eye_ramp: ObjectGuid,
    plag_eye_boss: ObjectGuid,
    plag_portal: ObjectGuid,
    mili_eye_ramp: ObjectGuid,
    mili_eye_boss: ObjectGuid,
    mili_portal: ObjectGuid,
    cons_eye_ramp: ObjectGuid,
    cons_eye_boss: ObjectGuid,
    cons_portal: ObjectGuid,
    hub_portal: ObjectGuid,
    horsemen_chest: ObjectGuid,
    heigan_traps: Vec<ObjectGuid>,
    horsemen_death_counter: u32,
    chamber_x: f32,
    chamber_y: f32,
    events: Vec<(u32, u32)>,
    events_initialized: bool,
    save_string: String,
    /// `m_faerlinaHaveGreeted` / `m_thaddiusHaveGreeted` /
    /// `m_haveDoneDKWingIntro` (`instance_naxxramas.cpp:1383-1411`, S19e).
    faerlina_greeted: bool,
    thaddius_greeted: bool,
    dk_wing_intro_done: bool,
}

impl NaxxramasState {
    pub(crate) fn new() -> Self {
        Self {
            encounter: [0; NAX_MAX_ENCOUNTER],
            goth_trigger_list: Vec::new(),
            goth_trigger_map: Vec::new(),
            thaddius: ObjectGuid::EMPTY,
            mograine: ObjectGuid::EMPTY,
            zeliek: ObjectGuid::EMPTY,
            thane: ObjectGuid::EMPTY,
            blaumeux: ObjectGuid::EMPTY,
            kelthuzad: ObjectGuid::EMPTY,
            anub_door: ObjectGuid::EMPTY,
            anub_gate: ObjectGuid::EMPTY,
            faer_web: ObjectGuid::EMPTY,
            faer_door: ObjectGuid::EMPTY,
            maex_inner_door: ObjectGuid::EMPTY,
            maex_outer_door: ObjectGuid::EMPTY,
            noth_entry_door: ObjectGuid::EMPTY,
            noth_exit_door: ObjectGuid::EMPTY,
            heig_entry_door: ObjectGuid::EMPTY,
            heig_old_exit_door: ObjectGuid::EMPTY,
            loat_door: ObjectGuid::EMPTY,
            goth_entry_gate: ObjectGuid::EMPTY,
            goth_exit_gate: ObjectGuid::EMPTY,
            goth_combat_gate: ObjectGuid::EMPTY,
            horsemen_door: ObjectGuid::EMPTY,
            cons_path_exit_door: ObjectGuid::EMPTY,
            cons_glut_exit_door: ObjectGuid::EMPTY,
            cons_thad_door: ObjectGuid::EMPTY,
            kel_waterfall_door: ObjectGuid::EMPTY,
            kel_door: ObjectGuid::EMPTY,
            arac_eye_ramp: ObjectGuid::EMPTY,
            arac_eye_boss: ObjectGuid::EMPTY,
            arac_portal: ObjectGuid::EMPTY,
            plag_eye_ramp: ObjectGuid::EMPTY,
            plag_eye_boss: ObjectGuid::EMPTY,
            plag_portal: ObjectGuid::EMPTY,
            mili_eye_ramp: ObjectGuid::EMPTY,
            mili_eye_boss: ObjectGuid::EMPTY,
            mili_portal: ObjectGuid::EMPTY,
            cons_eye_ramp: ObjectGuid::EMPTY,
            cons_eye_boss: ObjectGuid::EMPTY,
            cons_portal: ObjectGuid::EMPTY,
            hub_portal: ObjectGuid::EMPTY,
            horsemen_chest: ObjectGuid::EMPTY,
            heigan_traps: Vec::new(),
            horsemen_death_counter: 0,
            chamber_x: 0.0,
            chamber_y: 0.0,
            events: Vec::new(),
            events_initialized: false,
            save_string: String::new(),
            faerlina_greeted: false,
            thaddius_greeted: false,
            dk_wing_intro_done: false,
        }
    }
}

#[allow(clippy::large_enum_variant)] // one state per map
pub(crate) enum InstanceState {
    Deadmines(DeadminesState),
    ShadowfangKeep(ShadowfangKeepState),
    WailingCaverns(WailingCavernsState),
    RazorfenKraul(RazorfenKraulState),
    RazorfenDowns(RazorfenDownsState),
    OnyxiaLair(OnyxiaLairState),
    Maraudon(MaraudonState),
    Scholomance(ScholomanceState),
    Gnomeregan(GnomereganState),
    ZulFarrak(ZulFarrakState),
    BlackfathomDeeps(BlackfathomDeepsState),
    ScarletMonastery(ScarletMonasteryState),
    ZulGurub(ZulGurubState),
    Uldaman(UldamanState),
    SunkenTemple(SunkenTempleState),
    RuinsOfAhnqiraj(RuinsOfAhnqirajState),
    MoltenCore(MoltenCoreState),
    BlackrockSpire(BlackrockSpireState),
    TempleOfAhnqiraj(TempleOfAhnqirajState),
    Stratholme(StratholmeState),
    BlackrockDepths(BlackrockDepthsState),
    DireMaul(DireMaulState),
    BlackwingLair(BlackwingLairState),
    Naxxramas(NaxxramasState),
}

/// Which implemented instance script a map runs
/// (Copy tag for borrow-free dispatch).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstanceKind {
    Deadmines,
    ShadowfangKeep,
    WailingCaverns,
    RazorfenKraul,
    RazorfenDowns,
    OnyxiaLair,
    Maraudon,
    Scholomance,
    Gnomeregan,
    ZulFarrak,
    BlackfathomDeeps,
    ScarletMonastery,
    ZulGurub,
    Uldaman,
    SunkenTemple,
    RuinsOfAhnqiraj,
    MoltenCore,
    BlackrockSpire,
    TempleOfAhnqiraj,
    Stratholme,
    BlackrockDepths,
    DireMaul,
    BlackwingLair,
    Naxxramas,
}

impl InstanceState {
    /// `ScriptMgr::CreateInstanceData` by
    /// script name; `None` while the named
    /// script is unported.
    pub(crate) fn for_script(name: &str) -> Option<Self> {
        match name {
            "instance_deadmines" => Some(Self::Deadmines(DeadminesState::new())),
            "instance_shadowfang_keep" => Some(Self::ShadowfangKeep(ShadowfangKeepState::new())),
            "instance_wailing_caverns" => Some(Self::WailingCaverns(WailingCavernsState::new())),
            "instance_razorfen_kraul" => Some(Self::RazorfenKraul(RazorfenKraulState::new())),
            "instance_razorfen_downs" => Some(Self::RazorfenDowns(RazorfenDownsState::new())),
            "instance_onyxia_lair" => Some(Self::OnyxiaLair(OnyxiaLairState::new())),
            "instance_maraudon" => Some(Self::Maraudon(MaraudonState::new())),
            "instance_scholomance" => Some(Self::Scholomance(ScholomanceState::new())),
            "instance_gnomeregan" => Some(Self::Gnomeregan(GnomereganState::new())),
            "instance_zulfarrak" => Some(Self::ZulFarrak(ZulFarrakState::new())),
            "instance_blackfathom_deeps" => {
                Some(Self::BlackfathomDeeps(BlackfathomDeepsState::new()))
            }
            "instance_scarlet_monastery" => {
                Some(Self::ScarletMonastery(ScarletMonasteryState::new()))
            }
            "instance_zulgurub" => Some(Self::ZulGurub(ZulGurubState::new())),
            "instance_uldaman" => Some(Self::Uldaman(UldamanState::new())),
            "instance_sunken_temple" => Some(Self::SunkenTemple(SunkenTempleState::new())),
            "instance_ruins_of_ahnqiraj" => {
                Some(Self::RuinsOfAhnqiraj(RuinsOfAhnqirajState::new()))
            }
            "instance_molten_core" => Some(Self::MoltenCore(MoltenCoreState::new())),
            "instance_blackrock_spire" => Some(Self::BlackrockSpire(BlackrockSpireState::new())),
            "instance_temple_of_ahnqiraj" => {
                Some(Self::TempleOfAhnqiraj(TempleOfAhnqirajState::new()))
            }
            "instance_stratholme" => Some(Self::Stratholme(StratholmeState::new())),
            "instance_blackrock_depths" => Some(Self::BlackrockDepths(BlackrockDepthsState::new())),
            "instance_dire_maul" => Some(Self::DireMaul(DireMaulState::new())),
            "instance_blackwing_lair" => Some(Self::BlackwingLair(BlackwingLairState::new())),
            "instance_naxxramas" => Some(Self::Naxxramas(NaxxramasState::new())),
            _ => None,
        }
    }

    pub(crate) fn kind(&self) -> InstanceKind {
        match self {
            Self::Deadmines(_) => InstanceKind::Deadmines,
            Self::ShadowfangKeep(_) => InstanceKind::ShadowfangKeep,
            Self::WailingCaverns(_) => InstanceKind::WailingCaverns,
            Self::RazorfenKraul(_) => InstanceKind::RazorfenKraul,
            Self::RazorfenDowns(_) => InstanceKind::RazorfenDowns,
            Self::OnyxiaLair(_) => InstanceKind::OnyxiaLair,
            Self::Maraudon(_) => InstanceKind::Maraudon,
            Self::Scholomance(_) => InstanceKind::Scholomance,
            Self::Gnomeregan(_) => InstanceKind::Gnomeregan,
            Self::ZulFarrak(_) => InstanceKind::ZulFarrak,
            Self::BlackfathomDeeps(_) => InstanceKind::BlackfathomDeeps,
            Self::ScarletMonastery(_) => InstanceKind::ScarletMonastery,
            Self::ZulGurub(_) => InstanceKind::ZulGurub,
            Self::Uldaman(_) => InstanceKind::Uldaman,
            Self::SunkenTemple(_) => InstanceKind::SunkenTemple,
            Self::RuinsOfAhnqiraj(_) => InstanceKind::RuinsOfAhnqiraj,
            Self::MoltenCore(_) => InstanceKind::MoltenCore,
            Self::BlackrockSpire(_) => InstanceKind::BlackrockSpire,
            Self::TempleOfAhnqiraj(_) => InstanceKind::TempleOfAhnqiraj,
            Self::Stratholme(_) => InstanceKind::Stratholme,
            Self::BlackrockDepths(_) => InstanceKind::BlackrockDepths,
            Self::DireMaul(_) => InstanceKind::DireMaul,
            Self::BlackwingLair(_) => InstanceKind::BlackwingLair,
            Self::Naxxramas(_) => InstanceKind::Naxxramas,
        }
    }
}

// ---- `impl Map` instance-state bodies ----

impl Map {
    /// `DoUseDoorOrButton` (open when closed).
    pub(crate) fn use_door(&mut self, go: ObjectGuid) {
        if self.object_get_field(go, offsets::GAMEOBJECT_STATE) != GO_STATE_ACTIVE {
            let _ =
                self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        }
    }

    pub(crate) fn go_state(&self, go: ObjectGuid) -> u32 {
        self.object_get_field(go, offsets::GAMEOBJECT_STATE)
    }

    pub(crate) fn deadmines(&self) -> Option<&DeadminesState> {
        match &self.instance {
            Some(InstanceState::Deadmines(s)) => Some(s),
            _ => None,
        }
    }

    fn deadmines_mut(&mut self) -> Option<&mut DeadminesState> {
        match &mut self.instance {
            Some(InstanceState::Deadmines(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn shadowfang_keep(&self) -> Option<&ShadowfangKeepState> {
        match &self.instance {
            Some(InstanceState::ShadowfangKeep(s)) => Some(s),
            _ => None,
        }
    }

    fn shadowfang_keep_mut(&mut self) -> Option<&mut ShadowfangKeepState> {
        match &mut self.instance {
            Some(InstanceState::ShadowfangKeep(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn wailing_caverns(&self) -> Option<&WailingCavernsState> {
        match &self.instance {
            Some(InstanceState::WailingCaverns(s)) => Some(s),
            _ => None,
        }
    }

    fn wailing_caverns_mut(&mut self) -> Option<&mut WailingCavernsState> {
        match &mut self.instance {
            Some(InstanceState::WailingCaverns(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn razorfen_kraul(&self) -> Option<&RazorfenKraulState> {
        match &self.instance {
            Some(InstanceState::RazorfenKraul(s)) => Some(s),
            _ => None,
        }
    }

    fn razorfen_kraul_mut(&mut self) -> Option<&mut RazorfenKraulState> {
        match &mut self.instance {
            Some(InstanceState::RazorfenKraul(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn razorfen_downs(&self) -> Option<&RazorfenDownsState> {
        match &self.instance {
            Some(InstanceState::RazorfenDowns(s)) => Some(s),
            _ => None,
        }
    }

    fn razorfen_downs_mut(&mut self) -> Option<&mut RazorfenDownsState> {
        match &mut self.instance {
            Some(InstanceState::RazorfenDowns(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn onyxia_lair(&self) -> Option<&OnyxiaLairState> {
        match &self.instance {
            Some(InstanceState::OnyxiaLair(s)) => Some(s),
            _ => None,
        }
    }

    fn onyxia_lair_mut(&mut self) -> Option<&mut OnyxiaLairState> {
        match &mut self.instance {
            Some(InstanceState::OnyxiaLair(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn maraudon(&self) -> Option<&MaraudonState> {
        match &self.instance {
            Some(InstanceState::Maraudon(s)) => Some(s),
            _ => None,
        }
    }

    fn maraudon_mut(&mut self) -> Option<&mut MaraudonState> {
        match &mut self.instance {
            Some(InstanceState::Maraudon(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn scholomance(&self) -> Option<&ScholomanceState> {
        match &self.instance {
            Some(InstanceState::Scholomance(s)) => Some(s),
            _ => None,
        }
    }

    fn scholomance_mut(&mut self) -> Option<&mut ScholomanceState> {
        match &mut self.instance {
            Some(InstanceState::Scholomance(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn gnomeregan(&self) -> Option<&GnomereganState> {
        match &self.instance {
            Some(InstanceState::Gnomeregan(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn gnomeregan_mut(&mut self) -> Option<&mut GnomereganState> {
        match &mut self.instance {
            Some(InstanceState::Gnomeregan(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn zul_farrak(&self) -> Option<&ZulFarrakState> {
        match &self.instance {
            Some(InstanceState::ZulFarrak(s)) => Some(s),
            _ => None,
        }
    }

    fn zul_farrak_mut(&mut self) -> Option<&mut ZulFarrakState> {
        match &mut self.instance {
            Some(InstanceState::ZulFarrak(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn blackfathom_deeps(&self) -> Option<&BlackfathomDeepsState> {
        match &self.instance {
            Some(InstanceState::BlackfathomDeeps(s)) => Some(s),
            _ => None,
        }
    }

    fn blackfathom_deeps_mut(&mut self) -> Option<&mut BlackfathomDeepsState> {
        match &mut self.instance {
            Some(InstanceState::BlackfathomDeeps(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn scarlet_monastery(&self) -> Option<&ScarletMonasteryState> {
        match &self.instance {
            Some(InstanceState::ScarletMonastery(s)) => Some(s),
            _ => None,
        }
    }

    fn scarlet_monastery_mut(&mut self) -> Option<&mut ScarletMonasteryState> {
        match &mut self.instance {
            Some(InstanceState::ScarletMonastery(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn zul_gurub(&self) -> Option<&ZulGurubState> {
        match &self.instance {
            Some(InstanceState::ZulGurub(s)) => Some(s),
            _ => None,
        }
    }

    fn zul_gurub_mut(&mut self) -> Option<&mut ZulGurubState> {
        match &mut self.instance {
            Some(InstanceState::ZulGurub(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn uldaman(&self) -> Option<&UldamanState> {
        match &self.instance {
            Some(InstanceState::Uldaman(s)) => Some(s),
            _ => None,
        }
    }

    fn uldaman_mut(&mut self) -> Option<&mut UldamanState> {
        match &mut self.instance {
            Some(InstanceState::Uldaman(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn sunken_temple(&self) -> Option<&SunkenTempleState> {
        match &self.instance {
            Some(InstanceState::SunkenTemple(s)) => Some(s),
            _ => None,
        }
    }

    fn sunken_temple_mut(&mut self) -> Option<&mut SunkenTempleState> {
        match &mut self.instance {
            Some(InstanceState::SunkenTemple(s)) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn ruins_of_ahnqiraj(&self) -> Option<&RuinsOfAhnqirajState> {
        match &self.instance {
            Some(InstanceState::RuinsOfAhnqiraj(s)) => Some(s),
            _ => None,
        }
    }

    fn ruins_of_ahnqiraj_mut(&mut self) -> Option<&mut RuinsOfAhnqirajState> {
        match &mut self.instance {
            Some(InstanceState::RuinsOfAhnqiraj(s)) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn molten_core(&self) -> Option<&MoltenCoreState> {
        match &self.instance {
            Some(InstanceState::MoltenCore(s)) => Some(s),
            _ => None,
        }
    }

    fn molten_core_mut(&mut self) -> Option<&mut MoltenCoreState> {
        match &mut self.instance {
            Some(InstanceState::MoltenCore(s)) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn blackrock_spire(&self) -> Option<&BlackrockSpireState> {
        match &self.instance {
            Some(InstanceState::BlackrockSpire(s)) => Some(s),
            _ => None,
        }
    }

    fn blackrock_spire_mut(&mut self) -> Option<&mut BlackrockSpireState> {
        match &mut self.instance {
            Some(InstanceState::BlackrockSpire(s)) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn temple_of_ahnqiraj(&self) -> Option<&TempleOfAhnqirajState> {
        match &self.instance {
            Some(InstanceState::TempleOfAhnqiraj(s)) => Some(s),
            _ => None,
        }
    }

    fn temple_of_ahnqiraj_mut(&mut self) -> Option<&mut TempleOfAhnqirajState> {
        match &mut self.instance {
            Some(InstanceState::TempleOfAhnqiraj(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn stratholme(&self) -> Option<&StratholmeState> {
        match &self.instance {
            Some(InstanceState::Stratholme(s)) => Some(s),
            _ => None,
        }
    }

    fn stratholme_mut(&mut self) -> Option<&mut StratholmeState> {
        match &mut self.instance {
            Some(InstanceState::Stratholme(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn blackrock_depths(&self) -> Option<&BlackrockDepthsState> {
        match &self.instance {
            Some(InstanceState::BlackrockDepths(s)) => Some(s),
            _ => None,
        }
    }

    pub(super) fn blackrock_depths_mut(&mut self) -> Option<&mut BlackrockDepthsState> {
        match &mut self.instance {
            Some(InstanceState::BlackrockDepths(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn dire_maul(&self) -> Option<&DireMaulState> {
        match &self.instance {
            Some(InstanceState::DireMaul(s)) => Some(s),
            _ => None,
        }
    }

    fn dire_maul_mut(&mut self) -> Option<&mut DireMaulState> {
        match &mut self.instance {
            Some(InstanceState::DireMaul(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn blackwing_lair(&self) -> Option<&BlackwingLairState> {
        match &self.instance {
            Some(InstanceState::BlackwingLair(s)) => Some(s),
            _ => None,
        }
    }

    /// Instance scalar `DATA_CHROM_BREATH` (`boss_chromaggus.cpp:75`):
    /// the breath-pair roll seed. Implemented (S19d); the value rides
    /// `blackwing_lair().chrom_breath`, not an `ObjectGuid` slot.
    pub(crate) fn bwl_chrom_breath(&self) -> u32 {
        self.blackwing_lair().map_or(0, |s| s.chrom_breath)
    }

    /// Instance scalar `DATA_NEF_COLOR`
    /// (`boss_victor_nefarius.cpp:99`): the drake-pair roll seed.
    /// Implemented (S19d).
    pub(crate) fn bwl_nef_color(&self) -> u32 {
        self.blackwing_lair().map_or(0, |s| s.nef_color)
    }

    /// Instance scalar `DATA_SCEPTER_RUN_TIME`
    /// (`boss_victor_nefarius.cpp:196`): remaining scepter-run time.
    /// Implemented (S19d).
    pub(crate) fn bwl_scepter_run_time(&self) -> u32 {
        self.blackwing_lair().map_or(0, |s| s.scepter_run_time)
    }

    fn blackwing_lair_mut(&mut self) -> Option<&mut BlackwingLairState> {
        match &mut self.instance {
            Some(InstanceState::BlackwingLair(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn naxxramas(&self) -> Option<&NaxxramasState> {
        match &self.instance {
            Some(InstanceState::Naxxramas(s)) => Some(s),
            _ => None,
        }
    }

    fn naxxramas_mut(&mut self) -> Option<&mut NaxxramasState> {
        match &mut self.instance {
            Some(InstanceState::Naxxramas(s)) => Some(s),
            _ => None,
        }
    }

    /// Combat-gate guid for the Gothik side checks (`GetSingleGameObjectFromStorage(GO_MILI_GOTH_COMBAT_GATE)`).
    #[must_use]
    pub(crate) fn naxx_goth_combat_gate(&self) -> ObjectGuid {
        self.naxxramas()
            .map_or(ObjectGuid::EMPTY, |s| s.goth_combat_gate)
    }

    /// Replace the classified Gothik trigger map (`SetGothTriggers`).
    pub(crate) fn set_goth_trigger_map(&mut self, map: Vec<(ObjectGuid, GothTriggerSpot)>) {
        if let Some(s) = self.naxxramas_mut() {
            s.goth_trigger_map = map;
        }
    }

    // ------------------------------------------------ instance: deadmines

    /// `instance_deadmines::OnCreatureCreate`.
    pub(super) fn deadmines_on_creature_create(&mut self, guid: ObjectGuid) {
        if self.deadmines().is_none() {
            return;
        }
        let delay = self
            .creatures
            .get(&guid)
            .and_then(|c| c.data.as_ref())
            .map_or(0, |d| d.spawntimesecsmin);
        if delay == 43199 || delay == 43201 {
            self.hidden_objects.insert(guid);
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
        }
    }

    /// `instance_deadmines::OnObjectCreate`.
    pub(super) fn deadmines_on_object_create(&mut self, guid: ObjectGuid) {
        if self.deadmines().is_none() {
            return;
        }
        if self.object_entry(guid) == Some(GO_DMF_CHEST) {
            self.hidden_objects.insert(guid);
        }
    }

    /// `instance_deadmines::OnCreatureDeath`.
    pub(super) fn deadmines_on_creature_death(&mut self, victim: ObjectGuid) {
        if self.deadmines().is_none() {
            return;
        }
        let (entry, pos) = match self.creatures.get(&victim) {
            Some(c) => (c.info.entry, c.unit.world.position()),
            None => return,
        };
        let door = match entry {
            NPC_RHAHKZOR => {
                if let Some(dm) = self.deadmines_mut() {
                    dm.rhahk_dead = true;
                    dm.rhahk_patrol_ms = 60_000;
                    dm.rhahk_death_pos = pos;
                }
                self.find_gameobject(GO_DOOR1, None)
            }
            NPC_SNEED => self.find_gameobject(GO_DOOR2, Some((-291.0, -290.0))),
            NPC_GILDNID => {
                if let Some(dm) = self.deadmines_mut() {
                    dm.gilnid_dead = true;
                    dm.gilnid_patrol_ms = 30_000;
                    dm.gilnid_death_pos = pos;
                }
                self.find_gameobject(GO_DOOR3, Some((-169.0, -168.0)))
            }
            _ => None,
        };
        if let Some(door) = door
            && self.go_state(door) != GO_STATE_ACTIVE
        {
            self.use_door(door);
        }
    }

    /// `instance_deadmines::SetData` reactions. Returns
    /// true when the instance script owns the field.
    pub(super) fn deadmines_set_data(&mut self, field: u32, data: u32) -> bool {
        if self.deadmines().is_none() {
            return false;
        }
        match field {
            TYPE_DEFIAS_ENDDOOR => {
                if data == IN_PROGRESS
                    && let Some(iron) = self.find_gameobject(GO_IRON_CLAD, None)
                {
                    if self.go_state(iron) != GO_STATE_ACTIVE {
                        self.use_door(iron);
                    }
                    if let Some(dm) = self.deadmines_mut() {
                        dm.iron_door_timer_ms = 3000;
                    }
                }
                if let Some(dm) = self.deadmines_mut() {
                    dm.encounter_enddoor = data;
                }
                true
            }
            GUN_POWDER_EVENT => {
                if let Some(dm) = self.deadmines_mut() {
                    dm.gunpowder_done = data;
                }
                true
            }
            _ => false,
        }
    }

    /// `instance_deadmines::GetData`.
    pub(super) fn deadmines_get_data(&self, field: u32) -> Option<u32> {
        let dm = self.deadmines()?;
        match field {
            TYPE_DEFIAS_ENDDOOR => Some(dm.encounter_enddoor),
            GUN_POWDER_EVENT => Some(dm.gunpowder_done),
            _ => None,
        }
    }

    /// `instance_deadmines::GetData64`.
    pub(super) fn deadmines_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        if self.deadmines().is_none() || field != DATA_DEFIAS_DOOR {
            return None;
        }
        self.find_gameobject(GO_IRON_CLAD, None)
    }

    /// `instance_deadmines::Update`.
    pub(super) fn deadmines_update(&mut self, diff_ms: u32) {
        let Some(dm) = self.deadmines_mut() else {
            return;
        };
        let rhahk_fire = dm.rhahk_dead && dm.rhahk_patrol_ms > 0 && {
            if dm.rhahk_patrol_ms <= diff_ms {
                dm.rhahk_patrol_ms = 0;
                true
            } else {
                dm.rhahk_patrol_ms -= diff_ms;
                false
            }
        };
        let gilnid_fire = dm.gilnid_dead && dm.gilnid_patrol_ms > 0 && {
            if dm.gilnid_patrol_ms <= diff_ms {
                dm.gilnid_patrol_ms = 0;
                true
            } else {
                dm.gilnid_patrol_ms -= diff_ms;
                false
            }
        };
        let iron_fire = dm.iron_door_timer_ms > 0 && {
            if dm.iron_door_timer_ms <= diff_ms {
                true
            } else {
                dm.iron_door_timer_ms -= diff_ms;
                false
            }
        };
        let rhahk_pos = dm.rhahk_death_pos;
        let gilnid_pos = dm.gilnid_death_pos;
        if rhahk_fire {
            self.activate_patrol(rhahk_pos, &[634, 1729], 43199);
        }
        if gilnid_fire {
            self.activate_patrol(gilnid_pos, &[4417, 4418], 43201);
        }
        if iron_fire {
            self.iron_door_step();
        }
    }

    fn activate_patrol(&mut self, center: Position, entries: &[u32], delay_marker: u32) {
        let guids: Vec<ObjectGuid> = self
            .creatures
            .values()
            .filter(|c| {
                entries.contains(&c.info.entry)
                    && c.data.as_ref().map_or(0, |d| d.spawntimesecsmin) == delay_marker
                    && crate::visibility::dist2d(center, c.unit.world.position()) <= 400.0
            })
            .map(|c| c.unit.guid())
            .collect();
        for guid in guids {
            self.hidden_objects.remove(&guid);
            let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 17);
        }
    }

    fn iron_door_step(&mut self) {
        let step = self.deadmines().map_or(0, |dm| dm.iron_door_step);
        let Some(smite) = self.find_creature_by_entry(NPC_MR_SMITE) else {
            if let Some(dm) = self.deadmines_mut() {
                dm.iron_door_timer_ms = 0;
            }
            return;
        };
        if step == 0 {
            self.do_script_text(INST_SAY_ALARM1, smite, None, -1);
            let pirates: Vec<ObjectGuid> = self
                .creatures
                .values()
                .filter(|c| {
                    c.info.entry == 657
                        && c.data.as_ref().map_or(0, |d| d.spawntimesecsmin) == 43202
                })
                .map(|c| c.unit.guid())
                .collect();
            let dest = Position::new(-99.661_1, -671.071_66, 7.422_41, 0.0);
            for pirate in pirates {
                self.creature_move_point(pirate, 0, dest, 0, 0.0, -10.0);
            }
            if let Some(dm) = self.deadmines_mut() {
                dm.iron_door_step = 1;
                dm.iron_door_timer_ms = 15_000;
            }
        } else {
            self.do_script_text(INST_SAY_ALARM2, smite, None, -1);
            if let Some(dm) = self.deadmines_mut() {
                dm.iron_door_step = 0;
                dm.iron_door_timer_ms = 0;
            }
        }
    }

    // ------------------------------------------------ instance: shadowfang keep

    fn sfk_encounter(&self, index: usize) -> u32 {
        self.shadowfang_keep().map_or(0, |s| s.encounter[index])
    }

    /// `instance_shadowfang_keep::OnCreatureCreate`.
    pub(super) fn sfk_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            SFK_NPC_ASH => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.ash = guid;
                }
            }
            SFK_NPC_ADA => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.ada = guid;
                }
            }
            SFK_NPC_FENRUS => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.fenrus = guid;
                }
            }
            SFK_NPC_ARUGAL => {
                if self.sfk_encounter(4) == DONE {
                    self.hidden_objects.insert(guid);
                }
            }
            SFK_NPC_VINCENT => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.vincent = guid;
                }
                if self.sfk_encounter(4) == DONE {
                    // SetStandState(UNIT_STAND_STATE_DEAD)
                    self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, 7);
                }
            }
            SFK_NPC_BARON_SILVERLAINE => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.baron_silverlaine = guid;
                }
            }
            SFK_NPC_NANDOS => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.nandos = guid;
                }
            }
            SFK_NPC_CMD_SPRINGVALE => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.cmd_springvale = guid;
                }
            }
            SFK_NPC_WOLF_GUARD => {
                self.hidden_objects.insert(guid);
                let _ =
                    self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
            }
            _ => {}
        }
    }

    /// `instance_shadowfang_keep::OnCreatureDeath`.
    pub(super) fn sfk_on_creature_death(&mut self, victim: ObjectGuid) {
        let Some(entry) = self.object_entry(victim) else {
            return;
        };
        match entry {
            SFK_NPC_BARON_SILVERLAINE => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.show_silverlaine_patrol = true;
                }
            }
            SFK_NPC_CMD_SPRINGVALE => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.show_springvale_patrol = true;
                }
            }
            _ => {}
        }
    }

    /// `instance_shadowfang_keep::
    /// OnCreatureEnterCombat` (Fenrus howl).
    pub(super) fn sfk_on_creature_enter_combat(&mut self, creature: ObjectGuid) {
        if self.object_entry(creature) == Some(SFK_NPC_FENRUS) {
            self.play_direct_sound(creature, SFK_SOUND_FENRUS_AGGRO, None);
        }
    }

    /// `instance_shadowfang_keep::OnObjectCreate`.
    pub(super) fn sfk_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        let (slot, encounter_idx) = match entry {
            SFK_GO_COURTYARD_DOOR => (0, 0),
            SFK_GO_SORCERER_DOOR => (1, 2),
            SFK_GO_ARUGAL_DOOR => (2, 3),
            _ => return,
        };
        if let Some(s) = self.shadowfang_keep_mut() {
            match slot {
                0 => s.door_courtyard = guid,
                1 => s.door_sorcerer = guid,
                _ => s.door_arugal = guid,
            }
        }
        if self.sfk_encounter(encounter_idx) == DONE {
            let _ =
                self.object_set_field(guid, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        }
    }

    /// One patrol-reveal branch of
    /// `instance_shadowfang_keep::Update` (the
    /// Repeats the block for Baron/Cmd; the
    /// timer stalls while the boss object is
    /// gone, quirk preserved).
    fn sfk_patrol_update(&mut self, diff_ms: u32, baron: bool) {
        let (show, boss, timer) = match self.shadowfang_keep() {
            Some(s) if baron => (
                s.show_silverlaine_patrol,
                s.baron_silverlaine,
                s.patrol_on_baron_death_ms,
            ),
            Some(s) => (
                s.show_springvale_patrol,
                s.cmd_springvale,
                s.patrol_on_cmd_death_ms,
            ),
            None => return,
        };
        if !show {
            return;
        }
        let Some(boss_pos) = self.object_position(boss) else {
            return;
        };
        if timer > diff_ms {
            if let Some(s) = self.shadowfang_keep_mut() {
                if baron {
                    s.patrol_on_baron_death_ms -= diff_ms;
                } else {
                    s.patrol_on_cmd_death_ms -= diff_ms;
                }
            }
            return;
        }
        let marker: u32 = if baron { 7201 } else { 7202 };
        let guards: Vec<ObjectGuid> = self
            .creatures
            .values()
            .filter(|c| {
                c.info.entry == SFK_NPC_WOLF_GUARD
                    && c.data.as_ref().map_or(0, |d| d.spawntimesecsmin) == marker
                    && crate::visibility::dist3d(c.unit.world.position(), boss_pos) <= 400.0
            })
            .map(|c| c.unit.guid())
            .collect();
        for guard in guards {
            self.hidden_objects.remove(&guard);
            let _ =
                self.object_set_field(guard, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 17);
            if let Some(s) = self.shadowfang_keep_mut() {
                if baron {
                    s.show_silverlaine_patrol = false;
                } else {
                    s.show_springvale_patrol = false;
                }
            }
        }
    }

    /// `instance_shadowfang_keep::Update`.
    pub(super) fn sfk_update(&mut self, diff_ms: u32) {
        self.sfk_patrol_update(diff_ms, true);
        self.sfk_patrol_update(diff_ms, false);
    }

    /// `instance_shadowfang_keep::SetData`.
    pub(super) fn sfk_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            SFK_TYPE_FREE_NPC => {
                if data == DONE {
                    let door = self
                        .shadowfang_keep()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_courtyard);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                    }
                }
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.encounter[0] = data;
                }
            }
            SFK_TYPE_RETHILGORE => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.encounter[1] = data;
                }
            }
            SFK_TYPE_FENRUS => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.encounter[2] = data;
                }
            }
            SFK_TYPE_NANDOS => {
                if data == DONE {
                    let door = self
                        .shadowfang_keep()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_arugal);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                    }
                }
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.encounter[3] = data;
                }
            }
            SFK_TYPE_INTRO => {
                if let Some(s) = self.shadowfang_keep_mut() {
                    s.encounter[4] = data;
                }
            }
            SFK_TYPE_VOIDWALKER => {
                if data == DONE {
                    let count = if let Some(s) = self.shadowfang_keep_mut() {
                        s.encounter[5] += 1;
                        s.encounter[5]
                    } else {
                        0
                    };
                    if count > 3 {
                        let door = self
                            .shadowfang_keep()
                            .map_or(ObjectGuid::EMPTY, |s| s.door_sorcerer);
                        if door != ObjectGuid::EMPTY {
                            self.use_door(door);
                        }
                    }
                }
            }
            _ => return false,
        }
        if data == DONE
            && let Some(s) = self.shadowfang_keep_mut()
        {
            let e = s.encounter;
            s.save_string = format!("{} {} {} {} {} {}", e[0], e[1], e[2], e[3], e[4], e[5]);
        }
        true
    }

    /// `instance_shadowfang_keep::GetData`.
    pub(super) fn sfk_get_data(&self, field: u32) -> Option<u32> {
        let s = self.shadowfang_keep()?;
        match field {
            SFK_TYPE_FREE_NPC => Some(s.encounter[0]),
            SFK_TYPE_RETHILGORE => Some(s.encounter[1]),
            SFK_TYPE_FENRUS => Some(s.encounter[2]),
            SFK_TYPE_NANDOS => Some(s.encounter[3]),
            SFK_TYPE_INTRO => Some(s.encounter[4]),
            _ => None,
        }
    }

    /// `instance_shadowfang_keep::Save`.
    pub(super) fn sfk_save(&self) -> Option<String> {
        self.shadowfang_keep().map(|s| s.save_string.clone())
    }

    /// `instance_shadowfang_keep::Load`.
    pub(super) fn sfk_load(&mut self, data: &str) {
        let mut loaded = [0u32; 6];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0; // NOT_STARTED
            }
        }
        if let Some(s) = self.shadowfang_keep_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16: `Load` must
            // leave boot-loadable state behind).
            let e = s.encounter;
            s.save_string = format!("{} {} {} {} {} {}", e[0], e[1], e[2], e[3], e[4], e[5]);
        }
    }

    // ------------------------------------------------ instance: wailing caverns

    /// `instance_wailing_caverns::OnCreatureCreate`.
    pub(super) fn wc_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            WC_NPC_DISCIPLE => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.disciple = guid;
                }
            }
            WC_NPC_NARALEX => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.naralex = guid;
                }
            }
            WC_NPC_SERPENTIS => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.serpentis = guid;
                }
            }
            WC_NPC_ANACONDRA => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.anacondra = guid;
                }
            }
            _ => {}
        }
        // `GetCreatureType != CREATURE_TYPE_CRITTER &&
        // GetFactionTemplateId != 35 && entry != Kresh(3653)`.
        let faction = self.object_get_field(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE);
        let is_critter = self
            .creatures
            .get(&guid)
            .is_some_and(|c| c.info.creature_type == WC_CREATURE_TYPE_CRITTER);
        if !is_critter && faction != 35 && entry != WC_NPC_KRESH {
            if let Some(s) = self.wailing_caverns_mut() {
                s.nightmare_monsters.push(guid);
            }
        }
    }

    /// `instance_wailing_caverns::OnObjectCreate`.
    pub(super) fn wc_on_object_create(&mut self, guid: ObjectGuid) {
        if self.wailing_caverns().is_none() {
            return;
        }
        if self.object_entry(guid) == Some(WC_GO_DMF_CHEST) {
            self.hidden_objects.insert(guid);
        }
    }

    /// `instance_wailing_caverns::SetData`.
    pub(super) fn wc_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            WC_TYPE_ANACONDRA => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.encounter[WC_TYPE_ANACONDRA as usize] = data;
                }
                self.wc_serpentis_first_yell(data);
                if data == WC_SPECIAL {
                    self.wc_anacondra_special();
                }
            }
            WC_TYPE_COBRAHN => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.encounter[WC_TYPE_COBRAHN as usize] = data;
                }
                self.wc_serpentis_first_yell(data);
            }
            WC_TYPE_PYTHAS => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.encounter[WC_TYPE_PYTHAS as usize] = data;
                }
                self.wc_serpentis_first_yell(data);
            }
            WC_TYPE_MUTANUS => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.encounter[field as usize] = data;
                }
                if data == DONE {
                    // Despawn every hostile creature. The
                    // also despawns dead-but-unlooted corpses
                    // (`loot.empty`); Rust Map holds no loot
                    // state, so corpses remain (recorded).
                    let guids: Vec<ObjectGuid> = self
                        .wailing_caverns()
                        .map_or(Vec::new(), |s| s.nightmare_monsters.clone());
                    for guid in guids {
                        if self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive()) {
                            self.despawn_creature_now(guid, 0);
                        }
                        if let Some(s) = self.wailing_caverns_mut() {
                            s.nightmare_monsters.retain(|g| *g != guid);
                        }
                    }
                }
            }
            WC_TYPE_SERPENTIS | WC_TYPE_DISCIPLE => {
                if let Some(s) = self.wailing_caverns_mut() {
                    s.encounter[field as usize] = data;
                }
            }
            _ => return false,
        }
        // All four fanglords DONE and disciple not started:
        // disciple becomes SPECIAL (gossip + yell).
        let all_done = self.wailing_caverns().is_some_and(|s| {
            s.encounter[0] == DONE
                && s.encounter[1] == DONE
                && s.encounter[2] == DONE
                && s.encounter[3] == DONE
                && s.encounter[4] == WC_NOT_STARTED
        });
        if all_done {
            self.wc_set_data(WC_TYPE_DISCIPLE, WC_SPECIAL);
            let disciple = self
                .wailing_caverns()
                .map_or(ObjectGuid::EMPTY, |s| s.disciple);
            // `SetDefaultGossipMenuId(202)`: gossip menu state lands with
            // the gossip framework.
            self.do_script_text(WC_YELL_AFTER_GOSSIP, disciple, None, -1);
        }
        if data == DONE
            && let Some(s) = self.wailing_caverns_mut()
        {
            let e = s.encounter;
            s.save_string = format!("{} {} {} {} {} {}", e[0], e[1], e[2], e[3], e[4], e[5]);
        }
        true
    }

    /// Serpentis' one-time yell on the first fanglord
    /// death (`!Assaulted` arm shared by
    /// ANACONDRA/COBRAHN/PYTHAS).
    fn wc_serpentis_first_yell(&mut self, data: u32) {
        if data != DONE || self.wailing_caverns().is_some_and(|s| s.assaulted) {
            return;
        }
        let serpentis = self
            .wailing_caverns()
            .map_or(ObjectGuid::EMPTY, |s| s.serpentis);
        if self
            .creatures
            .get(&serpentis)
            .is_some_and(|c| c.unit.is_alive())
        {
            self.do_script_text(WC_SERPENTIS_YELL, serpentis, None, -1);
        }
        if let Some(s) = self.wailing_caverns_mut() {
            s.assaulted = true;
        }
    }

    /// `TYPE_ANACONDRA` SPECIAL: the closest living
    /// druid (3840) within `INTERACTION_DISTANCE` of
    /// Anacondra `DisappearAndDie`s.
    fn wc_anacondra_special(&mut self) {
        let ana_pos = self
            .wailing_caverns()
            .and_then(|s| self.object_position(s.anacondra));
        let Some(ana_pos) = ana_pos else {
            return;
        };
        let druid: Option<ObjectGuid> = self
            .creatures
            .values()
            .filter(|c| c.info.entry == WC_NPC_DRUID)
            .map(|c| {
                (
                    c.unit.guid(),
                    crate::visibility::dist3d(c.unit.world.position(), ana_pos),
                )
            })
            .filter(|(_, d)| *d <= WC_INTERACTION_DISTANCE)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g);
        if let Some(druid) = druid
            && self
                .creatures
                .get(&druid)
                .is_some_and(|c| c.unit.is_alive())
        {
            self.despawn_creature_now(druid, 0);
        }
    }

    /// `instance_wailing_caverns::GetData`.
    pub(super) fn wc_get_data(&self, field: u32) -> Option<u32> {
        let s = self.wailing_caverns()?;
        match field {
            WC_TYPE_ANACONDRA | WC_TYPE_COBRAHN | WC_TYPE_PYTHAS | WC_TYPE_SERPENTIS
            | WC_TYPE_DISCIPLE | WC_TYPE_MUTANUS => Some(s.encounter[field as usize]),
            _ => None,
        }
    }

    /// `instance_wailing_caverns::GetData64`.
    pub(super) fn wc_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.wailing_caverns()?;
        match field {
            WC_DATA_NARALEX => (!s.naralex.is_empty()).then_some(s.naralex),
            _ => None,
        }
    }

    /// `instance_wailing_caverns::Save`.
    pub(super) fn wc_save(&self) -> Option<String> {
        self.wailing_caverns().map(|s| s.save_string.clone())
    }

    /// `instance_wailing_caverns::Load`.
    pub(super) fn wc_load(&mut self, data: &str) {
        let mut loaded = [0u32; 6];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = WC_NOT_STARTED;
            }
        }
        if let Some(s) = self.wailing_caverns_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!("{} {} {} {} {} {}", e[0], e[1], e[2], e[3], e[4], e[5]);
        }
    }

    // ------------------------------------------------ instance: razorfen kraul

    /// `instance_razorfen_kraul::OnObjectCreate`.
    pub(super) fn rfk_on_object_create(&mut self, guid: ObjectGuid) {
        if self.object_entry(guid) != Some(RFK_GO_AGATHELOS_WARD) {
            return;
        }
        if let Some(s) = self.razorfen_kraul_mut() {
            s.agathelos_ward = guid;
        }
        if self.razorfen_kraul().map_or(0, |s| s.encounter[0]) == DONE {
            let _ =
                self.object_set_field(guid, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        }
    }

    /// `instance_razorfen_kraul::OnCreatureCreate`.
    pub(super) fn rfk_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            RFK_NPC_WARD_KEEPER => {
                if let Some(s) = self.razorfen_kraul_mut() {
                    s.ward_keepers_remaining += 1;
                }
            }
            RFK_NPC_AGATHELOS => {
                if let Some(s) = self.razorfen_kraul_mut() {
                    s.agathelos = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_razorfen_kraul::SetData`.
    pub(super) fn rfk_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            RFK_TYPE_AGATHELOS => {
                let open = if let Some(s) = self.razorfen_kraul_mut() {
                    s.ward_keepers_remaining = s.ward_keepers_remaining.wrapping_sub(1);
                    s.ward_keepers_remaining == 0
                } else {
                    return false;
                };
                if open {
                    if let Some(s) = self.razorfen_kraul_mut() {
                        s.encounter[0] = data;
                    }
                    let ward = self
                        .razorfen_kraul()
                        .map_or(ObjectGuid::EMPTY, |s| s.agathelos_ward);
                    if ward != ObjectGuid::EMPTY {
                        self.use_door(ward);
                    }
                    // SetWalk(false) + MoveWaypoint
                    // (SetDefaultMovementType has no Rust
                    // motion-default equivalent).
                    let agathelos = self
                        .razorfen_kraul()
                        .map_or(ObjectGuid::EMPTY, |s| s.agathelos);
                    if agathelos != ObjectGuid::EMPTY && self.creatures.contains_key(&agathelos) {
                        self.set_walk(agathelos, false);
                        self.creature_move_waypoint(agathelos, 0, true);
                    }
                }
            }
            _ => return false,
        }
        // Refreshes `m_strInstData` on DONE, but never
        // overrides `Save` (base returns ""), so nothing
        // observable persists.
        true
    }

    /// `instance_razorfen_kraul::GetData`.
    pub(super) fn rfk_get_data(&self, field: u32) -> Option<u32> {
        let s = self.razorfen_kraul()?;
        match field {
            RFK_TYPE_AGATHELOS => Some(s.encounter[0]),
            _ => None,
        }
    }

    /// `instance_razorfen_kraul::Load`.
    pub(super) fn rfk_load(&mut self, data: &str) {
        let mut loaded = [0u32; 1];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0; // NOT_STARTED
            }
        }
        if let Some(s) = self.razorfen_kraul_mut() {
            s.encounter = loaded;
        }
    }

    // ------------------------------------------------ instance: razorfen downs

    /// `instance_razorfen_downs::OnObjectCreate`.
    pub(super) fn rfd_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            RFD_GO_GONG => {
                if let Some(s) = self.razorfen_downs_mut() {
                    s.gong = guid;
                }
                if self.razorfen_downs().map_or(0, |s| s.encounter[0]) == DONE {
                    // `SetFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`.
                    let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_FLAGS),
                        flags | RFD_GO_FLAG_NO_INTERACT,
                    );
                }
            }
            RFD_GO_IDOL_CUP_FIRE => {
                if let Some(s) = self.razorfen_downs_mut() {
                    if s.cup_fire_1.is_empty() {
                        s.cup_fire_1 = guid;
                    } else {
                        s.cup_fire_2 = guid;
                    }
                }
            }
            _ => {}
        }
    }

    /// `instance_razorfen_downs::SetData` . Returns true
    /// when the instance script owns the field (exemplar convention;
    /// the C++ itself returns void).
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub(super) fn rfd_set_data(&mut self, field: u32, data: u32) -> bool {
        if field == RFD_DATA_GONG_WAVES {
            // C++ assigns the u32 straight into a `uint8`.
            if let Some(s) = self.razorfen_downs_mut() {
                s.gong_waves = data as u8;
            }
            let waves = self.razorfen_downs().map_or(0, |s| s.gong_waves);
            match waves {
                9 | 14 => {
                    // `RemoveFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`
                    // (; guarded by the null check there).
                    let gong = self.razorfen_downs().map_or(ObjectGuid::EMPTY, |s| s.gong);
                    if gong != ObjectGuid::EMPTY {
                        let flags = self.object_get_field(gong, offsets::GAMEOBJECT_FLAGS);
                        let _ = self.object_set_field(
                            gong,
                            u32::from(offsets::GAMEOBJECT_FLAGS),
                            flags & !RFD_GO_FLAG_NO_INTERACT,
                        );
                    }
                }
                1 | 10 | 15 => self.rfd_gong_wave_spawn(waves),
                _ => {}
            }
            return true;
        }

        if field == RFD_BOSS_TUTEN_KASH {
            if let Some(s) = self.razorfen_downs_mut() {
                s.encounter[0] = data;
            }
            // `if (uiData == DONE) SaveToDB`
            // (`instance_razorfen_downs.cpp:177`, S19e).
            if data == DONE
                && let Some(s) = self.razorfen_downs_mut()
            {
                s.save_string = format!("{}", s.encounter[0]);
            }
            return true;
        }

        if field == RFD_EXTINGUISH_FIRES {
            // `SetLootState(GO_JUST_DEACTIVATED)` on both cup fires
            // (`instance_razorfen_downs.cpp:182-185`, S19e).
            let (cup1, cup2) = self
                .razorfen_downs()
                .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                    (s.cup_fire_1, s.cup_fire_2)
                });
            if cup1 != ObjectGuid::EMPTY {
                self.go_set_just_deactivated(cup1);
            }
            if cup2 != ObjectGuid::EMPTY {
                self.go_set_just_deactivated(cup2);
            }
            return true;
        }

        false
    }

    /// Gong wave spawn (`DATA_GONG_WAVES` 1/10/15 arm):
    /// lock the gong, summon the wave at the two
    /// spawn points with irand jitter, send them to
    /// the muster point.
    #[allow(clippy::cast_precision_loss)]
    fn rfd_gong_wave_spawn(&mut self, waves: u8) {
        // Wave spawn . The C++ `if (!pGo)
        // return;` exits all of `SetData`.
        let gong = self.razorfen_downs().map_or(ObjectGuid::EMPTY, |s| s.gong);
        if self.gameobject(gong).is_none() {
            return;
        }
        let flags = self.object_get_field(gong, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            gong,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | RFD_GO_FLAG_NO_INTERACT,
        );
        let (entry, extra) = match waves {
            1 => (RFD_CREATURE_TOMB_FIEND, 7),
            10 => (RFD_CREATURE_TOMB_REAVER, 3),
            _ => (RFD_CREATURE_TUTEN_KASH, 0),
        };
        let spawn = Position::new(2502.635, 844.140, 46.896, 0.633);
        if let Some(leader) =
            self.summon_creature(entry, spawn, gong, RFD_TEMPSUMMON_DEAD_DESPAWN, 25_000)
        {
            self.set_walk(leader, false);
            if waves == 1 || waves == 10 {
                for i in 0..extra {
                    let (x, y, z) = if i % 2 == 1 {
                        (2502.635, 844.140, 46.896)
                    } else {
                        (2546.33, 887.455, 47.69)
                    };
                    // `float(irand(-5, 5))` jitter.
                    let at = Position::new(
                        x + self.spell_rng().irand(-5, 5) as f32,
                        y + self.spell_rng().irand(-5, 5) as f32,
                        z,
                        0.633,
                    );
                    if let Some(summon) =
                        self.summon_creature(entry, at, gong, RFD_TEMPSUMMON_DEAD_DESPAWN, 25_000)
                    {
                        self.set_walk(summon, false);
                        // `MovePoint(0, 2533.479, 870.020,
                        // 47.678, MOVE_PATHFINDING)` with
                        // jitter; `-10.0` keeps facing
                        // (`motion.rs`: only `> -7.0`
                        // applies a facing).
                        let dest = Position::new(
                            2533.479 + self.spell_rng().irand(-5, 5) as f32,
                            870.020 + self.spell_rng().irand(-5, 5) as f32,
                            47.678,
                            0.0,
                        );
                        self.creature_move_point(summon, 0, dest, RFD_MOVE_PATHFINDING, 0.0, -10.0);
                    }
                }
            }
            // Leader `MovePoint` , same muster point.
            let dest = Position::new(
                2533.479 + self.spell_rng().irand(-5, 5) as f32,
                870.020 + self.spell_rng().irand(-5, 5) as f32,
                47.678,
                0.0,
            );
            self.creature_move_point(leader, 0, dest, RFD_MOVE_PATHFINDING, 0.0, -10.0);
        }
    }

    /// `instance_razorfen_downs::GetData`.
    pub(super) fn rfd_get_data(&self, field: u32) -> Option<u32> {
        let s = self.razorfen_downs()?;
        match field {
            RFD_DATA_GONG_WAVES => Some(u32::from(s.gong_waves)),
            _ => None,
        }
    }

    /// `instance_razorfen_downs::GetData64`.
    pub(super) fn rfd_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        if field != RFD_DATA_GONG {
            return None;
        }
        let guid = self.razorfen_downs().map_or(ObjectGuid::EMPTY, |s| s.gong);
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_razorfen_downs::Load` . The C++ null
    /// `chrIn` check has no Rust equivalent (`&str` is never null).
    /// `instance_razorfen_downs::Save` : cached string (S19e).
    pub(super) fn rfd_save(&self) -> Option<String> {
        self.razorfen_downs().map(|s| s.save_string.clone())
    }

    pub(super) fn rfd_load(&mut self, data: &str) {
        let mut loaded = [0u32; 1];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0; // NOT_STARTED
            }
        }
        if let Some(s) = self.razorfen_downs_mut() {
            s.encounter = loaded;
        }
    }

    // ------------------------------------------------ instance: onyxias lair

    /// `instance_onyxia_lair::OnObjectCreate`.
    /// `GameObject::CastSpell(x, y, z, spell, true)`
    /// has no `Map` equivalent (`cast_spell` is the
    /// `Unit::CastSpell` subset), so the whelp-spawner
    /// summon cast is unmodeled (recorded in
    ///).
    pub(super) fn ony_on_object_create(&mut self, guid: ObjectGuid) {
        let _ = ONY_SPELL_SUMMON_WHELP;
        let _ = self.object_entry(guid) == Some(ONY_GO_WHELP_SPAWNER);
    }

    /// `instance_onyxia_lair::SetData`.
    pub(super) fn ony_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            ONY_DATA_ONYXIA_EVENT => {
                if let Some(s) = self.onyxia_lair_mut() {
                    s.encounter[0] = data;
                }
            }
            _ => return false,
        }
        // Refreshes `m_strInstData` on DONE, but never
        // overrides `Save` (base returns ""), so nothing
        // observable persists.
        true
    }

    /// `instance_onyxia_lair::GetData`.
    pub(super) fn ony_get_data(&self, field: u32) -> Option<u32> {
        let s = self.onyxia_lair()?;
        match field {
            ONY_DATA_ONYXIA_EVENT => Some(s.encounter[0]),
            _ => None,
        }
    }

    // ------------------------------------------------ instance: maraudon

    /// `instance_maraudon::OnCreatureCreate`.
    pub(super) fn mar_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            MAR_NPC_CELEBRAS_REDEEMED => {
                if let Some(s) = self.maraudon_mut() {
                    s.celebras_redeemed = guid;
                }
                // `SetVisibility(VISIBILITY_OFF)`.
                if self
                    .maraudon()
                    .map_or(0, |s| s.encounter[MAR_TYPE_CELEBRAS as usize])
                    != DONE
                {
                    self.set_visibility(guid, UnitVisibility::Off);
                }
            }
            MAR_NPC_SPEWED_LARVA => {
                if let Some(s) = self.maraudon_mut() {
                    s.spewed_larva = guid;
                }
                // `DisappearAndDie` (no direct helper; cf. `wc_anacondra_special`).
                if self
                    .maraudon()
                    .map_or(0, |s| s.encounter[MAR_TYPE_LARVA_SPEWER as usize])
                    == DONE
                {
                    self.despawn_creature_now(guid, 0);
                }
            }
            _ => {}
        }
    }

    /// `instance_maraudon::OnGameObjectCreate`.
    pub(super) fn mar_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            MAR_GO_HEALED_CELEBRIAN_VINE => {
                // The healed vine is summoned by the corrupted one.
                if let Some(s) = self.maraudon_mut() {
                    s.vine = guid;
                }
            }
            MAR_GO_LARVA_SPEWER => {
                if let Some(s) = self.maraudon_mut() {
                    s.larva_spewer = guid;
                }
                // Alternative state = destroyed.
                if self
                    .maraudon()
                    .map_or(0, |s| s.encounter[MAR_TYPE_LARVA_SPEWER as usize])
                    == DONE
                {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        MAR_GO_STATE_ACTIVE_ALTERNATIVE,
                    );
                }
            }
            _ => {}
        }
    }

    // `OnCreatureRespawn` needs no separate
    // body: respawns re-enter through
    // `instance_on_creature_create`, whose larva arm is
    // identical.

    /// `instance_maraudon::SetData` . Returns true when the
    /// instance script owns the field (exemplar convention; C++ returns void).
    pub(super) fn mar_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            MAR_TYPE_LARVA_SPEWER => {
                if data == IN_PROGRESS {
                    // First kill our larva.
                    if let Some(larva) = self
                        .maraudon()
                        .map(|s| s.spewed_larva)
                        .filter(|g| self.creatures.contains_key(g))
                    {
                        // The 4s-delayed `Respawn` in `mar_update`
                        // rides `respawns_due` (`update_respawns` is the
                        // `Creature::Respawn` re-materialization subset).
                        self.despawn_creature_now(larva, 4);
                    }
                    self.mar_spew_larva();
                } else if let Some(s) = self.maraudon_mut() {
                    s.encounter[MAR_TYPE_LARVA_SPEWER as usize] = data;
                }
            }
            MAR_TYPE_CELEBRAS => {
                if data == DONE {
                    // `SetVisibility(VISIBILITY_ON)`.
                    let celebras = self
                        .maraudon()
                        .map_or(ObjectGuid::EMPTY, |s| s.celebras_redeemed);
                    if celebras != ObjectGuid::EMPTY {
                        self.set_visibility(celebras, UnitVisibility::On);
                    }
                }
                if let Some(s) = self.maraudon_mut() {
                    s.encounter[MAR_TYPE_CELEBRAS as usize] = data;
                }
            }
            _ => return false,
        }
        if data == DONE
            && let Some(s) = self.maraudon_mut()
        {
            let e = s.encounter;
            s.save_string = format!("{} {} ", e[0], e[1]);
        }
        true
    }

    /// `instance_maraudon::GetData`.
    pub(super) fn mar_get_data(&self, field: u32) -> Option<u32> {
        let s = self.maraudon()?;
        match field {
            MAR_TYPE_LARVA_SPEWER => Some(s.encounter[MAR_TYPE_LARVA_SPEWER as usize]),
            MAR_TYPE_CELEBRAS => Some(s.encounter[MAR_TYPE_CELEBRAS as usize]),
            _ => None,
        }
    }

    /// `instance_maraudon::GetData64`.
    pub(super) fn mar_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        if field != MAR_NPC_CELEBRAS_REDEEMED {
            return None;
        }
        let guid = self
            .maraudon()
            .map_or(ObjectGuid::EMPTY, |s| s.celebras_redeemed);
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_maraudon::SpewLarva`.
    /// Recorded deviation (S19e, `instance_maraudon.cpp:167-168`):
    /// `SendGameObjectCustomAnim` has no send seam on `Map` (the packet
    /// itself exists, but no helper emits it); the spew timer/flag (the
    /// reachable part) is kept.
    fn mar_spew_larva(&mut self) {
        let spewer = self
            .maraudon()
            .map_or(ObjectGuid::EMPTY, |s| s.larva_spewer);
        if self.gameobject(spewer).is_none() || self.go_state(spewer) != GO_STATE_READY {
            return;
        }
        if let Some(s) = self.maraudon_mut() {
            s.respawn_spewed_larva = true;
            s.spewed_larva_timer_ms = 4000;
        }
    }

    /// `instance_maraudon::Update`.
    pub(super) fn mar_update(&mut self, diff_ms: u32) {
        // Remove a corrupted vine when a healed one was summoned over it.
        let vine = self.maraudon().map_or(ObjectGuid::EMPTY, |s| s.vine);
        if !vine.is_empty() {
            // `GetClosestGameObjectWithEntry` has no helper; open-coded.
            if let Some(vine_pos) = self.object_position(vine) {
                let corrupted: Option<ObjectGuid> = self
                    .gameobjects
                    .iter()
                    .filter(|(_, go)| {
                        go.world
                            .object
                            .values()
                            .get_u32(offsets::OBJECT_FIELD_ENTRY)
                            == MAR_GO_VYLESTEM_VINE
                    })
                    .map(|(g, go)| (*g, crate::visibility::dist3d(go.world.position(), vine_pos)))
                    .filter(|(_, d)| *d <= MAR_INTERACTION_DISTANCE)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(g, _)| g);
                // `AddObjectToRemoveList` (immediate here, not end-of-tick).
                if let Some(corrupted) = corrupted {
                    self.despawn_gameobject_now(corrupted);
                }
            }
            if let Some(s) = self.maraudon_mut() {
                s.vine = ObjectGuid::EMPTY;
            }
        }

        // Respawn a larva 4 seconds after the spewer animation start.
        // The respawn itself rides `respawns_due` (see `mar_set_data`);
        // here only the C++ timer/flag is retired.
        let elapse = self
            .maraudon()
            .is_some_and(|s| s.respawn_spewed_larva && s.spewed_larva_timer_ms <= diff_ms);
        if elapse {
            if let Some(s) = self.maraudon_mut() {
                s.respawn_spewed_larva = false;
            }
        } else if let Some(s) = self.maraudon_mut()
            && s.respawn_spewed_larva
        {
            s.spewed_larva_timer_ms -= diff_ms;
        }
    }

    /// `instance_maraudon::Save`.
    pub(super) fn mar_save(&self) -> Option<String> {
        self.maraudon().map(|s| s.save_string.clone())
    }

    /// `instance_maraudon::Load` . The C++ null `chrIn`
    /// check has no Rust equivalent (`&str` is never null).
    pub(super) fn mar_load(&mut self, data: &str) {
        let mut loaded = [0u32; 2];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0; // NOT_STARTED
            }
        }
        if let Some(s) = self.maraudon_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!("{} {} ", e[0], e[1]);
        }
    }

    // ------------------------------------------------ instance: scholomance

    /// `instance_scholomance::OnCreatureCreate` (C++ lines 61-72).
    pub(super) fn sch_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            SCH_NPC_VECTUS => {
                if let Some(s) = self.scholomance_mut() {
                    s.vectus = guid;
                }
            }
            SCH_NPC_MARDUKE => {
                if let Some(s) = self.scholomance_mut() {
                    s.marduke = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_scholomance::OnGameObjectCreate` (C++ lines 73-109).
    pub(super) fn sch_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            SCH_GO_GATE_KIRTONOS => {
                if let Some(s) = self.scholomance_mut() {
                    s.gate_kirtonos = guid;
                }
            }
            SCH_GO_GATE_GANDLING => {
                if let Some(s) = self.scholomance_mut() {
                    s.gate_gandling = guid;
                }
            }
            SCH_GO_GATE_MALICIA => {
                if let Some(s) = self.scholomance_mut() {
                    s.gate_malicia = guid;
                }
            }
            SCH_GO_GATE_THEOLEN => {
                if let Some(s) = self.scholomance_mut() {
                    s.gate_theolen = guid;
                }
            }
            SCH_GO_GATE_POLKELT => {
                if let Some(s) = self.scholomance_mut() {
                    s.gate_polkelt = guid;
                }
            }
            SCH_GO_GATE_RAVENIAN => {
                if let Some(s) = self.scholomance_mut() {
                    s.gate_ravenian = guid;
                }
            }
            SCH_GO_GATE_BAROV => {
                if let Some(s) = self.scholomance_mut() {
                    s.gate_barov = guid;
                }
            }
            SCH_GO_GATE_ILLUCIA => {
                if let Some(s) = self.scholomance_mut() {
                    s.gate_illucia = guid;
                }
            }
            SCH_GO_BRAZIER_KIRTONOS => {
                if let Some(s) = self.scholomance_mut() {
                    s.brazier_kirtonos = guid;
                }
            }
            SCH_GO_VIEWING_ROOM_DOOR
                if self.sch_get_data(SCH_TYPE_VIEWING_ROOM_DOOR) == Some(DONE) =>
            {
                self.use_door(guid);
            }
            _ => {}
        }
    }

    /// `instance_scholomance::OnCreatureDeath` (C++ lines 134-144):
    /// Kirtonos' death opens his gate.
    pub(super) fn sch_on_creature_death(&mut self, victim: ObjectGuid) {
        if self.object_entry(victim) != Some(SCH_NPC_KIRTONOS) {
            return;
        }
        let gate = self
            .scholomance()
            .map_or(ObjectGuid::EMPTY, |s| s.gate_kirtonos);
        if gate != ObjectGuid::EMPTY && self.go_state(gate) != GO_STATE_ACTIVE {
            self.use_door(gate);
        }
    }

    /// `instance_scholomance::SetData` (C++ lines 146-216). Returns
    /// true when the instance script owns the field.
    pub(super) fn sch_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            SCH_TYPE_GANDLING => {
                if let Some(s) = self.scholomance_mut() {
                    s.encounter[SCH_TYPE_GANDLING as usize] = data;
                }
                if data == SCH_FAIL || data == DONE {
                    let gates = self.scholomance().map_or([ObjectGuid::EMPTY; 6], |s| {
                        [
                            s.gate_malicia,
                            s.gate_theolen,
                            s.gate_polkelt,
                            s.gate_ravenian,
                            s.gate_barov,
                            s.gate_illucia,
                        ]
                    });
                    for gate in gates {
                        if gate != ObjectGuid::EMPTY && self.go_state(gate) != GO_STATE_ACTIVE {
                            self.use_door(gate);
                        }
                    }
                }
            }
            SCH_TYPE_KIRTONOS => {
                if let Some(s) = self.scholomance_mut() {
                    s.encounter[SCH_TYPE_KIRTONOS as usize] = data;
                }
                let gate = self
                    .scholomance()
                    .map_or(ObjectGuid::EMPTY, |s| s.gate_kirtonos);
                if data == IN_PROGRESS {
                    // DoUseDoorOrButton closes an ACTIVE gate;
                    // `use_door` only opens, so write READY.
                    if gate != ObjectGuid::EMPTY && self.go_state(gate) == GO_STATE_ACTIVE {
                        let _ = self.object_set_field(
                            gate,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                    }
                } else if data == SCH_FAIL
                    && gate != ObjectGuid::EMPTY
                    && self.go_state(gate) != GO_STATE_ACTIVE
                {
                    self.use_door(gate);
                    // `pGo->ResetDoorOrButton` on the Kirtonos
                    // brazier: no `Map` helper exists yet
                    // (recorded in).
                }
            }
            SCH_TYPE_ALEXEIBAROV
            | SCH_TYPE_THEOLEN
            | SCH_TYPE_RAVENIAN
            | SCH_TYPE_POLKELT
            | SCH_TYPE_MALICIA
            | SCH_TYPE_ILLUCIABAROV
            | SCH_TYPE_VIEWING_ROOM_DOOR
            | SCH_TYPE_DARKREAVER => {
                if let Some(s) = self.scholomance_mut() {
                    s.encounter[field as usize] = data;
                }
            }
            _ => return false,
        }
        if data == DONE
            && let Some(s) = self.scholomance_mut()
        {
            let e = s.encounter;
            s.save_string = e.iter().fold(String::new(), |acc, v| format!("{acc}{v} "));
        }
        self.sch_summon_gandling_if_possible();
        true
    }

    /// `instance_scholomance::GetData` (C++ lines 111-122). The C++
    /// mutates `encounter[TYPE_GANDLING]` to `SPECIAL` inside the
    /// getter; `&self` cannot do that here, so the derivation is
    /// computed read-only (same observable value) and the store
    /// happens via `sch_set_data` in
    /// `sch_summon_gandling_if_possible`.
    pub(super) fn sch_get_data(&self, field: u32) -> Option<u32> {
        let s = self.scholomance()?;
        if field == SCH_TYPE_GANDLING {
            let ready = s.encounter[SCH_TYPE_GANDLING as usize] == SCH_NOT_STARTED
                && s.encounter[SCH_TYPE_ALEXEIBAROV as usize] == DONE
                && s.encounter[SCH_TYPE_THEOLEN as usize] == DONE
                && s.encounter[SCH_TYPE_RAVENIAN as usize] == DONE
                && s.encounter[SCH_TYPE_POLKELT as usize] == DONE
                && s.encounter[SCH_TYPE_MALICIA as usize] == DONE
                && s.encounter[SCH_TYPE_ILLUCIABAROV as usize] == DONE;
            if ready {
                return Some(SCH_SPECIAL);
            }
            return Some(s.encounter[SCH_TYPE_GANDLING as usize]);
        }
        if (field as usize) < SCH_MAX_ENCOUNTER {
            return Some(s.encounter[field as usize]);
        }
        None
    }

    /// `instance_scholomance::GetData64` (C++ lines 123-133).
    pub(super) fn sch_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.scholomance()?;
        match field {
            SCH_DATA_VECTUS => (!s.vectus.is_empty()).then_some(s.vectus),
            SCH_DATA_MARDUKE => (!s.marduke.is_empty()).then_some(s.marduke),
            _ => None,
        }
    }

    /// `instance_scholomance::Save` (C++ line 218).
    pub(super) fn sch_save(&self) -> Option<String> {
        self.scholomance().map(|s| s.save_string.clone())
    }

    /// `instance_scholomance::Load` (C++ lines 220-234).
    pub(super) fn sch_load(&mut self, data: &str) {
        let mut loaded = [0u32; SCH_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = SCH_NOT_STARTED;
            }
        }
        if let Some(s) = self.scholomance_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = e.iter().fold(String::new(), |acc, v| format!("{acc}{v} "));
        }
        self.sch_summon_gandling_if_possible();
    }

    /// `instance_scholomance::SummonGandlingIfPossible` (C++ lines
    /// 235-242): summon Gandling at the headmaster's study and flip
    /// `TYPE_GANDLING` to `IN_PROGRESS` once all six mini-bosses are
    /// `DONE`.
    fn sch_summon_gandling_if_possible(&mut self) {
        if self.sch_get_data(SCH_TYPE_GANDLING) != Some(SCH_SPECIAL) {
            return;
        }
        let spawn = Position::new(180.771, -5.428_6, 75.570_2, 1.291_54);
        self.summon_creature(
            SCH_NPC_GANDLING,
            spawn,
            ObjectGuid::EMPTY,
            SCH_TEMPSUMMON_DEAD_DESPAWN,
            0,
        );
        self.sch_set_data(SCH_TYPE_GANDLING, IN_PROGRESS);
    }

    // ------------------------------------------------ instance: gnomeregan

    /// `instance_gnomeregan::OnCreatureCreate`.
    pub(super) fn gno_on_creature_create(&mut self, guid: ObjectGuid) {
        if self.gnomeregan().is_none() {
            return;
        }
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            GNO_NPC_BLASTMASTER_SHORTFUSE => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.blastmaster_shortfuse = guid;
                }
            }
            GNO_NPC_ALARM_A_BOMB_2600 => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.alarm_a_bomb = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_gnomeregan::OnObjectCreate`.
    pub(super) fn gno_on_object_create(&mut self, guid: ObjectGuid) {
        if self.gnomeregan().is_none() {
            return;
        }
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            GNO_GO_RED_ROCKET => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.red_rockets.push(guid);
                }
            }
            GNO_GO_CAVE_IN_NORTH => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.cave_in_north = guid;
                }
            }
            GNO_GO_CAVE_IN_SOUTH => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.cave_in_south = guid;
                }
            }
            GNO_GO_EXPLOSIVE_CHARGE => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.explosive_charges.push(guid);
                }
            }
            GNO_GO_THE_FINAL_CHAMBER => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.door_final_chamber = guid;
                }
            }
            GNO_GO_GNOME_FACE_1 => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.bomb_faces[0].face = guid;
                }
            }
            GNO_GO_GNOME_FACE_2 => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.bomb_faces[1].face = guid;
                }
            }
            GNO_GO_GNOME_FACE_3 => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.bomb_faces[2].face = guid;
                }
            }
            GNO_GO_GNOME_FACE_4 => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.bomb_faces[3].face = guid;
                }
            }
            GNO_GO_GNOME_FACE_5 => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.bomb_faces[4].face = guid;
                }
            }
            GNO_GO_GNOME_FACE_6 => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.bomb_faces[5].face = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_gnomeregan::DoActivateBombFace` (also called by
    /// `boss_thermaplugg`).
    pub(crate) fn gno_activate_bomb_face(&mut self, index: u8) {
        if index as usize >= GNO_MAX_GNOME_FACES {
            return;
        }
        let face = self
            .gnomeregan()
            .map_or(ObjectGuid::EMPTY, |s| s.bomb_faces[index as usize].face);
        let active = self
            .gnomeregan()
            .is_some_and(|s| s.bomb_faces[index as usize].activated);
        if !active {
            if face != ObjectGuid::EMPTY {
                self.use_door(face);
            }
            if let Some(s) = self.gnomeregan_mut() {
                s.bomb_faces[index as usize].activated = true;
                s.bomb_faces[index as usize].bomb_timer_ms = 3000;
            }
        }
    }

    /// `instance_gnomeregan::DoDeactivateBombFace` (also called by
    /// `boss_thermaplugg`).
    fn gno_deactivate_bomb_face(&mut self, index: u8) {
        if index as usize >= GNO_MAX_GNOME_FACES {
            return;
        }
        let face = self
            .gnomeregan()
            .map_or(ObjectGuid::EMPTY, |s| s.bomb_faces[index as usize].face);
        let active = self
            .gnomeregan()
            .is_some_and(|s| s.bomb_faces[index as usize].activated);
        if active {
            // DoUseDoorOrButton closes an activated face;
            // `use_door` only opens, so write READY.
            if face != ObjectGuid::EMPTY {
                let _ = self.object_set_field(
                    face,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    GO_STATE_READY,
                );
            }
            if let Some(s) = self.gnomeregan_mut() {
                s.bomb_faces[index as usize].activated = false;
                s.bomb_faces[index as usize].bomb_timer_ms = 0;
            }
        }
    }

    /// `instance_gnomeregan::SetData`. Returns true when the instance
    /// script owns the field.
    #[allow(clippy::too_many_lines)] // one encounter-data dispatch
    pub(super) fn gno_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            GNO_TYPE_GRUBBIS => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.encounter[GNO_TYPE_GRUBBIS as usize] = data;
                }
                if data == IN_PROGRESS {
                    self.gno_sort_explosive_charges();
                }
                if data == GNO_FAIL {
                    // Despawn possible spawned explosive charges
                    // : recurse like the C++ `SetData` call.
                    self.gno_set_data(GNO_TYPE_EXPLOSIVE_CHARGE, GNO_DATA_EXPLOSIVE_CHARGE_USE);
                }
                if data == DONE {
                    // `DoRespawnGameObject(guid, HOUR)` per red rocket
                    // (`instance_gnomeregan.cpp:126-131`, `HOUR` = 3600s).
                    let rockets = self
                        .gnomeregan()
                        .map_or(Vec::new(), |s| s.red_rockets.clone());
                    for rocket in rockets {
                        self.do_respawn_gameobject(rocket, 3_600);
                    }
                }
            }
            GNO_TYPE_EXPLOSIVE_CHARGE => {
                match data {
                    GNO_DATA_EXPLOSIVE_CHARGE_1
                    | GNO_DATA_EXPLOSIVE_CHARGE_2
                    | GNO_DATA_EXPLOSIVE_CHARGE_3
                    | GNO_DATA_EXPLOSIVE_CHARGE_4 => {
                        // `DoRespawnGameObject(sorted, HOUR)` + track the
                        // spawn (`instance_gnomeregan.cpp:143-161`).
                        let slot = (data - 1) as usize;
                        let guid = self.gnomeregan().map_or(ObjectGuid::EMPTY, |s| {
                            s.explosive_sorted[slot / GNO_MAX_EXPLOSIVES_PER_SIDE]
                                [slot % GNO_MAX_EXPLOSIVES_PER_SIDE]
                        });
                        if guid != ObjectGuid::EMPTY {
                            self.do_respawn_gameobject(guid, 3_600);
                            if let Some(s) = self.gnomeregan_mut() {
                                s.spawned_explosive_charges.push(guid);
                            }
                        }
                    }
                    GNO_DATA_EXPLOSIVE_CHARGE_USE => {
                        // `pExplosive->Use(pBlastmaster)`
                        // (`instance_gnomeregan.cpp:163-172`): the
                        // creature-as-user `GameObject::Use` subset
                        // (`go_use_direct`, S12 GO entity).
                        let blastmaster = self
                            .gnomeregan()
                            .map_or(ObjectGuid::EMPTY, |s| s.blastmaster_shortfuse);
                        if blastmaster == ObjectGuid::EMPTY {
                            return true;
                        }
                        let charges = self
                            .gnomeregan()
                            .map_or(Vec::new(), |s| s.spawned_explosive_charges.clone());
                        for charge in charges {
                            self.go_use_direct(blastmaster, charge);
                        }
                        if let Some(s) = self.gnomeregan_mut() {
                            s.spawned_explosive_charges.clear();
                        }
                    }
                    _ => {}
                }
                // C++ `return`s here: no save refresh on this field, even
                // though `DATA_EXPLOSIVE_CHARGE_3 == DONE (3)`.
                return true;
            }
            GNO_TYPE_THERMAPLUGG => {
                if let Some(s) = self.gnomeregan_mut() {
                    s.encounter[GNO_TYPE_THERMAPLUGG as usize] = data;
                }
                if data == IN_PROGRESS {
                    // Make door locked (`instance_gnomeregan.cpp:178-186`,
                    // S19e): `ResetDoorOrButton` gated on
                    // `getLootState == GO_ACTIVATED`, then `LOCKED` flag.
                    // Note the flag write races `GO::Update` there too.
                    let door = self
                        .gnomeregan()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_final_chamber);
                    if door != ObjectGuid::EMPTY {
                        let activated = self
                            .go_runtime
                            .get(&door)
                            .is_some_and(|r| r.loot_state == crate::gameobjects::GO_LOOT_ACTIVATED);
                        if activated {
                            self.go_set_just_deactivated(door);
                        }
                        let flags = self.object_get_field(door, offsets::GAMEOBJECT_FLAGS);
                        let _ = self.object_set_field(
                            door,
                            u32::from(offsets::GAMEOBJECT_FLAGS),
                            flags | GNO_GO_FLAG_LOCKED,
                        );
                    }
                    // Always directly activates this bomb-face.
                    self.gno_activate_bomb_face(2);
                } else if data == DONE || data == GNO_FAIL {
                    // Make door unlocked again : `UseDoorOrButton`
                    // gated on `getLootState == GO_READY` implemented as
                    // `use_door` (loot-state check dropped, no accessor).
                    let door = self
                        .gnomeregan()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_final_chamber);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                        let flags = self.object_get_field(door, offsets::GAMEOBJECT_FLAGS);
                        let _ = self.object_set_field(
                            door,
                            u32::from(offsets::GAMEOBJECT_FLAGS),
                            flags & !GNO_GO_FLAG_LOCKED,
                        );
                    }
                    // Deactivate all remaining bomb faces.
                    for i in 0..GNO_MAX_GNOME_FACES as u8 {
                        self.gno_deactivate_bomb_face(i);
                    }
                }
            }
            _ => return false,
        }
        // Save refresh : space-joined encounters. Guarded to
        // the two encounter fields only -- `DATA_EXPLOSIVE_CHARGE_3 == DONE`
        // must not trigger a save (that arm returns above regardless).
        if data == DONE
            && (field == GNO_TYPE_GRUBBIS || field == GNO_TYPE_THERMAPLUGG)
            && let Some(s) = self.gnomeregan_mut()
        {
            let e = s.encounter;
            s.save_string = format!("{} {}", e[0], e[1]);
        }
        true
    }

    /// East-to-west sort + south/north partition of the pending explosive
    /// charges . `sortFromEastToWest` orders by ascending Y;
    /// `GetDistanceOrder(south, north)` is true when the charge is 3D-
    /// closer to the south cave-in.
    fn gno_sort_explosive_charges(&mut self) {
        let mut charges: Vec<(ObjectGuid, Position)> = Vec::new();
        let pending = self
            .gnomeregan()
            .map_or(Vec::new(), |s| s.explosive_charges.clone());
        for guid in pending {
            if let Some(pos) = self.object_position(guid) {
                charges.push((guid, pos));
            }
        }
        if charges.is_empty() {
            return;
        }
        charges.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        let south = self
            .gnomeregan()
            .map_or(ObjectGuid::EMPTY, |s| s.cave_in_south);
        let north = self
            .gnomeregan()
            .map_or(ObjectGuid::EMPTY, |s| s.cave_in_north);
        let (Some(south_pos), Some(north_pos)) =
            (self.object_position(south), self.object_position(north))
        else {
            return;
        };
        let mut south_count = 0usize;
        let mut north_count = 0usize;
        let mut sorted =
            [[ObjectGuid::EMPTY; GNO_MAX_EXPLOSIVES_PER_SIDE]; GNO_MAX_EXPLOSIVES_PER_SIDE];
        for (guid, pos) in charges {
            if crate::visibility::dist3d(pos, south_pos) < crate::visibility::dist3d(pos, north_pos)
                && south_count < GNO_MAX_EXPLOSIVES_PER_SIDE
            {
                sorted[0][south_count] = guid;
                south_count += 1;
            } else if north_count < GNO_MAX_EXPLOSIVES_PER_SIDE {
                sorted[1][north_count] = guid;
                north_count += 1;
            }
        }
        if let Some(s) = self.gnomeregan_mut() {
            s.explosive_sorted = sorted;
            s.explosive_charges.clear();
        }
    }

    /// `instance_gnomeregan::GetData`.
    pub(crate) fn gno_get_data(&self, field: u32) -> Option<u32> {
        let s = self.gnomeregan()?;
        match field {
            GNO_TYPE_GRUBBIS => Some(s.encounter[GNO_TYPE_GRUBBIS as usize]),
            GNO_TYPE_THERMAPLUGG => Some(s.encounter[GNO_TYPE_THERMAPLUGG as usize]),
            _ => None,
        }
    }

    /// `instance_gnomeregan::GetData64` (selectors are entry ids here).
    pub(super) fn gno_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.gnomeregan()?;
        let guid = match field {
            GNO_GO_CAVE_IN_NORTH => s.cave_in_north,
            GNO_GO_CAVE_IN_SOUTH => s.cave_in_south,
            GNO_NPC_ALARM_A_BOMB_2600 => s.alarm_a_bomb,
            _ => return None,
        };
        if guid.is_empty() { None } else { Some(guid) }
    }

    /// `instance_gnomeregan::Save`.
    pub(super) fn gno_save(&self) -> Option<String> {
        self.gnomeregan().map(|s| s.save_string.clone())
    }

    /// `instance_gnomeregan::Load`.
    pub(super) fn gno_load(&mut self, data: &str) {
        let mut loaded = [0u32; 2];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0; // NOT_STARTED
            }
        }
        if let Some(s) = self.gnomeregan_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!("{} {}", e[0], e[1]);
        }
    }

    // ------------------------------------------------ instance: zulfarrak

    /// `instance_zulfarrak::OnCreatureCreate` . The
    /// `SetReactState(REACT_PASSIVE)` arms are commented out.
    pub(super) fn zf_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            ZF_ENTRY_ZUMRAH => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.zumrah = guid;
                }
            }
            ZF_ENTRY_BLY => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.bly = guid;
                }
            }
            ZF_ENTRY_RAVEN => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.raven = guid;
                }
            }
            ZF_ENTRY_ORO => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.oro = guid;
                }
            }
            ZF_ENTRY_WEEGLI => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.weegli = guid;
                }
            }
            ZF_ENTRY_MURTA => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.murta = guid;
                }
            }
            ZF_ENTRY_UKORZ => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.ukorz = guid;
                }
            }
            ZF_NPC_GAHZRILLA => {
                // Respawned Gahz'rilla despawns when the encounter already
                // started; the first sighting opens it (`IN_PROGRESS`).
                if self.zul_farrak().map_or(0, |s| s.gahzrilla_encounter) >= IN_PROGRESS {
                    self.despawn_creature_now(guid, 0);
                } else if let Some(s) = self.zul_farrak_mut() {
                    s.gahzrilla_encounter = IN_PROGRESS;
                }
            }
            _ => {}
        }
    }

    /// `instance_zulfarrak::OnObjectCreate`.
    pub(super) fn zf_on_object_create(&mut self, guid: ObjectGuid) {
        if self.object_entry(guid) != Some(ZF_GO_END_DOOR) {
            return;
        }
        if let Some(s) = self.zul_farrak_mut() {
            s.end_door = guid;
        }
        // `pGo->UseDoorOrButton(0, true)`: the door was left open.
        if self.zul_farrak().map_or(0, |s| s.end_door_encounter) == DONE
            && guid != ObjectGuid::EMPTY
        {
            self.use_door(guid);
        }
    }

    /// `instance_zulfarrak::GetData`. Note: the has no
    /// `EVENT_END_DOOR` / `EVENT_GAHZRILLA` arms (they read 0).
    pub(crate) fn zf_get_data(&self, field: u32) -> Option<u32> {
        let s = self.zul_farrak()?;
        match field {
            ZF_EVENT_PYRAMID => Some(s.pyramid_phase),
            ZF_EVENT_ZUMRAH => Some(s.zumrah_encounter),
            ZF_EVENT_ANTUSUL => Some(s.antusul_encounter),
            _ => None,
        }
    }

    /// `instance_zulfarrak::GetData64`. The keys GUIDs
    /// by creature/GO entry and returns 0 when unset; Rust returns `None`.
    pub(super) fn zf_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.zul_farrak()?;
        let guid = match field {
            ZF_ENTRY_ZUMRAH => s.zumrah,
            ZF_ENTRY_BLY => s.bly,
            ZF_ENTRY_RAVEN => s.raven,
            ZF_ENTRY_ORO => s.oro,
            ZF_ENTRY_WEEGLI => s.weegli,
            ZF_ENTRY_MURTA => s.murta,
            ZF_ENTRY_UKORZ => s.ukorz,
            ZF_GO_END_DOOR => s.end_door,
            _ => return None,
        };
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_zulfarrak::SetData` . Returns true when the
    /// instance script owns the field (exemplar convention; the C++
    /// itself returns void). No `EVENT_GAHZRILLA` arm.
    pub(crate) fn zf_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            ZF_EVENT_PYRAMID => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.pyramid_phase = data;
                }
            }
            ZF_EVENT_END_DOOR => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.end_door_encounter = data;
                }
            }
            ZF_EVENT_ZUMRAH => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.zumrah_encounter = data;
                }
            }
            ZF_EVENT_ANTUSUL => {
                if let Some(s) = self.zul_farrak_mut() {
                    s.antusul_encounter = data;
                }
            }
            _ => return false,
        }
        // `save_to_db` has no Rust equivalent; only the
        // stream refresh is kept. It fires on ANY field set to DONE
        // (including EVENT_PYRAMID reaching WAVE_1 == 3). Shape is a
        // single value with NO trailing space.
        if data == DONE
            && let Some(s) = self.zul_farrak_mut()
        {
            s.save_string = format!("{}", s.end_door_encounter);
        }
        true
    }

    /// `instance_zulfarrak::MoveNPCIfAlive` . The `o`
    /// parameter is unused body (`MovePoint` takes x/y/z
    /// only; `SetHomePosition` reuses the NPC's own orientation), so it
    /// is dropped here.
    fn zf_move_npc_if_alive(&mut self, entry: u32, x: f32, y: f32, z: f32) {
        let Some(npc) = self.zf_get_data64(entry) else {
            return;
        };
        if !self.creatures.get(&npc).is_some_and(|c| c.unit.is_alive()) {
            return;
        }
        // `MovePoint(1, x, y, z, MOVE_PATHFINDING | MOVE_WALK_MODE)`;
        // `-10.0` keeps facing (`motion.rs`: only `> -7.0` applies one).
        let dest = Position::new(x, y, z, 0.0);
        self.creature_move_point(
            npc,
            1,
            dest,
            ZF_MOVE_PATHFINDING | ZF_MOVE_WALK_MODE,
            0.0,
            -10.0,
        );
        // `SetCombatStartPosition` / `SetHomePosition` have no `Map`
        // helper (recorded in).
    }

    /// `instance_zulfarrak::SpawnPyramidWave` . The
    /// commented-out `MoveRandom(10)` stays out.
    #[allow(clippy::cast_possible_truncation)]
    fn zf_spawn_pyramid_wave(&mut self, wave: u32) {
        // `instance->SummonCreature`: no summoner object; the default
        // kind/despawn (`TEMPSUMMON_DEAD_DESPAWN`, 25000 ms) applies.
        for row in ZF_PYRAMID_SPAWNS {
            if row[0] as u32 != wave {
                continue;
            }
            let at = Position::new(row[2], row[3], 8.87, 0.0);
            if let Some(summon) = self.summon_creature(
                row[1] as u32,
                at,
                ObjectGuid::EMPTY,
                ZF_TEMPSUMMON_DEAD_DESPAWN,
                25_000,
            ) && let Some(s) = self.zul_farrak_mut()
            {
                s.adds_at_base.push(summon);
            }
        }
    }

    /// `instance_zulfarrak::IsWaveAllDead` . Missing GUIDs
    /// count as dead (`GetCreature` returns null and skips them).
    fn zf_is_wave_all_dead(&self) -> bool {
        let Some(s) = self.zul_farrak() else {
            return true;
        };
        for guid in s.adds_at_base.iter().chain(s.movedadds.iter()) {
            if self.creatures.get(guid).is_some_and(|c| c.unit.is_alive()) {
                return false;
            }
        }
        true
    }

    /// `instance_zulfarrak::SendAddsUpStairs`. The
    /// pushes the add onto `movedadds` whenever the creature object
    /// exists (even dead); only the move itself needs it alive.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn zf_send_adds_up_stairs(&mut self, count: u32) {
        for _ in 0..count {
            let next = self
                .zul_farrak()
                .and_then(|s| s.adds_at_base.first().copied());
            let Some(add) = next else {
                break;
            };
            // `addsAtBase.erase(addsAtBase.begin)` (pop front).
            if let Some(s) = self.zul_farrak_mut() {
                s.adds_at_base.remove(0);
            }
            if !self.creatures.contains_key(&add) {
                continue;
            }
            if self.creatures.get(&add).is_some_and(|c| c.unit.is_alive()) {
                // `MovePoint(0, 1880 + urand(0, 10), 1274, 42,
                // MOVE_PATHFINDING | MOVE_RUN_MODE)` then `SetWalk(false)`.
                let dest = Position::new(
                    1880.0 + self.spell_rng().irand(0, 10) as f32,
                    1274.0,
                    42.0,
                    0.0,
                );
                self.creature_move_point(
                    add,
                    0,
                    dest,
                    ZF_MOVE_PATHFINDING | ZF_MOVE_RUN_MODE,
                    0.0,
                    -10.0,
                );
                self.set_walk(add, false);
            }
            if let Some(s) = self.zul_farrak_mut() {
                s.movedadds.push(add);
            }
        }
    }

    /// `instance_zulfarrak::Update` . Timer `else` arms only
    /// subtract when the timer covers `diff_ms`, so plain `-=` cannot
    /// underflow (same guard shape as `deadmines`/`sfk`).
    pub(super) fn zf_update(&mut self, diff_ms: u32) {
        let phase = self.zul_farrak().map_or(0, |s| s.pyramid_phase);
        match phase {
            ZF_PYRAMID_ARRIVED_AT_STAIR => {
                self.zf_spawn_pyramid_wave(1);
                self.zf_set_data(ZF_EVENT_PYRAMID, ZF_PYRAMID_WAVE_1);
                if let Some(s) = self.zul_farrak_mut() {
                    s.major_wave_timer_ms = 120_000;
                    s.minor_wave_timer_ms = 0;
                    s.add_group_size = 2;
                }
            }
            ZF_PYRAMID_WAVE_1 => {
                if self.zf_is_wave_all_dead() {
                    // Give players a few seconds before wave 2 to rebuff.
                    self.zf_set_data(ZF_EVENT_PYRAMID, ZF_PYRAMID_PRE_WAVE_2);
                    if let Some(s) = self.zul_farrak_mut() {
                        s.major_wave_timer_ms = 10_000;
                    }
                } else {
                    let minor = self.zul_farrak().map_or(0, |s| s.minor_wave_timer_ms);
                    if minor < diff_ms {
                        let n = self.zul_farrak().map_or(0, |s| s.add_group_size);
                        self.zf_send_adds_up_stairs(n);
                        if let Some(s) = self.zul_farrak_mut() {
                            s.add_group_size = s.add_group_size.wrapping_add(1);
                            s.minor_wave_timer_ms = 10_000;
                        }
                    } else if let Some(s) = self.zul_farrak_mut() {
                        s.minor_wave_timer_ms -= diff_ms;
                    }
                }
            }
            ZF_PYRAMID_PRE_WAVE_2 => {
                let major = self.zul_farrak().map_or(0, |s| s.major_wave_timer_ms);
                if major < diff_ms {
                    // Beginning 2nd wave!
                    self.zf_spawn_pyramid_wave(2);
                    self.zf_set_data(ZF_EVENT_PYRAMID, ZF_PYRAMID_WAVE_2);
                    if let Some(s) = self.zul_farrak_mut() {
                        s.minor_wave_timer_ms = 0;
                        s.add_group_size = 2;
                    }
                } else if let Some(s) = self.zul_farrak_mut() {
                    s.major_wave_timer_ms -= diff_ms;
                }
            }
            ZF_PYRAMID_WAVE_2 => {
                if self.zf_is_wave_all_dead() {
                    self.zf_spawn_pyramid_wave(3);
                    self.zf_set_data(ZF_EVENT_PYRAMID, ZF_PYRAMID_PRE_WAVE_3);
                    // Give NPCs time to return to their home spots.
                    if let Some(s) = self.zul_farrak_mut() {
                        s.major_wave_timer_ms = 5000;
                    }
                } else {
                    let minor = self.zul_farrak().map_or(0, |s| s.minor_wave_timer_ms);
                    if minor < diff_ms {
                        let n = self.zul_farrak().map_or(0, |s| s.add_group_size);
                        self.zf_send_adds_up_stairs(n);
                        if let Some(s) = self.zul_farrak_mut() {
                            s.add_group_size = s.add_group_size.wrapping_add(1);
                            s.minor_wave_timer_ms = 10_000;
                        }
                    } else if let Some(s) = self.zul_farrak_mut() {
                        s.minor_wave_timer_ms -= diff_ms;
                    }
                }
            }
            ZF_PYRAMID_PRE_WAVE_3 => {
                let major = self.zul_farrak().map_or(0, |s| s.major_wave_timer_ms);
                if major < diff_ms {
                    // Move NPCs to bottom of stair.
                    self.zf_move_npc_if_alive(ZF_ENTRY_BLY, 1887.92, 1228.179, 9.98);
                    self.zf_move_npc_if_alive(ZF_ENTRY_MURTA, 1891.57, 1228.68, 9.69);
                    self.zf_move_npc_if_alive(ZF_ENTRY_ORO, 1897.23, 1228.34, 9.43);
                    self.zf_move_npc_if_alive(ZF_ENTRY_RAVEN, 1883.68, 1227.95, 9.543);
                    self.zf_move_npc_if_alive(ZF_ENTRY_WEEGLI, 1878.02, 1227.65, 9.485);
                    self.zf_set_data(ZF_EVENT_PYRAMID, ZF_PYRAMID_WAVE_3);
                } else if let Some(s) = self.zul_farrak_mut() {
                    s.major_wave_timer_ms -= diff_ms;
                }
            }
            ZF_PYRAMID_WAVE_3 if self.zf_is_wave_all_dead() => {
                self.zf_set_data(ZF_EVENT_PYRAMID, ZF_PYRAMID_KILLED_ALL_TROLLS);
                // Move NPCs to their final positions.
                self.zf_move_npc_if_alive(ZF_ENTRY_BLY, 1883.82, 1200.83, 8.87);
                self.zf_move_npc_if_alive(ZF_ENTRY_MURTA, 1891.83, 1201.45, 8.87);
                self.zf_move_npc_if_alive(ZF_ENTRY_ORO, 1894.50, 1204.40, 8.87);
                self.zf_move_npc_if_alive(ZF_ENTRY_RAVEN, 1874.11, 1206.17, 8.87);
                self.zf_move_npc_if_alive(ZF_ENTRY_WEEGLI, 1877.52, 1199.63, 8.87);
            }
            _ => {}
        }
    }

    /// `instance_zulfarrak::Save`.
    pub(super) fn zf_save(&self) -> Option<String> {
        self.zul_farrak().map(|s| s.save_string.clone())
    }

    /// `instance_zulfarrak::Load` . The C++ null-`chrIn`
    /// check has no Rust equivalent (`&str` is never null). Only `DONE`
    /// persists; anything else resets to `NOT_STARTED`.
    pub(super) fn zf_load(&mut self, data: &str) {
        let mut value: u32 = data
            .split_whitespace()
            .next()
            .and_then(|tok| tok.parse().ok())
            .unwrap_or(0);
        if value != DONE {
            value = ZF_NOT_STARTED;
        }
        if let Some(s) = self.zul_farrak_mut() {
            s.end_door_encounter = value;
            // Refresh the cached save string (S16).
            s.save_string = format!("{value}");
        }
    }

    // ------------------------------------------------ instance: blackfathom deeps

    /// `instance_blackfathom_deeps::OnCreatureCreate`.
    pub(super) fn bfd_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        if entry == BFD_NPC_TWILIGHT_LORD_KELRIS
            && let Some(s) = self.blackfathom_deeps_mut()
        {
            s.twilight_lord_kelris = guid;
        }
    }

    /// `instance_blackfathom_deeps::OnObjectCreate`.
    pub(super) fn bfd_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            BFD_GO_SHRINE_1 => {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.shrine_1 = guid;
                }
            }
            BFD_GO_SHRINE_2 => {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.shrine_2 = guid;
                }
            }
            BFD_GO_SHRINE_3 => {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.shrine_3 = guid;
                }
            }
            BFD_GO_SHRINE_4 => {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.shrine_4 = guid;
                }
            }
            BFD_GO_SHRINE_OF_GELIHAST => {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.shrine_of_gelihast = guid;
                }
            }
            BFD_GO_ALTAR_OF_THE_DEEPS => {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.altar_of_the_deeps = guid;
                }
            }
            BFD_GO_PORTAL_DOOR => {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.main_door = guid;
                }
                let both_done = self.blackfathom_deeps().is_some_and(|s| {
                    s.encounter[BFD_ENCOUNTER_SHRINE as usize] == DONE
                        && s.encounter[BFD_ENCOUNTER_KELRIS as usize] == DONE
                });
                if both_done {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            _ => {}
        }
    }

    /// `instance_blackfathom_deeps::SetData` . Returns true
    /// when the instance script owns the field (exemplar convention;
    /// the C++ itself returns void).
    pub(super) fn bfd_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            BFD_TYPE_KELRIS => {
                if data == DONE
                    && self
                        .blackfathom_deeps()
                        .is_some_and(|s| s.encounter[BFD_ENCOUNTER_SHRINE as usize] == DONE)
                {
                    let door = self
                        .blackfathom_deeps()
                        .map_or(ObjectGuid::EMPTY, |s| s.main_door);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                    }
                }
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.encounter[BFD_ENCOUNTER_KELRIS as usize] = data;
                }
            }
            BFD_TYPE_SHRINE => {
                if data == IN_PROGRESS {
                    // `assert(m_uiShrinesLit < 4)` : the four
                    // fires each set `IN_PROGRESS` once (re-use blocked by
                    // `GO_FLAG_NO_INTERACT` in `go_fire_of_akumaiAI`), so the
                    // index below cannot overflow in practice.
                    if let Some(s) = self.blackfathom_deeps_mut() {
                        // Guarded index: a 5th IN_PROGRESS (
                        // ASSERT/UB) is a no-op here instead of a panic.
                        if s.shrines_lit < 4 {
                            let lit = s.shrines_lit;
                            s.spawn_mobs_timer_ms[lit as usize] = 3000;
                            s.check_event_end_ms = 5000;
                            s.shrines_lit += 1;
                        }
                    }
                // Commented-out `if (m_uiShrinesLit > 3) uiData = DONE;`
                // is dead code; not implemented.
                } else if data == DONE
                    && self
                        .blackfathom_deeps()
                        .is_some_and(|s| s.encounter[BFD_ENCOUNTER_KELRIS as usize] == DONE)
                {
                    let door = self
                        .blackfathom_deeps()
                        .map_or(ObjectGuid::EMPTY, |s| s.main_door);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                    }
                }
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.encounter[BFD_ENCOUNTER_SHRINE as usize] = data;
                }
            }
            BFD_TYPE_AQUANIS => {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.encounter[BFD_ENCOUNTER_AQUANIS as usize] = data;
                }
            }
            _ => return false,
        }
        // `if (uiData == DONE)` save shape : separator
        // form, so no trailing space (unlike the `<< i << ' '` loop form).
        if data == DONE
            && let Some(s) = self.blackfathom_deeps_mut()
        {
            let e = s.encounter;
            s.save_string = format!("{} {} {}", e[0], e[1], e[2]);
        }
        true
    }

    /// `instance_blackfathom_deeps::GetData`.
    pub(super) fn bfd_get_data(&self, field: u32) -> Option<u32> {
        let s = self.blackfathom_deeps()?;
        match field {
            BFD_TYPE_KELRIS => Some(s.encounter[BFD_ENCOUNTER_KELRIS as usize]),
            BFD_TYPE_SHRINE => Some(s.encounter[BFD_ENCOUNTER_SHRINE as usize]),
            BFD_TYPE_AQUANIS => Some(s.encounter[BFD_ENCOUNTER_AQUANIS as usize]),
            _ => None,
        }
    }

    /// `instance_blackfathom_deeps::GetData64`.
    /// `DATA_ALTAR_OF_THE_DEEPS` is cached by `OnObjectCreate` but has no
    /// `GetData64` case; mirrored by omission here.
    pub(super) fn bfd_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.blackfathom_deeps()?;
        let guid = match field {
            BFD_DATA_TWILIGHT_LORD_KELRIS => s.twilight_lord_kelris,
            BFD_DATA_SHRINE1 => s.shrine_1,
            BFD_DATA_SHRINE2 => s.shrine_2,
            BFD_DATA_SHRINE3 => s.shrine_3,
            BFD_DATA_SHRINE4 => s.shrine_4,
            BFD_DATA_SHRINE_OF_GELIHAST => s.shrine_of_gelihast,
            BFD_DATA_MAINDOOR => s.main_door,
            _ => return None,
        };
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_blackfathom_deeps::Save`.
    pub(super) fn bfd_save(&self) -> Option<String> {
        self.blackfathom_deeps().map(|s| s.save_string.clone())
    }

    /// `instance_blackfathom_deeps::Load` . The C++ null
    /// `chrIn` check has no Rust equivalent (`&str` is never null).
    pub(super) fn bfd_load(&mut self, data: &str) {
        let mut loaded = [0u32; BFD_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0; // NOT_STARTED
            }
        }
        if let Some(s) = self.blackfathom_deeps_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!("{} {} {}", e[0], e[1], e[2]);
        }
    }

    /// `instance_blackfathom_deeps::OnCreatureDeath`.
    pub(super) fn bfd_on_creature_death(&mut self, victim: ObjectGuid) {
        if self.object_entry(victim) == Some(BFD_NPC_BARON_AQUANIS) {
            self.bfd_set_data(BFD_TYPE_AQUANIS, DONE);
        }
    }

    /// `instance_blackfathom_deeps::DoSpawnMobs`.
    fn bfd_spawn_mobs(&mut self, wave_index: u8) {
        let kelris = self
            .blackfathom_deeps()
            .map_or(ObjectGuid::EMPTY, |s| s.twilight_lord_kelris);
        if !self.creatures.contains_key(&kelris) {
            return;
        }
        // `pKelris->GetRespawnCoord` is his spawn
        // position; `SetHomePosition(x, y, z, 0)` zeroes facing.
        let home = self.creatures.get(&kelris).map_or_else(
            || self.object_position(kelris).unwrap_or_default(),
            |c| {
                let h = c.home_position;
                Position::new(h.x, h.y, h.z, 0.0)
            },
        );
        for info in BFD_WAVE_SUMMON_INFORMATION {
            if info.wave_index != wave_index {
                continue;
            }
            for slot in info.slots {
                for k in 0..slot.count {
                    let loc = BFD_SPAWN_LOCATIONS[slot.summon_position as usize];
                    // `fPosY` spread for multi-count slots.
                    let mut y = loc.y;
                    if slot.count > 1 {
                        y = loc.y - BFD_INTERACTION_DISTANCE / 2.0
                            + f32::from(k) * BFD_INTERACTION_DISTANCE / f32::from(slot.count);
                    }
                    let at = Position::new(loc.x, y, loc.z, loc.o);
                    if let Some(summoned) = self.summon_creature(
                        info.npc_entry,
                        at,
                        kelris,
                        BFD_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    ) {
                        self.set_walk(summoned, true);
                        // `pSummoned->CastSpell(pSummoned, 7741, true)`.
                        let _ = self.cast_spell(
                            summoned,
                            BFD_SPELL_SUMMONED_DEMON_VISUAL,
                            CastTarget::SelfCast,
                            CastOptions {
                                triggered: true,
                                skip_known: true,
                                ..Default::default()
                            },
                        );
                        // `SetHomePosition`: direct field write,
                        // same as the `home_position` precedent in content.rs.
                        if let Some(c) = self.creatures.get_mut(&summoned) {
                            c.home_position = home;
                        }
                        // `SetInCombatWithZone`.
                        self.set_in_combat_with_zone(summoned);
                        // Commented-out `MovePoint` is dead
                        // code; not implemented.
                        if let Some(s) = self.blackfathom_deeps_mut() {
                            s.wave_mobs.push(summoned);
                        }
                    }
                }
            }
        }
    }

    /// `instance_blackfathom_deeps::IsWaveEventFinished`.
    fn bfd_is_wave_event_finished(&self) -> bool {
        // If not all fires are lighted return.
        if self.blackfathom_deeps().map_or(0, |s| s.shrines_lit) < 4 {
            return false;
        }
        // Missing GUIDs (despawned/gone) read as dead,'s
        // `GetCreature` null path.
        let guids = self
            .blackfathom_deeps()
            .map_or(Vec::new(), |s| s.wave_mobs.clone());
        for guid in guids {
            if self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive()) {
                return false;
            }
        }
        true
    }

    /// `instance_blackfathom_deeps::Update`.
    pub(super) fn bfd_update(&mut self, diff_ms: u32) {
        // Only use this function if shrine event is in progress.
        if self
            .blackfathom_deeps()
            .map_or(0, |s| s.encounter[BFD_ENCOUNTER_SHRINE as usize])
            != IN_PROGRESS
        {
            return;
        }
        let check_due = self
            .blackfathom_deeps()
            .is_some_and(|s| s.check_event_end_ms <= diff_ms);
        if check_due {
            if self.bfd_is_wave_event_finished() {
                self.bfd_set_data(BFD_TYPE_SHRINE, DONE);
            } else if let Some(s) = self.blackfathom_deeps_mut() {
                s.check_event_end_ms = 1000;
            }
        } else if let Some(s) = self.blackfathom_deeps_mut() {
            s.check_event_end_ms -= diff_ms;
        }
        for i in 0..4u8 {
            let idx = i as usize;
            let timer = self
                .blackfathom_deeps()
                .map_or(0, |s| s.spawn_mobs_timer_ms[idx]);
            if timer == 0 {
                continue;
            }
            if timer <= diff_ms {
                if let Some(s) = self.blackfathom_deeps_mut() {
                    s.spawn_mobs_timer_ms[idx] = 0;
                }
                self.bfd_spawn_mobs(i);
            } else if let Some(s) = self.blackfathom_deeps_mut() {
                s.spawn_mobs_timer_ms[idx] -= diff_ms;
            }
        }
    }

    // ------------------------------------------------ instance: scarlet monastery

    /// `instance_scarlet_monastery::IsMograineOrWhitemaneDead`: a missing (despawned/unknown) boss counts as dead.
    fn sm_mograine_or_whitemane_dead(&self) -> bool {
        let (mograine, whitemane) = self
            .scarlet_monastery()
            .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                (s.mograine, s.whitemane)
            });
        for boss in [mograine, whitemane] {
            let dead = self.creatures.get(&boss).is_none_or(|c| !c.unit.is_alive());
            if dead {
                return true;
            }
        }
        false
    }

    /// One `m_events.ScheduleEvent` entry.
    fn sm_schedule_event(&mut self, event: u32, delay_ms: u32) {
        if let Some(s) = self.scarlet_monastery_mut() {
            s.ashbringer_events.push((event, delay_ms));
        }
    }

    /// `instance_scarlet_monastery::OnCreatureCreate`.
    pub(super) fn sm_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            SM_NPC_SCARLET_SORCERER
            | SM_NPC_SCARLET_MYRIDON
            | SM_NPC_SCARLET_DEFENDER
            | SM_NPC_SCARLET_CHAPLAIN
            | SM_NPC_SCARLET_WIZARD
            | SM_NPC_SCARLET_CENTURION
            | SM_NPC_SCARLET_CHAMPION
            | SM_NPC_SCARLET_ABBOT
            | SM_NPC_SCARLET_MONK
            | SM_NPC_FAIRBANKS => {
                // `m_ashbringerReactedNpcs.emplace` (set semantics).
                if let Some(s) = self.scarlet_monastery_mut()
                    && !s.ashbringer_reacted_npcs.contains(&guid)
                {
                    s.ashbringer_reacted_npcs.push(guid);
                }
            }
            SM_NPC_COMMANDER_MOGRAINE => {
                if let Some(s) = self.scarlet_monastery_mut() {
                    s.mograine = guid;
                    if !s.ashbringer_reacted_npcs.contains(&guid) {
                        s.ashbringer_reacted_npcs.push(guid);
                    }
                }
            }
            SM_NPC_INQUISITOR_WHITEMANE => {
                if let Some(s) = self.scarlet_monastery_mut() {
                    s.whitemane = guid;
                }
            }
            SM_NPC_VORREL_SENGUTZ => {
                if let Some(s) = self.scarlet_monastery_mut() {
                    s.vorrel = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_scarlet_monastery::OnObjectCreate`.
    pub(super) fn sm_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            SM_GO_HIGH_INQUISITOR_DOOR => {
                if let Some(s) = self.scarlet_monastery_mut() {
                    s.door_high_inquisitor = guid;
                }
            }
            SM_GO_CHAPEL_DOOR => {
                if let Some(s) = self.scarlet_monastery_mut() {
                    s.chapel_door = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_scarlet_monastery::OnCreatureDeath` : when one
    /// of the pair dies while the other is already dead, the encounter is
    /// done. A missing other boss reads as "not dead" here, matching the
    /// null-`GetCreature` no-op.
    pub(super) fn sm_on_creature_death(&mut self, victim: ObjectGuid) {
        let Some(entry) = self.object_entry(victim) else {
            return;
        };
        let other = match entry {
            SM_NPC_COMMANDER_MOGRAINE => self
                .scarlet_monastery()
                .map_or(ObjectGuid::EMPTY, |s| s.whitemane),
            SM_NPC_INQUISITOR_WHITEMANE => self
                .scarlet_monastery()
                .map_or(ObjectGuid::EMPTY, |s| s.mograine),
            _ => return,
        };
        if self
            .creatures
            .get(&other)
            .is_some_and(|c| !c.unit.is_alive())
        {
            self.sm_set_data(SM_TYPE_MOGRAINE_AND_WHITE_EVENT, SM_STAGE_MOGRAINE_DONE);
        }
    }

    /// `instance_scarlet_monastery::SetData` . Returns true when
    /// the instance script owns the field (exemplar convention; C++ returns
    /// void). Save refresh copies the exactly: the Mograine arm saves on
    /// `STAGE_MOGRAINE_DONE`:, the Ashbringer arm on `DONE`:.
    #[allow(clippy::too_many_lines)] // one SetData/Update port
    pub(crate) fn sm_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            SM_TYPE_MOGRAINE_AND_WHITE_EVENT => {
                let mut data = data;
                let current = self.scarlet_monastery().map_or(0, |s| s.encounter[0]);
                if data == SM_STAGE_MOGRAINE_NOT_STARTED && self.sm_mograine_or_whitemane_dead() {
                    // Dead bosses must not re-run the encounter :
                    // `AddObjectToRemoveList` both, then force DONE.
                    let (mograine, whitemane) = self
                        .scarlet_monastery()
                        .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                            (s.mograine, s.whitemane)
                        });
                    if mograine != ObjectGuid::EMPTY {
                        self.despawn_creature_now(mograine, 0);
                    }
                    if whitemane != ObjectGuid::EMPTY {
                        self.despawn_creature_now(whitemane, 0);
                    }
                    data = SM_STAGE_MOGRAINE_DONE;
                } else if data == SM_STAGE_MOGRAINE_NOT_STARTED
                    || data == SM_STAGE_MOGRAINE_IN_PROGRESS
                {
                    // Closing the High Inquisitor door writes `GO_STATE_READY`
                    // (`use_door` only opens;).
                    let door = self
                        .scarlet_monastery()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_high_inquisitor);
                    if door != ObjectGuid::EMPTY {
                        let _ = self.object_set_field(
                            door,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                    }
                    if data == SM_STAGE_MOGRAINE_NOT_STARTED
                        && current == SM_STAGE_MOGRAINE_DIED_ONCE
                    {
                        // Whitemane was on her way to revive Mograine: reset
                        // her (`SetDeathState(JUST_DIED)` + `Respawn()`,
                        // `instance_scarlet_monastery.cpp:234-240`, S19e).
                        let whitemane = self
                            .scarlet_monastery()
                            .map_or(ObjectGuid::EMPTY, |s| s.whitemane);
                        if whitemane != ObjectGuid::EMPTY {
                            self.despawn_creature_now(whitemane, 0);
                            self.respawn_creature(whitemane);
                        }
                    }
                    if data == SM_STAGE_MOGRAINE_IN_PROGRESS {
                        // Mograine's nearby Scarlet adds join the fight
                        //.
                        let mograine = self
                            .scarlet_monastery()
                            .map_or(ObjectGuid::EMPTY, |s| s.mograine);
                        if let Some(mograine_pos) = self.object_position(mograine)
                            && let Some(victim) = self.unit_victim(mograine)
                        {
                            let assist: Vec<ObjectGuid> = self
                                .creatures
                                .values()
                                .filter(|c| {
                                    matches!(
                                        c.info.entry,
                                        SM_NPC_SCARLET_CHAPLAIN
                                            | SM_NPC_SCARLET_WIZARD
                                            | SM_NPC_SCARLET_CENTURION
                                            | SM_NPC_SCARLET_CHAMPION
                                            | SM_NPC_SCARLET_ABBOT
                                            | SM_NPC_SCARLET_MONK
                                    ) && crate::visibility::dist3d(
                                        c.unit.world.position(),
                                        mograine_pos,
                                    ) <= 82.0
                                })
                                .map(|c| c.unit.guid())
                                .collect();
                            for add in assist {
                                if self.creatures.get(&add).is_some_and(|c| c.unit.is_alive()) {
                                    self.attack_start(add, victim);
                                }
                            }
                        }
                    }
                } else if data == SM_STAGE_MOGRAINE_DIED_ONCE {
                    // Open the door; Whitemane yells and runs to Mograine
                    //.
                    let (door, whitemane, mograine) = self.scarlet_monastery().map_or(
                        (ObjectGuid::EMPTY, ObjectGuid::EMPTY, ObjectGuid::EMPTY),
                        |s| (s.door_high_inquisitor, s.whitemane, s.mograine),
                    );
                    if door != ObjectGuid::EMPTY {
                        // `set_go_state(GO_STATE_ACTIVE)`.
                        let _ = self.object_set_field(
                            door,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_ACTIVE,
                        );
                    }
                    if whitemane != ObjectGuid::EMPTY {
                        self.do_script_text(SM_YELL_WHITEMANE, whitemane, None, -1);
                        if let Some(mograine_pos) = self.object_position(mograine) {
                            self.creature_move_point(
                                whitemane,
                                100,
                                mograine_pos,
                                SM_MOVE_PATHFINDING | SM_MOVE_RUN_MODE,
                                0.0,
                                -10.0,
                            );
                        }
                    }
                } else if data == SM_STAGE_MOGRAINE_REVIVED {
                    // `SetInCombatWithZone` on both bosses.
                    let (mograine, whitemane) = self
                        .scarlet_monastery()
                        .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                            (s.mograine, s.whitemane)
                        });
                    for boss in [mograine, whitemane] {
                        if self.creatures.get(&boss).is_some_and(|c| c.unit.is_alive())
                            && !self.ai_in_combat(boss)
                        {
                            self.set_in_combat_with_zone(boss);
                        }
                    }
                }
                if let Some(s) = self.scarlet_monastery_mut() {
                    s.encounter[0] = data;
                }
                // `OUT_SAVE_INST_DATA` + `SaveToDB` on DONE
                // has no Rust persistence; `Save`
                // recomputes live (see `sm_save`).
            }
            SM_TYPE_ASHBRINGER_EVENT => {
                if data == IN_PROGRESS {
                    // `LoadGrid` is a no-op here: map grids are
                    // always resident.
                    let (chapel_door, whitemane) = self
                        .scarlet_monastery()
                        .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                            (s.chapel_door, s.whitemane)
                        });
                    if chapel_door != ObjectGuid::EMPTY {
                        // `set_go_state(GO_STATE_ACTIVE)`; the
                        // `SetLootState(GO_ACTIVATED)` + `GO_FLAG_IN_USE`
                        // writes have no equivalent.
                        let _ = self.object_set_field(
                            chapel_door,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_ACTIVE,
                        );
                    }
                    if self
                        .creatures
                        .get(&whitemane)
                        .is_some_and(|c| c.unit.is_alive())
                        && !self.ai_in_combat(whitemane)
                    {
                        // `DespawnOrUnsummon`.
                        self.despawn_creature_now(whitemane, 0);
                    }
                    // Scarlet Cathedral NPCs stand down.
                    let reacted: Vec<ObjectGuid> = self
                        .scarlet_monastery()
                        .map_or(Vec::new(), |s| s.ashbringer_reacted_npcs.clone());
                    for npc in reacted {
                        if self.creatures.get(&npc).is_some_and(|c| c.unit.is_alive())
                            && !self.ai_in_combat(npc)
                        {
                            // `SetFactionTemplateId(35)`.
                            let _ = self.object_set_field(
                                npc,
                                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                                35,
                            );
                        }
                    }
                }
                if let Some(s) = self.scarlet_monastery_mut() {
                    s.encounter[1] = data;
                }
                // `OUT_SAVE_INST_DATA` + `SaveToDB` on DONE
                // : no Rust persistence.
            }
            _ => return false,
        }
        true
    }

    /// `instance_scarlet_monastery::GetData`.
    pub(crate) fn sm_get_data(&self, field: u32) -> Option<u32> {
        let s = self.scarlet_monastery()?;
        match field {
            SM_TYPE_MOGRAINE_AND_WHITE_EVENT => Some(s.encounter[0]),
            SM_TYPE_ASHBRINGER_EVENT => Some(s.encounter[1]),
            _ => None,
        }
    }

    /// `instance_scarlet_monastery::GetData64` : stored GUIDs;
    /// `EMPTY` reads as `None` (returns 0).
    pub(crate) fn sm_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.scarlet_monastery()?;
        let guid = match field {
            SM_DATA_MOGRAINE => s.mograine,
            SM_DATA_WHITEMANE => s.whitemane,
            SM_DATA_VORREL => s.vorrel,
            SM_DATA_DOOR_WHITEMANE => s.door_high_inquisitor,
            SM_DATA_DOOR_CHAPEL => s.chapel_door,
            _ => return None,
        };
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_scarlet_monastery::Save` : streams the
    /// live encounter pair every call (no cached string).
    pub(super) fn sm_save(&self) -> Option<String> {
        self.scarlet_monastery()
            .map(|s| format!("{} {}", s.encounter[0], s.encounter[1]))
    }

    /// `instance_scarlet_monastery::Load` : `IN_PROGRESS`
    /// resets to 0 (`NOT_STARTED`); other stages persist.
    pub(super) fn sm_load(&mut self, data: &str) {
        let mut loaded = [0u32; SM_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0; // NOT_STARTED
            }
        }
        if let Some(s) = self.scarlet_monastery_mut() {
            s.encounter = loaded;
        }
    }

    /// One due Ashbringer `EventMap` step of
    /// `instance_scarlet_monastery::Update` . A missing Mograine
    /// skips the step (the `continue`).
    #[allow(clippy::too_many_lines)] // one SetData/Update port
    fn sm_ashbringer_event(&mut self, event: u32) {
        let mograine = self
            .scarlet_monastery()
            .map_or(ObjectGuid::EMPTY, |s| s.mograine);
        if !self.creatures.contains_key(&mograine) {
            return;
        }
        // `GetClosestCreatureWithEntry(pMograine, HIGHLORD, 100.0)` (open-coded).
        let highlord: Option<ObjectGuid> =
            self.object_position(mograine).and_then(|mograine_pos| {
                self.creatures
                    .values()
                    .filter(|c| c.info.entry == SM_NPC_HIGHLORD_MOGRAINE)
                    .map(|c| {
                        (
                            c.unit.guid(),
                            crate::visibility::dist3d(c.unit.world.position(), mograine_pos),
                        )
                    })
                    .filter(|(_, d)| *d <= 100.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(g, _)| g)
            });
        match event {
            SM_EVENT_KNEEL => {
                // `SetSheath(SHEATH_STATE_UNARMED)` + kneel.
                self.unit_set_byte(mograine, offsets::UNIT_FIELD_BYTES_2, 0, SHEATH_UNARMED);
                self.unit_set_byte(mograine, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
                self.sm_schedule_event(SM_EVENT_TALK1, 2000);
            }
            SM_EVENT_TALK1 => {
                // Text targets the Ashbringer wielder when on the map
                //.
                let wielder = self
                    .scarlet_monastery()
                    .map_or(ObjectGuid::EMPTY, |s| s.ashbringer_wielder);
                if wielder != ObjectGuid::EMPTY && self.players.contains_key(&wielder) {
                    self.do_script_text(SM_SAY_COMMANDER1, mograine, Some(wielder), -1);
                }
            }
            SM_EVENT_SUMMON => {
                // The Highlord apparition walks to the cathedral.
                let at = Position::new(1_034.925_2, 1_399.065_3, 27.393_204, 6.257_957);
                if let Some(summoned) = self.summon_creature(
                    SM_NPC_HIGHLORD_MOGRAINE,
                    at,
                    mograine,
                    SM_TEMPSUMMON_TIMED_DESPAWN,
                    400_000,
                ) {
                    // `SetFactionTemporary(35)` rides the faction-template
                    // field (fresh summons restore from DB anyway);
                    // `SetDisplayId(16180)` + `SetObjectScale(2.0)`
                    // (`instance_scarlet_monastery.cpp:421-424`, S19e).
                    let _ = self.object_set_field(
                        summoned,
                        u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                        35,
                    );
                    self.unit_set_display_id(summoned, SM_MODEL_HIGHLORD_MOGRAINE);
                    let _ = self.object_set_float_value(
                        summoned,
                        u32::from(offsets::OBJECT_FIELD_SCALE_X),
                        2.0,
                    );
                    self.set_virtual_item_by_id(summoned, 0, 0);
                    let _ = self.cast_spell(
                        summoned,
                        SM_SPELL_MOGRAINE_COMETH_DND,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: false,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                    let dest = Position::new(1_150.391_1, 1398.723, 32.546_13, 0.0);
                    self.creature_move_point(summoned, 0, dest, 0, 0.0, -10.0);
                }
                self.sm_schedule_event(SM_EVENT_TALK2, 48_500);
            }
            SM_EVENT_TALK2 => {
                if let Some(highlord) = highlord {
                    self.stop_moving(highlord);
                    // `pHighlord->SetFacingToObject(pMograine)`
                    // (`instance_scarlet_monastery.cpp:435`, S19e).
                    self.set_facing_to_object(highlord, mograine);
                    self.do_script_text(SM_SAY_ASHBRINGER1, highlord, None, -1);
                }
                self.sm_schedule_event(SM_EVENT_STAND, 4000);
            }
            SM_EVENT_STAND => {
                // Mograine rises ; `SetFacingToObject(pHighlord)`
                // (`instance_scarlet_monastery.cpp:443`, S19e).
                self.unit_set_byte(mograine, offsets::UNIT_FIELD_BYTES_2, 0, SHEATH_MELEE);
                self.handle_emote_command(mograine, SM_EMOTE_STATE_STAND);
                self.unit_set_byte(mograine, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                if let Some(highlord) = highlord {
                    self.set_facing_to_object(mograine, highlord);
                }
                self.sm_schedule_event(SM_EVENT_TALK3, 2000);
            }
            SM_EVENT_TALK3 => {
                self.do_script_text(SM_SAY_COMMANDER2, mograine, None, -1);
                self.sm_schedule_event(SM_EVENT_TALK4, 4000);
            }
            SM_EVENT_TALK4 => {
                if let Some(highlord) = highlord {
                    self.do_script_text(SM_SAY_ASHBRINGER2, highlord, None, -1);
                }
                self.sm_schedule_event(SM_EVENT_SECOND_DOUBT, 4000);
            }
            SM_EVENT_SECOND_DOUBT => {
                // `pHighlord->HandleEmote(EMOTE_ONESHOT_QUESTION)`
                // (`instance_scarlet_monastery.cpp:457`, S19e).
                if let Some(highlord) = highlord {
                    self.handle_emote_command(highlord, SM_EMOTE_ONESHOT_QUESTION);
                }
                self.sm_schedule_event(SM_EVENT_POINT, 4000);
            }
            SM_EVENT_POINT => {
                // `pHighlord->HandleEmote(EMOTE_ONESHOT_POINT)`
                // (`instance_scarlet_monastery.cpp:462`, S19e).
                if let Some(highlord) = highlord {
                    self.handle_emote_command(highlord, SM_EMOTE_ONESHOT_POINT);
                }
                self.sm_schedule_event(SM_EVENT_ROAR, 3000);
            }
            SM_EVENT_ROAR => {
                // `pHighlord->HandleEmote(EMOTE_ONESHOT_BATTLEROAR)`
                // (`instance_scarlet_monastery.cpp:467`, S19e).
                if let Some(highlord) = highlord {
                    self.handle_emote_command(highlord, SM_EMOTE_ONESHOT_BATTLEROAR);
                }
                self.sm_schedule_event(SM_EVENT_TALK5, 4000);
            }
            SM_EVENT_TALK5 => {
                self.do_script_text(SM_SAY_COMMANDER3, mograine, None, -1);
                self.sm_schedule_event(SM_EVENT_SPELL, 4000);
            }
            SM_EVENT_SPELL => {
                // TODO comment kept: the lightning visual on the
                // target is unmodeled.
                if let Some(highlord) = highlord {
                    let _ = self.cast_spell(
                        highlord,
                        SM_SPELL_FORGIVENESS,
                        CastTarget::Unit(mograine),
                        CastOptions {
                            triggered: false,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
                self.sm_schedule_event(SM_EVENT_FORGIVEN, 4000);
            }
            SM_EVENT_FORGIVEN => {
                if let Some(highlord) = highlord {
                    self.do_script_text(SM_SAY_ASHBRINGER3, highlord, None, -1);
                }
                self.sm_schedule_event(SM_EVENT_DESPAWN, 4000);
            }
            SM_EVENT_DESPAWN => {
                // `((TemporarySummon*)pHighlord)->UnSummon`.
                if let Some(highlord) = highlord {
                    self.despawn_creature_now(highlord, 0);
                }
                if let Some(s) = self.scarlet_monastery_mut() {
                    s.ashbringer_wielder = ObjectGuid::EMPTY;
                }
            }
            _ => {}
        }
    }

    /// `instance_scarlet_monastery::OnCreatureSpellHit`: a player hitting Mograine with the Ashbringer proc starts the
    /// apparition (`SetFacingToObject` has no equivalent).
    #[allow(clippy::cast_sign_loss)]
    pub(super) fn sm_on_creature_spell_hit(
        &mut self,
        caster: ObjectGuid,
        receiver: ObjectGuid,
        spell_id: u32,
    ) {
        if self
            .scarlet_monastery()
            .is_some_and(|s| s.ashbringer_active)
        {
            return;
        }
        if !caster.is_player() || spell_id != SM_SPELL_AB_EFFECT {
            return;
        }
        if self.object_entry(receiver) != Some(SM_NPC_COMMANDER_MOGRAINE)
            || !self
                .creatures
                .get(&receiver)
                .is_some_and(|c| c.unit.is_alive())
        {
            return;
        }
        if let Some(s) = self.scarlet_monastery_mut() {
            s.ashbringer_wielder = caster;
            s.ashbringer_active = true;
        }
        let kneel_ms = self.spell_rng().irand(1000, 2000) as u32;
        self.sm_schedule_event(SM_EVENT_KNEEL, kneel_ms);
        self.sm_schedule_event(SM_EVENT_SUMMON, 20);
    }

    /// `instance_scarlet_monastery::Update` : only the Ashbringer
    /// apparition runs here. Due `EventMap` entries fire in schedule order;
    /// entries scheduled mid-tick wait for the next update,.
    pub(super) fn sm_update(&mut self, diff_ms: u32) {
        if !self
            .scarlet_monastery()
            .is_some_and(|s| s.ashbringer_active)
        {
            return;
        }
        let due: Vec<u32> = self.scarlet_monastery_mut().map_or(Vec::new(), |s| {
            for (_, remaining) in &mut s.ashbringer_events {
                *remaining = remaining.saturating_sub(diff_ms);
            }
            let mut due = Vec::new();
            s.ashbringer_events.retain(|(id, remaining)| {
                if *remaining == 0 {
                    due.push(*id);
                    false
                } else {
                    true
                }
            });
            due
        });
        for event in due {
            self.sm_ashbringer_event(event);
        }
    }

    // ------------------------------------------------ instance: zulgurub

    /// `instance_zulgurub::Create` + `GenerateRandomBoss`: `GetGameDay` is `(gameTime + tzOffset) / DAY`
    /// with the default zero offset. Run lazily on the first
    /// instance update (the runs it at instance creation; the
    /// Rust map has no clock until its first tick). `SpawnRandomBoss`
    /// is deactivated (early return) beyond
    /// setting the spawned flag.
    #[allow(clippy::cast_possible_truncation)]
    fn zg_create(&mut self) {
        let day = (self.now_unix / 86_400) as u32;
        let weekmod = ((day - (day % 14)) / 14) % 3;
        if let Some(s) = self.zul_gurub_mut() {
            s.encounter[9] = 15_082 + weekmod;
            // `GenSaveData(m_auiEncounter, 11)` streams slots 0..=11,
            // separator form, no trailing space.
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {}",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7], e[8], e[9], e[10], e[11]
            );
            s.random_boss_spawned = true;
        }
    }

    /// Lazy `Create` carrier: the has no `Update` override,
    /// so the dispatcher arm exists only to run `zg_create` once
    /// (skipped after `Load`, which sets the spawned flag itself).
    pub(super) fn zg_update(&mut self, _diff_ms: u32) {
        if self.now_unix != 0 && !self.zul_gurub().is_some_and(|s| s.random_boss_spawned) {
            self.zg_create();
        }
    }

    /// `instance_zulgurub::IsEncounterInProgress`.
    pub(super) fn zg_is_encounter_in_progress(&self) -> bool {
        self.zul_gurub().is_some_and(|s| {
            s.encounter
                .iter()
                .any(|&v| v == IN_PROGRESS || v == ZG_SPECIAL)
        })
    }

    /// `instance_zulgurub::HandleLoadCreature` : a DONE
    /// encounter drops the just-spawned creature. Returns whether the
    /// encounter was DONE. `u32::MAX` = no respawn: DONE bosses stay
    /// gone (the re-removes them on every respawn; steady state
    /// is identical).
    fn zg_handle_load_creature(&mut self, field: u32, guid: ObjectGuid) -> bool {
        let done = self.zg_get_data(field) == Some(DONE);
        if done {
            // `AddObjectToRemoveList`.
            self.despawn_creature_now(guid, u32::MAX);
        }
        done
    }

    /// `UpdateHakkarPowerStacks`.
    fn zg_update_hakkar_power_stacks(&mut self) {
        let hakkar = self.zul_gurub().map_or(ObjectGuid::EMPTY, |s| s.hakkar);
        if hakkar == ObjectGuid::EMPTY || !self.unit_is_alive(hakkar) {
            return;
        }
        // High priests still standing: encounter slots 0..5.
        let needed = self.zul_gurub().map_or(0, |s| {
            s.encounter[0..5].iter().filter(|&&v| v != DONE).count() as u32
        });
        let current = self
            .aura_holders(hakkar)
            .iter()
            .find(|h| h.spell_id == ZG_SPELL_HAKKAR_POWER)
            .map_or(0, |h| h.stack);
        if needed == current {
            return;
        }
        if needed == 0 {
            self.remove_auras_due_to_spell(hakkar, ZG_SPELL_HAKKAR_POWER);
            return;
        }
        if current == 0 {
            for _ in 0..needed {
                let _ = self.cast_spell(
                    hakkar,
                    ZG_SPELL_HAKKAR_POWER,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        }
        // `set_stack_amount`: the cast loop above doses
        // toward `needed` when the spell stacks (plain
        // refresh otherwise); the stomp governs the
        // end-state stack either way.
        self.set_aura_stack_amount(hakkar, ZG_SPELL_HAKKAR_POWER, needed);
    }

    /// `Thekal_GetUnitThatCanRez`: alive and not
    /// fake-dead. Stand state is byte 0 of `UNIT_FIELD_BYTES_1`
    /// (`UNIT_STAND_STATE_DEAD` = 7).
    fn zg_thekal_unit_that_can_rez(&self) -> Option<ObjectGuid> {
        let (lorkhan, zath, thekal) = self.zul_gurub().map(|s| (s.lorkhan, s.zath, s.thekal))?;
        [lorkhan, zath, thekal].into_iter().find(|&guid| {
            guid != ObjectGuid::EMPTY
                && self.unit_is_alive(guid)
                && (self.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_1) & 0xFF) != 7
        })
    }

    /// `Thekal_GetUnitThatNeedsRez`: alive but
    /// fake-dead.
    fn zg_thekal_unit_that_needs_rez(&self) -> Option<ObjectGuid> {
        let (lorkhan, zath, thekal) = self.zul_gurub().map(|s| (s.lorkhan, s.zath, s.thekal))?;
        [lorkhan, zath, thekal].into_iter().find(|&guid| {
            guid != ObjectGuid::EMPTY
                && self.unit_is_alive(guid)
                && (self.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_1) & 0xFF) == 7
        })
    }

    /// `Thekal_GetUnitCastingRez`: `GetCurrentSpell(CURRENT_GENERIC_SPELL)` reduced to the single
    /// active-cast store.
    fn zg_thekal_unit_casting_rez(&self) -> Option<ObjectGuid> {
        let (lorkhan, zath, thekal) = self.zul_gurub().map(|s| (s.lorkhan, s.zath, s.thekal))?;
        [lorkhan, zath, thekal]
            .into_iter()
            .find(|&guid| self.bot_casting_spell(guid) == Some(ZG_SPELL_THEKAL_RESURRECTION))
    }

    /// `instance_zulgurub::OnCreatureCreate`.
    pub(super) fn zg_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            ZG_NPC_LORKHAN => {
                let done = self.zg_handle_load_creature(ZG_TYPE_THEKAL, guid);
                if let Some(s) = self.zul_gurub_mut() {
                    s.lorkhan = if done { ObjectGuid::EMPTY } else { guid };
                }
            }
            ZG_NPC_ZATH => {
                let done = self.zg_handle_load_creature(ZG_TYPE_THEKAL, guid);
                if let Some(s) = self.zul_gurub_mut() {
                    s.zath = if done { ObjectGuid::EMPTY } else { guid };
                }
            }
            ZG_NPC_THEKAL => {
                let done = self.zg_handle_load_creature(ZG_TYPE_THEKAL, guid);
                if let Some(s) = self.zul_gurub_mut() {
                    s.thekal = if done { ObjectGuid::EMPTY } else { guid };
                }
                self.zg_update_hakkar_power_stacks();
            }
            ZG_NPC_JINDO => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.jindo = guid;
                }
            }
            ZG_NPC_HAKKAR => {
                let done = self.zg_handle_load_creature(ZG_TYPE_HAKKAR, guid);
                if let Some(s) = self.zul_gurub_mut() {
                    s.hakkar = if done { ObjectGuid::EMPTY } else { guid };
                }
                self.zg_update_hakkar_power_stacks();
            }
            ZG_NPC_VENOXIS => {
                let _ = self.zg_handle_load_creature(ZG_TYPE_VENOXIS, guid);
                self.zg_update_hakkar_power_stacks();
            }
            ZG_NPC_ARLOKK => {
                let _ = self.zg_handle_load_creature(ZG_TYPE_ARLOKK, guid);
                self.zg_update_hakkar_power_stacks();
            }
            ZG_NPC_MARLI => {
                let _ = self.zg_handle_load_creature(ZG_TYPE_MARLI, guid);
                // Stores Marli unconditionally , even
                // when the DONE check just despawned her.
                if let Some(s) = self.zul_gurub_mut() {
                    s.marli = guid;
                }
                self.zg_update_hakkar_power_stacks();
            }
            ZG_NPC_JEKLIK => {
                self.zg_update_hakkar_power_stacks();
            }
            ZG_NPC_RAZZASHI_SKITTERER
            | ZG_NPC_RAZZASHI_VENOMBROOD
            | ZG_NPC_HAKARI_SHADOWCASTER
            | ZG_NPC_RAZZASHI_BROODWIDOW => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.marli_trash.push(guid);
                }
            }
            ZG_NPC_GAHZRANKA => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.gahzranka = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_zulgurub::OnCreatureDeath`.
    pub(super) fn zg_on_creature_death(&mut self, victim: ObjectGuid) {
        let Some(entry) = self.object_entry(victim) else {
            return;
        };
        // `BOSS_GRILEK..BOSS_WUSHOOLAY`.
        if (15_082..=15_085).contains(&entry) {
            self.zg_set_data(ZG_TYPE_RANDOM_BOSS, DONE);
        }
        if entry == ZG_NPC_NIGHTMARE_ILLUSION {
            // `forced_despawn(3000)` delay has no helper;
            // `SetRespawnTime(345600000)` ~= never, hence
            // `u32::MAX`.
            self.despawn_creature_now(victim, u32::MAX);
        }
    }

    /// `instance_zulgurub::SetData`.
    #[allow(clippy::too_many_lines)] // one SetData/Update port
    pub(super) fn zg_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            ZG_TYPE_HAKKAR_POWER => {
                self.zg_update_hakkar_power_stacks();
            }
            ZG_TYPE_ARLOKK => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[0] = data;
                }
            }
            ZG_TYPE_JEKLIK => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[1] = data;
                }
            }
            ZG_TYPE_VENOXIS => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[2] = data;
                }
            }
            ZG_TYPE_MARLI => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[3] = data;
                }
                if data == IN_PROGRESS {
                    let marli = self.zul_gurub().map_or(ObjectGuid::EMPTY, |s| s.marli);
                    let Some(victim) = self.unit_victim(marli) else {
                        return true;
                    };
                    let trash: Vec<ObjectGuid> = self
                        .zul_gurub()
                        .map_or(Vec::new(), |s| s.marli_trash.clone());
                    for guid in trash {
                        // Map 309 / zone 1977 / area 3379
                        // (`instance_zulgurub.cpp:181`, S19e).
                        let placed = self.object_position(guid).is_some_and(|p| {
                            self.map_id == 309 && self.zone_area_at(p) == (1977, 3379)
                        });
                        if placed && self.unit_is_alive(guid) && !self.ai_in_combat(guid) {
                            self.enter_combat(guid, victim);
                        }
                    }
                }
            }
            ZG_TYPE_THEKAL => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[4] = data;
                }
            }
            ZG_TYPE_THEKAL_DEATH_TIME => {
                // `data == SPECIAL` stores `sWorld.GetGameTime`
                // , truncated into the u32 slot as in
                // the; `now_unix` is the same epoch-second clock.
                let value = if data == ZG_SPECIAL {
                    self.now_unix as u32
                } else {
                    data
                };
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[5] = value;
                }
            }
            ZG_TYPE_THEKAL_REZ_TIME => {
                let value = if data == ZG_SPECIAL {
                    self.now_unix as u32
                } else {
                    data
                };
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[6] = value;
                }
            }
            ZG_TYPE_OHGAN => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[7] = data;
                }
            }
            ZG_TYPE_HAKKAR => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[8] = data;
                }
            }
            ZG_TYPE_RANDOM_BOSS => {
                // `data == 0` re-rolls from the active edge boss event
                // (`instance_zulgurub.cpp:209-219`, S19e).
                if data == 0 {
                    let pick = if self.game_event_active(29) {
                        ZG_BOSS_GRILEK
                    } else if self.game_event_active(30) {
                        ZG_BOSS_HAZZARAH
                    } else if self.game_event_active(31) {
                        ZG_BOSS_RENATAKI
                    } else if self.game_event_active(32) {
                        ZG_BOSS_WUSHOOLAY
                    } else {
                        0
                    };
                    if pick != 0
                        && let Some(s) = self.zul_gurub_mut()
                    {
                        s.encounter[9] = pick;
                    }
                } else if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[9] = data;
                }
            }
            ZG_TYPE_JINDO => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[10] = data;
                }
            }
            ZG_TYPE_GAHZRANKA => {
                if let Some(s) = self.zul_gurub_mut() {
                    s.encounter[11] = data;
                }
            }
            _ => return false,
        }
        if data == DONE
            && let Some(s) = self.zul_gurub_mut()
        {
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {}",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7], e[8], e[9], e[10], e[11]
            );
        }
        true
    }

    /// `instance_zulgurub::GetData`.
    pub(super) fn zg_get_data(&self, field: u32) -> Option<u32> {
        let s = self.zul_gurub()?;
        match field {
            ZG_TYPE_ARLOKK => Some(s.encounter[0]),
            ZG_TYPE_JEKLIK => Some(s.encounter[1]),
            ZG_TYPE_VENOXIS => Some(s.encounter[2]),
            ZG_TYPE_MARLI => Some(s.encounter[3]),
            ZG_TYPE_THEKAL => Some(s.encounter[4]),
            ZG_TYPE_THEKAL_DEATH_TIME => Some(s.encounter[5]),
            ZG_TYPE_THEKAL_REZ_TIME => Some(s.encounter[6]),
            ZG_TYPE_OHGAN => Some(s.encounter[7]),
            ZG_TYPE_HAKKAR => Some(s.encounter[8]),
            ZG_TYPE_RANDOM_BOSS => {
                let v = s.encounter[9];
                // Range `15080..=15085` ; the boss
                // entries proper are `15082..=15085`.
                if (15_080..=15_085).contains(&v) {
                    Some(v)
                } else {
                    Some(0)
                }
            }
            ZG_TYPE_JINDO => Some(s.encounter[10]),
            ZG_TYPE_GAHZRANKA => Some(s.encounter[11]),
            _ => None,
        }
    }

    /// `instance_zulgurub::GetData64`.
    pub(super) fn zg_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        // `DATA_THEKAL_NEED_REZ` resolves a unit, not a stored GUID.
        if field == ZG_DATA_THEKAL_NEED_REZ {
            return self.zg_thekal_unit_that_needs_rez();
        }
        let guid = match field {
            ZG_DATA_LORKHAN => self.zul_gurub().map_or(ObjectGuid::EMPTY, |s| s.lorkhan),
            ZG_DATA_ZATH => self.zul_gurub().map_or(ObjectGuid::EMPTY, |s| s.zath),
            ZG_DATA_THEKAL => self.zul_gurub().map_or(ObjectGuid::EMPTY, |s| s.thekal),
            ZG_DATA_JINDO => self.zul_gurub().map_or(ObjectGuid::EMPTY, |s| s.jindo),
            ZG_DATA_HAKKAR => self.zul_gurub().map_or(ObjectGuid::EMPTY, |s| s.hakkar),
            ZG_DATA_GAHZRANKA => self.zul_gurub().map_or(ObjectGuid::EMPTY, |s| s.gahzranka),
            _ => return None,
        };
        if guid.is_empty() { None } else { Some(guid) }
    }

    /// `instance_zulgurub::CheckConditionCriteriaMeet`.
    /// `player`/`source` are unused by the body.
    pub(super) fn zg_check_condition(&self, map_id: u32, condition_id: u32) -> bool {
        // `MAP_ZUL_GURUB`.
        if map_id != 309 {
            return false;
        }
        match condition_id {
            // Thekal encounter: a unit that can rez exists.
            1 => self.zg_thekal_unit_that_can_rez().is_some(),
            // Thekal encounter: a unit needs rez, none is casting
            // it, and both stored times are 10s past.
            2 => {
                let (death, rez) = self
                    .zul_gurub()
                    .map_or((0, 0), |s| (s.encounter[5], s.encounter[6]));
                self.zg_thekal_unit_that_needs_rez().is_some()
                    && self.zg_thekal_unit_casting_rez().is_none()
                    && u64::from(death) + 10 < self.now_unix
                    && u64::from(rez) + 10 < self.now_unix
            }
            _ => false,
        }
    }

    /// `instance_zulgurub::Save`.
    pub(super) fn zg_save(&self) -> Option<String> {
        self.zul_gurub().map(|s| s.save_string.clone())
    }

    /// `instance_zulgurub::Load` . `LoadSaveData` streams
    /// slots 0..=11 and leaves slot 12 untouched; the `IN_PROGRESS`
    /// sweep covers all 13 slots.
    pub(super) fn zg_load(&mut self, data: &str) {
        let mut loaded = [0u32; 12];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        if let Some(s) = self.zul_gurub_mut() {
            s.encounter[0..12].copy_from_slice(&loaded);
            for value in &mut s.encounter {
                if *value == IN_PROGRESS {
                    *value = 0; // NOT_STARTED
                }
            }
            // `SpawnRandomBoss` is deactivated (early return).
            s.random_boss_spawned = true;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {}",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7], e[8], e[9], e[10], e[11]
            );
        }
    }

    // ------------------------------------------------ instance: uldaman

    /// `instance_uldaman::OnCreatureCreate`.
    pub(super) fn uld_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            ULD_NPC_STONE_KEEPER => {
                if let Some(s) = self.uldaman_mut() {
                    if !s.stone_keeper.contains(&guid) {
                        s.stone_keeper.push(guid);
                    }
                }
                if self.uldaman().map_or(0, |s| {
                    s.encounter[ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS as usize]
                }) != DONE
                {
                    self.uld_apply_refreeze(guid);
                    self.uld_respawn_minion(guid);
                }
            }
            ULD_NPC_EARTHEN_CUSTODIAN | ULD_NPC_EARTHEN_HALLSHAPER => {
                if let Some(s) = self.uldaman_mut() {
                    if !s.archaedas_wall_minions.contains(&guid) {
                        s.archaedas_wall_minions.push(guid);
                    }
                }
                if self
                    .uldaman()
                    .map_or(0, |s| s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize])
                    != DONE
                {
                    self.uld_apply_refreeze(guid);
                    self.uld_respawn_minion(guid);
                }
            }
            ULD_NPC_EARTHEN_GUARDIAN => {
                if let Some(s) = self.uldaman_mut() {
                    if !s.earthen_guardian.contains(&guid) {
                        s.earthen_guardian.push(guid);
                    }
                }
                if self
                    .uldaman()
                    .map_or(0, |s| s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize])
                    != DONE
                {
                    self.uld_apply_refreeze(guid);
                    self.uld_respawn_minion(guid);
                }
            }
            ULD_NPC_IRONAYA => {
                if let Some(s) = self.uldaman_mut() {
                    s.ironaya = guid;
                }
                if self.uldaman().map_or(0, |s| {
                    s.encounter[ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR as usize]
                }) != DONE
                {
                    self.uld_set_frozen_state(guid);
                }
            }
            ULD_NPC_VAULT_WARDER => {
                // Only take the ones inside the Archaedas room.
                let near_room = self.object_position(guid).is_some_and(|p| {
                    crate::visibility::dist2d(p, Position::new(104.0, 272.0, 0.0, 0.0)) <= 35.0
                });
                if near_room {
                    if let Some(s) = self.uldaman_mut() {
                        if !s.vault_warder.contains(&guid) {
                            s.vault_warder.push(guid);
                        }
                    }
                    if self
                        .uldaman()
                        .map_or(0, |s| s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize])
                        != DONE
                    {
                        self.uld_apply_refreeze(guid);
                        self.uld_respawn_minion(guid);
                    }
                } else if let Some(s) = self.uldaman_mut() {
                    if !s.vault_warder_furniture.contains(&guid) {
                        s.vault_warder_furniture.push(guid);
                    }
                }
            }
            ULD_NPC_ARCHAEDAS => {
                if let Some(s) = self.uldaman_mut() {
                    s.archaedas = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_uldaman::OnObjectCreate`.
    pub(super) fn uld_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            ULD_GO_ALTAR_ARCHAEDAS => {
                if let Some(s) = self.uldaman_mut() {
                    s.altar_of_archaedas = guid;
                }
            }
            ULD_GO_ALTAR_KEEPERS => {
                if let Some(s) = self.uldaman_mut() {
                    s.altar_of_the_keeper = guid;
                }
            }
            ULD_GO_ALTAR_OF_THE_KEEPER_TEMPLE_DOOR => {
                if let Some(s) = self.uldaman_mut() {
                    s.altar_of_the_keeper_temple_door = guid;
                }
                if self.uldaman().map_or(0, |s| {
                    s.encounter[ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS as usize]
                }) == DONE
                {
                    self.use_door(guid);
                }
            }
            ULD_GO_ARCHAEDAS_TEMPLE_DOOR => {
                if let Some(s) = self.uldaman_mut() {
                    s.archaedas_temple_door = guid;
                }
                if self
                    .uldaman()
                    .map_or(0, |s| s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize])
                    == DONE
                {
                    self.use_door(guid);
                }
            }
            ULD_GO_ANCIENT_VAULT_DOOR => {
                // `set_go_state(GO_STATE_READY)` + `SetUInt32Value(flags, 33)`: direct writes, then a DONE-gated open.
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    GO_STATE_READY,
                );
                let _ = self.object_set_field(guid, u32::from(offsets::GAMEOBJECT_FLAGS), 33);
                if let Some(s) = self.uldaman_mut() {
                    s.ancient_vault_door = guid;
                }
                if self
                    .uldaman()
                    .map_or(0, |s| s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize])
                    == DONE
                {
                    self.use_door(guid);
                }
            }
            ULD_GO_IRONAYA_SEAL_DOOR => {
                if let Some(s) = self.uldaman_mut() {
                    s.ironaya_seal_door = guid;
                }
                if self.uldaman().map_or(0, |s| {
                    s.encounter[ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR as usize]
                }) == DONE
                {
                    self.use_door(guid);
                }
            }
            // Stores the keystone guid but never reads it; not
            // mirrored. `SetUInt32Value(GAMEOBJECT_FLAGS,
            // GO_FLAG_INTERACT_COND)` overwrites the flags
            // word when the Ironaya door encounter is DONE.
            ULD_GO_KEYSTONE
                if self.uldaman().map_or(0, |s| {
                    s.encounter[ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR as usize]
                }) == DONE =>
            {
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    ULD_GO_FLAG_INTERACT_COND,
                );
            }
            _ => {}
        }
    }

    /// `instance_uldaman::SetFrozenState`.
    fn uld_set_frozen_state(&mut self, guid: ObjectGuid) {
        if !self.creatures.contains_key(&guid) {
            return;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags | ULD_UNIT_FLAG_FROZEN,
        );
        self.remove_all_auras(guid);
        if self
            .aura_holders(guid)
            .iter()
            .any(|h| h.spell_id == ULD_SPELL_STONED)
        {
            return;
        }
        let _ = self.cast_spell(
            guid,
            ULD_SPELL_STONED,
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

    /// `instance_uldaman::SetUnFrozenState`.
    fn uld_set_unfrozen_state(&mut self, guid: ObjectGuid) {
        if !self.creatures.contains_key(&guid) {
            return;
        }
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            flags & !ULD_UNIT_FLAG_FROZEN,
        );
        if self
            .aura_holders(guid)
            .iter()
            .any(|h| h.spell_id == ULD_SPELL_STONED)
        {
            self.remove_auras_due_to_spell(guid, ULD_SPELL_STONED);
        }
    }

    /// `instance_uldaman::RespawnMinion`.
    fn uld_respawn_minion(&mut self, guid: ObjectGuid) {
        let Some(c) = self.creatures.get(&guid) else {
            return;
        };
        // `has_flag(IMMUNE_TO_PLAYER | IMMUNE_TO_NPC)`: nonzero when either immune bit is set (`Object::HasFlag`).
        if c.unit.is_alive()
            && self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
                & (ULD_UNIT_FLAG_IMMUNE_TO_PLAYER | ULD_UNIT_FLAG_IMMUNE_TO_NPC)
                != 0
        {
            return;
        }
        // Kill + immediate respawn through the normal spawn path; the
        // immune bits go back on at re-create via the refreeze mark
        // (`Respawn` + `SetFlag` is synchronous; the Rust return
        // lands on a later tick — recorded in).
        if let Some(s) = self.uldaman_mut() {
            s.minions_to_refreeze.push((guid, false));
        }
        self.despawn_creature_now(guid, 0);
    }

    /// Re-apply the frozen flags a force-respawned minion lost in
    /// materialization (see `uld_respawn_minion`).
    fn uld_apply_refreeze(&mut self, guid: ObjectGuid) {
        let full = self.uldaman_mut().and_then(|s| {
            s.minions_to_refreeze
                .iter()
                .position(|(g, _)| *g == guid)
                .map(|i| s.minions_to_refreeze.remove(i).1)
        });
        match full {
            Some(true) => self.uld_set_frozen_state(guid),
            Some(false) => {
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags | ULD_UNIT_FLAG_IMMUNE_TO_PLAYER | ULD_UNIT_FLAG_IMMUNE_TO_NPC,
                );
            }
            None => {}
        }
    }

    /// `instance_uldaman::DespawnMinion`.
    fn uld_despawn_minion(&mut self, guid: ObjectGuid) {
        // `set_death_state(JUST_DIED)` + `RemoveCorpse` collapses into
        // `despawn_creature_now` (zf precedent); the dead/missing gate is kept.
        if self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive()) {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `instance_uldaman::SetData64`. Type ids are-magic
    /// (no header names): 0 = Ironaya's waker (stores the
    /// player guid), 1 = unfreeze this creature ,
    /// 2 = freeze this creature. No `instance_set_data64` dispatcher exists
    /// yet; the integrator wires this method to one.
    pub(crate) fn uld_set_data64(&mut self, field: u32, data: ObjectGuid) -> bool {
        match field {
            0 => {
                if let Some(s) = self.uldaman_mut() {
                    s.who_woke_ironaya = data;
                }
            }
            1 => {
                if self.creatures.contains_key(&data) {
                    self.uld_set_unfrozen_state(data);
                }
            }
            2 => {
                if self.creatures.contains_key(&data) {
                    self.uld_set_frozen_state(data);
                }
            }
            _ => return false,
        }
        true
    }

    /// `instance_uldaman::GetData64` . Vector indexing
    /// is bounds-guarded here (no panics); `return 0`
    /// for unset becomes `None`.
    pub(super) fn uld_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.uldaman()?;
        let guid = match field {
            // `uiWhoWokeIronayaGUID`.
            0 => s.who_woke_ironaya,
            // `vVaultWarder[0]` / `[1]`.
            1 => s.vault_warder.first().copied().unwrap_or(ObjectGuid::EMPTY),
            2 => s.vault_warder.get(1).copied().unwrap_or(ObjectGuid::EMPTY),
            // `vEarthenGuardian[0..5]`.
            5 => s
                .earthen_guardian
                .first()
                .copied()
                .unwrap_or(ObjectGuid::EMPTY),
            6 => s
                .earthen_guardian
                .get(1)
                .copied()
                .unwrap_or(ObjectGuid::EMPTY),
            7 => s
                .earthen_guardian
                .get(2)
                .copied()
                .unwrap_or(ObjectGuid::EMPTY),
            8 => s
                .earthen_guardian
                .get(3)
                .copied()
                .unwrap_or(ObjectGuid::EMPTY),
            9 => s
                .earthen_guardian
                .get(4)
                .copied()
                .unwrap_or(ObjectGuid::EMPTY),
            10 => s
                .earthen_guardian
                .get(5)
                .copied()
                .unwrap_or(ObjectGuid::EMPTY),
            // `uiArchaedasGUID`.
            11 => s.archaedas,
            // `vVaultWarderFurniture[0]` / `[1]`.
            12 => s
                .vault_warder_furniture
                .first()
                .copied()
                .unwrap_or(ObjectGuid::EMPTY),
            13 => s
                .vault_warder_furniture
                .get(1)
                .copied()
                .unwrap_or(ObjectGuid::EMPTY),
            _ => return None,
        };
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_uldaman::SetData` . Returns true when the
    /// instance script owns the field (exemplar convention; the C++ itself
    /// returns void).
    #[allow(clippy::too_many_lines)] // one SetData/Update port
    pub(super) fn uld_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR => {
                if data == DONE {
                    if let Some(s) = self.uldaman_mut() {
                        s.keystone_check = true;
                        s.encounter[ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR as usize] = data;
                    }
                }
            }
            ULD_DATA_KEEPERS_ALTAR => {
                if data == IN_PROGRESS {
                    let altar = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.altar_of_the_keeper);
                    if altar != ObjectGuid::EMPTY {
                        let _ = self.object_set_field(
                            altar,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_ACTIVE,
                        );
                    }
                } else if data == ULD_NOT_STARTED {
                    let altar = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.altar_of_the_keeper);
                    if altar != ObjectGuid::EMPTY {
                        let _ = self.object_set_field(
                            altar,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                    }
                }
            }
            ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS => match data {
                DONE => {
                    if let Some(s) = self.uldaman_mut() {
                        s.encounter[ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS as usize] = data;
                    }
                    let door = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.altar_of_the_keeper_temple_door);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                    }
                }
                IN_PROGRESS => {
                    if let Some(s) = self.uldaman_mut() {
                        s.encounter[ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS as usize] = data;
                    }
                    // Check the list of Stone Keepers created at instance
                    // creation.
                    let keepers = self
                        .uldaman()
                        .map_or(Vec::new(), |s| s.stone_keeper.clone());
                    let mut target = ObjectGuid::EMPTY;
                    let mut encounter_done = true;
                    for guid in keepers {
                        let Some(c) = self.creatures.get(&guid) else {
                            continue;
                        };
                        if !c.unit.is_alive() {
                            continue;
                        }
                        // Do nothing if one is already alive and awaken.
                        if self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
                            & (ULD_UNIT_FLAG_IMMUNE_TO_PLAYER | ULD_UNIT_FLAG_IMMUNE_TO_NPC)
                            == 0
                        {
                            target = ObjectGuid::EMPTY;
                            encounter_done = false;
                            break;
                        }
                        // Save a creature that can be awaken for later.
                        if target.is_empty() {
                            target = guid;
                        }
                    }
                    if !target.is_empty() {
                        encounter_done = false;
                        // Creature becomes alive.
                        self.uld_set_unfrozen_state(target);
                        // `SetFactionTemporary(470,
                        // TEMPFACTION_RESTORE_RESPAWN |
                        // TEMPFACTION_RESTORE_COMBAT_STOP)`
                        // (`instance_uldaman.cpp:333`) via the S6
                        // temporary-faction stage.
                        self.set_faction_temporary(
                            target,
                            470,
                            crate::state::TEMPFACTION_RESTORE_RESPAWN
                                | crate::state::TEMPFACTION_RESTORE_COMBAT_STOP,
                        );
                        // `SelectNearestTarget(80.0f)` reduced
                        // to the nearest living player (hostile pets/NPCs
                        // not considered); no victim means FAIL.
                        let target_pos = self.object_position(target);
                        let victim = target_pos.and_then(|pos| {
                            self.players
                                .keys()
                                .copied()
                                .filter(|p| self.unit_is_alive(*p))
                                .filter_map(|p| {
                                    self.object_position(p)
                                        .map(|pp| (p, crate::visibility::dist3d(pp, pos)))
                                })
                                .filter(|(_, d)| *d <= 80.0)
                                .min_by(|a, b| a.1.total_cmp(&b.1))
                                .map(|(p, _)| p)
                        });
                        match victim {
                            Some(v) => self.enter_combat(target, v),
                            None => {
                                self.uld_set_data(ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS, ULD_FAIL);
                            }
                        }
                    }
                    if encounter_done {
                        self.uld_set_data(ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS, DONE);
                    }
                }
                ULD_FAIL => {
                    if let Some(s) = self.uldaman_mut() {
                        s.encounter[ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS as usize] = data;
                    }
                    let keepers = self
                        .uldaman()
                        .map_or(Vec::new(), |s| s.stone_keeper.clone());
                    for guid in keepers {
                        let Some(c) = self.creatures.get(&guid) else {
                            continue;
                        };
                        let refreeze = !c.unit.is_alive()
                            || self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
                                & (ULD_UNIT_FLAG_IMMUNE_TO_PLAYER | ULD_UNIT_FLAG_IMMUNE_TO_NPC)
                                == 0;
                        if refreeze {
                            // `Respawn` + `SetFrozenState` (cpp
                            // 355-366), via the refreeze mark.
                            if let Some(s) = self.uldaman_mut() {
                                s.minions_to_refreeze.push((guid, true));
                            }
                            self.despawn_creature_now(guid, 0);
                        }
                    }
                }
                _ => {
                    if let Some(s) = self.uldaman_mut() {
                        s.encounter[ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS as usize] = data;
                    }
                }
            },
            ULD_DATA_ANCIENT_DOOR => {
                if data == DONE {
                    // Archaedas defeated: re-open the entrance, open the vault.
                    let temple = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.archaedas_temple_door);
                    if temple != ObjectGuid::EMPTY {
                        self.use_door(temple);
                    }
                    let vault = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.ancient_vault_door);
                    if vault != ObjectGuid::EMPTY {
                        self.use_door(vault);
                    }
                } else if data == ULD_FAIL {
                    let temple = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.archaedas_temple_door);
                    if temple != ObjectGuid::EMPTY {
                        self.use_door(temple);
                    }
                    // `RemoveFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`.
                    if temple != ObjectGuid::EMPTY {
                        let flags = self.object_get_field(temple, offsets::GAMEOBJECT_FLAGS);
                        let _ = self.object_set_field(
                            temple,
                            u32::from(offsets::GAMEOBJECT_FLAGS),
                            flags & !ULD_GO_FLAG_NO_INTERACT,
                        );
                    }
                } else if data == IN_PROGRESS {
                    // `DoResetDoor` closes; `use_door` only opens,
                    // so write READY when ACTIVE (sch precedent).
                    let temple = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.archaedas_temple_door);
                    if temple != ObjectGuid::EMPTY && self.go_state(temple) == GO_STATE_ACTIVE {
                        let _ = self.object_set_field(
                            temple,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                    }
                    // `SetFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`.
                    if temple != ObjectGuid::EMPTY {
                        let flags = self.object_get_field(temple, offsets::GAMEOBJECT_FLAGS);
                        let _ = self.object_set_field(
                            temple,
                            u32::from(offsets::GAMEOBJECT_FLAGS),
                            flags | ULD_GO_FLAG_NO_INTERACT,
                        );
                    }
                }
            }
            ULD_DATA_ARCHAEDAS_ALTAR => {
                if data == IN_PROGRESS {
                    let altar = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.altar_of_archaedas);
                    if altar != ObjectGuid::EMPTY {
                        let _ = self.object_set_field(
                            altar,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_ACTIVE,
                        );
                    }
                } else if data == ULD_NOT_STARTED {
                    let altar = self
                        .uldaman()
                        .map_or(ObjectGuid::EMPTY, |s| s.altar_of_archaedas);
                    if altar != ObjectGuid::EMPTY {
                        let _ = self.object_set_field(
                            altar,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                    }
                }
            }
            ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS => {
                match data {
                    IN_PROGRESS => {
                        // Event is started.
                        let current = self
                            .uldaman()
                            .map_or(0, |s| s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize]);
                        if current == IN_PROGRESS {
                            // Wake a wall minion (only the first one found).
                            let archaedas =
                                self.uldaman().map_or(ObjectGuid::EMPTY, |s| s.archaedas);
                            if !archaedas.is_empty() {
                                let minions = self
                                    .uldaman()
                                    .map_or(Vec::new(), |s| s.archaedas_wall_minions.clone());
                                for guid in minions {
                                    let frozen_awakeable = self
                                        .creatures
                                        .get(&guid)
                                        .is_some_and(|c| c.unit.is_alive())
                                        && self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
                                            & (ULD_UNIT_FLAG_IMMUNE_TO_PLAYER
                                                | ULD_UNIT_FLAG_IMMUNE_TO_NPC)
                                            != 0;
                                    if !frozen_awakeable {
                                        continue;
                                    }
                                    let _ = self.cast_spell(
                                        archaedas,
                                        ULD_SPELL_AWAKEN_EARTHEN_DWARF,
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
                                    // `RemoveFlag(IMMUNE_TO_PLAYER |
                                    // IMMUNE_TO_NPC | NOT_SELECTABLE)`.
                                    let flags =
                                        self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                                    let _ = self.object_set_field(
                                        guid,
                                        u32::from(offsets::UNIT_FIELD_FLAGS),
                                        flags & !ULD_UNIT_FLAG_FROZEN,
                                    );
                                    break;
                                }
                            }
                        } else {
                            if self.uldaman().map_or(0, |s| {
                                s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize]
                            }) != DONE
                            {
                                self.uld_set_data(ULD_DATA_ANCIENT_DOOR, IN_PROGRESS);
                            }
                            let archaedas =
                                self.uldaman().map_or(ObjectGuid::EMPTY, |s| s.archaedas);
                            if self
                                .creatures
                                .get(&archaedas)
                                .is_some_and(|c| c.unit.is_alive())
                                && self.object_get_field(archaedas, offsets::UNIT_FIELD_FLAGS)
                                    & (ULD_UNIT_FLAG_IMMUNE_TO_PLAYER | ULD_UNIT_FLAG_IMMUNE_TO_NPC)
                                    != 0
                            {
                                let _ = self.cast_spell(
                                    archaedas,
                                    ULD_SPELL_ARCHAEDAS_AWAKEN,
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
                                self.uld_set_unfrozen_state(archaedas);
                            }
                        }
                        if let Some(s) = self.uldaman_mut() {
                            s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize] = data;
                        }
                    }
                    ULD_NOT_STARTED => {
                        // Archaedas reaches his spawn point: respawn any
                        // aggroed wall minions via `uld_respawn_minion`
                        // (`instance_uldaman.cpp:197-209`). The
                        // `RemoveCorpse` half is an oracle no-op
                        // (`RespawnMinion`: `SetDeathState(JUST_DIED)` first,
                        // so the `CORPSE` guard at `Creature.cpp:263` never
                        // fires); narrowed, owner uldaman lane.
                        let minions = self
                            .uldaman()
                            .map_or(Vec::new(), |s| s.archaedas_wall_minions.clone());
                        for guid in minions {
                            self.uld_respawn_minion(guid);
                        }
                        let warders = self
                            .uldaman()
                            .map_or(Vec::new(), |s| s.vault_warder.clone());
                        for guid in warders {
                            self.uld_respawn_minion(guid);
                        }
                        let guardians = self
                            .uldaman()
                            .map_or(Vec::new(), |s| s.earthen_guardian.clone());
                        for guid in guardians {
                            self.uld_respawn_minion(guid);
                        }
                        // Furniture: respawn when despawned.
                        let furniture = self
                            .uldaman()
                            .map_or(Vec::new(), |s| s.vault_warder_furniture.clone());
                        for guid in furniture {
                            // `Respawn` when `IsDespawned`: a dead
                            // furniture warder re-materializes fresh; a
                            // guid absent entirely is already on the
                            // normal respawn path.
                            if self
                                .creatures
                                .get(&guid)
                                .is_some_and(|c| !c.unit.is_alive())
                            {
                                self.despawn_creature_now(guid, 0);
                            }
                        }
                        let archaedas = self.uldaman().map_or(ObjectGuid::EMPTY, |s| s.archaedas);
                        if !archaedas.is_empty() {
                            self.uld_set_frozen_state(archaedas);
                        }
                        if let Some(s) = self.uldaman_mut() {
                            s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize] = data;
                        }
                    }
                    ULD_FAIL => {
                        if let Some(s) = self.uldaman_mut() {
                            s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize] = data;
                        }
                        // Open the temple door.
                        self.uld_set_data(ULD_DATA_ANCIENT_DOOR, ULD_FAIL);
                    }
                    DONE => {
                        if let Some(s) = self.uldaman_mut() {
                            s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize] = data;
                        }
                        // Remove anything that isn't dead.
                        let minions = self
                            .uldaman()
                            .map_or(Vec::new(), |s| s.archaedas_wall_minions.clone());
                        for guid in minions {
                            self.uld_despawn_minion(guid);
                        }
                        let warders = self
                            .uldaman()
                            .map_or(Vec::new(), |s| s.vault_warder.clone());
                        for guid in warders {
                            self.uld_despawn_minion(guid);
                        }
                        let guardians = self
                            .uldaman()
                            .map_or(Vec::new(), |s| s.earthen_guardian.clone());
                        for guid in guardians {
                            self.uld_despawn_minion(guid);
                        }
                        // Furniture: respawn when despawned.
                        let furniture = self
                            .uldaman()
                            .map_or(Vec::new(), |s| s.vault_warder_furniture.clone());
                        for guid in furniture {
                            if self
                                .creatures
                                .get(&guid)
                                .is_some_and(|c| !c.unit.is_alive())
                            {
                                self.despawn_creature_now(guid, 0);
                            }
                        }
                        // Open the Vault door.
                        self.uld_set_data(ULD_DATA_ANCIENT_DOOR, DONE);
                        // `SummonGameObject(141979, 153.39, 289.091,
                        // -52.226_2, 2.687_81, ...)` : no temp
                        // gameobject summon helper on `Map` yet
                        // (recorded in).
                    }
                    _ => {
                        if let Some(s) = self.uldaman_mut() {
                            s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize] = data;
                        }
                    }
                }
            }
            _ => return false,
        }
        // Save shape : refresh only for encounter fields
        // set DONE, separator form (no trailing space, like bfd).
        if field < ULD_ULDAMAN_MAX_ENCOUNTER
            && data == DONE
            && let Some(s) = self.uldaman_mut()
        {
            let e = s.encounter;
            s.save_string = format!("{} {} {}", e[0], e[1], e[2]);
        }
        true
    }

    /// `instance_uldaman::IsEncounterInProgress`.
    pub(super) fn uld_is_encounter_in_progress(&self) -> bool {
        self.uldaman()
            .is_some_and(|s| s.encounter.contains(&IN_PROGRESS))
    }

    /// `instance_uldaman::GetData`.
    pub(super) fn uld_get_data(&self, field: u32) -> Option<u32> {
        let s = self.uldaman()?;
        match field {
            ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR => {
                Some(s.encounter[ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR as usize])
            }
            ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS => {
                Some(s.encounter[ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS as usize])
            }
            ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS => {
                Some(s.encounter[ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS as usize])
            }
            _ => None,
        }
    }

    /// `instance_uldaman::Save`.
    pub(super) fn uld_save(&self) -> Option<String> {
        self.uldaman().map(|s| s.save_string.clone())
    }

    /// `instance_uldaman::Load` . The C++ null `chrIn`
    /// check has no Rust equivalent (`&str` is never null). Any stored
    /// value that is not DONE loads as `NOT_STARTED`.
    pub(super) fn uld_load(&mut self, data: &str) {
        let mut loaded = [0u32; ULD_ULDAMAN_MAX_ENCOUNTER as usize];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value != DONE {
                *value = ULD_NOT_STARTED;
            }
        }
        if let Some(s) = self.uldaman_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!("{} {} {}", e[0], e[1], e[2]);
        }
    }

    /// `instance_uldaman::Update`.
    pub(super) fn uld_update(&mut self, diff_ms: u32) {
        if !self.uldaman().is_some_and(|s| s.keystone_check) {
            return;
        }
        let timer = self.uldaman().map_or(0, |s| s.ironaya_seal_door_timer_ms);
        if timer <= diff_ms {
            let ironaya = self.uldaman().map_or(ObjectGuid::EMPTY, |s| s.ironaya);
            if !self.creatures.contains_key(&ironaya) {
                return;
            }
            self.uld_set_unfrozen_state(ironaya);
            // `set_faction_template_id(415)` : Ironaya's combat
            // faction (literal, not a header enum).
            let _ =
                self.object_set_field(ironaya, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 415);
            let door = self
                .uldaman()
                .map_or(ObjectGuid::EMPTY, |s| s.ironaya_seal_door);
            if door != ObjectGuid::EMPTY {
                self.use_door(door);
            }
            if let Some(s) = self.uldaman_mut() {
                s.keystone_check = false;
            }
        } else if let Some(s) = self.uldaman_mut() {
            s.ironaya_seal_door_timer_ms -= diff_ms;
        }
    }

    // ------------------------------------------------ instance: sunken temple

    /// `instance_sunken_temple::OnObjectCreate` (C++ lines 203-246).
    pub(super) fn st_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            ST_GO_JAMMALAN_BARRIER => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.jammalan_barrier = guid;
                }
                if self.st_get_data(ST_TYPE_PROTECTORS) == Some(DONE) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            ST_GO_IDOL_OF_HAKKAR => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.idol_hakkar = guid;
                }
                // `SetFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`.
                let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    flags | ST_GO_FLAG_NO_INTERACT,
                );
            }
            ST_GO_ATALAI_STATUE_1 => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.statue_guids[0] = guid;
                }
            }
            ST_GO_ATALAI_STATUE_2 => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.statue_guids[1] = guid;
                }
            }
            ST_GO_ATALAI_STATUE_3 => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.statue_guids[2] = guid;
                }
            }
            ST_GO_ATALAI_STATUE_4 => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.statue_guids[3] = guid;
                }
            }
            ST_GO_ATALAI_STATUE_5 => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.statue_guids[4] = guid;
                }
            }
            ST_GO_ATALAI_STATUE_6 => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.statue_guids[5] = guid;
                }
            }
            ST_GO_ATALAI_LIGHT_BIG => {
                // First free slot by occupancy count.
                let count = self.sunken_temple().map_or(0, |s| {
                    s.big_light_guids
                        .iter()
                        .filter(|g| !g.is_empty() && **g != guid)
                        .count()
                });
                // Guarded index: a 7th distinct light (OOB write)
                // is dropped instead of panicking.
                if count < ST_MAX_ENCOUNTER {
                    if let Some(s) = self.sunken_temple_mut() {
                        s.big_light_guids[count] = guid;
                    }
                }
            }
            _ => {}
        }
    }

    /// `instance_sunken_temple::OnCreatureCreate` (C++ lines 248-316).
    pub(super) fn st_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            ST_NPC_ZOLO => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.protectors[0] = guid;
                }
            }
            ST_NPC_GASHER => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.protectors[1] = guid;
                }
            }
            ST_NPC_LORO => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.protectors[2] = guid;
                }
            }
            ST_NPC_HUKKU => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.protectors[3] = guid;
                }
            }
            ST_NPC_ZULLOR => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.protectors[4] = guid;
                }
            }
            ST_NPC_MIJAN => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.protectors[5] = guid;
                }
            }
            ST_NPC_JAMMALAN => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.jammalan = guid;
                }
            }
            ST_NPC_ATALARION => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.atalarion = guid;
                }
                let circle = self
                    .st_get_data(ST_TYPE_SECRET_CIRCLE)
                    .unwrap_or(ST_NOT_STARTED);
                if circle != ST_SPECIAL && circle != DONE {
                    // `SetVisibility(VISIBILITY_OFF)`.
                    self.set_visibility(guid, UnitVisibility::Off);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_NOT_SELECTABLE);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_SPAWNING);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_IMMUNE_TO_NPC);
                }
            }
            ST_NPC_SHADE_OF_ERANIKUS => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.shade_eranikus = guid;
                }
                if self.st_get_data(ST_TYPE_JAMMALAN) != Some(DONE) {
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_NOT_SELECTABLE);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_SPAWNING);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_IMMUNE_TO_NPC);
                    // `SetStandState(UNIT_STAND_STATE_SLEEP)`.
                    self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, ST_STAND_STATE_SLEEP);
                }
            }
            ST_NPC_DREAMSCYTH => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.dreamscyth = guid;
                }
                if self.st_get_data(ST_TYPE_JAMMALAN) != Some(DONE) {
                    // `SetVisibility(VISIBILITY_OFF)`.
                    self.set_visibility(guid, UnitVisibility::Off);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_NOT_SELECTABLE);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_SPAWNING);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_IMMUNE_TO_NPC);
                    self.creature_move_idle(guid);
                }
            }
            ST_NPC_WEAVER => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.weaver = guid;
                }
                if self.st_get_data(ST_TYPE_JAMMALAN) != Some(DONE) {
                    // `SetVisibility(VISIBILITY_OFF)`.
                    self.set_visibility(guid, UnitVisibility::Off);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_NOT_SELECTABLE);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_SPAWNING);
                    self.st_set_unit_flag(guid, ST_UNIT_FLAG_IMMUNE_TO_NPC);
                    self.creature_move_idle(guid);
                }
            }
            _ => {}
        }
    }

    /// `instance_sunken_temple::OnCreatureEnterCombat` (C++ lines 318-340).
    pub(super) fn st_on_creature_enter_combat(&mut self, creature: ObjectGuid) {
        let Some(entry) = self.object_entry(creature) else {
            return;
        };
        match entry {
            ST_NPC_DREAMSCYTH => {
                self.do_script_text(ST_SAY_DREAMSCYTHE_AGGRO, creature, None, -1);
            }
            ST_NPC_ATALARION => {
                // Hidden (`GetVisibility != VISIBILITY_ON`):
                // evade and re-freeze instead of the aggro yell.
                if self.get_visibility(creature) == UnitVisibility::On {
                    self.do_script_text(ST_SAY_ATALALARION_AGGRO, creature, None, -1);
                } else {
                    self.enter_evade_mode(creature);
                    self.st_set_unit_flag(creature, ST_UNIT_FLAG_NOT_SELECTABLE);
                    self.st_set_unit_flag(creature, ST_UNIT_FLAG_SPAWNING);
                    self.st_set_unit_flag(creature, ST_UNIT_FLAG_IMMUNE_TO_NPC);
                }
            }
            ST_NPC_SHADE_OF_ERANIKUS => {
                // `SetStandState(UNIT_STAND_STATE_STAND)`.
                self.unit_set_byte(creature, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
            }
            _ => {}
        }
    }

    /// `instance_sunken_temple::OnCreatureDeath` (C++ lines 342-353).
    pub(super) fn st_on_creature_death(&mut self, victim: ObjectGuid) {
        if self.object_entry(victim) != Some(ST_NPC_ATALARION) {
            return;
        }
        let idol = self
            .sunken_temple()
            .map_or(ObjectGuid::EMPTY, |s| s.idol_hakkar);
        if idol == ObjectGuid::EMPTY || self.gameobject(idol).is_none() {
            return;
        }
        // `RemoveFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`.
        let flags = self.object_get_field(idol, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            idol,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags & !ST_GO_FLAG_NO_INTERACT,
        );
    }

    /// `instance_sunken_temple::SetData` (C++ lines 355-512). Returns
    /// true when the instance script owns the field.
    #[allow(clippy::too_many_lines)] // one SetData/Update port
    pub(super) fn st_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            ST_TYPE_SECRET_CIRCLE => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.encounter[0] = data;
                }
                if data == DONE {
                    self.st_statue_event_done();
                    self.st_spawn_atalarion_if_can();
                }
            }
            ST_TYPE_PROTECTORS => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.encounter[1] = data;
                }
                if data == DONE {
                    // All six protectors dead (a missing creature counts
                    // as dead, null check).
                    let all_dead = self.sunken_temple().is_none_or(|s| {
                        s.protectors
                            .iter()
                            .all(|g| self.creatures.get(g).is_none_or(|c| !c.unit.is_alive()))
                    });
                    if all_dead {
                        let barrier = self
                            .sunken_temple()
                            .map_or(ObjectGuid::EMPTY, |s| s.jammalan_barrier);
                        // `GetGoState != GO_STATE_ACTIVE` then
                        // `DoUseDoorOrButton`.
                        if barrier != ObjectGuid::EMPTY && self.go_state(barrier) != GO_STATE_ACTIVE
                        {
                            self.use_door(barrier);
                        }
                        let jam = self
                            .sunken_temple()
                            .map_or(ObjectGuid::EMPTY, |s| s.jammalan);
                        if self.creatures.contains_key(&jam) {
                            self.do_script_text(ST_SAY_JAMMALAN_INTRO, jam, None, -1);
                        }
                    }
                }
            }
            ST_TYPE_JAMMALAN => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.encounter[2] = data;
                }
                if data == DONE {
                    let eranikus = self
                        .sunken_temple()
                        .map_or(ObjectGuid::EMPTY, |s| s.shade_eranikus);
                    if self.creatures.contains_key(&eranikus) {
                        self.st_remove_unit_flag(eranikus, ST_UNIT_FLAG_NOT_SELECTABLE);
                        self.st_remove_unit_flag(eranikus, ST_UNIT_FLAG_SPAWNING);
                        self.st_remove_unit_flag(eranikus, ST_UNIT_FLAG_IMMUNE_TO_NPC);
                    }
                    let dream = self
                        .sunken_temple()
                        .map_or(ObjectGuid::EMPTY, |s| s.dreamscyth);
                    if self.creatures.contains_key(&dream) {
                        // `SetVisibility(VISIBILITY_ON)`.
                        self.set_visibility(dream, UnitVisibility::On);
                        self.st_remove_unit_flag(dream, ST_UNIT_FLAG_NOT_SELECTABLE);
                        self.st_remove_unit_flag(dream, ST_UNIT_FLAG_SPAWNING);
                        self.st_remove_unit_flag(dream, ST_UNIT_FLAG_IMMUNE_TO_NPC);
                        // `MoveWaypoint` (defaults: start 0, repeat).
                        self.creature_move_waypoint(dream, 0, true);
                        self.do_script_text(ST_SAY_DREAMSCYTHE_INTRO, dream, None, -1);
                    }
                    let weaver = self.sunken_temple().map_or(ObjectGuid::EMPTY, |s| s.weaver);
                    if self.creatures.contains_key(&weaver) {
                        // `SetVisibility(VISIBILITY_ON)`.
                        self.set_visibility(weaver, UnitVisibility::On);
                        self.st_remove_unit_flag(weaver, ST_UNIT_FLAG_NOT_SELECTABLE);
                        self.st_remove_unit_flag(weaver, ST_UNIT_FLAG_SPAWNING);
                        self.st_remove_unit_flag(weaver, ST_UNIT_FLAG_IMMUNE_TO_NPC);
                        // `MoveWaypoint` (defaults: start 0, repeat).
                        self.creature_move_waypoint(weaver, 0, true);
                    }
                } else if data == IN_PROGRESS {
                    // Pull the Jammalain-hall guards into the fight
                    //.
                    let jam = self
                        .sunken_temple()
                        .map_or(ObjectGuid::EMPTY, |s| s.jammalan);
                    if !jam.is_empty() {
                        for entry in [
                            ST_NPC_MUMMIFIED_ATALAI,
                            ST_NPC_ATALAI_DEATHWALKER,
                            ST_NPC_ATALAI_HIGH_PRIEST,
                        ] {
                            for mob in self.st_grid_mob_guids(jam, entry, 150.0) {
                                // `curr->SetInCombatWithZone`.
                                self.set_in_combat_with_zone(mob);
                            }
                        }
                    }
                }
            }
            ST_TYPE_MALFURION => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.encounter[3] = data;
                }
            }
            ST_TYPE_AVATAR => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.encounter[4] = data;
                }
            }
            ST_TYPE_ERANIKUS => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.encounter[5] = data;
                }
                if data == IN_PROGRESS {
                    // Pull the Eranikus-hall nightmares into the fight
                    //.
                    let eranikus = self
                        .sunken_temple()
                        .map_or(ObjectGuid::EMPTY, |s| s.shade_eranikus);
                    if !eranikus.is_empty() {
                        for entry in [
                            ST_NPC_NIGHTMARE_SCALEBANE,
                            ST_NPC_NIGHTMARE_WYRMKIN,
                            ST_NPC_NIGHTMARE_WHELP,
                            ST_NPC_NIGHTMARE_WANDERER,
                        ] {
                            for mob in self.st_grid_mob_guids(eranikus, entry, 300.0) {
                                self.set_in_combat_with_zone(mob);
                            }
                        }
                    }
                }
            }
            ST_TYPE_ETERNAL_FLAME => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.flame_counter = data;
                }
            }
            _ => return false,
        }
        // Shape copied exactly : ANY field set DONE
        // refreshes the save string over the fixed six encounter values.
        if data == DONE
            && let Some(s) = self.sunken_temple_mut()
        {
            let e = s.encounter;
            s.save_string = format!("{} {} {} {} {} {}", e[0], e[1], e[2], e[3], e[4], e[5]);
        }
        true
    }

    /// `instance_sunken_temple::SetData64` (C++ lines 514-536). No
    /// `instance_set_data64` dispatcher exists in `content.rs` yet; the
    /// integrator adds it alongside the other dispatch arms.
    pub(super) fn st_set_data64(&mut self, field: u32, data: ObjectGuid) -> bool {
        match field {
            ST_NPC_SHADE_OF_HAKKAR => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.shade_hakkar = data;
                }
            }
            ST_NPC_ATALARION => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.atalarion = data;
                }
            }
            ST_NPC_AVATAR_OF_HAKKAR => {
                if let Some(s) = self.sunken_temple_mut() {
                    s.avatar_hakkar = data;
                }
            }
            ST_GO_ATALAI_STATUE_1
            | ST_GO_ATALAI_STATUE_2
            | ST_GO_ATALAI_STATUE_3
            | ST_GO_ATALAI_STATUE_4
            | ST_GO_ATALAI_STATUE_5
            | ST_GO_ATALAI_STATUE_6 => {
                self.st_process_statue_used(field);
            }
            _ => return false,
        }
        true
    }

    /// `instance_sunken_temple::GetData` (C++ lines 540-561).
    pub(super) fn st_get_data(&self, field: u32) -> Option<u32> {
        let s = self.sunken_temple()?;
        match field {
            ST_TYPE_SECRET_CIRCLE => Some(s.encounter[0]),
            ST_TYPE_PROTECTORS => Some(s.encounter[1]),
            ST_TYPE_JAMMALAN => Some(s.encounter[2]),
            ST_TYPE_MALFURION => Some(s.encounter[3]),
            ST_TYPE_AVATAR => Some(s.encounter[4]),
            ST_TYPE_ERANIKUS => Some(s.encounter[5]),
            ST_TYPE_ETERNAL_FLAME => Some(s.flame_counter),
            _ => None,
        }
    }

    /// `instance_sunken_temple::GetData64` (C++ lines 563-575). The
    /// returns 0 when unset; Rust returns `None`.
    pub(super) fn st_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.sunken_temple()?;
        match field {
            ST_NPC_SHADE_OF_HAKKAR => (!s.shade_hakkar.is_empty()).then_some(s.shade_hakkar),
            ST_NPC_ATALARION => (!s.atalarion.is_empty()).then_some(s.atalarion),
            ST_NPC_AVATAR_OF_HAKKAR => (!s.avatar_hakkar.is_empty()).then_some(s.avatar_hakkar),
            _ => None,
        }
    }

    /// `instance_sunken_temple::Save` (C++ line 538).
    pub(super) fn st_save(&self) -> Option<String> {
        self.sunken_temple().map(|s| s.save_string.clone())
    }

    /// `instance_sunken_temple::Load` (C++ lines 609-629). The
    /// null-`chrIn` check has no Rust equivalent (`&str` is never null).
    pub(super) fn st_load(&mut self, data: &str) {
        let mut loaded = [0u32; ST_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = ST_NOT_STARTED;
            }
        }
        if let Some(s) = self.sunken_temple_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!("{} {} {} {} {} {}", e[0], e[1], e[2], e[3], e[4], e[5]);
        }
    }

    /// `instance_sunken_temple::Update` (C++ lines 577-607).
    pub(super) fn st_update(&mut self, diff_ms: u32) {
        let elapsed = self
            .sunken_temple()
            .is_some_and(|s| s.remove_timer_ms < diff_ms);
        if elapsed {
            // (ii, S19e): no remove-list seam exists; every Rust
            // removal is an immediate `despawn_*_now`, so the flush is
            // vacuous. The 5s re-arm below is the reachable part.
            if let Some(s) = self.sunken_temple_mut() {
                s.remove_timer_ms = 5000;
            }
        } else if let Some(s) = self.sunken_temple_mut() {
            s.remove_timer_ms -= diff_ms;
        }

        // One-shot post-crash circle-state restore.
        let restore = self.sunken_temple().is_some_and(|s| s.restore_circle_state);
        if !restore {
            return;
        }
        if let Some(s) = self.sunken_temple_mut() {
            s.restore_circle_state = false;
        }
        if self.st_get_data(ST_TYPE_SECRET_CIRCLE) == Some(DONE) {
            self.st_statue_event_done();
            // The idol is interactable once a dead Atalarion is found
            //.
            let atalarion = self
                .sunken_temple()
                .map_or(ObjectGuid::EMPTY, |s| s.atalarion);
            if self
                .creatures
                .get(&atalarion)
                .is_some_and(|c| !c.unit.is_alive())
            {
                let idol = self
                    .sunken_temple()
                    .map_or(ObjectGuid::EMPTY, |s| s.idol_hakkar);
                if idol != ObjectGuid::EMPTY && self.gameobject(idol).is_some() {
                    // `RemoveFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`.
                    let flags = self.object_get_field(idol, offsets::GAMEOBJECT_FLAGS);
                    let _ = self.object_set_field(
                        idol,
                        u32::from(offsets::GAMEOBJECT_FLAGS),
                        flags & !ST_GO_FLAG_NO_INTERACT,
                    );
                }
            }
        }
    }

    /// `DoSpawnAtalarionIfCan` (C++ lines 95-107). The comment
    /// says "return if already summoned" but the code returns when
    /// Atalarion is *missing*; mirrored as written.
    fn st_spawn_atalarion_if_can(&mut self) {
        let Some(atalarion) = self.st_get_data64(ST_NPC_ATALARION) else {
            return;
        };
        if !self.creatures.contains_key(&atalarion) {
            return;
        }
        self.do_script_text(ST_SAY_ATALALARION_SPAWN, atalarion, None, -1);
        // `SetVisibility(VISIBILITY_ON)`.
        self.set_visibility(atalarion, UnitVisibility::On);
        self.st_remove_unit_flag(atalarion, ST_UNIT_FLAG_NOT_SELECTABLE);
        self.st_remove_unit_flag(atalarion, ST_UNIT_FLAG_SPAWNING);
        self.st_remove_unit_flag(atalarion, ST_UNIT_FLAG_IMMUNE_TO_NPC);
    }

    /// `HandleStatueEventDone` (C++ lines 109-124).
    fn st_statue_event_done(&mut self) {
        // `DoRespawnGameObject(m_uiIdolHakkarGUID, HOUR * IN_MILLISECONDS)`: passes 3_600_000 "seconds" (41+ days); kept
        // exact via `do_respawn_gameobject`.
        let idol = self
            .sunken_temple()
            .map_or(ObjectGuid::EMPTY, |s| s.idol_hakkar);
        if !idol.is_empty() {
            self.do_respawn_gameobject(idol, 3_600_000);
        }
        // Disable interacting with the circle stones.
        let statues = self
            .sunken_temple()
            .map_or([ObjectGuid::EMPTY; 6], |s| s.statue_guids);
        for statue in statues {
            if statue.is_empty() || self.gameobject(statue).is_none() {
                continue;
            }
            // `SetFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`.
            let flags = self.object_get_field(statue, offsets::GAMEOBJECT_FLAGS);
            let _ = self.object_set_field(
                statue,
                u32::from(offsets::GAMEOBJECT_FLAGS),
                flags | ST_GO_FLAG_NO_INTERACT,
            );
        }
        // `DoRespawnGameObject(guid, HOUR * IN_MILLISECONDS)` per big
        // light : same exact 3_600_000 as the idol above.
        let big_lights = self
            .sunken_temple()
            .map_or([ObjectGuid::EMPTY; 6], |s| s.big_light_guids);
        for light in big_lights {
            if !light.is_empty() {
                self.do_respawn_gameobject(light, 3_600_000);
            }
        }
    }

    /// `ProcessStatueUsed` (C++ lines 126-201).
    fn st_process_statue_used(&mut self, statue_entry: u32) {
        if self.st_get_data(ST_TYPE_SECRET_CIRCLE) == Some(DONE) {
            return;
        }
        if self.st_get_data(ST_TYPE_SECRET_CIRCLE) != Some(IN_PROGRESS) {
            self.st_set_data(ST_TYPE_SECRET_CIRCLE, IN_PROGRESS);
        }
        let statue_guid = match statue_entry {
            ST_GO_ATALAI_STATUE_1 => self
                .sunken_temple()
                .map_or(ObjectGuid::EMPTY, |s| s.statue_guids[0]),
            ST_GO_ATALAI_STATUE_2 => self
                .sunken_temple()
                .map_or(ObjectGuid::EMPTY, |s| s.statue_guids[1]),
            ST_GO_ATALAI_STATUE_3 => self
                .sunken_temple()
                .map_or(ObjectGuid::EMPTY, |s| s.statue_guids[2]),
            ST_GO_ATALAI_STATUE_4 => self
                .sunken_temple()
                .map_or(ObjectGuid::EMPTY, |s| s.statue_guids[3]),
            ST_GO_ATALAI_STATUE_5 => self
                .sunken_temple()
                .map_or(ObjectGuid::EMPTY, |s| s.statue_guids[4]),
            ST_GO_ATALAI_STATUE_6 => self
                .sunken_temple()
                .map_or(ObjectGuid::EMPTY, |s| s.statue_guids[5]),
            _ => ObjectGuid::EMPTY,
        };
        if statue_guid.is_empty() || self.gameobject(statue_guid).is_none() {
            return;
        }
        let mut activation_success = false;
        // Correct-order check : the counter must equal the
        // statue's position in the required order.
        let counter = self.sunken_temple().map_or(0, |s| s.statue_counter);
        for i in 0..ST_MAX_STATUES {
            if statue_entry == ST_ATALAI_STATUE_ORDER[i as usize] && counter == i {
                if let Some(s) = self.sunken_temple_mut() {
                    s.statue_counter += 1;
                }
                activation_success = true;
                // `SetFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)`.
                let flags = self.object_get_field(statue_guid, offsets::GAMEOBJECT_FLAGS);
                let _ = self.object_set_field(
                    statue_guid,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    flags | ST_GO_FLAG_NO_INTERACT,
                );
                // Show the green light: respawn the closest
                // `GO_ATALAI_LIGHT` within interaction distance.
                if let Some(light) = self.st_closest_gameobject(
                    statue_guid,
                    ST_GO_ATALAI_LIGHT,
                    ST_INTERACTION_DISTANCE,
                ) {
                    // `DoRespawnGameObject(light, HOUR * IN_MILLISECONDS)`: same exact 3_600_000.
                    self.do_respawn_gameobject(light, 3_600_000);
                }
                break;
            }
        }
        if self.sunken_temple().map_or(0, |s| s.statue_counter) == ST_MAX_STATUES {
            self.st_set_data(ST_TYPE_SECRET_CIRCLE, DONE);
            return;
        }
        if activation_success {
            return;
        }
        // Wrong statue: trigger a random nearby trap.
        // `PickRandomValue` over the three trap entries.
        let Some(atalarion) = self.st_get_data64(ST_NPC_ATALARION) else {
            return;
        };
        if !self.creatures.contains_key(&atalarion) {
            return;
        }
        let roll = self.spell_rng().irand(0, 2);
        let trap_entry = match roll {
            0 => ST_GO_ATALAI_TRAP_1,
            1 => ST_GO_ATALAI_TRAP_2,
            _ => ST_GO_ATALAI_TRAP_3,
        };
        if let Some(trap) =
            self.st_closest_gameobject(statue_guid, trap_entry, ST_INTERACTION_DISTANCE)
        {
            // `pTrap->Use(pAtalarion)`: the creature-as-user
            // `GameObject::Use` subset (`go_use_direct`, S12 GO
            // entity — the GNO explosive-charge precedent).
            self.go_use_direct(atalarion, trap);
        }
    }

    /// `SetFlag(UNIT_FIELD_FLAGS, ...)` via the existing field helpers
    /// (`object_set_field` covers units; no flag helper exists on `Map`).
    fn st_set_unit_flag(&mut self, guid: ObjectGuid, flag: u32) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), flags | flag);
    }

    /// `RemoveFlag(UNIT_FIELD_FLAGS, ...)` via the existing field helpers.
    fn st_remove_unit_flag(&mut self, guid: ObjectGuid, flag: u32) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), flags & !flag);
    }

    /// `GetCreatureListWithEntryInGrid` + the loop-body filters
    /// (DB-spawned and alive / 479-490): living
    /// DB-spawned mobs of `entry` within `range` of `origin`.
    fn st_grid_mob_guids(&self, origin: ObjectGuid, entry: u32, range: f32) -> Vec<ObjectGuid> {
        let Some(center) = self.object_position(origin) else {
            return Vec::new();
        };
        self.creatures
            .values()
            .filter(|c| {
                c.info.entry == entry
                    // `!curr->GetDBTableGUIDLow`: skip summons.
                    && c.data.is_some()
                    && c.unit.is_alive()
                    && crate::visibility::dist3d(c.unit.world.position(), center) <= range
            })
            .map(|c| c.unit.guid())
            .collect()
    }

    /// `GetClosestGameObjectWithEntry` (no helper; open-coded like the
    /// MAR vine lookup): closest gameobject of `entry` within `range`
    /// of `origin`.
    fn st_closest_gameobject(
        &self,
        origin: ObjectGuid,
        entry: u32,
        range: f32,
    ) -> Option<ObjectGuid> {
        let center = self.object_position(origin)?;
        self.gameobjects
            .keys()
            .copied()
            .filter(|g| self.object_entry(*g) == Some(entry))
            .filter_map(|g| {
                self.object_position(g)
                    .map(|p| (g, crate::visibility::dist3d(p, center)))
            })
            .filter(|(_, d)| *d <= range)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g)
    }

    // ------------------------------------------------ instance: ruins of ahnqiraj

    /// `instance_ruins_of_ahnqiraj::OnCreatureCreate`.
    pub(super) fn aq20_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            AQ20_NPC_KURINNAXX => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.kurinnaxx = guid;
                }
            }
            AQ20_NPC_CAPTAIN_QEEZ => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.qeez = guid;
                }
            }
            AQ20_NPC_CAPTAIN_TUUBID => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.tuubid = guid;
                }
            }
            AQ20_NPC_CAPTAIN_DRENN => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.drenn = guid;
                }
            }
            AQ20_NPC_CAPTAIN_XURREM => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.xurrem = guid;
                }
            }
            AQ20_NPC_MAJOR_YEGGETH => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.yeggeth = guid;
                }
            }
            AQ20_NPC_MAJOR_PAKKON => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.pakkon = guid;
                }
            }
            AQ20_NPC_COLONEL_ZERRAN => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.zerran = guid;
                }
            }
            AQ20_NPC_RAJAXX => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.rajaxx = guid;
                }
            }
            AQ20_NPC_BURU => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.buru = guid;
                }
            }
            AQ20_NPC_AYAMISS => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.ayamiss = guid;
                }
            }
            AQ20_NPC_MOAM => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.moam = guid;
                }
            }
            AQ20_NPC_OSSIRIAN => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.ossirian = guid;
                }
            }
            AQ20_NPC_GENERAL_ANDOROV => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.andorov = guid;
                }
            }
            AQ20_NPC_KALDOREI_ELITE => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    if !s.kaldorei_elites.contains(&guid) {
                        s.kaldorei_elites.push(guid);
                    }
                }
            }
            _ => {}
        }
    }

    /// `instance_ruins_of_ahnqiraj::OnCreatureEnterCombat`.
    pub(super) fn aq20_on_creature_enter_combat(&mut self, creature: ObjectGuid) {
        let Some(entry) = self.object_entry(creature) else {
            return;
        };
        match entry {
            AQ20_NPC_CAPTAIN_QEEZ
            | AQ20_NPC_CAPTAIN_TUUBID
            | AQ20_NPC_CAPTAIN_DRENN
            | AQ20_NPC_CAPTAIN_XURREM
            | AQ20_NPC_MAJOR_YEGGETH
            | AQ20_NPC_MAJOR_PAKKON
            | AQ20_NPC_COLONEL_ZERRAN
            | AQ20_NPC_SWARMGUARD_NEEDLER
            | AQ20_NPC_QIRAJI_WARRIOR => {
                // Yeggeth shield-list push: recorded deviation (S19e,
                // `instance_ruins_of_ahnqiraj.cpp:138-141`): no
                // `CreatureGroup`-leader reader, so the list stays empty.
                // `sWorld.GetWowPatch >= WOW_PATCH_110` is
                // statically true: this build is patch 1.12
                // (progression 10 > `WOW_PATCH_110` 8).
                let trigger = self.ruins_of_ahnqiraj().is_some_and(|s| {
                    s.encounter[AQ20_TYPE_RAJAXX as usize] != DONE
                        && (s.encounter[AQ20_TYPE_GENERAL_ANDOROV as usize] == AQ20_NOT_STARTED
                            || s.encounter[AQ20_TYPE_GENERAL_ANDOROV as usize] == AQ20_FAIL)
                });
                if trigger {
                    let andorov = self
                        .ruins_of_ahnqiraj()
                        .map_or(ObjectGuid::EMPTY, |s| s.andorov);
                    if self.creatures.contains_key(&andorov) {
                        // `if (!pAndorov->IsAlive()) pAndorov->Respawn()`
                        // (`instance_ruins_of_ahnqiraj.cpp:154`, S19e);
                        // the script still starts.
                        if !self.unit_is_alive(andorov) {
                            self.respawn_creature(andorov);
                        }
                        self.scripts_start_generic(
                            AQ20_ANDOROV_START_SCRIPT,
                            Some(andorov),
                            Some(andorov),
                        );
                        self.aq20_set_data(AQ20_TYPE_GENERAL_ANDOROV, IN_PROGRESS);
                    }
                }
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.rajaxx_reset_pending = false;
                }
            }
            _ => {}
        }
    }

    /// `instance_ruins_of_ahnqiraj::OnCreatureDeath`.
    /// `NPC_RAJAXX` has no arm: recorded deviation (S19e,
    /// `instance_ruins_of_ahnqiraj.cpp:574-645`).
    /// `GiveRepAfterRajaxxDeath` scales Cenarion Circle rep by alive
    /// helpers for the loot recipient + group; no flat rep-grant seam
    /// exists on `Map`.
    pub(super) fn aq20_on_creature_death(&mut self, victim: ObjectGuid) {
        let Some(entry) = self.object_entry(victim) else {
            return;
        };
        match entry {
            AQ20_NPC_CAPTAIN_QEEZ
            | AQ20_NPC_CAPTAIN_TUUBID
            | AQ20_NPC_CAPTAIN_DRENN
            | AQ20_NPC_CAPTAIN_XURREM
            | AQ20_NPC_MAJOR_YEGGETH
            | AQ20_NPC_MAJOR_PAKKON
            | AQ20_NPC_COLONEL_ZERRAN
            | AQ20_NPC_SWARMGUARD_NEEDLER
            | AQ20_NPC_QIRAJI_WARRIOR => {
                if entry == AQ20_NPC_SWARMGUARD_NEEDLER || entry == AQ20_NPC_QIRAJI_WARRIOR {
                    // `ForcedDespawn(3000)` + `SetRespawnTime(4 days)`
                    // (`instance_ruins_of_ahnqiraj.cpp:292-295`, S19e).
                    self.despawn_creature_after(victim, 3000, AQ20_RESPAWN_FOUR_DAYS);
                }
            }
            // `RemoveFlag(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_GOSSIP)`
            //; the then falls through to the elite
            // respawn timing (`SetRespawnTime`, no helper).
            AQ20_NPC_GENERAL_ANDOROV if self.creatures.contains_key(&victim) => {
                let flags = self.object_get_field(victim, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    victim,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags & !AQ20_UNIT_NPC_FLAG_GOSSIP,
                );
            }
            AQ20_NPC_GENERAL_ANDOROV => {
                let _ = victim;
            }
            // `NPC_KALDOREI_ELITE`: respawn timing only
            // (`instance_ruins_of_ahnqiraj.cpp:301-305`, S19e).
            AQ20_NPC_KALDOREI_ELITE => {
                let kurinnaxx_done = self
                    .ruins_of_ahnqiraj()
                    .is_some_and(|s| s.encounter[AQ20_TYPE_KURINNAXX as usize] == DONE);
                let rajaxx_busy = self
                    .ruins_of_ahnqiraj()
                    .is_some_and(|s| s.encounter[AQ20_TYPE_RAJAXX as usize] == IN_PROGRESS);
                self.set_creature_respawn_time(
                    victim,
                    if kurinnaxx_done && !rajaxx_busy {
                        AQ20_RESPAWN_15_MINUTES
                    } else {
                        AQ20_RESPAWN_FOUR_DAYS
                    },
                );
            }
            _ => {}
        }
    }

    /// `instance_ruins_of_ahnqiraj::OnCreatureEvade`.
    /// The elite arm's `AddThreatsOf` (full threat-list copy) is
    /// reduced to re-engaging Andorov's current victim.
    pub(super) fn aq20_on_creature_evade(&mut self, creature: ObjectGuid) {
        let Some(entry) = self.object_entry(creature) else {
            return;
        };
        match entry {
            AQ20_NPC_CAPTAIN_QEEZ
            | AQ20_NPC_CAPTAIN_TUUBID
            | AQ20_NPC_CAPTAIN_DRENN
            | AQ20_NPC_CAPTAIN_XURREM
            | AQ20_NPC_MAJOR_YEGGETH
            | AQ20_NPC_MAJOR_PAKKON
            | AQ20_NPC_COLONEL_ZERRAN
            | AQ20_NPC_SWARMGUARD_NEEDLER
            | AQ20_NPC_QIRAJI_WARRIOR => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.rajaxx_reset_timer_ms = 2000;
                    s.rajaxx_reset_pending = true;
                }
            }
            AQ20_NPC_KALDOREI_ELITE => {
                let andorov = self
                    .ruins_of_ahnqiraj()
                    .map_or(ObjectGuid::EMPTY, |s| s.andorov);
                if self.ai_in_combat(andorov)
                    && let Some(victim) = self.unit_victim(andorov)
                {
                    self.enter_combat(creature, victim);
                }
            }
            _ => {}
        }
    }

    /// `instance_ruins_of_ahnqiraj::SetData`.
    pub(super) fn aq20_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            AQ20_TYPE_QIRAJI_GLADIATOR => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    if data > 0 {
                        s.gladiator_deaths = s.gladiator_deaths.wrapping_add(data);
                    } else {
                        s.gladiator_deaths = 0;
                    }
                }
                // Early-returns , skipping the save
                // refresh below.
                return true;
            }
            AQ20_TYPE_KURINNAXX => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.encounter[AQ20_TYPE_KURINNAXX as usize] = data;
                }
            }
            AQ20_TYPE_GENERAL_ANDOROV => {
                if data == AQ20_NOT_STARTED || data == AQ20_FAIL {
                    // Recorded deviation (S19e,
                    // `instance_ruins_of_ahnqiraj.cpp:349`):
                    // `SetDefaultGossipMenuId` has no gossip-menu seam on `Map`.
                }
                if data == IN_PROGRESS {
                    self.aq20_set_andorov_squad_immunity(false);
                    // Recorded deviation (S19e,
                    // `instance_ruins_of_ahnqiraj.cpp:356`):
                    // `SetDefaultGossipMenuId` has no gossip-menu seam on `Map`.
                    let andorov = self
                        .ruins_of_ahnqiraj()
                        .map_or(ObjectGuid::EMPTY, |s| s.andorov);
                    if self.creatures.contains_key(&andorov) {
                        // `RemoveFlag(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_VENDOR)`
                        //.
                        let flags = self.object_get_field(andorov, offsets::UNIT_NPC_FLAGS);
                        let _ = self.object_set_field(
                            andorov,
                            u32::from(offsets::UNIT_NPC_FLAGS),
                            flags & !AQ20_UNIT_NPC_FLAG_VENDOR,
                        );
                    }
                }
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.encounter[AQ20_TYPE_GENERAL_ANDOROV as usize] = data;
                }
            }
            AQ20_TYPE_RAJAXX => {
                if data == AQ20_NOT_STARTED
                    && self
                        .ruins_of_ahnqiraj()
                        .is_some_and(|s| s.encounter[AQ20_TYPE_KURINNAXX as usize] == DONE)
                {
                    // `SetAndorovSquadRespawnTime(15 min)`
                    // (`instance_ruins_of_ahnqiraj.cpp:365-367`, S19e).
                    self.aq20_set_andorov_squad_respawn_time(AQ20_RESPAWN_15_MINUTES);
                }
                if data == DONE {
                    // Patch gate `>= WOW_PATCH_110` is
                    // statically true (see enter-combat).
                    let andorov = self
                        .ruins_of_ahnqiraj()
                        .map_or(ObjectGuid::EMPTY, |s| s.andorov);
                    if self.creatures.contains_key(&andorov) {
                        // `SetFlag(UNIT_NPC_FLAGS, UNIT_NPC_FLAG_VENDOR)`
                        //.
                        let flags = self.object_get_field(andorov, offsets::UNIT_NPC_FLAGS);
                        let _ = self.object_set_field(
                            andorov,
                            u32::from(offsets::UNIT_NPC_FLAGS),
                            flags | AQ20_UNIT_NPC_FLAG_VENDOR,
                        );
                        // Recorded deviation (S19e,
                        // `instance_ruins_of_ahnqiraj.cpp:379`):
                        // `SetDefaultGossipMenuId` has no gossip-menu seam.
                        // `SetRespawnTime(4 days)` (`:380`, S19e).
                        self.set_creature_respawn_time(andorov, AQ20_RESPAWN_FOUR_DAYS);
                    }
                    self.aq20_set_andorov_squad_immunity(true);
                }
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.rajaxx_reset_pending = false;
                    s.encounter[AQ20_TYPE_RAJAXX as usize] = data;
                }
            }
            AQ20_TYPE_OSSIRIAN => {
                if data == AQ20_FAIL || data == DONE {
                    // Crystal cleanup :
                    // `AddObjectToRemoveList` over live crystals.
                    let crystals = self
                        .ruins_of_ahnqiraj()
                        .map_or(Vec::new(), |s| s.crystal_guids.clone());
                    for guid in crystals {
                        self.despawn_gameobject_now(guid);
                    }
                    if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                        s.crystal_guids.clear();
                        s.crystal_indexes.clear();
                    }
                }
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.encounter[AQ20_TYPE_OSSIRIAN as usize] = data;
                }
            }
            AQ20_TYPE_BURU | AQ20_TYPE_MOAM | AQ20_TYPE_AYAMISS => {
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.encounter[field as usize] = data;
                }
            }
            _ => return false,
        }
        // Condition copied exactly : ANY field below
        // `MAX_ENCOUNTER` set `DONE` refreshes the cached string over
        // the fixed 7-slot stream (separator form, no trailing space,
        //); the early `return`s above skip it like the.
        if field < AQ20_MAX_ENCOUNTER as u32
            && data == DONE
            && let Some(s) = self.ruins_of_ahnqiraj_mut()
        {
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {}",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6]
            );
        }
        true
    }

    /// `instance_ruins_of_ahnqiraj::GetData`. The
    /// returns 0 for unknown fields; content.rs convention is `None`.
    pub(super) fn aq20_get_data(&self, field: u32) -> Option<u32> {
        let s = self.ruins_of_ahnqiraj()?;
        match field {
            AQ20_TYPE_QIRAJI_GLADIATOR => Some(s.gladiator_deaths),
            AQ20_TYPE_KURINNAXX
            | AQ20_TYPE_GENERAL_ANDOROV
            | AQ20_TYPE_RAJAXX
            | AQ20_TYPE_BURU
            | AQ20_TYPE_MOAM
            | AQ20_TYPE_AYAMISS
            | AQ20_TYPE_OSSIRIAN => Some(s.encounter[field as usize]),
            _ => None,
        }
    }

    /// `instance_ruins_of_ahnqiraj::GetData64`.
    pub(super) fn aq20_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        if field == AQ20_DATA_YEGGETH_SHIELD {
            // Intent (ii, S19e): random shield-list entry (the oracle
            // loop is buggy: `||` runs `itr` past `end`). Unreachable in
            // practice: the enter-combat push is a recorded deviation
            // (no `CreatureGroup` seam, above), and the pick needs `&mut`
            // rng while `GetData64` is `&self`. The read keeps the slot
            // shape without inventing a `&self` pick.
            let shield = self
                .ruins_of_ahnqiraj()
                .map_or(Vec::new(), |s| s.yeggeth_shield.clone());
            if shield.is_empty() {
                return None;
            }
            return shield.first().copied();
        }
        let guid = match field {
            AQ20_DATA_OSSIRIAN => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.ossirian),
            AQ20_DATA_BURU => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.buru),
            AQ20_DATA_AYAMISS => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.ayamiss),
            AQ20_DATA_MOAM => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.moam),
            AQ20_DATA_ANDOROV => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.andorov),
            AQ20_DATA_KURINNAXX => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.kurinnaxx),
            AQ20_DATA_QEEZ => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.qeez),
            AQ20_DATA_TUUBID => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.tuubid),
            AQ20_DATA_DRENN => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.drenn),
            AQ20_DATA_XURREM => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.xurrem),
            AQ20_DATA_YEGGETH => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.yeggeth),
            AQ20_DATA_PAKKON => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.pakkon),
            AQ20_DATA_ZERRAN => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.zerran),
            AQ20_DATA_RAJAXX => self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.rajaxx),
            _ => return None,
        };
        if guid.is_empty() { None } else { Some(guid) }
    }

    /// `instance_ruins_of_ahnqiraj::IsEncounterInProgress`.
    pub(super) fn aq20_is_encounter_in_progress(&self) -> bool {
        self.ruins_of_ahnqiraj().is_some_and(|s| {
            s.encounter
                .iter()
                .any(|&v| v == IN_PROGRESS || v == AQ20_SPECIAL)
        })
    }

    /// `instance_ruins_of_ahnqiraj::Save` : cached string
    /// (the never recomputes from encounters here).
    pub(super) fn aq20_save(&self) -> Option<String> {
        self.ruins_of_ahnqiraj().map(|s| s.save_string.clone())
    }

    /// `instance_ruins_of_ahnqiraj::Load` . Streams 7
    /// slots; `IN_PROGRESS` or above `SPECIAL` resets to
    /// `NOT_STARTED`, plus the extra Andorov `DONE` reset.
    pub(super) fn aq20_load(&mut self, data: &str) {
        let mut loaded = [0u32; AQ20_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS || *value > AQ20_SPECIAL {
                *value = AQ20_NOT_STARTED;
            }
        }
        if loaded[AQ20_TYPE_GENERAL_ANDOROV as usize] == DONE {
            loaded[AQ20_TYPE_GENERAL_ANDOROV as usize] = AQ20_NOT_STARTED;
        }
        if let Some(s) = self.ruins_of_ahnqiraj_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {}",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6]
            );
        }
    }

    /// `instance_ruins_of_ahnqiraj::Update`.
    /// `SpawnNewCrystals` (`instance_ruins_of_ahnqiraj.cpp:662-739`, S19e).
    /// Called from the Ossirian boss script with the used crystal (or
    /// `None` on aggro); keeps two live crystals near the hint location.
    /// `pub` for the boss-lane wire-up; the FAIL/DONE cleanup and the
    /// `Update` prune above consume the stored guids.
    #[allow(clippy::cast_possible_wrap)] // small index tables
    pub fn aq20_spawn_new_crystals(&mut self, used: Option<ObjectGuid>) {
        let mut history = self
            .ruins_of_ahnqiraj()
            .map_or(Vec::new(), |s| s.crystal_index_history.clone());
        let mut live: Vec<(ObjectGuid, u32)> = self
            .ruins_of_ahnqiraj()
            .map_or(Vec::new(), |s| s.crystal_indexes.clone());
        let mut used_index = 0u32;
        if let Some(used_guid) = used
            && let Some(pos) = live.iter().position(|(g, _)| *g == used_guid)
        {
            used_index = live[pos].1;
            live.remove(pos);
            // The oracle erases only the index map here; the guid list
            // drains at FAIL/DONE and through the `Update` prune.
            if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                s.crystal_indexes.remove(pos);
            }
        }
        history.truncate(2);
        history.insert(0, used_index);
        let mut previous = AQ20_CRYSTAL_SPAWN[used_index as usize % AQ20_CRYSTAL_SPAWN.len()];
        if let Some((_, hint)) = live.first() {
            previous = AQ20_CRYSTAL_SPAWN[*hint as usize % AQ20_CRYSTAL_SPAWN.len()];
            history.insert(0, *hint);
        }
        let mut candidates: Vec<u32> = (0..AQ20_CRYSTAL_SPAWN.len() as u32)
            .filter(|i| !history.contains(i))
            .collect();
        // Fisher-Yates over the candidate indexes (oracle shuffles).
        for i in (1..candidates.len()).rev() {
            let j = self.spell_rng().irand(0, i as i32) as usize;
            candidates.swap(i, j);
        }
        let mut attempts = 0u32;
        let mut max_dist = 80.0f32;
        let mut min_dist = 40.0f32;
        if !live.is_empty() {
            max_dist *= 0.75;
            min_dist *= 0.75;
        }
        let mut spawned: Vec<(ObjectGuid, u32)> = Vec::new();
        // The oracle re-scans the candidate list until two crystals are
        // live (the widened band applies across passes); a single pass
        // can strand the second spawn. The watchdog is unreachable: the
        // band widens monotonically, so every remaining candidate
        // eventually matches.
        let mut pass_guard = 0u32;
        while live.len() + spawned.len() < 2 && !candidates.is_empty() && pass_guard < 64 {
            pass_guard += 1;
            let mut i = 0;
            while i < candidates.len() && live.len() + spawned.len() < 2 {
                attempts += 1;
                if attempts >= 5 {
                    min_dist *= 0.9;
                    max_dist *= 1.1;
                }
                let index = candidates[i];
                let loc = AQ20_CRYSTAL_SPAWN[index as usize];
                let dist = ((loc[0] - previous[0]).powi(2) + (loc[1] - previous[1]).powi(2)).sqrt();
                if dist > max_dist || dist < min_dist {
                    i += 1;
                    continue;
                }
                let at = Position::new(loc[0], loc[1], loc[2], 0.0);
                let Some(guid) =
                    self.create_dynamic_gameobject(AQ20_GO_OSSIAN_CRYSTAL, at, [0.0; 4])
                else {
                    return;
                };
                max_dist *= 0.5;
                min_dist *= 0.5;
                previous = loc;
                spawned.push((guid, index));
                candidates.remove(i);
            }
        }
        if let Some(s) = self.ruins_of_ahnqiraj_mut() {
            for (guid, index) in spawned {
                s.crystal_guids.push(guid);
                s.crystal_indexes.push((guid, index));
            }
            s.crystal_index_history = history;
        }
    }

    pub(super) fn aq20_update(&mut self, diff_ms: u32) {
        // Patch gate `sWorld.GetWowPatch > WOW_PATCH_109`
        // is statically true (see enter-combat).
        if self.aq20_is_any_boss_in_combat() {
            // `SummonGameObject(176149, -8526, 1507.4, 49, ...)` AQ door
            // (`instance_ruins_of_ahnqiraj.cpp:467`, S19e).
            if self.ruins_of_ahnqiraj().is_some_and(|s| s.door.is_empty())
                && let Some(door) = self.create_dynamic_gameobject(
                    AQ20_GO_AQ_DOOR,
                    Position::new(-8_526.0, 1_507.4, 49.0, 4.206_62),
                    [0.0, 0.0, 0.861_534, -0.507_7],
                )
                && let Some(s) = self.ruins_of_ahnqiraj_mut()
            {
                s.door = door;
            }
        } else {
            let door = self
                .ruins_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.door);
            if !door.is_empty() {
                // `AddObjectToRemoveList`.
                self.despawn_gameobject_now(door);
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.door = ObjectGuid::EMPTY;
                }
            }
        }
        // Kurinnaxx-DONE Andorov auto-spawn
        // (`instance_ruins_of_ahnqiraj.cpp:482-490`, S19e):
        // `LoadCreatureSpawnWithGroup(ANDOROV_DB_GUID)` rides
        // `spawn_creature` (DB-guid row, group rows attach there);
        // `MoveWaypoint` rides `creature_move_waypoint`. The gossip arm
        // below is a recorded deviation (no gossip-menu seam).
        if self.ruins_of_ahnqiraj().is_some_and(|s| {
            s.encounter[AQ20_TYPE_KURINNAXX as usize] == DONE
                && s.encounter[AQ20_TYPE_RAJAXX as usize] != DONE
                && s.andorov.is_empty()
        }) && let Some(andorov) = self.spawn_creature(
            AQ20_ANDOROV_DB_GUID,
            &mangos_world_data::spawn_support::RespawnTimes::default(),
        ) {
            if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                s.andorov = andorov;
            }
            self.creature_move_waypoint(andorov, 0, false);
        }
        if self
            .ruins_of_ahnqiraj()
            .is_some_and(|s| s.rajaxx_reset_pending)
        {
            // Comparison copied exactly (`<`).
            let fire = if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                if s.rajaxx_reset_timer_ms < diff_ms {
                    true
                } else {
                    s.rajaxx_reset_timer_ms -= diff_ms;
                    false
                }
            } else {
                false
            };
            if fire {
                let rajaxx = self
                    .ruins_of_ahnqiraj()
                    .map_or(ObjectGuid::EMPTY, |s| s.rajaxx);
                if !rajaxx.is_empty() {
                    // `pRajaxx->AI->EnterEvadeMode`.
                    self.enter_evade_mode(rajaxx);
                }
                if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                    s.rajaxx_reset_pending = false;
                }
            }
        }
        // Prune despawned crystals.
        let stale: Vec<ObjectGuid> = self.ruins_of_ahnqiraj().map_or(Vec::new(), |s| {
            s.crystal_indexes
                .iter()
                .map(|(g, _)| *g)
                .filter(|g| !self.gameobjects.contains_key(g))
                .collect()
        });
        for guid in stale {
            if let Some(s) = self.ruins_of_ahnqiraj_mut() {
                s.crystal_indexes.retain(|(g, _)| *g != guid);
            }
        }
    }

    /// `SetAndorovSquadRespawnTime`
    /// (`instance_ruins_of_ahnqiraj.cpp:536-550`, S19e): dead squad
    /// members come back on the new delay.
    fn aq20_set_andorov_squad_respawn_time(&mut self, secs: u32) {
        let (andorov, elites) = self
            .ruins_of_ahnqiraj()
            .map_or((ObjectGuid::EMPTY, Vec::new()), |s| {
                (s.andorov, s.kaldorei_elites.clone())
            });
        if andorov != ObjectGuid::EMPTY && !self.unit_is_alive(andorov) {
            self.set_creature_respawn_time(andorov, secs);
        }
        for elite in elites {
            if elite != ObjectGuid::EMPTY && !self.unit_is_alive(elite) {
                self.set_creature_respawn_time(elite, secs);
            }
        }
    }

    /// `SetAndorovSquadImmunity`.
    fn aq20_set_andorov_squad_immunity(&mut self, immune: bool) {
        let (andorov, elites) = self
            .ruins_of_ahnqiraj()
            .map_or((ObjectGuid::EMPTY, Vec::new()), |s| {
                (s.andorov, s.kaldorei_elites.clone())
            });
        let mut squad = Vec::with_capacity(elites.len() + 1);
        squad.push(andorov);
        squad.extend(elites);
        for guid in squad {
            if !self.creatures.contains_key(&guid) {
                continue;
            }
            let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
            let _ = self.object_set_field(
                guid,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                if immune {
                    flags | AQ20_UNIT_FLAG_IMMUNE_TO_NPC
                } else {
                    flags & !AQ20_UNIT_FLAG_IMMUNE_TO_NPC
                },
            );
        }
    }

    /// `IsAnyBossInCombat`.
    fn aq20_is_any_boss_in_combat(&self) -> bool {
        if self.aq20_get_data(AQ20_TYPE_GENERAL_ANDOROV) == Some(IN_PROGRESS) {
            return true;
        }
        for field in AQ20_DATA_KURINNAXX..=AQ20_DATA_ZERRAN {
            let guid = self.aq20_get_data64(field).unwrap_or(ObjectGuid::EMPTY);
            if guid != ObjectGuid::EMPTY
                && self
                    .creatures
                    .get(&guid)
                    .is_some_and(|c| c.unit.is_alive() && self.unit_victim(guid).is_some())
            {
                return true;
            }
        }
        false
    }

    // ------------------------------------------------ instance: molten core

    /// Shared rune-GO arm of `instance_molten_core::OnObjectCreate`: when the rune's state is already DONE, queue the
    /// GO for the fire-anim cleanup pass in `mc_update`.
    fn mc_note_rune_go(&mut self, guid: ObjectGuid, slot: usize) {
        if self.molten_core().map_or(0, |s| s.rune_states[slot]) == DONE
            && let Some(s) = self.molten_core_mut()
        {
            s.go_use_guids[slot] = guid;
        }
    }

    /// `instance_molten_core::IsEncounterInProgress`.
    pub(super) fn mc_is_encounter_in_progress(&self) -> bool {
        self.molten_core().is_some_and(|s| {
            s.encounter
                .iter()
                .any(|e| *e == IN_PROGRESS || *e == MC_SPECIAL)
        })
    }

    /// `instance_molten_core::OnObjectCreate`.
    pub(super) fn mc_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            MC_RUNE_SULFURON => self.mc_note_rune_go(guid, 0),
            MC_RUNE_GEDDON => self.mc_note_rune_go(guid, 1),
            MC_RUNE_SHAZZRAH => self.mc_note_rune_go(guid, 2),
            MC_RUNE_GOLEMAGG => self.mc_note_rune_go(guid, 3),
            MC_RUNE_GARR => self.mc_note_rune_go(guid, 4),
            MC_RUNE_MAGMADAR => self.mc_note_rune_go(guid, 5),
            MC_RUNE_GEHENNAS => self.mc_note_rune_go(guid, 6),
            MC_GO_HOT_COALS => {
                // `set_flag(GAMEOBJECT_FLAGS, GO_FLAG_IN_USE)`: read-modify-write through
                // `GAMEOBJECT_FLAGS` (no flag helper on `Map`).
                // The stored HotCoals GUID is never read; dropped.
                let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    flags | MC_GO_FLAG_IN_USE,
                );
            }
            MC_RUNE_MAJORDOMO => {
                if let Some(s) = self.molten_core_mut() {
                    s.firelord_cache = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_molten_core::OnCreatureCreate`.
    /// `OnCreatureRespawn` DONE-gated removals re-enter
    /// through this hook (maraudon precedent).
    pub(super) fn mc_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            MC_NPC_SULFURON => {
                if let Some(s) = self.molten_core_mut() {
                    s.sulfuron = guid;
                }
            }
            MC_NPC_GOLEMAGG => {
                if let Some(s) = self.molten_core_mut() {
                    s.golemagg = guid;
                }
            }
            MC_NPC_GARR => {
                if let Some(s) = self.molten_core_mut() {
                    s.garr = guid;
                }
                // `m_mNpcEntryGuidStore[entry] = guid` is
                // base-class state with no Rust equivalent (ii, S19e;
                // `instance_molten_core.cpp:399`): nothing reads it back;
                // the `m_uiGarrGUID` store above covers
                // `GetData64(DATA_GARR)`.
            }
            MC_NPC_MAJORDOMO => {
                if let Some(s) = self.molten_core_mut() {
                    s.majordomo = guid;
                }
            }
            MC_NPC_FLAMEWAKER_PRIEST => {
                // Stored GUID never read; only the DONE-gated removal
                // (shared with `OnCreatureRespawn`
                //) is implemented.
                if self
                    .molten_core()
                    .map_or(0, |s| s.encounter[MC_TYPE_SULFURON as usize])
                    == DONE
                {
                    // `AddObjectToRemoveList`.
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            MC_NPC_CORE_RAGER => {
                if self
                    .molten_core()
                    .map_or(0, |s| s.encounter[MC_TYPE_GOLEMAGG as usize])
                    == DONE
                {
                    // `AddObjectToRemoveList`.
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            MC_NPC_FLAMEWAKER => {
                if self
                    .molten_core()
                    .map_or(0, |s| s.encounter[MC_TYPE_GEHENNAS as usize])
                    == DONE
                {
                    // `AddObjectToRemoveList`.
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            MC_NPC_FLAMEWAKER_PROTECTOR => {
                if self
                    .molten_core()
                    .map_or(0, |s| s.encounter[MC_TYPE_LUCIFRON as usize])
                    == DONE
                {
                    // `AddObjectToRemoveList`.
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            MC_NPC_CORE_HOUND | MC_NPC_ANCIENT_CORE_HOUND => {
                if self
                    .molten_core()
                    .map_or(0, |s| s.encounter[MC_TYPE_MAGMADAR as usize])
                    == DONE
                {
                    // `AddObjectToRemoveList`.
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            MC_NPC_FIRESWORN | MC_NPC_LAVA_SURGER => {
                if self
                    .molten_core()
                    .map_or(0, |s| s.encounter[MC_TYPE_GARR as usize])
                    == DONE
                {
                    // `AddObjectToRemoveList`.
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            MC_NPC_LAVA_SPAWN => {
                // Prevent exponential lava spawn creation in case of
                // evade bug.
                let Some(src_pos) = self.object_position(guid) else {
                    return;
                };
                let nearby = self
                    .creatures
                    .values()
                    .filter(|c| {
                        c.info.entry == MC_NPC_LAVA_SPAWN
                            && crate::visibility::dist3d(c.unit.world.position(), src_pos) <= 100.0
                    })
                    .count();
                if nearby > MC_MAX_LAVA_SPAWNS {
                    // `ForcedDespawn`.
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            // Recorded deviation (S19e,
            // `instance_molten_core.cpp:234-253`):
            // `LAVA_ANNIHILATOR`/`FIRELORD` swap entries via
            // `UpdateEntry` + `SetEntry` + `AIM_Initialize`; no
            // entry-swap/AI-reset helper exists on `Map`.
            _ => {}
        }
    }

    /// `instance_molten_core::OnCreatureEnterCombat`: Majordomo mob linking (can't be done in DB since Majordomo is
    /// summoned). `set_in_combat_with(pVictim)` rides
    /// `attack_start`; the alive/not-in-combat gate is kept.
    pub(super) fn mc_on_creature_enter_combat(&mut self, creature: ObjectGuid) {
        let entry = self.object_entry(creature);
        if entry != Some(MC_NPC_MAJORDOMO)
            && entry != Some(MC_NPC_FLAMEWAKER_HEALER)
            && entry != Some(MC_NPC_FLAMEWAKER_ELITE)
        {
            return;
        }
        // `GetVictim`.
        let Some(victim) = self.unit_victim(creature) else {
            return;
        };
        let Some(src_pos) = self.object_position(creature) else {
            return;
        };
        // `GetCreatureListWithEntryInGrid` x3, 150 ft.
        let mut linked: Vec<ObjectGuid> = Vec::new();
        for want in [
            MC_NPC_FLAMEWAKER_HEALER,
            MC_NPC_FLAMEWAKER_ELITE,
            MC_NPC_MAJORDOMO,
        ] {
            for guid in self
                .creatures
                .values()
                .filter(|c| {
                    c.info.entry == want
                        && crate::visibility::dist3d(c.unit.world.position(), src_pos) <= 150.0
                })
                .map(|c| c.unit.guid())
            {
                linked.push(guid);
            }
        }
        if linked.is_empty() {
            return;
        }
        for add in linked {
            if self
                .creatures
                .get(&add)
                .is_some_and(|c| c.unit.is_alive() && !c.unit.is_in_combat())
            {
                self.attack_start(add, victim);
            }
        }
    }

    /// `instance_molten_core::SetData` . Returns true
    /// when the instance script owns the field (exemplar convention;
    /// C++ returns void).
    pub(super) fn mc_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            MC_TYPE_SULFURON | MC_TYPE_GEDDON | MC_TYPE_SHAZZRAH | MC_TYPE_GOLEMAGG
            | MC_TYPE_GARR | MC_TYPE_MAGMADAR | MC_TYPE_GEHENNAS | MC_TYPE_LUCIFRON => {
                if let Some(s) = self.molten_core_mut() {
                    s.encounter[field as usize] = data;
                }
            }
            MC_TYPE_MAJORDOMO => {
                if let Some(s) = self.molten_core_mut() {
                    s.encounter[MC_TYPE_MAJORDOMO as usize] = data;
                }
                if data == DONE {
                    // `DoRespawnGameObject(m_uiFirelordCacheGUID, HOUR)`
                    // (`instance_molten_core.cpp:446`, S19e).
                    let cache = self
                        .molten_core()
                        .map_or(ObjectGuid::EMPTY, |s| s.firelord_cache);
                    if cache != ObjectGuid::EMPTY {
                        self.do_respawn_gameobject(cache, 3_600);
                    }
                }
            }
            MC_TYPE_RAGNAROS => {
                // Writes index 9 literally.
                if let Some(s) = self.molten_core_mut() {
                    s.encounter[MC_TYPE_RAGNAROS as usize] = data;
                }
            }
            MC_DATA_RUNE_ACTIVE_0
            | MC_DATA_RUNE_ACTIVE_1
            | MC_DATA_RUNE_ACTIVE_2
            | MC_DATA_RUNE_ACTIVE_3
            | MC_DATA_RUNE_ACTIVE_4
            | MC_DATA_RUNE_ACTIVE_5
            | MC_DATA_RUNE_ACTIVE_6 => {
                if let Some(s) = self.molten_core_mut() {
                    s.rune_states[(field - MC_DATA_RUNE_ACTIVE_0) as usize] = data;
                }
            }
            MC_DATA_DOMO_SPAWNED => {
                if let Some(s) = self.molten_core_mut() {
                    s.domo_spawned = data;
                }
            }
            _ => return false,
        }
        // `save_to_db` runs on every DONE write;
        // no Rust persistence, and `Save` recomputes live.
        true
    }

    /// `instance_molten_core::GetData`.
    pub(super) fn mc_get_data(&self, field: u32) -> Option<u32> {
        let s = self.molten_core()?;
        match field {
            MC_TYPE_SULFURON | MC_TYPE_GEDDON | MC_TYPE_SHAZZRAH | MC_TYPE_GOLEMAGG
            | MC_TYPE_GARR | MC_TYPE_MAGMADAR | MC_TYPE_GEHENNAS | MC_TYPE_LUCIFRON
            | MC_TYPE_MAJORDOMO | MC_TYPE_RAGNAROS => Some(s.encounter[field as usize]),
            MC_DATA_RUNE_ACTIVE_0
            | MC_DATA_RUNE_ACTIVE_1
            | MC_DATA_RUNE_ACTIVE_2
            | MC_DATA_RUNE_ACTIVE_3
            | MC_DATA_RUNE_ACTIVE_4
            | MC_DATA_RUNE_ACTIVE_5
            | MC_DATA_RUNE_ACTIVE_6 => {
                Some(s.rune_states[(field - MC_DATA_RUNE_ACTIVE_0) as usize])
            }
            MC_DATA_DOMO_SPAWNED => Some(s.domo_spawned),
            _ => None,
        }
    }

    /// `instance_molten_core::GetData64` : stored GUID,
    /// or `None` when empty (returns 0).
    pub(super) fn mc_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let guid = match field {
            MC_DATA_SULFURON => self.molten_core().map_or(ObjectGuid::EMPTY, |s| s.sulfuron),
            MC_DATA_GOLEMAGG => self.molten_core().map_or(ObjectGuid::EMPTY, |s| s.golemagg),
            MC_DATA_GARR => self.molten_core().map_or(ObjectGuid::EMPTY, |s| s.garr),
            MC_DATA_MAJORDOMO => self
                .molten_core()
                .map_or(ObjectGuid::EMPTY, |s| s.majordomo),
            _ => return None,
        };
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_molten_core::Save` : streams the live
    /// encounters + runes every call (no cached string).
    pub(super) fn mc_save(&self) -> Option<String> {
        self.molten_core().map(|s| {
            let e = s.encounter;
            let r = s.rune_states;
            format!(
                "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                e[0],
                e[1],
                e[2],
                e[3],
                e[4],
                e[5],
                e[6],
                e[7],
                e[8],
                e[9],
                r[0],
                r[1],
                r[2],
                r[3],
                r[4],
                r[5],
                r[6]
            )
        })
    }

    /// `instance_molten_core::Load`.
    pub(super) fn mc_load(&mut self, data: &str) {
        let mut encounter = [0u32; MC_INSTANCE_MC_MAX_ENCOUNTER];
        let mut runes = [0u32; 7];
        let mut tokens = data.split_whitespace();
        for slot in encounter.iter_mut().chain(runes.iter_mut()) {
            *slot = tokens.next().and_then(|t| t.parse().ok()).unwrap_or(0);
        }
        // Resets IN_PROGRESS encounters only, not runes
        //.
        for value in &mut encounter {
            if *value == IN_PROGRESS {
                *value = MC_NOT_STARTED;
            }
        }
        if let Some(s) = self.molten_core_mut() {
            s.encounter = encounter;
            s.rune_states = runes;
        }
        // Re-applies encounters through `SetData`.
        for (i, value) in encounter.iter().enumerate() {
            self.mc_set_data(i as u32, *value);
        }
        // Quirk : the rune re-apply loop passes the
        // constant field `DATA_RUNE_ACTIVE_0 + 16` (32), which matches
        // no `SetData` arm, so every iteration is a no-op; mirrored
        // literally.
        for value in runes {
            self.mc_set_data(MC_DATA_RUNE_ACTIVE_0 + 16, value);
        }
    }

    /// `GOHello_go_rune_MC` (`instance_molten_core.cpp:722-834`).
    /// F6 (JEF-290 S19e appendix): entry-routed from `go_ai_on_use`
    /// (rune GOs carry no GO-AI state). Per-rune `UpdateRune` arm, then
    /// the all-runes-DONE Majordomo summon (`SAY_RUNES_DESTROYED`) or
    /// the Ragnaros-room crash-recovery variant. The `Update` fire-anim
    /// pass stays as the load-recovery path (idempotent with this arm).
    /// Returns true when the used GO is a rune (handled).
    #[allow(clippy::too_many_lines)] // one oracle arm (`:722-834`)
    pub(super) fn mc_rune_hello(&mut self, user: ObjectGuid, go: ObjectGuid) -> bool {
        const RUNES: [(u32, u32, u32, u32); 7] = [
            (
                MC_RUNE_SULFURON,
                MC_TYPE_SULFURON,
                MC_DATA_RUNE_ACTIVE_0,
                178_187,
            ),
            (
                MC_RUNE_GEDDON,
                MC_TYPE_GEDDON,
                MC_DATA_RUNE_ACTIVE_1,
                178_188,
            ),
            (
                MC_RUNE_SHAZZRAH,
                MC_TYPE_SHAZZRAH,
                MC_DATA_RUNE_ACTIVE_2,
                178_189,
            ),
            (
                MC_RUNE_GOLEMAGG,
                MC_TYPE_GOLEMAGG,
                MC_DATA_RUNE_ACTIVE_3,
                178_190,
            ),
            (MC_RUNE_GARR, MC_TYPE_GARR, MC_DATA_RUNE_ACTIVE_4, 178_191),
            (
                MC_RUNE_MAGMADAR,
                MC_TYPE_MAGMADAR,
                MC_DATA_RUNE_ACTIVE_5,
                178_192,
            ),
            (
                MC_RUNE_GEHENNAS,
                MC_TYPE_GEHENNAS,
                MC_DATA_RUNE_ACTIVE_6,
                178_193,
            ),
        ];
        if self.molten_core().is_none() {
            return false;
        }
        let Some(entry) = self.object_entry(go) else {
            return false;
        };
        let Some((_, boss_type, rune_data, fire_anim)) =
            RUNES.iter().find(|(rune, _, _, _)| *rune == entry)
        else {
            return false;
        };
        // `UpdateRune`: only a DONE boss arms its rune.
        if self.mc_get_data(*boss_type) != Some(DONE) {
            return true;
        }
        if self.mc_get_data(*rune_data) != Some(DONE) {
            self.mc_set_data(*rune_data, DONE);
        }
        if let Some(fire) = self.nearest_gameobject_with_entry(go, *fire_anim, 20.0) {
            self.despawn_gameobject_now(fire);
        }
        if self.mc_get_data(MC_TYPE_RAGNAROS) == Some(DONE)
            || self.mc_get_data(MC_DATA_DOMO_SPAWNED) == Some(DONE)
        {
            return true;
        }
        for slot in 0..7u32 {
            if self.mc_get_data(MC_DATA_RUNE_ACTIVE_0 + slot) != Some(DONE) {
                return true;
            }
        }
        self.mc_set_data(MC_DATA_DOMO_SPAWNED, DONE);
        if self.mc_get_data(MC_TYPE_MAJORDOMO) == Some(DONE) {
            // Server crash/shutdown during the Ragnaros encounter:
            // Majordomo in the Ragnaros chamber with gossip to
            // resummon Ragnaros.
            if let Some(domo) = self.summon_creature(
                MC_NPC_MAJORDOMO,
                Position::new(847.103, -816.153, -229.775, 4.344),
                user,
                MC_TEMPSUMMON_TIMED_DESPAWN,
                2 * 3_600_000,
            ) {
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    MC_DOMO_RECOVERY_FLAGS,
                );
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                    1_080,
                );
                self.combat_stop(domo, false);
                let flags = self.object_get_field(domo, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags | MC_UNIT_NPC_FLAG_GOSSIP,
                );
            }
        } else {
            // Default case: Majordomo at the rune circle + the yell.
            if let Some(domo) = self.summon_creature(
                MC_NPC_MAJORDOMO,
                Position::new(758.089, -1176.71, -118.64, 3.12414),
                user,
                MC_TEMPSUMMON_MANUAL_DESPAWN,
                2 * 3_600_000,
            ) {
                self.do_script_text(MC_SAY_RUNES_DESTROYED, domo, None, -1);
            }
        }
        true
    }

    /// `instance_molten_core::Update`.
    pub(super) fn mc_update(&mut self, diff_ms: u32) {
        // `m_ObjectRemoveTimer`; uses strict `<`.
        let flush = if let Some(s) = self.molten_core_mut() {
            if s.object_remove_timer_ms < diff_ms {
                s.object_remove_timer_ms = 5000;
                true
            } else {
                s.object_remove_timer_ms -= diff_ms;
                false
            }
        } else {
            false
        };
        if flush {
            // (ii, S19e; `instance_molten_core.cpp:606`): no
            // remove-list seam exists; every Rust removal is an
            // immediate `despawn_*_now`, so the flush is vacuous and
            // the 5s re-arm below is the reachable part.
        }
        // No players: no rune use pass.
        if self.player_count() == 0 {
            return;
        }
        // Rune fire-anim cleanup : for each queued rune
        // GO, delete the nearest fire anim within 20 ft and mark the
        // rune DONE (`pRune->Use(pUser)` re-enters the `go_rune_MC`
        // hello, whose reachable instance effect is exactly this
        // `SetData`).
        // F6 (JEF-290 S19e appendix): the live-use path is
        // `GOHello_go_rune_MC` (`mc_rune_hello`, entry-routed from
        // `go_ai_on_use`); this `Update` pass stays as the load-recovery
        // path for runes already DONE at `OnObjectCreate`.
        let queued = self
            .molten_core()
            .map_or([ObjectGuid::EMPTY; 7], |s| s.go_use_guids);
        for (slot, rune) in queued.iter().enumerate() {
            if *rune == ObjectGuid::EMPTY || self.gameobject(*rune).is_none() {
                continue;
            }
            let Some(fire) =
                self.nearest_gameobject_with_entry(*rune, MC_GO_RUNE_FIRE_ANIM[slot], 20.0)
            else {
                continue;
            };
            self.despawn_gameobject_now(fire);
            self.mc_set_data(MC_DATA_RUNE_ACTIVE_0 + slot as u32, DONE);
            if let Some(s) = self.molten_core_mut() {
                s.go_use_guids[slot] = ObjectGuid::EMPTY;
            }
        }
    }

    // ------------------------------------------------ instance: blackrock spire

    pub(crate) fn brs_encounter(&self, index: usize) -> u32 {
        self.blackrock_spire().map_or(0, |s| s.encounter[index])
    }

    /// `instance_blackrock_spire::OnCreatureCreate`.
    pub(super) fn brs_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            BRS_NPC_LORD_VICTOR_NEFARIUS => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.nefarius = guid;
                }
            }
            BRS_NPC_REND_BLACKHAND => {
                // Only the original Rend is saved.
                let empty = self.blackrock_spire().is_none_or(|s| s.rend.is_empty());
                if empty {
                    if let Some(s) = self.blackrock_spire_mut() {
                        s.rend = guid;
                    }
                }
            }
            BRS_NPC_GYTH => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.gyth = guid;
                }
            }
            BRS_NPC_SCARSHIELD_INFILTRATOR => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.infiltrator = guid;
                }
            }
            BRS_NPC_DRAKKISATH => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.drakkisath = guid;
                }
            }
            BRS_NPC_THE_BEAST => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.beast = guid;
                }
            }
            BRS_NPC_BLACKHAND_SUMMONER | BRS_NPC_BLACKHAND_VETERAN => {
                if let Some(s) = self.blackrock_spire_mut() {
                    if !s.room_event_mobs.contains(&guid) {
                        s.room_event_mobs.push(guid);
                    }
                }
            }
            BRS_NPC_FIREBRAND_GRUNT => {
                // 14.26% chance to spawn Bannok Grimaxe (entry 9596)
                // instead of one of his 3 placeholders.
                // Recorded deviation (S19e,
                // `instance_blackrock_spire.cpp:289`): the Bannok swap
                // needs `UpdateEntry`; no entry-swap helper exists on
                // `Map`. The roll and flag are kept so the integrator
                // sees where the swap belongs.
                let low = guid.counter();
                if low == 44_020 || low == 43_764 || low == 44_327 {
                    let already = self.blackrock_spire().is_none_or(|s| s.bannok_spawned);
                    if !already && self.spell_rng().irand(0, 99) < 5 {
                        if let Some(s) = self.blackrock_spire_mut() {
                            s.bannok_spawned = true;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// `instance_blackrock_spire::OnObjectCreate`.
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn brs_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            BRS_GO_BLACKROCK_ALTAR => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.blackrock_altar = guid;
                }
            }
            BRS_GO_EMBERSEER_IN => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.emberseer_in_door = guid;
                }
                if self.brs_encounter(BRS_TYPE_ROOM_EVENT as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_EMBERSEER_OUT => {
                // GUID stored by the but never read back;
                // only the DONE-gate below is implemented.
                if self.brs_encounter(BRS_TYPE_EMBERSEER as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_GYTH_ENTRY_DOOR => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.gyth_entry_door = guid;
                }
            }
            BRS_GO_GYTH_COMBAT_DOOR => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.gyth_combat_door = guid;
                }
            }
            BRS_GO_GYTH_EXIT_DOOR => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.gyth_exit_door = guid;
                }
                if self.brs_encounter(BRS_TYPE_STADIUM as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_DRAKKISATH_DOOR1 => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.drakkisath_door1 = guid;
                }
                if self.brs_encounter(BRS_TYPE_DRAKKISATH as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_DRAKKISATH_DOOR2 => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.drakkisath_door2 = guid;
                }
                if self.brs_encounter(BRS_TYPE_DRAKKISATH as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_ROOM_1_RUNE => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.room_runes[0] = guid;
                }
            }
            BRS_GO_ROOM_2_RUNE => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.room_runes[1] = guid;
                }
            }
            BRS_GO_ROOM_3_RUNE => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.room_runes[2] = guid;
                }
            }
            BRS_GO_ROOM_4_RUNE => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.room_runes[3] = guid;
                }
            }
            BRS_GO_ROOM_5_RUNE => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.room_runes[4] = guid;
                }
            }
            BRS_GO_ROOM_6_RUNE => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.room_runes[5] = guid;
                }
            }
            BRS_GO_ROOM_7_RUNE => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.room_runes[6] = guid;
                }
            }
            BRS_GO_DOOR_URBS => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.ubrs_door = guid;
                }
                if self.brs_encounter(BRS_TYPE_EVENT_DOOR_UBRS as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_BRAZIER01 => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.braziers[0] = guid;
                }
                if self.brs_encounter(BRS_TYPE_EVENT_DOOR_UBRS as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_BRAZIER02 => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.braziers[1] = guid;
                }
                if self.brs_encounter(BRS_TYPE_EVENT_DOOR_UBRS as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_BRAZIER03 => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.braziers[2] = guid;
                }
                if self.brs_encounter(BRS_TYPE_EVENT_DOOR_UBRS as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_BRAZIER04 => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.braziers[3] = guid;
                }
                if self.brs_encounter(BRS_TYPE_EVENT_DOOR_UBRS as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_BRAZIER05 => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.braziers[4] = guid;
                }
                if self.brs_encounter(BRS_TYPE_EVENT_DOOR_UBRS as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRS_GO_BRAZIER06 => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.braziers[5] = guid;
                }
                if self.brs_encounter(BRS_TYPE_EVENT_DOOR_UBRS as usize) == DONE {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            _ => {}
        }
    }

    /// `instance_blackrock_spire::SetData`.
    #[allow(clippy::too_many_lines)] // one override body
    pub(crate) fn brs_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            BRS_TYPE_ROOM_EVENT => {
                if data == DONE {
                    let door = self
                        .blackrock_spire()
                        .map_or(ObjectGuid::EMPTY, |s| s.emberseer_in_door);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                    }
                }
                if let Some(s) = self.blackrock_spire_mut() {
                    s.encounter[BRS_TYPE_ROOM_EVENT as usize] = data;
                }
            }
            BRS_TYPE_EMBERSEER => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.encounter[BRS_TYPE_EMBERSEER as usize] = data;
                }
            }
            BRS_TYPE_FLAMEWREATH => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.encounter[BRS_TYPE_FLAMEWREATH as usize] = data;
                }
            }
            BRS_TYPE_STADIUM => {
                // Don't set the same data twice. The
                // `break` still falls through to the save block below.
                if self.brs_encounter(BRS_TYPE_STADIUM as usize) != data {
                    let entry_door = self
                        .blackrock_spire()
                        .map_or(ObjectGuid::EMPTY, |s| s.gyth_entry_door);
                    if entry_door != ObjectGuid::EMPTY {
                        self.use_door(entry_door);
                    }
                    if data == IN_PROGRESS {
                        // F6: `StartNextDialogueText(SAY_NEFARIUS_INTRO_1)`
                        // (`instance_blackrock_spire.cpp:320`).
                        self.brs_start_next_dialogue(BRS_SAY_NEFARIUS_INTRO_1);
                    } else if data == DONE {
                        self.brs_despawn_stadium_spectators();
                        let exit_door = self
                            .blackrock_spire()
                            .map_or(ObjectGuid::EMPTY, |s| s.gyth_exit_door);
                        if exit_door != ObjectGuid::EMPTY {
                            self.use_door(exit_door);
                        }
                    } else if data == BRS_FAIL {
                        // Despawn Nefarius, Rend and the spectators on fail
                        // (the others are despawned OnCreatureEvade).
                        let (nefarius, rend, gyth) = self.blackrock_spire().map_or(
                            (ObjectGuid::EMPTY, ObjectGuid::EMPTY, ObjectGuid::EMPTY),
                            |s| (s.nefarius, s.rend, s.gyth),
                        );
                        for guid in [nefarius, rend, gyth] {
                            if guid != ObjectGuid::EMPTY {
                                self.despawn_creature_now(guid, 0);
                            }
                        }
                        self.brs_despawn_stadium_spectators();
                        if let Some(s) = self.blackrock_spire_mut() {
                            s.stadium_event_timer = 0;
                            s.stadium_mobs_alive = 0;
                            s.stadium_waves = 0;
                        }
                    }
                    if let Some(s) = self.blackrock_spire_mut() {
                        s.encounter[BRS_TYPE_STADIUM as usize] = data;
                    }
                }
            }
            BRS_TYPE_VALTHALAK => {
                if let Some(s) = self.blackrock_spire_mut() {
                    s.encounter[BRS_TYPE_VALTHALAK as usize] = data;
                }
            }
            BRS_TYPE_EVENT_DOOR_UBRS => {
                if data == DONE {
                    if let Some(s) = self.blackrock_spire_mut() {
                        s.ubrs_door_timer = 2000;
                    }
                }
                if let Some(s) = self.blackrock_spire_mut() {
                    s.encounter[BRS_TYPE_EVENT_DOOR_UBRS as usize] = data;
                }
            }
            BRS_TYPE_SOLAKAR => {
                if data == BRS_FAIL {
                    let running = self
                        .blackrock_spire()
                        .is_some_and(|s| s.father_flame_timer != 0);
                    if running {
                        // `DoRespawnGameObject(m_uiFatherFlameGUID, ...)`
                        // is commented out.
                        if let Some(s) = self.blackrock_spire_mut() {
                            s.father_flame_timer = 0;
                            s.father_flame_wave_count = 0;
                        }
                    }
                }
                if data == IN_PROGRESS {
                    if let Some(s) = self.blackrock_spire_mut() {
                        s.father_flame_timer = 5000;
                    }
                }
                if let Some(s) = self.blackrock_spire_mut() {
                    s.encounter[BRS_TYPE_SOLAKAR as usize] = data;
                }
            }
            BRS_TYPE_DRAKKISATH => {
                if data == DONE {
                    let (door1, door2) = self
                        .blackrock_spire()
                        .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                            (s.drakkisath_door1, s.drakkisath_door2)
                        });
                    if door1 != ObjectGuid::EMPTY {
                        self.use_door(door1);
                    }
                    if door2 != ObjectGuid::EMPTY {
                        self.use_door(door2);
                    }
                }
                if let Some(s) = self.blackrock_spire_mut() {
                    s.encounter[BRS_TYPE_DRAKKISATH as usize] = data;
                }
            }
            _ => return false,
        }
        // Refreshes `strInstData` from the fixed 8-slot stream on ANY
        // field set DONE ; separator form, no trailing space.
        if data == DONE {
            if let Some(s) = self.blackrock_spire_mut() {
                let e = s.encounter;
                s.save_string = format!(
                    "{} {} {} {} {} {} {} {}",
                    e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7]
                );
            }
        }
        true
    }

    /// `instance_blackrock_spire::OnCreatureDeath`.
    pub(super) fn brs_on_creature_death(&mut self, victim: ObjectGuid) {
        let Some(entry) = self.object_entry(victim) else {
            return;
        };
        match entry {
            BRS_NPC_CHROMATIC_WHELP | BRS_NPC_CHROMATIC_DRAGON | BRS_NPC_BLACKHAND_HANDLER => {
                // Only summoned stadium mobs count; same-entry mobs already
                // spawned in the instance are ignored.
                // `IsTemporarySummon` == membership in `summons`
                // (spells.rs precedent).
                if !self.summons.contains_key(&victim) {
                    return;
                }
                // 5% chance for Nefarius or Rend to taunt.
                if self.spell_rng().irand(0, 100) < 5 {
                    let nefarius = self
                        .blackrock_spire()
                        .map_or(ObjectGuid::EMPTY, |s| s.nefarius);
                    if !nefarius.is_empty() && self.creatures.contains_key(&nefarius) {
                        // `PickRandomValue` over the 8 taunts.
                        let taunts = [
                            BRS_SAY_NEFARIUS_TAUNT1,
                            BRS_SAY_NEFARIUS_TAUNT2,
                            BRS_SAY_NEFARIUS_TAUNT3,
                            BRS_SAY_NEFARIUS_TAUNT4,
                            BRS_SAY_NEFARIUS_TAUNT5,
                            BRS_SAY_NEFARIUS_TAUNT6,
                            BRS_SAY_NEFARIUS_TAUNT7,
                            BRS_SAY_NEFARIUS_TAUNT8,
                        ];
                        let pick = self.spell_rng().irand(0, 7) as usize;
                        self.do_script_text(taunts[pick], nefarius, None, -1);
                    }
                }
                if self.spell_rng().irand(0, 100) < 5 {
                    let rend = self.blackrock_spire().map_or(ObjectGuid::EMPTY, |s| s.rend);
                    if !rend.is_empty() && self.creatures.contains_key(&rend) {
                        let taunts = [
                            BRS_SAY_REND_TAUNT1,
                            BRS_SAY_REND_TAUNT2,
                            BRS_SAY_REND_TAUNT3,
                            BRS_SAY_REND_TAUNT4,
                        ];
                        let pick = self.spell_rng().irand(0, 3) as usize;
                        self.do_script_text(taunts[pick], rend, None, -1);
                    }
                }
                let (alive, waves) = if let Some(s) = self.blackrock_spire_mut() {
                    s.stadium_mobs_alive = s.stadium_mobs_alive.wrapping_sub(1);
                    (s.stadium_mobs_alive, s.stadium_waves)
                } else {
                    return;
                };
                if alive == 0 && waves == BRS_MAX_STADIUM_WAVES {
                    self.brs_send_next_stadium_wave();
                }
            }
            BRS_NPC_GYTH | BRS_NPC_REND_BLACKHAND => {
                if !self.summons.contains_key(&victim) {
                    return;
                }
                let alive = if let Some(s) = self.blackrock_spire_mut() {
                    s.stadium_mobs_alive = s.stadium_mobs_alive.wrapping_sub(1);
                    s.stadium_mobs_alive
                } else {
                    return;
                };
                if alive == 0 {
                    // F6: `StartNextDialogueText(SAY_NEFARIUS_VICTORY)`
                    // (gyth-arena cleared).
                    self.brs_start_next_dialogue(BRS_SAY_NEFARIUS_VICTORY);
                }
            }
            _ => {}
        }
    }

    /// `instance_blackrock_spire::OnCreatureEvade` . No
    /// `instance_on_creature_evade` dispatcher exists on `Map` yet; the
    /// integrator wires this when one is added.
    pub(super) fn brs_on_creature_evade(&mut self, creature: ObjectGuid) {
        let Some(entry) = self.object_entry(creature) else {
            return;
        };
        match entry {
            BRS_NPC_CHROMATIC_WHELP
            | BRS_NPC_CHROMATIC_DRAGON
            | BRS_NPC_BLACKHAND_HANDLER
            | BRS_NPC_GYTH
            | BRS_NPC_REND_BLACKHAND => {
                if !self.summons.contains_key(&creature) {
                    return;
                }
                self.brs_set_data(BRS_TYPE_STADIUM, BRS_FAIL);
                self.despawn_creature_now(creature, 0);
            }
            _ => {}
        }
    }

    /// `instance_blackrock_spire::SetData64`.
    pub(super) fn brs_set_data64(&mut self, field: u32, data: ObjectGuid) -> bool {
        if field != BRS_TYPE_ROOM_EVENT {
            return false;
        }
        if self.brs_encounter(BRS_TYPE_ROOM_EVENT as usize) != IN_PROGRESS {
            return false;
        }
        let mut remaining = 0u32;
        for i in 0..BRS_MAX_ROOMS {
            let rune = self
                .blackrock_spire()
                .map_or(ObjectGuid::EMPTY, |s| s.room_runes[i]);
            if rune.is_empty() {
                // Rune already processed.
                continue;
            }
            let mut sorted = self
                .blackrock_spire()
                .map_or(Vec::new(), |s| s.room_mobs_sorted[i].clone());
            sorted.retain(|guid| *guid != data);
            let empty = sorted.is_empty();
            if let Some(s) = self.blackrock_spire_mut() {
                s.room_mobs_sorted[i] = sorted;
            }
            if empty {
                if rune != ObjectGuid::EMPTY {
                    self.use_door(rune);
                }
                if let Some(s) = self.blackrock_spire_mut() {
                    s.room_runes[i] = ObjectGuid::EMPTY;
                }
            } else {
                remaining += 1;
            }
        }
        if remaining == 0 {
            self.brs_set_data(BRS_TYPE_ROOM_EVENT, DONE);
        }
        true
    }

    /// `instance_blackrock_spire::GetData`.
    pub(super) fn brs_get_data(&self, field: u32) -> Option<u32> {
        let s = self.blackrock_spire()?;
        match field {
            BRS_TYPE_ROOM_EVENT => Some(s.encounter[BRS_TYPE_ROOM_EVENT as usize]),
            BRS_TYPE_EMBERSEER => Some(s.encounter[BRS_TYPE_EMBERSEER as usize]),
            BRS_TYPE_FLAMEWREATH => Some(s.encounter[BRS_TYPE_FLAMEWREATH as usize]),
            BRS_TYPE_STADIUM => Some(s.encounter[BRS_TYPE_STADIUM as usize]),
            BRS_TYPE_VALTHALAK => Some(s.encounter[BRS_TYPE_VALTHALAK as usize]),
            BRS_TYPE_EVENT_DOOR_UBRS => Some(s.encounter[BRS_TYPE_EVENT_DOOR_UBRS as usize]),
            BRS_TYPE_SOLAKAR => Some(s.encounter[BRS_TYPE_SOLAKAR as usize]),
            BRS_TYPE_DRAKKISATH => Some(s.encounter[BRS_TYPE_DRAKKISATH as usize]),
            _ => None,
        }
    }

    /// `instance_blackrock_spire::GetData64` . A stored GUID is
    /// returned only when non-empty (the returns 0 then).
    pub(crate) fn brs_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let guid = match field {
            BRS_GO_BLACKROCK_ALTAR => self.blackrock_spire().map(|s| s.blackrock_altar),
            BRS_NPC_LORD_VICTOR_NEFARIUS => self.blackrock_spire().map(|s| s.nefarius),
            BRS_NPC_REND_BLACKHAND => self.blackrock_spire().map(|s| s.rend),
            BRS_NPC_GYTH => self.blackrock_spire().map(|s| s.gyth),
            BRS_NPC_SCARSHIELD_INFILTRATOR => self.blackrock_spire().map(|s| s.infiltrator),
            BRS_GO_GYTH_COMBAT_DOOR => self.blackrock_spire().map(|s| s.gyth_combat_door),
            BRS_NPC_DRAKKISATH => self.blackrock_spire().map(|s| s.drakkisath),
            BRS_NPC_THE_BEAST => self.blackrock_spire().map(|s| s.beast),
            _ => None,
        }?;
        if guid.is_empty() { None } else { Some(guid) }
    }

    /// `instance_blackrock_spire::Save` : returns the cached string
    /// refreshed by `brs_set_data`, not a live recomputation.
    pub(super) fn brs_save(&self) -> Option<String> {
        self.blackrock_spire().map(|s| s.save_string.clone())
    }

    /// `instance_blackrock_spire::Load`.
    pub(super) fn brs_load(&mut self, data: &str) {
        let mut loaded = [0u32; BRS_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = BRS_NOT_STARTED;
            }
        }
        if let Some(s) = self.blackrock_spire_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {}",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7]
            );
        }
    }

    /// `instance_blackrock_spire::Update`.
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn brs_update(&mut self, diff_ms: u32) {
        // F6: stadium dialogue tick (`DialogueUpdate`, S19e).
        self.brs_dialogue_update(diff_ms);
        let stadium_timer = self.blackrock_spire().map_or(0, |s| s.stadium_event_timer);
        if stadium_timer != 0 {
            if stadium_timer <= diff_ms {
                self.brs_send_next_stadium_wave();
            } else if let Some(s) = self.blackrock_spire_mut() {
                s.stadium_event_timer -= diff_ms;
            }
        }
        // UBRS brazier/door sequence.
        let (ubrs_timer, ubrs_step) = self
            .blackrock_spire()
            .map_or((0, 0), |s| (s.ubrs_door_timer, s.ubrs_door_step));
        if ubrs_timer != 0 {
            if ubrs_timer <= diff_ms {
                let (b1, b2, b3, b4, b5, b6, door) = self.blackrock_spire().map_or(
                    (
                        ObjectGuid::EMPTY,
                        ObjectGuid::EMPTY,
                        ObjectGuid::EMPTY,
                        ObjectGuid::EMPTY,
                        ObjectGuid::EMPTY,
                        ObjectGuid::EMPTY,
                        ObjectGuid::EMPTY,
                    ),
                    |s| {
                        (
                            s.braziers[0],
                            s.braziers[1],
                            s.braziers[2],
                            s.braziers[3],
                            s.braziers[4],
                            s.braziers[5],
                            s.ubrs_door,
                        )
                    },
                );
                match ubrs_step {
                    0 => {
                        if b1 != ObjectGuid::EMPTY {
                            self.use_door(b1);
                        }
                        if b2 != ObjectGuid::EMPTY {
                            self.use_door(b2);
                        }
                        if let Some(s) = self.blackrock_spire_mut() {
                            s.ubrs_door_timer = 3000;
                            s.ubrs_door_step += 1;
                        }
                    }
                    1 => {
                        if b3 != ObjectGuid::EMPTY {
                            self.use_door(b3);
                        }
                        if b4 != ObjectGuid::EMPTY {
                            self.use_door(b4);
                        }
                        if let Some(s) = self.blackrock_spire_mut() {
                            s.ubrs_door_timer = 3000;
                            s.ubrs_door_step += 1;
                        }
                    }
                    2 => {
                        if b5 != ObjectGuid::EMPTY {
                            self.use_door(b5);
                        }
                        if b6 != ObjectGuid::EMPTY {
                            self.use_door(b6);
                        }
                        if let Some(s) = self.blackrock_spire_mut() {
                            s.ubrs_door_timer = 3000;
                            s.ubrs_door_step += 1;
                        }
                    }
                    _ => {
                        if door != ObjectGuid::EMPTY {
                            self.use_door(door);
                        }
                        if let Some(s) = self.blackrock_spire_mut() {
                            s.ubrs_door_step = 0;
                            s.ubrs_door_timer = 0;
                        }
                    }
                }
            } else if let Some(s) = self.blackrock_spire_mut() {
                s.ubrs_door_timer -= diff_ms;
            }
        }
        // Rookery/Solakar waves while the event runs.
        if self.brs_encounter(BRS_TYPE_SOLAKAR as usize) == IN_PROGRESS {
            let (flame_timer, wave_count) = self.blackrock_spire().map_or((0, 0), |s| {
                (s.father_flame_timer, s.father_flame_wave_count)
            });
            if flame_timer <= diff_ms {
                if wave_count == 0 {
                    // First wave is a Rookery Hatcher with a yell.
                    if let Some(hatcher) = self.summon_creature(
                        BRS_NPC_ROOKERY_HATCHER,
                        Position::new(55.232_34, -265.751_28, 93.883, 5.0),
                        ObjectGuid::EMPTY,
                        BRS_TEMPSUMMON_DEAD_DESPAWN,
                        3_600_000, // `HOUR * IN_MILLISECONDS`
                    ) {
                        self.do_script_text(BRS_SAY_ROOKERY_EVENT_START, hatcher, None, -1);
                    }
                    self.summon_creature(
                        BRS_NPC_ROOKERY_HATCHER,
                        Position::new(60.011_333, -263.914_7, 94.022, 5.0),
                        ObjectGuid::EMPTY,
                        BRS_TEMPSUMMON_DEAD_DESPAWN,
                        3_600_000,
                    );
                    let delay = self.spell_rng().irand(30_000, 40_000) as u32;
                    if let Some(s) = self.blackrock_spire_mut() {
                        s.father_flame_timer = delay;
                        s.father_flame_wave_count += 1;
                    }
                } else if wave_count < 5 {
                    // `urand(0, 2)` wave mix.
                    let pick = self.spell_rng().irand(0, 2);
                    let guardian = Position::new(55.232_34, -265.751_28, 93.883, 5.0);
                    let hatchery = Position::new(60.011_333, -263.914_7, 94.022, 5.0);
                    match pick {
                        0 => {
                            self.summon_creature(
                                BRS_NPC_ROOKERY_GUARDIAN,
                                guardian,
                                ObjectGuid::EMPTY,
                                BRS_TEMPSUMMON_DEAD_DESPAWN,
                                3_600_000,
                            );
                            self.summon_creature(
                                BRS_NPC_ROOKERY_GUARDIAN,
                                hatchery,
                                ObjectGuid::EMPTY,
                                BRS_TEMPSUMMON_DEAD_DESPAWN,
                                3_600_000,
                            );
                        }
                        1 => {
                            self.summon_creature(
                                BRS_NPC_ROOKERY_HATCHER,
                                guardian,
                                ObjectGuid::EMPTY,
                                BRS_TEMPSUMMON_DEAD_DESPAWN,
                                3_600_000,
                            );
                            self.summon_creature(
                                BRS_NPC_ROOKERY_HATCHER,
                                hatchery,
                                ObjectGuid::EMPTY,
                                BRS_TEMPSUMMON_DEAD_DESPAWN,
                                3_600_000,
                            );
                        }
                        _ => {
                            self.summon_creature(
                                BRS_NPC_ROOKERY_GUARDIAN,
                                guardian,
                                ObjectGuid::EMPTY,
                                BRS_TEMPSUMMON_DEAD_DESPAWN,
                                3_600_000,
                            );
                            self.summon_creature(
                                BRS_NPC_ROOKERY_HATCHER,
                                hatchery,
                                ObjectGuid::EMPTY,
                                BRS_TEMPSUMMON_DEAD_DESPAWN,
                                3_600_000,
                            );
                        }
                    }
                    let delay = self.spell_rng().irand(30_000, 40_000) as u32;
                    if let Some(s) = self.blackrock_spire_mut() {
                        s.father_flame_timer = delay;
                        s.father_flame_wave_count += 1;
                    }
                } else {
                    self.summon_creature(
                        BRS_NPC_SOLAKAR,
                        Position::new(43.768_5, -259.82, 91.648_3, 0.0),
                        ObjectGuid::EMPTY,
                        BRS_TEMPSUMMON_DEAD_DESPAWN,
                        3_600_000,
                    );
                    self.brs_set_data(BRS_TYPE_SOLAKAR, DONE);
                    if let Some(s) = self.blackrock_spire_mut() {
                        s.father_flame_timer = 0;
                    }
                }
            } else if let Some(s) = self.blackrock_spire_mut() {
                s.father_flame_timer -= diff_ms;
            }
        }
    }

    /// `instance_blackrock_spire::DespawnStadiumSpectators`.
    fn brs_despawn_stadium_spectators(&mut self) {
        let spectators = self
            .blackrock_spire()
            .map_or(Vec::new(), |s| s.stadium_spectators.clone());
        if let Some(s) = self.blackrock_spire_mut() {
            s.stadium_spectators.clear();
        }
        for guid in spectators {
            self.despawn_creature_now(guid, 0);
        }
    }

    /// `instance_blackrock_spire::DoSendNextStadiumWave`.
    #[allow(clippy::cast_precision_loss)] // Urand jitter
    fn brs_send_next_stadium_wave(&mut self) {
        let waves = self.blackrock_spire().map_or(0, |s| s.stadium_waves);
        match waves.cmp(&BRS_MAX_STADIUM_WAVES) {
            core::cmp::Ordering::Less => {
                let nefarius = self
                    .blackrock_spire()
                    .map_or(ObjectGuid::EMPTY, |s| s.nefarius);
                if !nefarius.is_empty() {
                    let mut first: Option<ObjectGuid> = None;
                    let mut spawned = 0u32;
                    for entry in BRS_STADIUM_EVENT_NPCS[waves as usize] {
                        if entry == 0 {
                            continue;
                        }
                        // `GetRandomPoint(..., 7.0f)` + x clamp :
                        // no random-point helper; `irand` jitter approximates.
                        let jx = self.spell_rng().irand(-70, 70) as f32 / 10.0;
                        let jy = self.spell_rng().irand(-70, 70) as f32 / 10.0;
                        let at = Position::new(
                            (BRS_STADIUM_LOCS[0][0] + jx).min(BRS_STADIUM_LOCS[0][0]),
                            BRS_STADIUM_LOCS[0][1] + jy,
                            BRS_STADIUM_LOCS[0][2],
                            0.0,
                        );
                        if let Some(mob) = self.summon_creature(
                            entry,
                            at,
                            nefarius,
                            BRS_TEMPSUMMON_DEAD_DESPAWN,
                            0,
                        ) {
                            if first.is_none() {
                                first = Some(mob);
                            }
                            // Recorded deviation (S19e,
                            // `instance_blackrock_spire.cpp:549`):
                            // `JoinCreatureGroup` has no group-formation
                            // seam on `Map`; the wave mobs stay ungrouped.
                            spawned += 1;
                        }
                    }
                    if let Some(leader) = first {
                        // `MoveWaypoint(0, PATH_FROM_SPECIAL, 0, 0,
                        // WAYPOINT_ID_STADIUM, true)` : the explicit
                        // path id has no helper; the DB waypoint lookup by entry
                        // (10442 == WAYPOINT_ID_STADIUM) approximates.
                        self.creature_move_waypoint(leader, 0, true);
                    }
                    if let Some(s) = self.blackrock_spire_mut() {
                        s.stadium_mobs_alive += spawned;
                    }
                }
                // Fires even when Nefarius is gone (sits outside the
                // `GetCreature` gate).
                let combat_door = self
                    .blackrock_spire()
                    .map_or(ObjectGuid::EMPTY, |s| s.gyth_combat_door);
                if combat_door != ObjectGuid::EMPTY {
                    self.use_door(combat_door);
                }
            }
            core::cmp::Ordering::Equal => {
                // F6: all waves cleared — Gyth intro
                // (`StartNextDialogueText(SAY_NEFARIUS_LOSE1)`,
                // `instance_blackrock_spire.cpp:562`).
                self.brs_start_next_dialogue(BRS_SAY_NEFARIUS_LOSE1);
            }
            core::cmp::Ordering::Greater => {
                // Send Gyth.
                let nefarius = self
                    .blackrock_spire()
                    .map_or(ObjectGuid::EMPTY, |s| s.nefarius);
                if !nefarius.is_empty() {
                    // Stop Nefarius and put him back in place.
                    self.creature_move_idle(nefarius);
                    let back = Position::new(
                        BRS_STADIUM_LOCS[5][0],
                        BRS_STADIUM_LOCS[5][1],
                        BRS_STADIUM_LOCS[5][2],
                        0.0,
                    );
                    self.creature_move_point(nefarius, 0, back, 0, 0.0, BRS_STADIUM_LOCS[5][3]);
                    if let Some(gyth) = self.summon_creature(
                        BRS_NPC_GYTH,
                        Position::new(
                            BRS_STADIUM_LOCS[1][0],
                            BRS_STADIUM_LOCS[1][1],
                            BRS_STADIUM_LOCS[1][2],
                            0.0,
                        ),
                        nefarius,
                        BRS_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    ) {
                        self.set_walk(gyth, false);
                        self.creature_move_waypoint(gyth, 0, true);
                    }
                }
                // Set to 2, because Rend will be summoned later during the fight
                //.
                if let Some(s) = self.blackrock_spire_mut() {
                    s.stadium_mobs_alive = 2;
                }
                let combat_door = self
                    .blackrock_spire()
                    .map_or(ObjectGuid::EMPTY, |s| s.gyth_combat_door);
                if combat_door != ObjectGuid::EMPTY {
                    self.use_door(combat_door);
                }
            }
        }
        if let Some(s) = self.blackrock_spire_mut() {
            s.stadium_waves += 1;
            // Stop the timer when all the waves have been sent.
            if s.stadium_waves >= BRS_MAX_STADIUM_WAVES {
                s.stadium_event_timer = 0;
            } else {
                s.stadium_event_timer = 60_000;
            }
        }
    }

    /// `instance_blackrock_spire::DoSortRoomEventMobs`.
    /// Called from the LBRS areatrigger ; no areatrigger dispatcher
    /// exists on `Map`, so the integrator wires this with that trigger.
    pub fn brs_sort_room_event_mobs(&mut self) {
        if self.brs_encounter(BRS_TYPE_ROOM_EVENT as usize) != BRS_NOT_STARTED {
            return;
        }
        for i in 0..BRS_MAX_ROOMS {
            let rune = self
                .blackrock_spire()
                .map_or(ObjectGuid::EMPTY, |s| s.room_runes[i]);
            if rune.is_empty() {
                continue;
            }
            let Some(rune_pos) = self.object_position(rune) else {
                continue;
            };
            let mobs = self
                .blackrock_spire()
                .map_or(Vec::new(), |s| s.room_event_mobs.clone());
            let mut sorted = Vec::new();
            for guid in mobs {
                let alive = self.creatures.get(&guid).is_some_and(|c| c.unit.is_alive());
                if !alive {
                    continue;
                }
                let close = self
                    .object_position(guid)
                    .is_some_and(|pos| crate::visibility::dist3d(pos, rune_pos) <= 10.0);
                if close {
                    sorted.push(guid);
                }
            }
            if let Some(s) = self.blackrock_spire_mut() {
                s.room_mobs_sorted[i] = sorted;
            }
        }
        self.brs_set_data(BRS_TYPE_ROOM_EVENT, IN_PROGRESS);
    }

    /// BRS stadium dialogue table (`aStadiumDialogue`,
    /// `instance_blackrock_spire.cpp:101-103`, S19e): (text, speaker, timer
    /// ms), terminator `(0, 0, 0)`. The first field doubles as the
    /// `JustDidDialogueStep` argument — including NPC entries (the handler
    /// and Rend rows), matching `DialogueHelper::DoNextDialogueStep`.
    #[allow(clippy::cast_possible_wrap)] // oracle ids fit `i32`
    const BRS_STADIUM_DIALOGUE: [(i32, u32, u32); 11] = [
        (BRS_NPC_LORD_VICTOR_NEFARIUS as i32, 0, 1_000),
        (
            BRS_SAY_NEFARIUS_INTRO_1,
            BRS_NPC_LORD_VICTOR_NEFARIUS,
            7_000,
        ),
        (
            BRS_SAY_NEFARIUS_INTRO_2,
            BRS_NPC_LORD_VICTOR_NEFARIUS,
            5_000,
        ),
        (BRS_NPC_BLACKHAND_HANDLER as i32, 0, 0),
        (BRS_SAY_NEFARIUS_LOSE1, BRS_NPC_LORD_VICTOR_NEFARIUS, 3_000),
        (BRS_SAY_REND_ATTACK, BRS_NPC_REND_BLACKHAND, 2_000),
        (
            BRS_SAY_NEFARIUS_WARCHIEF,
            BRS_NPC_LORD_VICTOR_NEFARIUS,
            3_000,
        ),
        (BRS_SAY_NEFARIUS_PACING, BRS_NPC_LORD_VICTOR_NEFARIUS, 0),
        (
            BRS_SAY_NEFARIUS_VICTORY,
            BRS_NPC_LORD_VICTOR_NEFARIUS,
            5_000,
        ),
        (BRS_NPC_REND_BLACKHAND as i32, 0, 0),
        (0, 0, 0),
    ];

    /// `DialogueHelper::StartNextDialogueText` for the BRS stadium dialogue
    /// (`ScriptedInstance.cpp:216-253`): find the text row and step
    /// immediately; unknown entries log nothing and stay idle (oracle
    /// logs an error — no script logger on `Map`).
    /// F6 (JEF-290 S19e appendix).
    pub(super) fn brs_start_next_dialogue(&mut self, text_entry: i32) {
        let pos = Self::BRS_STADIUM_DIALOGUE
            .iter()
            .position(|(text, _, _)| *text == text_entry);
        if let Some(s) = self.blackrock_spire_mut() {
            s.dialogue_pos = pos;
            s.dialogue_timer_ms = 0;
        }
        if pos.is_some() {
            self.brs_dialogue_step();
        }
    }

    /// `DialogueHelper::DialogueUpdate` for the BRS stadium dialogue
    /// (`ScriptedInstance.cpp:311-321`). Called from `brs_update`.
    /// F6 (JEF-290 S19e appendix).
    pub(super) fn brs_dialogue_update(&mut self, diff_ms: u32) {
        let timer = self.blackrock_spire().map_or(0, |s| s.dialogue_timer_ms);
        if timer == 0 {
            return;
        }
        if timer <= diff_ms {
            if let Some(s) = self.blackrock_spire_mut() {
                s.dialogue_timer_ms = 0;
            }
            self.brs_dialogue_step();
        } else if let Some(s) = self.blackrock_spire_mut() {
            s.dialogue_timer_ms = timer - diff_ms;
        }
    }

    /// One `DialogueHelper::DoNextDialogueStep` (`ScriptedInstance.cpp:256-309`):
    /// say the text via the speaker, run `JustDidDialogueStep`, advance,
    /// arm the row timer; the terminator row idles the runner.
    fn brs_dialogue_step(&mut self) {
        let Some(pos) = self.blackrock_spire().and_then(|s| s.dialogue_pos) else {
            return;
        };
        let Some((text, speaker, timer)) = Self::BRS_STADIUM_DIALOGUE.get(pos).copied() else {
            if let Some(s) = self.blackrock_spire_mut() {
                s.dialogue_pos = None;
                s.dialogue_timer_ms = 0;
            }
            return;
        };
        if text == 0 {
            if let Some(s) = self.blackrock_spire_mut() {
                s.dialogue_pos = None;
                s.dialogue_timer_ms = 0;
            }
            return;
        }
        if speaker != 0 {
            if let Some(speaker_guid) = self.brs_speaker_for_entry(speaker) {
                self.do_script_text(text, speaker_guid, None, -1);
            }
        }
        self.brs_just_did_dialogue_step(text);
        if let Some(s) = self.blackrock_spire_mut() {
            s.dialogue_pos = Some(pos + 1);
            s.dialogue_timer_ms = timer;
        }
    }

    /// `instance_blackrock_spire::JustDidDialogueStep` . The
    /// `DialogueHelper` sequencing (`StartNextDialogueText`,
    /// `DialogueUpdate`) runs through the F6 runner above (S19e); every
    /// reachable movement / summon op inside is implemented.
    #[allow(clippy::cast_possible_wrap)] // Dialogue entry space
    pub fn brs_just_did_dialogue_step(&mut self, entry: i32) {
        if entry == BRS_NPC_BLACKHAND_HANDLER as i32 {
            if let Some(s) = self.blackrock_spire_mut() {
                s.stadium_event_timer = 1000;
            }
            // `pRend->SetFacingTo(aStadiumLocs[5].o)`
            // (`instance_blackrock_spire.cpp:469`, S19e).
            let rend = self.blackrock_spire().map_or(ObjectGuid::EMPTY, |s| s.rend);
            if rend != ObjectGuid::EMPTY {
                self.set_orientation(rend, BRS_STADIUM_LOCS[5][3]);
            }
            let nefarius = self
                .blackrock_spire()
                .map_or(ObjectGuid::EMPTY, |s| s.nefarius);
            if !nefarius.is_empty() {
                let balcony = Position::new(
                    BRS_STADIUM_LOCS[5][0],
                    BRS_STADIUM_LOCS[5][1],
                    BRS_STADIUM_LOCS[5][2],
                    0.0,
                );
                self.creature_move_point(nefarius, 0, balcony, 0, 0.0, BRS_STADIUM_LOCS[5][3]);
                // Summon the spectators and move them to the western balcony
                //.
                for i in 0..12usize {
                    let at = Position::new(
                        BRS_SPECTATOR_SPAWNS[i][0],
                        BRS_SPECTATOR_SPAWNS[i][1],
                        BRS_SPECTATOR_SPAWNS[i][2],
                        BRS_SPECTATOR_SPAWNS[i][3],
                    );
                    if let Some(spec) = self.summon_creature(
                        BRS_SPECTATOR_ENTRIES[i],
                        at,
                        nefarius,
                        BRS_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    ) {
                        // Recorded deviation (S19e,
                        // `instance_blackrock_spire.cpp:479-480`):
                        // per-creature `SetDetectionDistance(1.0f)` /
                        // `SetNoCallAssistance` have no setters on `Map`
                        // (detection rides the template range; the AI
                        // records no-assistance globally).
                        self.set_walk(spec, false);
                        // `SetHomePosition`: orientation copied
                        // exactly, passes it explicitly.
                        let home = Position::new(
                            BRS_SPECTATOR_TARGETS[i][0],
                            BRS_SPECTATOR_TARGETS[i][1],
                            BRS_SPECTATOR_TARGETS[i][2],
                            BRS_SPECTATOR_TARGETS[i][3],
                        );
                        if let Some(c) = self.creatures.get_mut(&spec) {
                            c.home_position = home;
                        }
                        self.creature_move_point(
                            spec,
                            0,
                            home,
                            0,
                            0.0,
                            BRS_SPECTATOR_TARGETS[i][3],
                        );
                        if let Some(s) = self.blackrock_spire_mut() {
                            s.stadium_spectators.push(spec);
                        }
                    }
                }
            }
        } else if entry == BRS_SAY_NEFARIUS_WARCHIEF {
            // Prepare for Gyth.
            let rend = self.blackrock_spire().map_or(ObjectGuid::EMPTY, |s| s.rend);
            if !rend.is_empty() {
                // `ForcedDespawn(5000)` : the walk-out still
                // issues first; the despawn lands 5s later, back on the
                // staged delay.
                self.set_walk(rend, false);
                let out = Position::new(
                    BRS_STADIUM_LOCS[6][0],
                    BRS_STADIUM_LOCS[6][1],
                    BRS_STADIUM_LOCS[6][2],
                    0.0,
                );
                // Passes no orientation ; -10.0 keeps facing
                // (`motion.rs`: only `> -7.0` applies one).
                self.creature_move_point(rend, 0, out, 0, 0.0, -10.0);
                let delay = self.creature_respawn_delay(rend);
                self.despawn_creature_after(rend, 5_000, delay);
            }
            if let Some(s) = self.blackrock_spire_mut() {
                s.stadium_event_timer = 30_000;
            }
        } else if entry == BRS_SAY_NEFARIUS_PACING {
            // Nefarius walks back and forth while Rend prepares Gyth
            //.
            let nefarius = self
                .blackrock_spire()
                .map_or(ObjectGuid::EMPTY, |s| s.nefarius);
            if !nefarius.is_empty() {
                self.creature_move_waypoint(nefarius, 0, true);
            }
        } else if entry == BRS_SAY_NEFARIUS_VICTORY {
            self.brs_set_data(BRS_TYPE_STADIUM, DONE);
        } else if entry == BRS_NPC_REND_BLACKHAND as i32 {
            // Despawn Nefarius.
            let nefarius = self
                .blackrock_spire()
                .map_or(ObjectGuid::EMPTY, |s| s.nefarius);
            if !nefarius.is_empty() {
                let out = Position::new(
                    BRS_STADIUM_LOCS[6][0],
                    BRS_STADIUM_LOCS[6][1],
                    BRS_STADIUM_LOCS[6][2],
                    0.0,
                );
                self.creature_move_point(nefarius, 0, out, 0, 0.0, -10.0);
                self.despawn_creature_now(nefarius, u32::MAX);
            }
        }
    }

    /// `instance_blackrock_spire::GetSpeakerByEntry` . Same
    /// dialogue-dispatcher caveat as `brs_just_did_dialogue_step`; the
    /// returns null for unknown entries or missing creatures.
    #[must_use]
    pub fn brs_speaker_for_entry(&self, entry: u32) -> Option<ObjectGuid> {
        let guid = match entry {
            BRS_NPC_LORD_VICTOR_NEFARIUS => self.blackrock_spire().map(|s| s.nefarius),
            BRS_NPC_REND_BLACKHAND => self.blackrock_spire().map(|s| s.rend),
            _ => None,
        }?;
        if guid.is_empty() { None } else { Some(guid) }
    }

    // ------------------------------------------------ instance: temple of ahnqiraj

    pub(crate) fn aq40_encounter(&self, index: usize) -> u32 {
        self.temple_of_ahnqiraj()
            .and_then(|s| s.encounter.get(index).copied())
            .unwrap_or(0)
    }

    /// `instance_temple_of_ahnqiraj::OnCreatureCreate`
    /// . The caches boss GUIDs in
    /// `m_mNpcEntryGuidStore` for boss scripts; those arms
    /// are dropped here (re-resolved with
    /// `find_creature_by_entry`, Deadmines precedent).
    /// Ends with the own `OnCreatureRespawn` tail
    /// call.
    pub(super) fn aq40_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            AQ40_NPC_SARTURA_S_ROYAL_GUARD => {
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    if !s.royal_guards.contains(&guid) {
                        s.royal_guards.push(guid);
                    }
                }
            }
            AQ40_NPC_CAELESTRASZ => {
                let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags | AQ40_UNIT_NPC_FLAG_GOSSIP,
                );
            }
            _ => {}
        }
        // Recorded deviation (S19e,
        // `instance_temple_of_ahnqiraj.cpp:271-285`): `QIRAJI_SLAYER` /
        // `QIRAJI_MINDSLAYER` entry randomization needs
        // `SetEntry`/`UpdateEntry`/`AIM_Initialize`; no `Map` helper
        // exists, so trash keeps its DB entry.
        self.aq40_handle_respawn(guid);
    }

    /// `instance_temple_of_ahnqiraj::OnCreatureRespawn`, with the tail
    /// `OnCreatureCreate` call folded in (ii, S19e; molten-core /
    /// naxxramas precedent): no distinct respawn dispatcher exists on
    /// `Map`; DONE-gated bosses are re-removed on every create, so
    /// steady state is identical.
    /// Removals use `despawn_creature_now(guid, u32::MAX)`.
    fn aq40_handle_respawn(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        // Skeram trash gates on
        // `TYPE_SKERAM`; twins trash on
        // `TYPE_TWINS`; C'thun trash on
        // `TYPE_CTHUN`.
        let done_gated = matches!(
            entry,
            AQ40_NPC_ANUBISATH_SENTINEL | AQ40_NPC_OBSIDIAN_ERADICATOR
        ) && self.aq40_encounter(AQ40_TYPE_SKERAM as usize) == DONE
            || matches!(
                entry,
                AQ40_NPC_ANUBISATH_DEFENDER | AQ40_NPC_QIRAJI_SCARAB | AQ40_NPC_QIRAJI_SCORPION
            ) && self.aq40_encounter(AQ40_TYPE_TWINS as usize) == DONE
            || matches!(
                entry,
                AQ40_NPC_QIRAJI_MINDSLAYER
                    | AQ40_NPC_QIRAJI_SLAYER
                    | AQ40_NPC_QIRAJI_CHAMPION
                    | AQ40_NPC_ANUBISATH_WARDER
                    | AQ40_NPC_OBSIDIAN_NULLIFIER
            ) && self.aq40_encounter(AQ40_TYPE_CTHUN as usize) == DONE;
        if done_gated {
            self.despawn_creature_now(guid, u32::MAX);
            return;
        }
        // Sartura trash gates on
        // `TYPE_SARTURA`; Huhuran trash on
        // `TYPE_HUHURAN`; Fankriss trash on
        // `TYPE_FANKRISS`.
        let sartura_trash = matches!(
            entry,
            AQ40_NPC_QIRAJI_BRAINWASHER
                | AQ40_NPC_VEKNISS_GUARDIAN
                | AQ40_NPC_VEKNISS_WARRIOR
                | AQ40_NPC_SARTURA_S_ROYAL_GUARD
        ) && self.aq40_encounter(AQ40_TYPE_SARTURA as usize) == DONE;
        let huhuran_trash = matches!(
            entry,
            AQ40_NPC_VEKNISS_DRONE
                | AQ40_NPC_VEKNISS_SOLDIER
                | AQ40_NPC_VEKNISS_HIVE_CRAWLER
                | AQ40_NPC_VEKNISS_WASP
                | AQ40_NPC_QIRAJI_LASHER
                | AQ40_NPC_VEKNISS_STINGER
        ) && self.aq40_encounter(AQ40_TYPE_HUHURAN as usize) == DONE;
        let fankriss_trash = matches!(entry, AQ40_NPC_VEKNISS_DRONE | AQ40_NPC_VEKNISS_SOLDIER)
            && self.aq40_encounter(AQ40_TYPE_FANKRISS as usize) == DONE;
        if sartura_trash || huhuran_trash || fankriss_trash {
            self.despawn_creature_now(guid, u32::MAX);
            return;
        }
        // Outro gates: ouro scarabs while Ouro is not in
        // progress ; the Master's Eye once
        // the twins intro ran.
        if entry == AQ40_NPC_OURO_SCARAB
            && self.aq40_encounter(AQ40_TYPE_OURO as usize) != IN_PROGRESS
        {
            self.despawn_creature_now(guid, u32::MAX);
            return;
        }
        if entry == AQ40_NPC_MASTERS_EYE
            && self
                .temple_of_ahnqiraj()
                .is_some_and(|s| s.twins_intro_done)
        {
            self.despawn_creature_now(guid, u32::MAX);
        }
    }

    /// `instance_temple_of_ahnqiraj::OnObjectCreate`
    /// . Door GUIDs are re-resolved with
    /// `find_gameobject` at use sites (Deadmines
    /// precedent); only the grasp list is stored.
    pub(super) fn aq40_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            AQ40_GO_SKERAM_GATE => {
                if self.aq40_encounter(AQ40_TYPE_SKERAM as usize) == DONE {
                    self.use_door(guid);
                }
            }
            AQ40_GO_TWINS_ENTER_DOOR => {
                if self.aq40_encounter(AQ40_TYPE_HUHURAN as usize) == DONE {
                    self.use_door(guid);
                }
            }
            AQ40_GO_TWINS_EXIT_DOOR => {
                if self.aq40_encounter(AQ40_TYPE_TWINS as usize) == DONE {
                    self.use_door(guid);
                }
            }
            AQ40_GO_GRASP_OF_CTHUN => {
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    if !s.grasps_of_cthun.contains(&guid) {
                        s.grasps_of_cthun.push(guid);
                    }
                }
                if self.aq40_encounter(AQ40_TYPE_CTHUN as usize) == DONE {
                    self.hidden_objects.insert(guid);
                }
            }
            _ => {}
        }
    }

    /// `instance_temple_of_ahnqiraj::SetData`.
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn aq40_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            AQ40_TYPE_SKERAM => {
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.encounter[AQ40_TYPE_SKERAM as usize] = data;
                }
                if data == DONE
                    && let Some(gate) = self.find_gameobject(AQ40_GO_SKERAM_GATE, None)
                {
                    self.use_door(gate);
                }
            }
            AQ40_TYPE_BUG_TRIO => {
                // `SPECIAL` counts one twin death without
                // storing ; the third
                // re-enters here as `DONE`.
                if data == AQ40_SPECIAL {
                    let deaths = self.temple_of_ahnqiraj_mut().map_or(0, |s| {
                        s.bug_trio_death_count += 1;
                        s.bug_trio_death_count
                    });
                    if deaths >= 3 {
                        self.aq40_set_data(AQ40_TYPE_BUG_TRIO, DONE);
                    }
                    return true;
                }
                if data == IN_PROGRESS
                    && let Some(s) = self.temple_of_ahnqiraj_mut()
                {
                    s.bug_trio_death_count = 0;
                }
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.encounter[AQ40_TYPE_BUG_TRIO as usize] = data;
                }
            }
            AQ40_TYPE_SARTURA | AQ40_TYPE_FANKRISS | AQ40_TYPE_VISCIDUS => {
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.encounter[field as usize] = data;
                }
            }
            AQ40_TYPE_HUHURAN => {
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.encounter[AQ40_TYPE_HUHURAN as usize] = data;
                }
                if data == DONE
                    && let Some(door) = self.find_gameobject(AQ40_GO_TWINS_ENTER_DOOR, None)
                {
                    self.use_door(door);
                }
            }
            AQ40_TYPE_TWINS => {
                // Either twin writes; a repeat write is a
                // no-op so the door/death-dialogue arms run
                // once.
                if self.aq40_encounter(AQ40_TYPE_TWINS as usize) == data {
                    return true;
                }
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.encounter[AQ40_TYPE_TWINS as usize] = data;
                }
                if data != IN_PROGRESS
                    && let Some(door) = self.find_gameobject(AQ40_GO_TWINS_ENTER_DOOR, None)
                {
                    self.use_door(door);
                }
                if data == DONE {
                    if let Some(door) = self.find_gameobject(AQ40_GO_TWINS_EXIT_DOOR, None) {
                        self.use_door(door);
                    }
                    // F6: `m_twinsDeadDialogue.StartNextDialogueText`
                    // (`instance_temple_of_ahnqiraj.cpp:353`).
                    self.aq40_twins_dead_start();
                }
            }
            AQ40_TYPE_OURO => {
                if data == AQ40_FAIL {
                    // Respawn the Ouro spawner on fail
                    // (`instance_temple_of_ahnqiraj.cpp:359-362`, S19e).
                    if let Some(spawner) = self.find_creature_by_entry(AQ40_NPC_OURO_SPAWNER) {
                        self.respawn_creature(spawner);
                    }
                }
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.encounter[AQ40_TYPE_OURO as usize] = data;
                }
            }
            AQ40_TYPE_CTHUN => {
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.encounter[AQ40_TYPE_CTHUN as usize] = data;
                }
                // `set_visible(uiData != DONE)`
                // rides `hidden_objects`
                // (gameobject precedent: WC chest).
                let grasps = self
                    .temple_of_ahnqiraj()
                    .map_or(Vec::new(), |s| s.grasps_of_cthun.clone());
                for grasp in grasps {
                    if data == DONE {
                        self.hidden_objects.insert(grasp);
                    } else {
                        self.hidden_objects.remove(&grasp);
                    }
                }
            }
            _ => return false,
        }
        // Save refresh on ANY field set `DONE`, streaming
        // the whole encounter array with a trailing space
        // (`ostringstream` shape); the
        // base returns cached `strInstData`, so no live
        // recompute here.
        if data == DONE
            && let Some(s) = self.temple_of_ahnqiraj_mut()
        {
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} ",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7], e[8], e[9]
            );
        }
        true
    }

    /// `instance_temple_of_ahnqiraj::GetData`.
    /// Bounds-guarded (no panics on wild `uiType`).
    pub(super) fn aq40_get_data(&self, field: u32) -> Option<u32> {
        self.temple_of_ahnqiraj()
            .and_then(|s| s.encounter.get(field as usize).copied())
    }

    /// `instance_temple_of_ahnqiraj::CheckConditionCriteriaMeet`
    ///.
    pub(super) fn aq40_check_condition(&self, _map_id: u32, condition_id: u32) -> bool {
        if condition_id as usize >= AQ40_MAX_ENCOUNTER {
            return false;
        }
        self.aq40_encounter(condition_id as usize) == DONE
    }

    /// `instance_temple_of_ahnqiraj::IsEncounterInProgress`
    ///.
    pub(super) fn aq40_is_encounter_in_progress(&self) -> bool {
        self.temple_of_ahnqiraj().is_some_and(|s| {
            s.encounter
                .iter()
                .any(|&v| v == IN_PROGRESS || v == AQ40_SPECIAL)
        })
    }

    /// `instance_temple_of_ahnqiraj::Save`: returns the cached string.
    pub(super) fn aq40_save(&self) -> Option<String> {
        self.temple_of_ahnqiraj().map(|s| s.save_string.clone())
    }

    /// `instance_temple_of_ahnqiraj::Load`.
    pub(super) fn aq40_load(&mut self, data: &str) {
        let mut loaded = [0u32; AQ40_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0; // NOT_STARTED
            }
        }
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} ",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7], e[8], e[9]
            );
            if s.encounter[AQ40_TYPE_TWINS as usize] == DONE {
                s.twins_intro_done = true;
            }
            if s.encounter[AQ40_TYPE_OURO as usize] != DONE {
                s.restore_ouro_timer_ms = 3000;
            }
        }
    }

    /// `instance_temple_of_ahnqiraj::Update`.
    /// F6 (JEF-290 S19e appendix): the dialogue ticks
    /// (`instance_temple_of_ahnqiraj.cpp:492-494`) run through the F6
    /// dialogue runners above.
    pub(super) fn aq40_update(&mut self, diff_ms: u32) {
        // F6: oracle `Update` order (`instance_temple_of_ahnqiraj.cpp:490`):
        // intro dialogue, dead dialogue, whisper, stomach, ouro-restore.
        self.aq40_twins_intro_update(diff_ms);
        self.aq40_twins_dead_update(diff_ms);
        self.aq40_update_cthun_whisper(diff_ms);
        self.aq40_update_stomach(diff_ms);
        let timer = self
            .temple_of_ahnqiraj()
            .map_or(0, |s| s.restore_ouro_timer_ms);
        if timer != 0 {
            if timer < diff_ms {
                self.aq40_restore_ouro_spawn_trigger();
            } else if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.restore_ouro_timer_ms -= diff_ms;
            }
        }
    }

    /// `instance_temple_of_ahnqiraj::UpdateCThunWhisper`
    /// . The charm-cast `ToDo`
    /// needs research: only the whisper text is sent.
    #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
    fn aq40_update_cthun_whisper(&mut self, diff_ms: u32) {
        if self.aq40_encounter(AQ40_TYPE_CTHUN as usize) == DONE {
            return;
        }
        let timer = self
            .temple_of_ahnqiraj()
            .map_or(0, |s| s.cthun_whisper_timer_ms);
        if timer >= diff_ms {
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.cthun_whisper_timer_ms -= diff_ms;
            }
            return;
        }
        let next = self.spell_rng().irand(
            AQ40_CTHUN_WHISPER_FREQ_MIN as i32,
            AQ40_CTHUN_WHISPER_FREQ_MAX as i32,
        ) as u32;
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.cthun_whisper_timer_ms = next;
        }
        // Decay mute entries.
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            let prev = s.cthun_prev_whisper_timer_ms;
            let mut i = 0;
            while i < s.cthun_whisper_mutes.len() {
                let left = s.cthun_whisper_mutes[i].1;
                let decayed = left.saturating_sub(prev.min(left));
                if decayed < AQ40_CTHUN_WHISPER_FREQ_MAX {
                    s.cthun_whisper_mutes.remove(i);
                } else {
                    s.cthun_whisper_mutes[i].1 = decayed;
                    i += 1;
                }
            }
            s.cthun_prev_whisper_timer_ms = s.cthun_whisper_timer_ms;
        }
        if self.aq40_encounter(AQ40_TYPE_CTHUN as usize) == IN_PROGRESS {
            return;
        }
        let Some(cthun) = self.find_creature_by_entry(AQ40_NPC_CTHUN) else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        // Alive, unmuted players (checks only
        // `!IsDead`).
        let mutes: Vec<ObjectGuid> = self.temple_of_ahnqiraj().map_or(Vec::new(), |s| {
            s.cthun_whisper_mutes.iter().map(|&(g, _)| g).collect()
        });
        let candidates: Vec<ObjectGuid> = self
            .players
            .keys()
            .copied()
            .filter(|p| self.unit_is_alive(*p) && !mutes.contains(p))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let pick = self.spell_rng().irand(0, candidates.len() as i32 - 1) as usize;
        let target = candidates[pick];
        let whisper = self
            .spell_rng()
            .irand(AQ40_SAY_CTHUN_WHISPER_8, AQ40_SAY_CTHUN_WHISPER_1);
        self.do_script_text(whisper, cthun, Some(target), -1);
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.cthun_whisper_mutes
                .push((target, AQ40_CTHUN_WHISPER_MUTE_DURATION));
        }
    }

    /// AQ40 twin NPC entries (dialogue speakers,
    /// `temple_of_ahnqiraj.h:39-40,72`).
    const AQ40_NPC_VEKNILASH: u32 = 15_275;
    const AQ40_NPC_VEKLOR: u32 = 15_276;

    /// Twins-death dialogue table (`twinsDeathDialogue`,
    /// `instance_temple_of_ahnqiraj.cpp:40-42`, S19e): (text, speaker,
    /// timer ms), terminator `(0, 0, 0)`.
    const AQ40_TWINS_DEAD_DIALOGUE: [(i32, u32, u32); 3] = [
        (11_454, Self::AQ40_NPC_VEKNILASH, 3_000),
        (11_452, Self::AQ40_NPC_VEKLOR, 0),
        (0, 0, 0),
    ];

    /// Twins-intro dialogue table (`aIntroDialogue`, `:64-68`, S19e):
    /// (entry, speaker, timer ms). `EMOTE_EYE_INTRO` (11700) says through
    /// `DoScriptText` like every other row; the `EVENT_*` rows (1, 2) drive
    /// `JustDidDialogueStep` only (eye turn, emperors rise).
    const AQ40_TWINS_INTRO_DIALOGUE: [(i32, u32, u32); 10] = [
        (11_700, AQ40_NPC_MASTERS_EYE, 2_000),
        (1, AQ40_NPC_MASTERS_EYE, 1_000),
        (2, AQ40_NPC_MASTERS_EYE, 5_000),
        (11_702, Self::AQ40_NPC_VEKLOR, 7_000),
        (11_706, Self::AQ40_NPC_VEKNILASH, 8_000),
        (11_707, Self::AQ40_NPC_VEKLOR, 3_000),
        (11_708, Self::AQ40_NPC_VEKNILASH, 3_000),
        (11_709, Self::AQ40_NPC_VEKLOR, 3_000),
        (11_710, Self::AQ40_NPC_VEKNILASH, 0),
        (0, 0, 0),
    ];

    /// `TwinsIntroDialogue::Start` (`:71-92`, S19e): arm the once-flag and
    /// begin stepping from `EMOTE_EYE_INTRO`. Missing creatures skip the
    /// dialogue (eye despawns when present), matching the oracle early-out.
    /// F6 (JEF-290 S19e appendix).
    pub(super) fn aq40_twins_intro_start(&mut self) {
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.twins_intro_done = true;
        }
        let eye = self.find_creature_by_entry(AQ40_NPC_MASTERS_EYE);
        let vik = self.find_creature_by_entry(Self::AQ40_NPC_VEKLOR);
        let vn = self.find_creature_by_entry(Self::AQ40_NPC_VEKNILASH);
        if eye.is_none() || vik.is_none() || vn.is_none() {
            if let Some(eye) = eye {
                self.despawn_creature_after(eye, 1_000, 0);
            }
            return;
        }
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.twins_intro_pos = Some(0);
            s.twins_intro_timer_ms = 0;
        }
        self.aq40_twins_intro_step();
    }

    /// `TwinsIntroDialogue::JustDidDialogueStep` (`:98-126`, S19e).
    /// Missing creatures stop this step's ops only (the advance already
    /// ran in the stepper, matching `DoNextDialogueStep` order).
    fn aq40_twins_intro_just_did(&mut self, entry: i32) {
        let (Some(eye), Some(vik), Some(vn)) = (
            self.find_creature_by_entry(AQ40_NPC_MASTERS_EYE),
            self.find_creature_by_entry(Self::AQ40_NPC_VEKLOR),
            self.find_creature_by_entry(Self::AQ40_NPC_VEKNILASH),
        ) else {
            return;
        };
        match entry {
            1 => self.set_orientation(eye, 1.57),
            2 => {
                const STAND_STATE_STAND: u8 = 0;
                self.set_stand_state(vik, STAND_STATE_STAND);
                self.set_stand_state(vn, STAND_STATE_STAND);
            }
            11_702 => self.despawn_creature_after(eye, 1, 0),
            _ => {}
        }
    }

    /// One intro step: say + `JustDid` + advance + arm timer.
    fn aq40_twins_intro_step(&mut self) {
        let Some(pos) = self.temple_of_ahnqiraj().and_then(|s| s.twins_intro_pos) else {
            return;
        };
        let Some((entry, speaker, timer)) = Self::AQ40_TWINS_INTRO_DIALOGUE.get(pos).copied()
        else {
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.twins_intro_pos = None;
                s.twins_intro_timer_ms = 0;
            }
            return;
        };
        if entry == 0 {
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.twins_intro_pos = None;
                s.twins_intro_timer_ms = 0;
            }
            return;
        }
        if let Some(speaker_guid) = self.find_creature_by_entry(speaker) {
            self.do_script_text(entry, speaker_guid, None, -1);
        }
        self.aq40_twins_intro_just_did(entry);
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.twins_intro_pos = Some(pos + 1);
            s.twins_intro_timer_ms = timer;
        }
    }

    /// Intro `DialogueUpdate` (`instance_temple_of_ahnqiraj.cpp:492`).
    /// Called from `aq40_update`. F6 (JEF-290 S19e appendix).
    fn aq40_twins_intro_update(&mut self, diff_ms: u32) {
        let timer = self
            .temple_of_ahnqiraj()
            .map_or(0, |s| s.twins_intro_timer_ms);
        if timer == 0 {
            return;
        }
        if timer <= diff_ms {
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.twins_intro_timer_ms = 0;
            }
            self.aq40_twins_intro_step();
        } else if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.twins_intro_timer_ms = timer - diff_ms;
        }
    }

    /// Twins-death `StartNextDialogueText(SAY_VEKNILASH_DEATH)` (`:353`,
    /// S19e). The instance defines no `JustDidDialogueStep` override, so
    /// steps only say. F6 (JEF-290 S19e appendix).
    pub(super) fn aq40_twins_dead_start(&mut self) {
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.twins_dead_pos = Some(0);
            s.twins_dead_timer_ms = 0;
        }
        self.aq40_twins_dead_step();
    }

    /// One twins-death step: say + advance + arm timer.
    fn aq40_twins_dead_step(&mut self) {
        let Some(pos) = self.temple_of_ahnqiraj().and_then(|s| s.twins_dead_pos) else {
            return;
        };
        let Some((text, speaker, timer)) = Self::AQ40_TWINS_DEAD_DIALOGUE.get(pos).copied() else {
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.twins_dead_pos = None;
                s.twins_dead_timer_ms = 0;
            }
            return;
        };
        if text == 0 {
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.twins_dead_pos = None;
                s.twins_dead_timer_ms = 0;
            }
            return;
        }
        if let Some(speaker_guid) = self.find_creature_by_entry(speaker) {
            self.do_script_text(text, speaker_guid, None, -1);
        }
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.twins_dead_pos = Some(pos + 1);
            s.twins_dead_timer_ms = timer;
        }
    }

    /// Twins-death `DialogueUpdate` (`instance_temple_of_ahnqiraj.cpp:494`).
    /// Called from `aq40_update`. F6 (JEF-290 S19e appendix).
    fn aq40_twins_dead_update(&mut self, diff_ms: u32) {
        let timer = self
            .temple_of_ahnqiraj()
            .map_or(0, |s| s.twins_dead_timer_ms);
        if timer == 0 {
            return;
        }
        if timer <= diff_ms {
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.twins_dead_timer_ms = 0;
            }
            self.aq40_twins_dead_step();
        } else if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.twins_dead_timer_ms = timer - diff_ms;
        }
    }

    /// `instance_temple_of_ahnqiraj::DoHandleTempleAreaTrigger`
    /// . Called from `at_temple_ahnqiraj` (the area-trigger dispatch in
    /// `area_triggers.rs`); the twins arm runs the intro dialogue `Start`.
    /// F6 (JEF-290 S19e appendix).
    pub fn aq40_handle_temple_area_trigger(&mut self, trigger_id: u32) {
        if trigger_id == AQ40_AREATRIGGER_TWIN_EMPERORS
            && !self.aq40_twins_dialogue_started_or_done()
        {
            self.aq40_twins_intro_start();
        } else if trigger_id == AQ40_AREATRIGGER_SARTURA {
            let state = self.aq40_encounter(AQ40_TYPE_SARTURA as usize);
            if (state == AQ40_NOT_STARTED || state == AQ40_FAIL)
                && let Some(sartura) = self.find_creature_by_entry(AQ40_NPC_BATTLEGUARD_SARTURA)
            {
                self.set_in_combat_with_zone(sartura);
            }
        }
    }

    /// `TwinsDialogueStartedOrDone` , read by
    /// `boss_twinemperors`.
    #[must_use]
    pub fn aq40_twins_dialogue_started_or_done(&self) -> bool {
        self.temple_of_ahnqiraj()
            .is_some_and(|s| s.twins_intro_done)
    }

    /// `GetRoyalGuardGUIDList` (header 142), read by
    /// `boss_sartura` leash handling.
    #[must_use]
    pub fn aq40_royal_guard_guids(&self) -> Vec<ObjectGuid> {
        self.temple_of_ahnqiraj()
            .map_or(Vec::new(), |s| s.royal_guards.clone())
    }

    /// `instance_temple_of_ahnqiraj::AddPlayerToStomach`
    /// , called from `boss_cthun`.
    pub fn aq40_add_player_to_stomach(&mut self, player: ObjectGuid) {
        if let Some(cthun) = self.find_creature_by_entry(AQ40_NPC_CTHUN) {
            let _ = self.cast_spell(
                cthun,
                AQ40_SPELL_DIGESTIVE_ACID,
                CastTarget::Unit(player),
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.players_in_stomach.push((
                player,
                Aq40StomachTimers {
                    acid_debuff_ms: AQ40_STOMACH_ACID_REFRESH_RATE,
                    since_ported_from_ms: 0,
                    since_ported_to_ms: 0,
                    did_knockback: false,
                },
            ));
        }
    }

    /// `instance_temple_of_ahnqiraj::PlayerInStomach`
    /// , read by `boss_cthun`.
    #[must_use]
    pub fn aq40_player_in_stomach(&self, unit: ObjectGuid) -> bool {
        self.temple_of_ahnqiraj()
            .is_some_and(|s| s.players_in_stomach.iter().any(|&(g, _)| g == unit))
    }

    /// `instance_temple_of_ahnqiraj::TeleportPlayerToCThun`
    /// . No area-trigger table exists on
    /// `Map`, so the own hardcoded fallback
    /// coordinates are used.
    fn aq40_teleport_player_to_cthun(&mut self, player: ObjectGuid) {
        let facing = self.object_position(player).map_or(0.0, |p| p.o);
        let angle = self.spell_rng().frand01() * 2.0 * core::f32::consts::PI;
        let at = Position::new(
            -8578.0 + angle.cos() * 0.1,
            1986.8 + angle.sin() * 0.1,
            100.4,
            facing,
        );
        self.teleport_player_in_map(player, at);
    }

    /// `instance_temple_of_ahnqiraj::PerformCthunKnockback`
    /// . Same hardcoded-fallback rule as the
    /// teleport above.
    fn aq40_perform_cthun_knockback(&mut self) {
        let at = Position::new(-8578.0, 1986.8, 100.22, 0.0);
        if let Some(summoned) = self.summon_creature(
            AQ40_EXIT_KNOCKBACK_CREATURE,
            at,
            ObjectGuid::EMPTY,
            AQ40_TEMPSUMMON_TIMED_DESPAWN,
            1000,
        ) {
            let _ = self.cast_spell(
                summoned,
                AQ40_SPELL_EXIT_STOMACH_KNOCKBACK,
                CastTarget::Unit(summoned),
                CastOptions {
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
    }

    /// `instance_temple_of_ahnqiraj::HandleStomachTriggers`
    /// . Called from `at_temple_ahnqiraj`
    /// with the trigger's id + position (the trigger row comes from the
    /// area-trigger store, `area_triggers.rs`).
    /// F6 (JEF-290 S19e appendix): the area-trigger dispatch
    /// (`at_temple_ahnqiraj` in `area_triggers.rs`) is the `Map`-side
    /// counterpart of the oracle `AreaTrigger_at_temple_ahnqiraj` script.
    pub fn aq40_handle_stomach_trigger(
        &mut self,
        player: ObjectGuid,
        trigger_id: u32,
        x: f32,
        y: f32,
        z: f32,
    ) {
        if trigger_id == AQ40_AREATRIGGER_STOMACH_GROUND {
            let punt = self
                .temple_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.punt_creature);
            if punt == ObjectGuid::EMPTY
                && let Some(summoned) = self.summon_creature(
                    AQ40_PUNT_CREATURE,
                    Position::new(x, y, z, 0.0),
                    ObjectGuid::EMPTY,
                    AQ40_TEMPSUMMON_TIMED_DESPAWN,
                    4000,
                )
            {
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.punt_creature = summoned;
                    s.quake_timer_ms = 1000;
                    s.punt_countdown_ms = AQ40_STOMACH_PUNT_CAST_TIME;
                }
                // Sends only the visual.
                self.send_spell_go_simple(summoned, AQ40_SPELL_QUAKE, summoned);
            }
        } else if trigger_id == AQ40_AREATRIGGER_STOMACH_AIR {
            self.aq40_teleport_player_to_cthun(player);
        } else if trigger_id == AQ40_AREATRIGGER_CTHUN_KNOCKBACK
            && self.aq40_encounter(AQ40_TYPE_CTHUN as usize) != DONE
        {
            self.aq40_perform_cthun_knockback();
            if let Some(s) = self.temple_of_ahnqiraj_mut()
                && let Some((_, timers)) =
                    s.players_in_stomach.iter_mut().find(|(g, _)| *g == player)
            {
                timers.did_knockback = true;
            }
        }
    }

    /// `instance_temple_of_ahnqiraj::KillPlayersInStomach`
    /// , called from `boss_cthun`. The
    /// god-mode carve-out has no
    /// `Map` reader: everyone listed is killed.
    pub fn aq40_kill_players_in_stomach(&mut self) -> bool {
        loop {
            let len = self
                .temple_of_ahnqiraj()
                .map_or(0, |s| s.players_in_stomach.len());
            if len == 0 {
                break;
            }
            let guid = self
                .temple_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.players_in_stomach[0].0);
            if self.players.contains_key(&guid) {
                if self.unit_is_alive(guid) {
                    self.kill_unit(guid, None);
                }
                if self
                    .aura_holders(guid)
                    .iter()
                    .any(|h| h.spell_id == AQ40_SPELL_DIGESTIVE_ACID)
                {
                    self.remove_auras_due_to_spell(guid, AQ40_SPELL_DIGESTIVE_ACID);
                }
            }
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.players_in_stomach.remove(0);
            }
        }
        true
    }

    /// `instance_temple_of_ahnqiraj::UpdateStomachOfCthun`
    /// . F6 (JEF-290 S19e appendix): the air-trigger proximity arm runs
    /// here (launched/falling state on `TempleOfAhnqirajState`), fed by the
    /// area-trigger dispatch in `area_triggers.rs`; called from
    /// `aq40_update` in oracle `Update` order.
    #[allow(clippy::too_many_lines)]
    fn aq40_update_stomach(&mut self, diff_ms: u32) {
        let punt = self
            .temple_of_ahnqiraj()
            .map_or(ObjectGuid::EMPTY, |s| s.punt_creature);
        if punt != ObjectGuid::EMPTY && self.creatures.contains_key(&punt) {
            let (quake, countdown) = self
                .temple_of_ahnqiraj()
                .map_or((0, 0), |s| (s.quake_timer_ms, s.punt_countdown_ms));
            if quake < diff_ms {
                self.send_spell_go_simple(punt, AQ40_SPELL_QUAKE, punt);
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.quake_timer_ms = 1000;
                }
            } else if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.quake_timer_ms -= diff_ms;
            }
            if countdown < diff_ms {
                let _ = self.cast_spell(
                    punt,
                    AQ40_SPELL_PUNT_UPWARD,
                    CastTarget::Unit(punt),
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.punt_countdown_ms = u32::MAX;
                    s.punt_creature = ObjectGuid::EMPTY;
                }
            } else if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.punt_countdown_ms -= diff_ms;
            }
        } else if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.punt_creature = ObjectGuid::EMPTY;
        }
        let empty = self
            .temple_of_ahnqiraj()
            .is_none_or(|s| s.players_in_stomach.is_empty());
        if empty {
            return;
        }
        let cthun = self.find_creature_by_entry(AQ40_NPC_CTHUN);
        let mut i = 0;
        loop {
            let len = self
                .temple_of_ahnqiraj()
                .map_or(0, |s| s.players_in_stomach.len());
            if i >= len {
                break;
            }
            let guid = self
                .temple_of_ahnqiraj()
                .map_or(ObjectGuid::EMPTY, |s| s.players_in_stomach[i].0);
            if !self.players.contains_key(&guid) {
                if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.players_in_stomach.remove(i);
                }
                continue;
            }
            if let Some(s) = self.temple_of_ahnqiraj_mut() {
                s.players_in_stomach[i].1.since_ported_to_ms += diff_ms;
            }
            // Outside the stomach (`GetPositionZ >
            // 0.0`).
            let outside = self.object_position(guid).is_some_and(|p| p.z > 0.0);
            if outside {
                let ready = self
                    .temple_of_ahnqiraj()
                    .is_some_and(|s| s.players_in_stomach[i].1.since_ported_to_ms > 4000);
                if ready {
                    if self
                        .aura_holders(guid)
                        .iter()
                        .any(|h| h.spell_id == AQ40_SPELL_DIGESTIVE_ACID)
                    {
                        self.remove_auras_due_to_spell(guid, AQ40_SPELL_DIGESTIVE_ACID);
                    }
                    let (knocked, since_from) = self.temple_of_ahnqiraj().map_or((true, 0), |s| {
                        (
                            s.players_in_stomach[i].1.did_knockback,
                            s.players_in_stomach[i].1.since_ported_from_ms,
                        )
                    });
                    if !knocked && since_from > 0 {
                        self.aq40_perform_cthun_knockback();
                        if let Some(s) = self.temple_of_ahnqiraj_mut() {
                            s.players_in_stomach[i].1.did_knockback = true;
                        }
                    } else if let Some(s) = self.temple_of_ahnqiraj_mut() {
                        s.players_in_stomach[i].1.since_ported_from_ms += diff_ms;
                    }
                    let done = self
                        .temple_of_ahnqiraj()
                        .is_some_and(|s| s.players_in_stomach[i].1.since_ported_from_ms > 1500);
                    if done {
                        if let Some(s) = self.temple_of_ahnqiraj_mut() {
                            s.players_in_stomach.remove(i);
                        }
                        continue;
                    }
                }
            } else {
                let acid = self
                    .temple_of_ahnqiraj()
                    .map_or(0, |s| s.players_in_stomach[i].1.acid_debuff_ms);
                if acid < diff_ms {
                    if let Some(cthun) = cthun {
                        let _ = self.cast_spell(
                            cthun,
                            AQ40_SPELL_DIGESTIVE_ACID,
                            CastTarget::Unit(guid),
                            CastOptions {
                                triggered: true,
                                skip_known: true,
                                ..Default::default()
                            },
                        );
                    }
                    if let Some(s) = self.temple_of_ahnqiraj_mut() {
                        s.players_in_stomach[i].1.acid_debuff_ms += AQ40_STOMACH_ACID_REFRESH_RATE;
                    }
                } else if let Some(s) = self.temple_of_ahnqiraj_mut() {
                    s.players_in_stomach[i].1.acid_debuff_ms -= diff_ms;
                }
            }
            i += 1;
        }
    }

    /// `instance_temple_of_ahnqiraj::RestoreOuroSpawnTrigger`
    /// (`instance_temple_of_ahnqiraj.cpp:795-803`, S19e): restores the
    /// DB home, then `Respawn`s the spawner.
    fn aq40_restore_ouro_spawn_trigger(&mut self) {
        if let Some(spawner) = self.find_creature_by_entry(AQ40_NPC_OURO_SPAWNER) {
            if let Some(c) = self.creatures.get_mut(&spawner) {
                c.home_position = Position::new(-9188.45, 2091.56, -64.17, 6.01);
            }
            self.respawn_creature(spawner);
        }
        if let Some(s) = self.temple_of_ahnqiraj_mut() {
            s.restore_ouro_timer_ms = 0;
        }
    }

    // ------------------------------------------------ instance: stratholme

    /// `instance_stratholme::UpdateGoState` : direct
    /// `SetGoState` unless `withRestoreTime` (`UseDoorOrButton(10)`),
    /// which has no timed-restore helper, so the reachable part is the
    /// toggle-open. All call sites pass `false`.
    fn strat_update_go_state(&mut self, go: ObjectGuid, new_state: u32, with_restore: bool) {
        if go.is_empty() {
            return;
        }
        if with_restore {
            self.use_door(go);
        } else {
            let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), new_state);
        }
    }

    /// `instance_stratholme::StartSlaugtherSquare`: missing crystals count as destroyed, like the
    /// `GetCreature` null path.
    fn strat_start_slaughter_square(&mut self) -> bool {
        let guids = self.stratholme().map_or(Vec::new(), |s| s.crystals.clone());
        let mut count = guids.len() as u32;
        for guid in guids {
            let destroyed = self.creatures.get(&guid).is_none_or(|c| !c.unit.is_alive());
            if destroyed {
                count = count.wrapping_sub(1);
            }
        }
        if count != 0 {
            return false;
        }
        let (gauntlet, slaughter) = self
            .stratholme()
            .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                (s.port_gauntlet, s.port_slaughter)
            });
        if gauntlet != ObjectGuid::EMPTY {
            self.strat_update_go_state(gauntlet, GO_STATE_ACTIVE, false);
        }
        if slaughter != ObjectGuid::EMPTY {
            self.strat_update_go_state(slaughter, GO_STATE_ACTIVE, false);
        }
        self.strat_set_data(STRAT_TYPE_CRISTAL_ALL_DIE, DONE);
        true
    }

    /// `instance_stratholme::SummonRamstein`.
    /// `instance->SummonCreature` has no summoner, so
    /// `ObjectGuid::EMPTY` is recorded.
    fn strat_summon_ramstein(&mut self) {
        let at = Position::new(4_032.35, -3_380.567, 119.739_57, 4.761_4);
        if let Some(ramstein) = self.summon_creature(
            STRAT_NPC_RAMSTEIN,
            at,
            ObjectGuid::EMPTY,
            STRAT_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
            1_800_000,
        ) {
            let dest = Position::new(4_033.009, -3_404.329_3, 115.355_4, 0.0);
            self.creature_move_point(ramstein, 0, dest, 0, 0.0, -10.0);
            if let Some(c) = self.creatures.get_mut(&ramstein) {
                c.home_position = Position::new(4_033.009, -3_404.329_3, 115.355_4, 4.788_97);
            }
            self.strat_set_data(STRAT_TYPE_RAMSTEIN_EVENT, DONE);
        }
    }

    /// `instance_stratholme::DoGateTrap` : close both trap
    /// gates. `do_use_door_or_button` toggles; the trap fires while the
    /// gates stand open, so closing an `ACTIVE` door via a `READY` write
    /// is the reachable part.
    fn strat_do_gate_trap(&mut self, gate: usize) {
        if self.stratholme().map_or(0, |s| s.gate_trap_timers[gate][0]) != 0 {
            return;
        }
        for k in 0..2 {
            let go = self
                .stratholme()
                .map_or(ObjectGuid::EMPTY, |s| s.rat_trap_gates[2 * gate + k]);
            if go != ObjectGuid::EMPTY && self.go_state(go) == GO_STATE_ACTIVE {
                let _ =
                    self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
            }
        }
        if let Some(s) = self.stratholme_mut() {
            // 30 * MINUTE * IN_MILLISECONDS, 20 / 2 * IN_MILLISECONDS.
            s.gate_trap_timers[gate][0] = 1_800_000;
            s.gate_trap_timers[gate][1] = 20_000;
            s.gate_trap_timers[gate][2] = 2000;
        }
    }

    /// `instance_stratholme::DoSpawnPlaguedCritters`
    /// (`instance_stratholme.cpp:993-1000`, S19e; ii): no
    /// `GetRandomPoint` helper exists, so the port scatters spawns with
    /// `irand` square jitter around the trap instead.
    #[allow(clippy::cast_precision_loss)] // one override body
    fn strat_spawn_plagued_critters(&mut self, gate: usize, summoner: ObjectGuid) {
        let trap = STRAT_GATE_TRAP[gate];
        let entry = STRAT_PLAGUED_CRITTERS[self.spell_rng().irand(0, 2) as usize];
        for _ in 0..30 {
            let jx = self.spell_rng().irand(-8, 8) as f32;
            let jy = self.spell_rng().irand(-8, 8) as f32;
            let at = Position::new(trap[0] + jx, trap[1] + jy, trap[2], 0.0);
            self.summon_creature(entry, at, summoner, STRAT_TEMPSUMMON_DEAD_DESPAWN, 0);
        }
    }

    /// `instance_stratholme::MoveAbomnationMob`.
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // one override body
    fn strat_move_abomnation_mob(&mut self) {
        let abos = self
            .stratholme()
            .map_or(Vec::new(), |s| s.slaughter_abos.clone());
        if abos.is_empty() {
            return;
        }
        let pick = self.spell_rng().irand(0, abos.len() as i32 - 1) as usize;
        let guid = abos[pick];
        if let Some(c) = self.creatures.get(&guid) {
            let entry = c.info.entry;
            if c.unit.is_alive() && !self.ai_in_combat(guid) {
                // `MovePoint(0, 4037.194, -3473.741_943, 121.738_81)`.
                let dest = Position::new(4_037.194, -3_473.742, 121.738_81, 0.0);
                self.creature_move_point(guid, 0, dest, 0, 0.0, -10.0);
            }
            // Always refreshes the timer and drops the mob from the
            // list once resolved (dead or alive, but not when gone).
            let delay = if entry == STRAT_NPC_ABOM_BILE {
                45_000
            } else {
                self.spell_rng().irand(35_000, 40_000) as u32
            };
            if let Some(s) = self.stratholme_mut() {
                s.slaughter_abo_mob_timer_ms = delay;
                s.slaughter_abos.retain(|g| *g != guid);
            }
        }
    }

    /// One Baron-run ultimatum broadcast (Update): cast the
    /// aura on every player missing that spell's holder.
    fn strat_cast_ultimatum(&mut self, spell: u32) {
        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
        for player in players {
            if !self
                .aura_holders(player)
                .iter()
                .any(|h| h.spell_id == spell)
            {
                let _ = self.cast_spell(
                    player,
                    spell,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        }
    }

    /// `TYPE_BARON` DONE cleanup (`instance_stratholme.cpp:517-542`,
    /// S19e): strip the four ultimatum auras still held, then grant
    /// Ysida kill credit to holders of `QUEST_DEAD_MAN_PLEA` (8945).
    fn strat_strip_ultimatums(&mut self, player: ObjectGuid) {
        for spell in [
            STRAT_SPELL_BARON_ULTIMATUM_45MIN,
            STRAT_SPELL_BARON_ULTIMATUM_10MIN,
            STRAT_SPELL_BARON_ULTIMATUM_5MIN,
            STRAT_SPELL_BARON_ULTIMATUM_1MIN,
        ] {
            if self
                .aura_holders(player)
                .iter()
                .any(|h| h.spell_id == spell)
            {
                self.remove_auras_due_to_spell(player, spell);
            }
        }
        if self.player_quest_incomplete(player, STRAT_QUEST_DEAD_MAN_PLEA) {
            let ysida = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ysida);
            self.quest_kill_credit_one(player, ysida, STRAT_NPC_YSIDA);
        }
    }

    /// `instance_stratholme::OnCreatureCreate` . List/set
    /// pushes dedupe: create refires on respawn and has no distinct
    /// respawn dispatcher.
    pub(super) fn strat_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            STRAT_NPC_BARON => {
                if let Some(s) = self.stratholme_mut() {
                    s.baron = guid;
                }
                if self.strat_get_data(STRAT_TYPE_RAMSTEIN) != Some(DONE) {
                    let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FLAGS),
                        flags | (STRAT_UNIT_FLAG_NOT_SELECTABLE | STRAT_UNIT_FLAG_SPAWNING),
                    );
                }
            }
            STRAT_NPC_YSIDA_TRIGGER => {
                if let Some(s) = self.stratholme_mut() {
                    s.ysida_trigger = guid;
                }
            }
            STRAT_NPC_YSIDA => {
                if let Some(s) = self.stratholme_mut() {
                    s.ysida = guid;
                }
            }
            STRAT_NPC_CRYSTAL => {
                if let Some(s) = self.stratholme_mut()
                    && !s.crystals.contains(&guid)
                {
                    s.crystals.push(guid);
                }
            }
            STRAT_NPC_ABOM_BILE | STRAT_NPC_ABOM_VENOM => {
                if let Some(s) = self.stratholme_mut() {
                    if !s.abomnations.contains(&guid) {
                        s.abomnations.push(guid);
                    }
                    if !s.slaughter_abos.contains(&guid) {
                        s.slaughter_abos.push(guid);
                    }
                }
            }
            STRAT_NPC_RAMSTEIN => {
                if let Some(s) = self.stratholme_mut() {
                    s.ramstein = guid;
                }
            }
            STRAT_NPC_TIMMY => {
                if let Some(s) = self.stratholme_mut() {
                    s.timmy = guid;
                }
            }
            STRAT_NPC_DATHROHAN => {
                if let Some(s) = self.stratholme_mut() {
                    s.dathrohan = guid;
                }
            }
            STRAT_NPC_MAGISTRATE => {
                let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags | STRAT_UNIT_FLAG_SPAWNING,
                );
            }
            _ => {}
        }
        // Tracks every creature here (triage happens per update;
        // the comment also notes a coordinate quirk with x/y/z = 0).
        if let Some(s) = self.stratholme_mut()
            && !s.scarlet_place.contains(&guid)
        {
            s.scarlet_place.push(guid);
        }
    }

    /// `instance_stratholme::OnGameObjectCreate`.
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn strat_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            STRAT_GO_SERVICE_ENTRANCE => {
                if let Some(s) = self.stratholme_mut() {
                    s.service_entrance = guid;
                }
            }
            STRAT_GO_GAUNTLET_GATE1 => {
                // Weird quirk, kept: the DB flag makes the client
                // respond as expected.
                let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    flags | STRAT_GO_FLAG_LOCKED,
                );
                if let Some(s) = self.stratholme_mut() {
                    s.gauntlet_gate1 = guid;
                }
            }
            STRAT_GO_SLAUGHTER_SQUARE_GATE => {
                if let Some(s) = self.stratholme_mut() {
                    s.slaughter_square_gate = guid;
                }
            }
            STRAT_GO_ZIGGURAT1 => {
                if let Some(s) = self.stratholme_mut() {
                    s.ziggurat1 = guid;
                }
                if self.strat_get_data(STRAT_TYPE_NERUB) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            STRAT_GO_ZIGGURAT2 => {
                if let Some(s) = self.stratholme_mut() {
                    s.ziggurat2 = guid;
                }
                if self.strat_get_data(STRAT_TYPE_NERUB) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            STRAT_GO_ZIGGURAT3 => {
                if let Some(s) = self.stratholme_mut() {
                    s.ziggurat3 = guid;
                }
                if self.strat_get_data(STRAT_TYPE_PALLID) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            STRAT_GO_ZIGGURAT4 => {
                if self.strat_get_data(STRAT_TYPE_RAMSTEIN) == Some(DONE) {
                    self.use_door(guid);
                }
                if let Some(s) = self.stratholme_mut() {
                    s.ziggurat4 = guid;
                }
            }
            STRAT_GO_ZIGGURAT5 => {
                if self.strat_get_data(STRAT_TYPE_RAMSTEIN) == Some(DONE) {
                    self.use_door(guid);
                }
                if let Some(s) = self.stratholme_mut() {
                    s.ziggurat5 = guid;
                }
            }
            STRAT_GO_PORT_GAUNTLET => {
                if let Some(s) = self.stratholme_mut() {
                    s.port_gauntlet = guid;
                }
                if self.strat_get_data(STRAT_TYPE_CRISTAL_ALL_DIE) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            STRAT_GO_PORT_SLAUGTHER => {
                if let Some(s) = self.stratholme_mut() {
                    s.port_slaughter = guid;
                }
                if self.strat_get_data(STRAT_TYPE_CRISTAL_ALL_DIE) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            STRAT_GO_PORT_ELDERS => {
                if let Some(s) = self.stratholme_mut() {
                    s.port_elder = guid;
                }
            }
            STRAT_GO_PORT_TRAP_GATE_1 => {
                if let Some(s) = self.stratholme_mut() {
                    s.rat_trap_gates[0] = guid;
                }
            }
            STRAT_GO_PORT_TRAP_GATE_2 => {
                if let Some(s) = self.stratholme_mut() {
                    s.rat_trap_gates[1] = guid;
                }
            }
            STRAT_GO_PORT_TRAP_GATE_3 => {
                if let Some(s) = self.stratholme_mut() {
                    s.rat_trap_gates[2] = guid;
                }
            }
            STRAT_GO_PORT_TRAP_GATE_4 => {
                if let Some(s) = self.stratholme_mut() {
                    s.rat_trap_gates[3] = guid;
                }
            }
            STRAT_GO_CAGE_YSIDA => {
                if let Some(s) = self.stratholme_mut() {
                    s.cage_ysida = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_stratholme::OnCreatureDeath`.
    pub(super) fn strat_on_creature_death(&mut self, victim: ObjectGuid) {
        if self.object_entry(victim) != Some(STRAT_NPC_BLACK_GUARD) {
            return;
        }
        let remaining = self
            .stratholme()
            .map_or(0, |s| s.blackguard_count)
            .wrapping_sub(1);
        if let Some(s) = self.stratholme_mut() {
            s.blackguard_count = remaining;
        }
        if remaining != 0 {
            return;
        }
        let baron = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.baron);
        if self.creatures.contains_key(&baron) {
            self.do_script_text(STRAT_RIVENDARE_YELL_READY, baron, None, -1);
        }
    }

    /// `instance_stratholme::GetData` . `TYPE_SH_QUEST`
    /// is derived (all five dead -> 1 else 0); other ids index the
    /// encounter array with the bounds guard.
    pub(super) fn strat_get_data(&self, field: u32) -> Option<u32> {
        if field == STRAT_TYPE_SH_QUEST {
            let done = self
                .stratholme()
                .is_some_and(|s| s.silver_hand_dead == [true; 5]);
            return Some(u32::from(done));
        }
        let s = self.stratholme()?;
        if (field as usize) < STRAT_MAX_ENCOUNTER {
            Some(s.encounter[field as usize])
        } else {
            None
        }
    }

    /// `instance_stratholme::GetData64`. Note the
    /// reuses the `NPC_DATHROHAN` creature entry as the data id.
    pub(super) fn strat_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.stratholme()?;
        let guid = match field {
            STRAT_DATA_BARON => s.baron,
            STRAT_DATA_YSIDA_TRIGGER => s.ysida_trigger,
            STRAT_NPC_DATHROHAN => s.dathrohan,
            _ => return None,
        };
        if guid.is_empty() { None } else { Some(guid) }
    }

    /// `instance_stratholme::IsEncounterInProgress`.
    pub(super) fn strat_is_encounter_in_progress(&self) -> bool {
        self.stratholme()
            .is_some_and(|s| s.encounter.contains(&IN_PROGRESS))
    }

    /// `instance_stratholme::SetData`.
    #[allow(clippy::too_many_lines, clippy::if_not_else)] // one override body
    pub(super) fn strat_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            STRAT_TYPE_BARON_RUN => {
                match data {
                    IN_PROGRESS => {
                        let active = self
                            .strat_get_data(STRAT_TYPE_BARON_RUN)
                            .is_some_and(|v| v == IN_PROGRESS || v == STRAT_FAIL);
                        if !active {
                            if let Some(s) = self.stratholme_mut() {
                                // 45 * MINUTE * IN_MILLISECONDS.
                                s.baron_run_timer_ms = 2_700_000;
                                s.phase_baron = 0;
                            }
                            let trigger = self
                                .stratholme()
                                .map_or(ObjectGuid::EMPTY, |s| s.ysida_trigger);
                            // `pYsidaT->SummonCreature(NPC_YSIDA, ..., 1 * HOUR * IN_MILLISECONDS)`.
                            self.summon_creature(
                                STRAT_NPC_YSIDA,
                                Position::new(4_044.163, -3_334.2, 115.059_6, 4.2),
                                trigger,
                                STRAT_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                                3_600_000,
                            );
                        }
                    }
                    // `FAIL`: comment only (auras already gone).
                    DONE => {
                        let cage = self
                            .stratholme()
                            .map_or(ObjectGuid::EMPTY, |s| s.cage_ysida);
                        if cage != ObjectGuid::EMPTY {
                            self.strat_update_go_state(cage, GO_STATE_ACTIVE, false);
                        }
                        let ysida = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ysida);
                        if ysida != ObjectGuid::EMPTY && self.creatures.contains_key(&ysida) {
                            let flags = self.object_get_field(ysida, offsets::UNIT_NPC_FLAGS);
                            let _ = self.object_set_field(
                                ysida,
                                u32::from(offsets::UNIT_NPC_FLAGS),
                                flags
                                    | (STRAT_UNIT_NPC_FLAG_GOSSIP | STRAT_UNIT_NPC_FLAG_QUESTGIVER),
                            );
                            self.set_walk(ysida, true);
                            // `MovePoint(1, 4041.2, -3339.0, 115.1, MOVE_PATHFINDING)`.
                            let dest = Position::new(4_041.2, -3_339.0, 115.1, 0.0);
                            self.creature_move_point(
                                ysida,
                                1,
                                dest,
                                STRAT_MOVE_PATHFINDING,
                                0.0,
                                -10.0,
                            );
                        }
                        if let Some(s) = self.stratholme_mut() {
                            s.ysida_reward_timer_ms = 5000;
                            s.baron_run_timer_ms = 0;
                        }
                    }
                    _ => {}
                }
                if let Some(s) = self.stratholme_mut() {
                    s.encounter[STRAT_TYPE_BARON_RUN as usize] = data;
                }
            }
            STRAT_TYPE_BARONESS => {
                if let Some(s) = self.stratholme_mut() {
                    s.encounter[STRAT_TYPE_BARONESS as usize] = data;
                }
                if data == DONE {
                    let go = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ziggurat1);
                    if go != ObjectGuid::EMPTY {
                        self.strat_update_go_state(go, GO_STATE_ACTIVE, false);
                    }
                }
            }
            STRAT_TYPE_NERUB => {
                if let Some(s) = self.stratholme_mut() {
                    s.encounter[STRAT_TYPE_NERUB as usize] = data;
                }
                if data == DONE {
                    let go = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ziggurat2);
                    if go != ObjectGuid::EMPTY {
                        self.strat_update_go_state(go, GO_STATE_ACTIVE, false);
                    }
                }
            }
            STRAT_TYPE_PALLID => {
                if let Some(s) = self.stratholme_mut() {
                    s.encounter[STRAT_TYPE_PALLID as usize] = data;
                }
                if data == DONE {
                    let go = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ziggurat3);
                    if go != ObjectGuid::EMPTY {
                        self.strat_update_go_state(go, GO_STATE_ACTIVE, false);
                    }
                }
            }
            STRAT_TYPE_RAMSTEIN => {
                // `SPECIAL`: mob aggro, close the gauntlet port.
                if data == STRAT_SPECIAL {
                    let port = self
                        .stratholme()
                        .map_or(ObjectGuid::EMPTY, |s| s.port_gauntlet);
                    if port != ObjectGuid::EMPTY && self.go_state(port) != GO_STATE_READY {
                        self.strat_update_go_state(port, GO_STATE_READY, false);
                    }
                    if let Some(s) = self.stratholme_mut() {
                        s.slaughter_abo_mob_timer_ms = 20_000;
                    }
                }
                // `IN_PROGRESS`: mob death / Ramstein aggro.
                if data == IN_PROGRESS {
                    if self.stratholme().is_some_and(|s| s.summoning_ramstein) {
                        return true;
                    }
                    if let Some(s) = self.stratholme_mut() {
                        // Guards re-entrant `SummonRamstein -> SetData`.
                        s.summoning_ramstein = true;
                    }
                    let ramstein = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ramstein);
                    if ramstein != ObjectGuid::EMPTY {
                        let port = self
                            .stratholme()
                            .map_or(ObjectGuid::EMPTY, |s| s.port_gauntlet);
                        if port != ObjectGuid::EMPTY && self.go_state(port) != GO_STATE_READY {
                            self.strat_update_go_state(port, GO_STATE_READY, false);
                        }
                        if let Some(s) = self.stratholme_mut() {
                            s.encounter[STRAT_TYPE_RAMSTEIN as usize] = data;
                            s.summoning_ramstein = false;
                        }
                    } else {
                        // Missing abomnations read as already dead here
                        // (no decrement), unlike `StartSlaugtherSquare`.
                        let abos = self
                            .stratholme()
                            .map_or(Vec::new(), |s| s.abomnations.clone());
                        let mut remaining = abos.len() as u32;
                        for guid in abos {
                            if let Some(c) = self.creatures.get(&guid)
                                && !c.unit.is_alive()
                            {
                                remaining = remaining.wrapping_sub(1);
                            }
                        }
                        if remaining == 0 {
                            let baron = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.baron);
                            if self.creatures.contains_key(&baron) {
                                self.do_script_text(
                                    STRAT_RIVENDARE_YELL_RAMMSTEIN,
                                    baron,
                                    None,
                                    -1,
                                );
                            }
                            let zig4 = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ziggurat4);
                            if zig4 != ObjectGuid::EMPTY {
                                self.strat_update_go_state(zig4, GO_STATE_ACTIVE, false);
                            }
                            if let Some(s) = self.stratholme_mut() {
                                s.slaughter_square_timer_ms = 5000;
                            }
                            self.strat_summon_ramstein();
                        }
                        if let Some(s) = self.stratholme_mut() {
                            s.summoning_ramstein = false;
                        }
                    }
                }
                // `DONE`: Ramstein death, slaughter event.
                if data == DONE {
                    let gate = self
                        .stratholme()
                        .map_or(ObjectGuid::EMPTY, |s| s.slaughter_square_gate);
                    if gate != ObjectGuid::EMPTY {
                        // `DoUseDoorOrButton(gate, 91)`: opening use.
                        self.use_door(gate);
                    }
                    for _ in 0..34 {
                        let x = 3_929.6 + self.spell_rng().frand01() * 3.0;
                        let y = -3_384.3 + self.spell_rng().frand01() * 3.0;
                        // `instance->SummonCreature`: no summoner recorded.
                        // Home + wander (`instance_stratholme.cpp:481-484`,
                        // S19e): `GetRandomPoint(4012, -3418.92, 117.294,
                        // 10)` rides the fixed center with a random
                        // facing (no random-point helper); `SetWalk(false)`
                        // and the final `MovePoint(1, ...)` below are kept.
                        if let Some(undead) = self.summon_creature(
                            STRAT_NPC_MINDLESS_UNDEAD,
                            Position::new(x, y, 120.0, 4.88),
                            ObjectGuid::EMPTY,
                            STRAT_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                            1_800_000,
                        ) {
                            let facing = self.spell_rng().frand01() * 2.0 * core::f32::consts::PI;
                            if let Some(c) = self.creatures.get_mut(&undead) {
                                c.home_position =
                                    Position::new(4_012.0, -3_418.92, 117.294, facing);
                            }
                            self.creature_move_random(undead, false, 5.0, 0);
                            self.set_walk(undead, false);
                            let dest = Position::new(3_941.29, -3_394.84, 119.69, 0.0);
                            self.creature_move_point(
                                undead,
                                1,
                                dest,
                                STRAT_MOVE_FORCE_DESTINATION | STRAT_MOVE_STRAIGHT_PATH,
                                0.0,
                                -10.0,
                            );
                        }
                    }
                    if let Some(s) = self.stratholme_mut() {
                        s.slaughter_square_timer_ms = 60_000;
                    }
                }
                // `FAIL`: mob evade / Ramstein evade.
                if data == STRAT_FAIL {
                    let port = self
                        .stratholme()
                        .map_or(ObjectGuid::EMPTY, |s| s.port_gauntlet);
                    if port != ObjectGuid::EMPTY && self.go_state(port) != GO_STATE_ACTIVE {
                        self.strat_update_go_state(port, GO_STATE_ACTIVE, false);
                    }
                    if let Some(s) = self.stratholme_mut() {
                        s.slaughter_abo_mob_timer_ms = 0;
                    }
                }
                if let Some(s) = self.stratholme_mut() {
                    s.encounter[STRAT_TYPE_RAMSTEIN as usize] = data;
                }
            }
            STRAT_TYPE_BARON => {
                if data == IN_PROGRESS {
                    let (zig4, zig5, port) = self.stratholme().map_or(
                        (ObjectGuid::EMPTY, ObjectGuid::EMPTY, ObjectGuid::EMPTY),
                        |s| (s.ziggurat4, s.ziggurat5, s.port_gauntlet),
                    );
                    for go in [zig4, zig5, port] {
                        if go != ObjectGuid::EMPTY && self.go_state(go) != GO_STATE_READY {
                            self.strat_update_go_state(go, GO_STATE_READY, false);
                        }
                    }
                }
                if data == DONE {
                    if self.strat_get_data(STRAT_TYPE_BARON_RUN) == Some(IN_PROGRESS) {
                        let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
                        for player in players {
                            self.strat_strip_ultimatums(player);
                        }
                        self.strat_set_data(STRAT_TYPE_BARON_RUN, DONE);
                    }
                    let (zig4, zig5, port) = self.stratholme().map_or(
                        (ObjectGuid::EMPTY, ObjectGuid::EMPTY, ObjectGuid::EMPTY),
                        |s| (s.ziggurat4, s.ziggurat5, s.port_gauntlet),
                    );
                    for go in [zig4, zig5, port] {
                        if go != ObjectGuid::EMPTY && self.go_state(go) != GO_STATE_ACTIVE {
                            self.strat_update_go_state(go, GO_STATE_ACTIVE, false);
                        }
                    }
                }
                if data == STRAT_FAIL {
                    let (zig4, zig5, port) = self.stratholme().map_or(
                        (ObjectGuid::EMPTY, ObjectGuid::EMPTY, ObjectGuid::EMPTY),
                        |s| (s.ziggurat4, s.ziggurat5, s.port_gauntlet),
                    );
                    for go in [zig4, zig5, port] {
                        if go != ObjectGuid::EMPTY && self.go_state(go) != GO_STATE_ACTIVE {
                            self.strat_update_go_state(go, GO_STATE_ACTIVE, false);
                        }
                    }
                }
                if let Some(s) = self.stratholme_mut() {
                    s.encounter[STRAT_TYPE_BARON as usize] = data;
                }
            }
            STRAT_TYPE_CRISTAL_DIE => {
                self.strat_start_slaughter_square();
            }
            STRAT_TYPE_CRISTAL_ALL_DIE
            | STRAT_TYPE_EVENT_AURIUS
            | STRAT_TYPE_RAMSTEIN_EVENT
            | STRAT_TYPE_UNFORGIVEN => {
                if let Some(s) = self.stratholme_mut() {
                    s.encounter[field as usize] = data;
                }
            }
            STRAT_TYPE_SH_AELMAR => {
                if let Some(s) = self.stratholme_mut() {
                    s.silver_hand_dead[0] = data != 0;
                }
            }
            STRAT_TYPE_SH_CATHELA => {
                if let Some(s) = self.stratholme_mut() {
                    s.silver_hand_dead[1] = data != 0;
                }
            }
            STRAT_TYPE_SH_GREGOR => {
                if let Some(s) = self.stratholme_mut() {
                    s.silver_hand_dead[2] = data != 0;
                }
            }
            STRAT_TYPE_SH_NEMAS => {
                if let Some(s) = self.stratholme_mut() {
                    s.silver_hand_dead[3] = data != 0;
                }
            }
            STRAT_TYPE_SH_VICAR => {
                if let Some(s) = self.stratholme_mut() {
                    s.silver_hand_dead[4] = data != 0;
                }
            }
            STRAT_TYPE_POSTMASTER => {
                if let Some(s) = self.stratholme_mut() {
                    s.encounter[STRAT_TYPE_POSTMASTER as usize] = data;
                }
                if data == IN_PROGRESS {
                    let used = self
                        .stratholme()
                        .map_or(0, |s| s.postboxes_used)
                        .wrapping_add(1);
                    if let Some(s) = self.stratholme_mut() {
                        s.postboxes_used = used;
                    }
                    // After the second postbox, arm the Post Master.
                    if used == 2 {
                        self.strat_set_data(STRAT_TYPE_POSTMASTER, STRAT_SPECIAL);
                    }
                }
                // Returns here: postboxes are never saved.
                return true;
            }
            _ => return false,
        }
        // Refresh condition, copied exactly: any owned field set
        // `DONE` (postmaster returns above) restreams the full array
        // with a trailing space (`<< i << ' '`).
        if data == DONE
            && let Some(s) = self.stratholme_mut()
        {
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} ",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7], e[8], e[9], e[10],
            );
        }
        true
    }

    /// `instance_stratholme::Save` / `Load`.
    /// `Save` returns the cached stream; `Load` parses whitespace
    /// `u32`s, maps `IN_PROGRESS` to 0, and re-summons Ramstein when the
    /// event finished without his death.
    pub(super) fn strat_save(&self) -> Option<String> {
        self.stratholme().map(|s| s.save_string.clone())
    }

    pub(super) fn strat_load(&mut self, data: &str) {
        let mut loaded = [0u32; STRAT_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = 0;
            }
        }
        if let Some(s) = self.stratholme_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} ",
                e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7], e[8], e[9], e[10],
            );
        }
        if self.strat_get_data(STRAT_TYPE_RAMSTEIN_EVENT) == Some(DONE)
            && self.strat_get_data(STRAT_TYPE_RAMSTEIN) != Some(DONE)
        {
            self.strat_summon_ramstein();
        }
    }

    /// `instance_stratholme::Update`.
    #[allow(clippy::too_many_lines, clippy::cast_precision_loss)] // one override body
    pub(super) fn strat_update(&mut self, diff_ms: u32) {
        // The Unforgiven ambush (`instance_stratholme.cpp:728-748`, S19e):
        // first living, targetable player within 10 yards of the trigger
        // spot. GM-gating rides `player_is_game_master`; stealth /
        // invisibility filters have no `Map` reader (recorded remainder).
        // `instance->SummonCreature`: no summoner recorded.
        if self.strat_get_data(STRAT_TYPE_UNFORGIVEN) == Some(STRAT_NOT_STARTED) {
            let spot = Position::new(
                STRAT_UNFORGIVEN_SPOT[0],
                STRAT_UNFORGIVEN_SPOT[1],
                STRAT_UNFORGIVEN_SPOT[2],
                0.0,
            );
            let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
            let ambushed = players.iter().any(|p| {
                self.unit_is_alive(*p)
                    && !self.player_is_game_master(*p)
                    && self
                        .object_position(*p)
                        .is_some_and(|pp| crate::visibility::dist3d(pp, spot) <= 10.0)
            });
            if ambushed {
                self.strat_set_data(STRAT_TYPE_UNFORGIVEN, DONE);
                let summons = [
                    (
                        STRAT_NPC_THE_UNFORGIVEN,
                        Position::new(3_719.82, -3_426.25, 131.844, 3.341_2),
                    ),
                    (
                        STRAT_NPC_VENGEFUL_PHANTOM,
                        Position::new(3_715.85, -3_428.25, 131.442, 3.577_92),
                    ),
                    (
                        STRAT_NPC_VENGEFUL_PHANTOM,
                        Position::new(3_714.14, -3_423.75, 131.673, 3.612_83),
                    ),
                    (
                        STRAT_NPC_VENGEFUL_PHANTOM,
                        Position::new(3_721.93, -3_429.88, 131.844, 3.333_58),
                    ),
                    (
                        STRAT_NPC_VENGEFUL_PHANTOM,
                        Position::new(3_718.09, -3_432.27, 131.306, 4.338_1),
                    ),
                ];
                for (entry, at) in summons {
                    self.summon_creature(
                        entry,
                        at,
                        ObjectGuid::EMPTY,
                        STRAT_TEMPSUMMON_DEAD_DESPAWN,
                        3_600_000,
                    );
                }
            }
        }

        // Gate traps : each trap has a cooldown timer, a
        // gate-reopen timer, and a critter-spawn delay timer.
        for (gate, trap_entry) in STRAT_GATE_TRAP.iter().copied().enumerate() {
            let cooldown = self.stratholme().map_or(0, |s| s.gate_trap_timers[gate][0]);
            if cooldown != 0 {
                // Shape, copied literally: decrement first, then
                // compare against the same diff.
                let dec = cooldown.wrapping_sub(diff_ms);
                if dec <= diff_ms {
                    if let Some(s) = self.stratholme_mut() {
                        s.gate_trap_timers[gate][0] = 0;
                    }
                } else if let Some(s) = self.stratholme_mut() {
                    s.gate_trap_timers[gate][0] = dec;
                }
            } else {
                // Player-or-pet trip within 2D 5.5, skipping GMs
                // (`instance_stratholme.cpp:766-777`, S19e); invisible-GM
                // filtering has no `Map` reader (recorded remainder).
                let trap = trap_entry;
                let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
                let mut tripped = false;
                for player in players {
                    if !self.unit_is_alive(player) || self.player_is_game_master(player) {
                        continue;
                    }
                    let near = |g: ObjectGuid| {
                        self.object_position(g).is_some_and(|p| {
                            crate::visibility::dist2d(
                                p,
                                Position::new(trap[0], trap[1], trap[2], trap[3]),
                            ) <= 5.5
                        })
                    };
                    if near(player) {
                        tripped = true;
                        break;
                    }
                    if let Some(pet) = self.pet_of(player)
                        && self.unit_is_alive(pet)
                        && near(pet)
                    {
                        tripped = true;
                        break;
                    }
                }
                if tripped {
                    self.strat_do_gate_trap(gate);
                }
            }
            let reopen = self.stratholme().map_or(0, |s| s.gate_trap_timers[gate][1]);
            if reopen != 0 {
                if reopen <= diff_ms {
                    for k in 0..2 {
                        let go = self
                            .stratholme()
                            .map_or(ObjectGuid::EMPTY, |s| s.rat_trap_gates[2 * gate + k]);
                        if go != ObjectGuid::EMPTY {
                            // Reopening use.
                            self.use_door(go);
                        }
                    }
                    if let Some(s) = self.stratholme_mut() {
                        s.gate_trap_timers[gate][1] = 0;
                    }
                } else if let Some(s) = self.stratholme_mut() {
                    s.gate_trap_timers[gate][1] -= diff_ms;
                }
            }
            let spawn_delay = self.stratholme().map_or(0, |s| s.gate_trap_timers[gate][2]);
            if spawn_delay != 0 {
                if spawn_delay <= diff_ms {
                    // `get_player_in_map`: first map player, if any.
                    let player = self.players.keys().next().copied();
                    if let Some(player) = player {
                        self.strat_spawn_plagued_critters(gate, player);
                    }
                    if let Some(s) = self.stratholme_mut() {
                        s.gate_trap_timers[gate][2] = 0;
                    }
                } else if let Some(s) = self.stratholme_mut() {
                    s.gate_trap_timers[gate][2] -= diff_ms;
                }
            }
        }

        // Baron 45-minute run . Phase gates read the
        // pre-decrement timer, like the.
        if self.stratholme().map_or(0, |s| s.baron_run_timer_ms) != 0 {
            let run = self.stratholme().map_or(0, |s| s.baron_run_timer_ms);
            let phase = self.stratholme().map_or(0, |s| s.phase_baron);
            if run <= 2_700_000 && phase == 0 {
                if let Some(s) = self.stratholme_mut() {
                    s.phase_baron = 1;
                }
                let baron = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.baron);
                if self.creatures.contains_key(&baron) {
                    self.do_script_text(STRAT_RIVENDARE_YELL_45MIN, baron, None, -1);
                }
                self.strat_cast_ultimatum(STRAT_SPELL_BARON_ULTIMATUM_45MIN);
            }
            if run <= 600_000 && self.stratholme().map_or(0, |s| s.phase_baron) == 1 {
                if let Some(s) = self.stratholme_mut() {
                    s.phase_baron = 2;
                }
                let baron = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.baron);
                if self.creatures.contains_key(&baron) {
                    self.do_script_text(STRAT_RIVENDARE_YELL_10MIN, baron, None, -1);
                }
                self.strat_cast_ultimatum(STRAT_SPELL_BARON_ULTIMATUM_10MIN);
            }
            if run <= 300_000 && self.stratholme().map_or(0, |s| s.phase_baron) == 2 {
                if let Some(s) = self.stratholme_mut() {
                    s.phase_baron = 3;
                }
                let baron = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.baron);
                if self.creatures.contains_key(&baron) {
                    self.do_script_text(STRAT_RIVENDARE_YELL_5MIN, baron, None, -1);
                }
                self.strat_cast_ultimatum(STRAT_SPELL_BARON_ULTIMATUM_5MIN);
            }
            if run <= 297_000 && self.stratholme().map_or(0, |s| s.phase_baron) == 3 {
                if let Some(s) = self.stratholme_mut() {
                    s.phase_baron = 4;
                }
                let ysida = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ysida);
                if self.creatures.contains_key(&ysida) {
                    self.do_script_text(STRAT_YSIDA_YELL_5MIN, ysida, None, -1);
                }
            }
            if run <= 60_000 && self.stratholme().map_or(0, |s| s.phase_baron) == 4 {
                if let Some(s) = self.stratholme_mut() {
                    s.phase_baron = 5;
                }
                self.strat_cast_ultimatum(STRAT_SPELL_BARON_ULTIMATUM_1MIN);
            }
            if run <= diff_ms {
                if let Some(s) = self.stratholme_mut() {
                    s.phase_baron = 6;
                    s.baron_run_timer_ms = 0;
                }
                if self.strat_get_data(STRAT_TYPE_BARON_RUN) != Some(DONE) {
                    self.strat_set_data(STRAT_TYPE_BARON_RUN, STRAT_FAIL);
                }
                let baron = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.baron);
                if self.creatures.contains_key(&baron) {
                    self.do_script_text(STRAT_RIVENDARE_YELL_FAILED, baron, None, -1);
                }
                let cage = self
                    .stratholme()
                    .map_or(ObjectGuid::EMPTY, |s| s.cage_ysida);
                if cage != ObjectGuid::EMPTY {
                    self.strat_update_go_state(cage, GO_STATE_ACTIVE, false);
                }
                let ysida = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ysida);
                if ysida != ObjectGuid::EMPTY && self.creatures.contains_key(&ysida) {
                    self.do_script_text(STRAT_YSIDA_YELL_FAILED, ysida, None, -1);
                    // `cast_spell(pYsida, 5, true)` (deathtouch).
                    let _ = self.cast_spell(
                        ysida,
                        5,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                }
            } else if let Some(s) = self.stratholme_mut() {
                s.baron_run_timer_ms -= diff_ms;
            }
        }

        // Slaughter-abomnation wander timer.
        if self
            .stratholme()
            .map_or(0, |s| s.slaughter_abo_mob_timer_ms)
            != 0
        {
            let timer = self
                .stratholme()
                .map_or(0, |s| s.slaughter_abo_mob_timer_ms);
            if timer <= diff_ms {
                if self
                    .stratholme()
                    .is_none_or(|s| s.slaughter_abos.is_empty())
                {
                    if let Some(s) = self.stratholme_mut() {
                        s.slaughter_abo_mob_timer_ms = 0;
                    }
                } else {
                    self.strat_move_abomnation_mob();
                }
            } else if let Some(s) = self.stratholme_mut() {
                s.slaughter_abo_mob_timer_ms -= diff_ms;
            }
        }

        // Slaughter-square timer.
        if self.stratholme().map_or(0, |s| s.slaughter_square_timer_ms) != 0 {
            let timer = self.stratholme().map_or(0, |s| s.slaughter_square_timer_ms);
            if timer <= diff_ms {
                if self.strat_get_data(STRAT_TYPE_RAMSTEIN) == Some(IN_PROGRESS) {
                    let zig4 = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ziggurat4);
                    if zig4 != ObjectGuid::EMPTY {
                        self.strat_update_go_state(zig4, GO_STATE_READY, false);
                    }
                    let ramstein = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ramstein);
                    if self.creatures.contains_key(&ramstein) {
                        self.do_script_text(STRAT_RAMMSTEIN_YELL_SPAWN, ramstein, None, -1);
                    }
                } else {
                    let baron = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.baron);
                    if baron != ObjectGuid::EMPTY && self.creatures.contains_key(&baron) {
                        // Five Black Guards (`pBaron->SummonCreature`).
                        for i in 0..5u8 {
                            let jx = self.spell_rng().irand(0, 2) as f32;
                            let jy = self.spell_rng().irand(0, 2) as f32;
                            if let Some(guard) = self.summon_creature(
                                STRAT_NPC_BLACK_GUARD,
                                Position::new(4_032.84 + jx, -3_380.567 + jy, 119.739_57, 4.761_4),
                                baron,
                                STRAT_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                                1_800_000,
                            ) {
                                let dest = Position::new(4_033.34, -3_419.75, 116.35, 0.0);
                                self.creature_move_point(guard, 0, dest, 0, 0.0, -10.0);
                                if let Some(c) = self.creatures.get_mut(&guard) {
                                    c.home_position =
                                        Position::new(4_033.34, -3_419.75, 116.35, 4.80);
                                }
                                if i == 0 {
                                    self.do_script_text(
                                        STRAT_BLACKGUARD_YELL_SPAWN,
                                        guard,
                                        None,
                                        -1,
                                    );
                                }
                            }
                        }
                        let (zig4, zig5) = self
                            .stratholme()
                            .map_or((ObjectGuid::EMPTY, ObjectGuid::EMPTY), |s| {
                                (s.ziggurat4, s.ziggurat5)
                            });
                        if zig4 != ObjectGuid::EMPTY {
                            self.strat_update_go_state(zig4, GO_STATE_ACTIVE, false);
                        }
                        if zig5 != ObjectGuid::EMPTY {
                            self.strat_update_go_state(zig5, GO_STATE_ACTIVE, false);
                        }
                        // `RemoveFlag(NOT_SELECTABLE | SPAWNING)`.
                        let flags = self.object_get_field(baron, offsets::UNIT_FIELD_FLAGS);
                        let _ = self.object_set_field(
                            baron,
                            u32::from(offsets::UNIT_FIELD_FLAGS),
                            flags & !(STRAT_UNIT_FLAG_NOT_SELECTABLE | STRAT_UNIT_FLAG_SPAWNING),
                        );
                    }
                }
                if let Some(s) = self.stratholme_mut() {
                    s.slaughter_square_timer_ms = 0;
                }
            } else if let Some(s) = self.stratholme_mut() {
                s.slaughter_square_timer_ms -= diff_ms;
            }
        }

        // Ysida reward yell . The Argent Dawn
        // reputation spell is commented out there, so it is not
        // implemented either.
        if self.stratholme().map_or(0, |s| s.ysida_reward_timer_ms) != 0 {
            let timer = self.stratholme().map_or(0, |s| s.ysida_reward_timer_ms);
            if timer <= diff_ms {
                let ysida = self.stratholme().map_or(ObjectGuid::EMPTY, |s| s.ysida);
                if self.creatures.contains_key(&ysida) {
                    self.do_script_text(STRAT_YSIDA_SAY_REWARD, ysida, None, -1);
                }
                if let Some(s) = self.stratholme_mut() {
                    s.ysida_reward_timer_ms = 0;
                }
            } else if let Some(s) = self.stratholme_mut() {
                s.ysida_reward_timer_ms -= diff_ms;
            }
        }
    }

    // ------------------------------------------------ instance: blackrock depths

    /// `instance_blackrock_depths::OnCreatureCreate` . The
    /// commented-out Panzor block is dead code; not implemented.
    /// List pushes are contains-guarded: create refires on respawn.
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn brd_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            BRD_NPC_EMPEROR => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.emperor = guid;
                }
            }
            BRD_NPC_PRINCESS => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.princess = guid;
                }
            }
            BRD_NPC_PHALANX => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.phalanx = guid;
                }
            }
            BRD_NPC_HATEREL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.haterel = guid;
                }
            }
            BRD_NPC_ANGERREL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.angerrel = guid;
                }
            }
            BRD_NPC_VILEREL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.vilerel = guid;
                }
            }
            BRD_NPC_GLOOMREL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.gloomrel = guid;
                }
            }
            BRD_NPC_SEETHREL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.seethrel = guid;
                }
            }
            BRD_NPC_DOOMREL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.doomrel = guid;
                }
            }
            BRD_NPC_DOPEREL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.doperel = guid;
                }
            }
            BRD_NPC_THELDREN => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.theldren = guid;
                }
            }
            BRD_NPC_RIBBLY_S_CRONY => {
                if let Some(s) = self.blackrock_depths_mut() {
                    if !s.ribbly_cronies.contains(&guid) {
                        s.ribbly_cronies.push(guid);
                    }
                }
            }
            BRD_NPC_MAGMUS => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.magmus = guid;
                }
            }
            BRD_NPC_ARENA_SPECTATOR
            | BRD_NPC_SHADOWFORGE_PEASANT
            | BRD_NPC_SHADOWFORGE_CITIZEN
            | BRD_NPC_SHADOWFORGE_SENATOR
            | BRD_NPC_ANVILRAGE_SOLDIER
            | BRD_NPC_ANVILRAGE_MEDIC
            | BRD_NPC_ANVILRAGE_OFFICER => {
                // `aArenaCrowdVolume` gate : outside the cylinder.
                let inside = self.object_position(guid).is_some_and(|pos| {
                    pos.z >= BRD_ARENA_CROWD_Z
                        && pos.z <= BRD_ARENA_CROWD_Z + BRD_ARENA_CROWD_HEIGHT
                        && crate::visibility::dist2d(
                            pos,
                            Position::new(
                                BRD_ARENA_CROWD_X,
                                BRD_ARENA_CROWD_Y,
                                BRD_ARENA_CROWD_Z,
                                0.0,
                            ),
                        ) <= BRD_ARENA_CROWD_RADIUS
                });
                if !inside {
                    return;
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    if !s.arena_spectators.contains(&guid) {
                        s.arena_spectators.push(guid);
                    }
                }
                if self.brd_get_data(BRD_TYPE_RING_OF_LAW) == Some(DONE) {
                    // `SetFactionTemporary(FACTION_ARENA_NEUTRAL,
                    // TEMPFACTION_RESTORE_RESPAWN)`
                    // (`instance_blackrock_depths.cpp:298-299`) via the
                    // S6 temporary-faction stage.
                    self.set_faction_temporary(
                        guid,
                        BRD_FACTION_ARENA_NEUTRAL,
                        crate::state::TEMPFACTION_RESTORE_RESPAWN,
                    );
                }
            }
            BRD_NPC_WRATH_HAMMER_CONSTRUCT | BRD_NPC_GOLEM_RAVAGE => {
                if let Some(s) = self.blackrock_depths_mut() {
                    if !s.argelmach_protectors.contains(&guid) {
                        s.argelmach_protectors.push(guid);
                    }
                }
            }
            BRD_NPC_GOLEM_LORD_ARGELMACH => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.golem_lord_argelmach = guid;
                }
            }
            BRD_NPC_PLUGGER_SPAZZRING => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.plugger_spazzring = guid;
                }
            }
            BRD_NPC_GUZZLING_PATRON | BRD_NPC_GRIM_PATRON | BRD_NPC_HAMMERED_PATRON => {
                if let Some(s) = self.blackrock_depths_mut() {
                    if !s.bar_patrons.contains(&guid) {
                        s.bar_patrons.push(guid);
                    }
                }
                if self.brd_get_data(BRD_TYPE_PLUGGER) == Some(DONE) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                        BRD_FACTION_DARK_IRON,
                    );
                    // `SetStandState(UNIT_STAND_STATE_STAND)`.
                    self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                    if let Some(s) = self.blackrock_depths_mut() {
                        s.bar_hostile = true;
                    }
                }
            }
            BRD_NPC_PRIVATE_ROCKNOT => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.rocknot = guid;
                }
            }
            BRD_NPC_MISTRESS_NAGMARA => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.nagmara = guid;
                }
            }
            BRD_NPC_OGRABISI => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.ograbisi = guid;
                }
            }
            BRD_NPC_SHILL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.shill = guid;
                }
            }
            BRD_NPC_CREST => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.crest = guid;
                }
            }
            BRD_NPC_JAZ => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.jaz = guid;
                }
            }
            BRD_NPC_GRIMSTONE => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.grimstone = guid;
                }
            }
            BRD_NPC_FLAMELASH => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.flamelash = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_blackrock_depths::OnObjectCreate`.
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn brd_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            BRD_GO_ARENA1 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.arena_door_1 = guid;
                }
            }
            BRD_GO_ARENA2 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.arena_door_2 = guid;
                }
            }
            BRD_GO_ARENA3 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.arena_door_3 = guid;
                }
                // Re-open the door for a saved instance after restart.
                if self.brd_get_data(BRD_TYPE_RING_OF_LAW) == Some(DONE) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BRD_GO_ARENA4 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.arena_door_4 = guid;
                }
            }
            BRD_GO_SHADOW_LOCK => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.shadow_lock = guid;
                }
            }
            BRD_GO_SHADOW_MECHANISM => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.shadow_mech = guid;
                }
            }
            BRD_GO_SHADOW_GIANT_DOOR => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.shadow_giant = guid;
                }
            }
            BRD_GO_SHADOW_DUMMY => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.shadow_dummy = guid;
                }
            }
            BRD_GO_BAR_KEG_SHOT => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.bar_keg = guid;
                }
            }
            BRD_GO_BAR_KEG_TRAP => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.bar_keg_trap = guid;
                }
            }
            BRD_GO_BAR_DOOR => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.bar_door = guid;
                }
                if self.brd_get_data(BRD_TYPE_ROCKNOT) == Some(DONE) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        BRD_GO_STATE_ACTIVE_ALTERNATIVE,
                    );
                }
                if self.brd_get_data(BRD_TYPE_NAGMARA) == Some(DONE)
                    || self.brd_get_data(BRD_TYPE_PLUGGER) == Some(DONE)
                {
                    // `SetGoState(GOState(0))` = open.
                    self.use_door(guid);
                }
            }
            BRD_GO_TOMB_ENTER => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.tomb_enter = guid;
                }
            }
            BRD_GO_TOMB_EXIT => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.tomb_exit = guid;
                }
                if self.brd_get_data(BRD_TYPE_TOMB_OF_SEVEN) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            BRD_GO_LYCEUM => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.lyceum = guid;
                }
            }
            BRD_GO_GOLEM_ROOM_N => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.golem_n = guid;
                }
                if self.brd_get_data(BRD_TYPE_LYCEUM) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            BRD_GO_GOLEM_ROOM_S => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.golem_s = guid;
                }
                if self.brd_get_data(BRD_TYPE_LYCEUM) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            BRD_GO_THRONE_ROOM => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.throne = guid;
                }
                if self.brd_get_data(BRD_TYPE_IRON_HALL) == Some(DONE) {
                    self.use_door(guid);
                }
            }
            BRD_GO_SPECTRAL_CHALICE => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.spectral_chalice = guid;
                }
            }
            BRD_GO_CHEST_SEVEN => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.sevens_chest = guid;
                }
            }
            BRD_GO_SECRET_DOOR => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.secret_door = guid;
                }
            }
            BRD_GO_JAIL_DOOR_SUPPLY => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.jail_supply_room = guid;
                }
            }
            BRD_GO_JAIL_SUPPLY_CRATE => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.jail_supply_crate = guid;
                }
            }
            BRD_GO_ARENA_SPOILS => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.arena_spoils = guid;
                }
            }
            BRD_GO_DWARF_RUNE_A01 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.dwarf_runes[0] = guid;
                }
            }
            BRD_GO_DWARF_RUNE_B01 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.dwarf_runes[1] = guid;
                }
            }
            BRD_GO_DWARF_RUNE_C01 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.dwarf_runes[2] = guid;
                }
            }
            BRD_GO_DWARF_RUNE_D01 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.dwarf_runes[3] = guid;
                }
            }
            BRD_GO_DWARF_RUNE_E01 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.dwarf_runes[4] = guid;
                }
            }
            BRD_GO_DWARF_RUNE_F01 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.dwarf_runes[5] = guid;
                }
            }
            BRD_GO_DWARF_RUNE_G01 => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.dwarf_runes[6] = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_blackrock_depths::OnCreatureDeath` . The
    /// commented-out Theldren arm is dead code; not implemented.
    pub(super) fn brd_on_creature_death(&mut self, victim: ObjectGuid) {
        let Some(entry) = self.object_entry(victim) else {
            return;
        };
        match entry {
            BRD_NPC_BURNING_SPIRIT => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.burning_spirits.retain(|g| *g != victim);
                }
            }
            BRD_NPC_SHADOWFORGE_SENATOR => {
                // Emperor Dagran Thaurissan performs a random yell upon the
                // death of Shadowforge Senators in the Throne Room.
                let dagran = self
                    .brd_get_data64(BRD_DATA_EMPEROR)
                    .unwrap_or(ObjectGuid::EMPTY);
                if dagran.is_empty() || !self.unit_is_alive(dagran) {
                    return;
                }
                if self.blackrock_depths().map_or(0, |s| s.dagran_timer_ms) > 0 {
                    return;
                }
                // 45s anti-spam timer.
                let text = match self.spell_rng().irand(0, 3) {
                    0 => BRD_YELL_SENATOR_1,
                    1 => BRD_YELL_SENATOR_2,
                    2 => BRD_YELL_SENATOR_3,
                    _ => BRD_YELL_SENATOR_4,
                };
                self.do_script_text(text, dagran, None, -1);
                if let Some(s) = self.blackrock_depths_mut() {
                    s.dagran_timer_ms = 45_000;
                }
            }
            _ => {}
        }
    }

    /// `instance_blackrock_depths::HandleBarPatrons`.
    #[allow(clippy::too_many_lines)] // one override body
    fn brd_handle_bar_patrons(&mut self, event: u32) {
        match event {
            BRD_PATRON_EMOTE => {
                if self.brd_get_data(BRD_TYPE_PLUGGER) == Some(DONE) {
                    return;
                }
                let patrons = self
                    .blackrock_depths()
                    .map_or(Vec::new(), |s| s.bar_patrons.clone());
                for patron in patrons {
                    if !self.creatures.contains_key(&patron) {
                        continue;
                    }
                    // About 5% of patrons emote at a given tick.
                    if self.spell_rng().irand(0, 100) < 4 {
                        let pick = self.spell_rng().irand(0, 5) as usize;
                        self.handle_emote_command(patron, BRD_PATRON_EMOTES[pick]);
                    }
                }
            }
            BRD_PATRON_PISSED => {
                // Three texts; patrons near the broken barrel react.
                let keg_trap = self
                    .blackrock_depths()
                    .map_or(ObjectGuid::EMPTY, |s| s.bar_keg_trap);
                let Some(trap_pos) = self.object_position(keg_trap) else {
                    return;
                };
                let patrons = self
                    .blackrock_depths()
                    .map_or(Vec::new(), |s| s.bar_patrons.clone());
                for patron in patrons {
                    let Some(pos) = self.object_position(patron) else {
                        continue;
                    };
                    if pos.z > trap_pos.z - 1.0 && crate::visibility::dist2d(pos, trap_pos) <= 18.0
                    {
                        // Case 1/2 is doubled to weight text 2.
                        let text = match self.spell_rng().irand(0, 4) {
                            0 => BRD_SAY_PISSED_PATRON_3,
                            1 | 2 => BRD_SAY_PISSED_PATRON_2,
                            _ => BRD_SAY_PISSED_PATRON_1,
                        };
                        self.do_script_text(text, patron, None, -1);
                    }
                }
            }
            BRD_PATRON_HOSTILE => {
                if self.blackrock_depths().is_some_and(|s| s.bar_hostile) {
                    return;
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.bar_hostile = true;
                }
                let patrons = self
                    .blackrock_depths()
                    .map_or(Vec::new(), |s| s.bar_patrons.clone());
                for patron in patrons {
                    if !self.creatures.contains_key(&patron) {
                        continue;
                    }
                    let _ = self.object_set_field(
                        patron,
                        u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                        BRD_FACTION_DARK_IRON,
                    );
                    self.unit_set_byte(patron, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
                    self.handle_emote_command(patron, 0);
                    // `SetDefaultMovementType(RANDOM)` + `SetWanderDistance(3.0)`
                    // + `Initialize` (`instance_blackrock_depths.cpp:589-591`,
                    // S19e): restart random movement from here.
                    if let Some(c) = self.creatures.get_mut(&patron) {
                        c.wander_distance = 3.0;
                    }
                    self.creature_move_random(patron, true, 3.0, 0);
                }
                // Mistress Nagmara and Private Rocknot despawn if the bar turns
                // hostile.
                let rocknot = self
                    .brd_get_data64(BRD_DATA_ROCKNOT)
                    .unwrap_or(ObjectGuid::EMPTY);
                if !rocknot.is_empty() && self.creatures.contains_key(&rocknot) {
                    // No despawn if Rocknot and Nagmara are kissing.
                    if self
                        .aura_holders(rocknot)
                        .iter()
                        .any(|h| h.spell_id == BRD_AURA_ROCKNOT_NAGMARA)
                    {
                        return;
                    }
                    self.do_script_text(BRD_SAY_ROCKNOT_DESPAWN, rocknot, None, -1);
                    // `ForcedDespawn`: normal respawn path.
                    self.despawn_creature_now(rocknot, 0);
                }
                let nagmara = self
                    .brd_get_data64(BRD_DATA_NAGMARA)
                    .unwrap_or(ObjectGuid::EMPTY);
                if !nagmara.is_empty() && self.creatures.contains_key(&nagmara) {
                    let _ = self.cast_spell(
                        nagmara,
                        BRD_SPELL_NAGMARA_VANISH,
                        CastTarget::SelfCast,
                        CastOptions {
                            triggered: true,
                            skip_known: true,
                            ..Default::default()
                        },
                    );
                    self.despawn_creature_now(nagmara, 0);
                }
            }
            _ => {}
        }
    }

    /// `instance_blackrock_depths::HandleBarPatrol`.
    #[allow(clippy::cast_precision_loss)] // one override body
    fn brd_handle_bar_patrol(&mut self, step: u32) {
        if self.brd_get_data(BRD_TYPE_PATROL) == Some(DONE) {
            return;
        }
        match step {
            0 => {
                let plugger = self
                    .brd_get_data64(BRD_DATA_PLUGGER)
                    .unwrap_or(ObjectGuid::EMPTY);
                if plugger.is_empty() || !self.creatures.contains_key(&plugger) {
                    return;
                }
                // If relevant, open the bar door.
                let bar_door = self
                    .blackrock_depths()
                    .map_or(ObjectGuid::EMPTY, |s| s.bar_door);
                if bar_door != ObjectGuid::EMPTY && self.go_state(bar_door) == GO_STATE_READY {
                    self.use_door(bar_door);
                }
                // One Fireguard Destroyer and two Anvilrage Officers are spawned
                // behind the bar door and march to the Grim Guzzler.
                for entry in BRD_BAR_PATROL_IDS {
                    // `GetRandomPoint(..., 2.0f)` (/638): no
                    // random-point helper; `irand` jitter approximates.
                    let jx = self.spell_rng().irand(-20, 20) as f32 / 10.0;
                    let jy = self.spell_rng().irand(-20, 20) as f32 / 10.0;
                    let at = Position::new(
                        BRD_BAR_PATROL_SPAWN[0] + jx,
                        BRD_BAR_PATROL_SPAWN[1] + jy,
                        BRD_BAR_PATROL_SPAWN[2],
                        BRD_BAR_PATROL_SPAWN[3],
                    );
                    if let Some(summoned) =
                        self.summon_creature(entry, at, plugger, BRD_TEMPSUMMON_DEAD_DESPAWN, 0)
                    {
                        if let Some(s) = self.blackrock_depths_mut() {
                            if !s.bar_patrols.contains(&summoned) {
                                s.bar_patrols.push(summoned);
                            }
                        }
                        // `MoveIdle` + `MovePoint(0, ...)`.
                        let kx = self.spell_rng().irand(-20, 20) as f32 / 10.0;
                        let ky = self.spell_rng().irand(-20, 20) as f32 / 10.0;
                        let dest = Position::new(
                            BRD_BAR_PATROL_DEST[0] + kx,
                            BRD_BAR_PATROL_DEST[1] + ky,
                            BRD_BAR_PATROL_DEST[2],
                            0.0,
                        );
                        self.creature_move_point(summoned, 0, dest, 0, 0.0, -10.0);
                    }
                }
                // Start the timer to handle the yells.
                if let Some(s) = self.blackrock_depths_mut() {
                    s.patrol_timer_ms = 5_000;
                }
            }
            1 => {
                let patrols = self
                    .blackrock_depths()
                    .map_or(Vec::new(), |s| s.bar_patrols.clone());
                for guid in patrols {
                    if self.object_entry(guid) == Some(BRD_NPC_ANVILRAGE_OFFICER) {
                        self.do_script_text(BRD_YELL_PATROL_1, guid, None, -1);
                        // Temporary SPECIAL before the next yell.
                        self.brd_set_data(BRD_TYPE_PATROL, BRD_SPECIAL);
                        if let Some(s) = self.blackrock_depths_mut() {
                            s.patrol_timer_ms = 3_000;
                        }
                        break;
                    }
                }
            }
            2 => {
                let patrols = self
                    .blackrock_depths()
                    .map_or(Vec::new(), |s| s.bar_patrols.clone());
                for guid in patrols {
                    if self.object_entry(guid) == Some(BRD_NPC_ANVILRAGE_OFFICER) {
                        self.do_script_text(BRD_YELL_PATROL_2, guid, None, -1);
                        self.brd_set_data(BRD_TYPE_PATROL, DONE);
                        if let Some(s) = self.blackrock_depths_mut() {
                            s.patrol_timer_ms = 0;
                        }
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    /// `instance_blackrock_depths::BeginTheldrenEvent` . The
    /// `CustomSpellCasted` trigger (spell 27517) has no dispatcher
    /// slot; the integrator wires this helper to one.
    pub(super) fn brd_begin_theldren_event(&mut self, player: ObjectGuid) {
        self.brd_set_data(BRD_DATA_THELDREN, IN_PROGRESS);
        if let Some(s) = self.blackrock_depths_mut() {
            s.challenger_player = player;
        }
    }

    /// `instance_blackrock_depths::DoSummonCreatureAndAttack`.
    /// Has no callers; implemented for fidelity.
    #[allow(dead_code)] // no callers either
    fn brd_summon_creature_and_attack(&mut self, entry: u32, who: ObjectGuid, num: u32) {
        let (x, y) = match num {
            0 => (598.0, -153.0),
            1 => (577.0, -162.0),
            2 => (583.0, -158.0),
            3 => (593.0, -154.0),
            _ => (586.0, -152.0),
        };
        let at = Position::new(x, y, -52.0, 4.8);
        // `instance->SummonCreature` defaults: dead-despawn, 25000 ms.
        if let Some(summoned) = self.summon_creature(
            entry,
            at,
            ObjectGuid::EMPTY,
            BRD_TEMPSUMMON_DEAD_DESPAWN,
            25_000,
        ) {
            self.set_in_combat_with_zone(summoned);
            self.attack_start(summoned, who);
            let _ =
                self.object_set_field(summoned, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 16);
        }
    }

    /// `instance_blackrock_depths::SetData`. The stores
    /// the patrol/jail/flamelash fields at raw encounter indices
    /// rather than at their header ids (31-43); mirrored exactly. The save
    /// refresh below fires on the passed-in `data == DONE` (streaming indices
    /// 0-19, separator form), copied verbatim from.
    #[allow(clippy::too_many_lines)] // one override body
    pub(crate) fn brd_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            BRD_TYPE_RING_OF_LAW => {
                if data == DONE {
                    let spectators = self
                        .blackrock_depths()
                        .map_or(Vec::new(), |s| s.arena_spectators.clone());
                    for guid in spectators {
                        if self.unit_is_alive(guid) {
                            let _ = self.object_set_field(
                                guid,
                                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                                BRD_FACTION_ARENA_NEUTRAL,
                            );
                        }
                    }
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[0] = data;
                }
            }
            BRD_TYPE_VAULT => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[1] = data;
                }
            }
            BRD_TYPE_ROCKNOT => {
                if data == BRD_SPECIAL {
                    if let Some(s) = self.blackrock_depths_mut() {
                        s.bar_ale_count += 1;
                    }
                } else {
                    if data == DONE {
                        self.brd_handle_bar_patrons(BRD_PATRON_PISSED);
                    }
                    if let Some(s) = self.blackrock_depths_mut() {
                        s.encounter[2] = data;
                    }
                }
            }
            BRD_TYPE_TOMB_OF_SEVEN => {
                match data {
                    IN_PROGRESS => {
                        let gate = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.tomb_enter);
                        if gate != ObjectGuid::EMPTY {
                            self.use_door(gate);
                        }
                    }
                    BRD_FAIL => {
                        // Prevent use more than one time.
                        if self.brd_get_data(BRD_TYPE_TOMB_OF_SEVEN) == Some(IN_PROGRESS) {
                            let gate = self
                                .blackrock_depths()
                                .map_or(ObjectGuid::EMPTY, |s| s.tomb_enter);
                            if gate != ObjectGuid::EMPTY {
                                self.use_door(gate);
                            }
                        }
                    }
                    DONE => {
                        // `DoRespawnGameObject(m_uiSevensChestGUID, HOUR *
                        // IN_MILLISECONDS)` (`instance_blackrock_depths.cpp:811`,
                        // S19e): the oracle scales HOUR by 1000, mirrored here.
                        let chest = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.sevens_chest);
                        if chest != ObjectGuid::EMPTY {
                            self.do_respawn_gameobject(chest, 3_600_000);
                        }
                        let exit = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.tomb_exit);
                        if exit != ObjectGuid::EMPTY {
                            self.use_door(exit);
                        }
                        let enter = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.tomb_enter);
                        if enter != ObjectGuid::EMPTY {
                            self.use_door(enter);
                        }
                    }
                    _ => {}
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[3] = data;
                }
            }
            BRD_TYPE_LYCEUM => {
                // `if (uiData == IN_PROGRESS && GetData(TYPE_LYCEUM) == DONE)
                // uiData = DONE`.
                let mut data = data;
                if data == IN_PROGRESS && self.brd_get_data(BRD_TYPE_LYCEUM) == Some(DONE) {
                    data = DONE;
                }
                if data == DONE {
                    let golem_n = self
                        .blackrock_depths()
                        .map_or(ObjectGuid::EMPTY, |s| s.golem_n);
                    if golem_n != ObjectGuid::EMPTY {
                        // `DoOpenDoor`.
                        self.use_door(golem_n);
                    }
                    let golem_s = self
                        .blackrock_depths()
                        .map_or(ObjectGuid::EMPTY, |s| s.golem_s);
                    if golem_s != ObjectGuid::EMPTY {
                        self.use_door(golem_s);
                    }
                    let magmus = self
                        .blackrock_depths()
                        .map_or(ObjectGuid::EMPTY, |s| s.magmus);
                    if self.creatures.contains_key(&magmus) {
                        self.do_script_text(BRD_YELL_MAGMUS, magmus, None, -1);
                    }
                    // `SetRespawnDelay(4 * DAY)` over the 8901 Anvilrage grid
                    // list (`instance_blackrock_depths.cpp:827-833`, S19e).
                    if let Some(center) = self.object_position(magmus) {
                        for anvil in self.creatures_with_entry_in_radius(8901, center, 400.0) {
                            self.set_creature_respawn_delay(anvil, 4 * 86_400);
                        }
                    }
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[4] = data;
                }
            }
            BRD_TYPE_IRON_HALL => {
                match data {
                    IN_PROGRESS => {
                        // `DoResetDoor` closes; `use_door` only opens, so
                        // write READY (uld/sch precedent).
                        for slot in [0, 1] {
                            let door = self.blackrock_depths().map_or(ObjectGuid::EMPTY, |s| {
                                if slot == 0 { s.golem_n } else { s.golem_s }
                            });
                            if door != ObjectGuid::EMPTY && self.go_state(door) == GO_STATE_ACTIVE {
                                let _ = self.object_set_field(
                                    door,
                                    u32::from(offsets::GAMEOBJECT_STATE),
                                    GO_STATE_READY,
                                );
                            }
                        }
                    }
                    BRD_FAIL => {
                        let golem_n = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.golem_n);
                        if golem_n != ObjectGuid::EMPTY {
                            self.use_door(golem_n);
                        }
                        let golem_s = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.golem_s);
                        if golem_s != ObjectGuid::EMPTY {
                            self.use_door(golem_s);
                        }
                    }
                    DONE => {
                        let golem_n = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.golem_n);
                        if golem_n != ObjectGuid::EMPTY {
                            self.use_door(golem_n);
                        }
                        let golem_s = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.golem_s);
                        if golem_s != ObjectGuid::EMPTY {
                            self.use_door(golem_s);
                        }
                        let throne = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.throne);
                        if throne != ObjectGuid::EMPTY {
                            self.use_door(throne);
                        }
                        // Recorded deviation (S19e,
                        // `instance_blackrock_depths.cpp:743-766`):
                        // `ReplacePrincessIfPossible` needs the quest-reward
                        // check (`QUEST_FATE_KINGDOM` / `QUEST_ROYAL_RESCUE`)
                        // plus `UpdateEntry`; neither seam exists on `Map`.
                    }
                    _ => {}
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[5] = data;
                }
            }
            BRD_TYPE_THUNDERBREW => {
                if data == IN_PROGRESS {
                    let done = if let Some(s) = self.blackrock_depths_mut() {
                        s.thunderbrew_count += 1;
                        s.thunderbrew_count == 3
                    } else {
                        false
                    };
                    if done {
                        if let Some(s) = self.blackrock_depths_mut() {
                            s.encounter[6] = DONE;
                        }
                    }
                }
            }
            BRD_TYPE_RELIC_COFFER => {
                if data == IN_PROGRESS {
                    let done = if let Some(s) = self.blackrock_depths_mut() {
                        s.relic_coffer_door_count += 1;
                        s.relic_coffer_door_count == 12
                    } else {
                        false
                    };
                    if done {
                        if let Some(s) = self.blackrock_depths_mut() {
                            s.encounter[7] = DONE;
                        }
                    }
                }
            }
            BRD_TYPE_DOOMGRIP => {
                if data == DONE {
                    let door = self
                        .blackrock_depths()
                        .map_or(ObjectGuid::EMPTY, |s| s.secret_door);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                    }
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[8] = data;
                }
            }
            BRD_TYPE_RIBBLY => {
                if data == DONE {
                    let cronies = self
                        .blackrock_depths()
                        .map_or(Vec::new(), |s| s.ribbly_cronies.clone());
                    for guid in cronies {
                        if !self.unit_is_alive(guid) {
                            continue;
                        }
                        let _ = self.object_set_field(
                            guid,
                            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                            14,
                        );
                        // `Unit* pVictim = pCreature->GetVictim`.
                        if let Some(victim) =
                            self.creatures.get(&guid).and_then(|c| c.unit.melee_victim)
                        {
                            self.attack_start(guid, victim);
                        }
                    }
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[9] = data;
                }
            }
            BRD_DATA_ARGELMACH_AGGRO => {
                if data == IN_PROGRESS {
                    let argelmach = self
                        .blackrock_depths()
                        .map_or(ObjectGuid::EMPTY, |s| s.golem_lord_argelmach);
                    let victim = self
                        .creatures
                        .get(&argelmach)
                        .and_then(|c| c.unit.melee_victim);
                    if let Some(victim) = victim {
                        let argelmach_pos = self.object_position(argelmach);
                        let protectors = self
                            .blackrock_depths()
                            .map_or(Vec::new(), |s| s.argelmach_protectors.clone());
                        for guid in protectors {
                            let in_range = argelmach_pos.is_some_and(|a| {
                                self.object_position(guid)
                                    .is_some_and(|p| crate::visibility::dist3d(a, p) <= 80.0)
                            });
                            if in_range && self.unit_is_alive(guid) {
                                self.attack_start(guid, victim);
                            }
                        }
                    }
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[10] = data;
                }
            }
            BRD_TYPE_PATROL => {
                if data == IN_PROGRESS {
                    self.brd_handle_bar_patrol(0);
                }
                // Stores `TYPE_PATROL`: at raw index 11.
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[11] = data;
                }
            }
            BRD_DATA_THELDREN => {
                if data == DONE {
                    // Kill credit (`NPC_THELDREN_KILL_CREDIT`) + arena-spoils
                    // respawn (`instance_blackrock_depths.cpp:918-926`, S19e).
                    let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
                    for player in players {
                        self.quest_kill_credit_one(
                            player,
                            ObjectGuid::EMPTY,
                            BRD_NPC_THELDREN_KILL_CREDIT,
                        );
                    }
                    let spoils = self
                        .blackrock_depths()
                        .map_or(ObjectGuid::EMPTY, |s| s.arena_spoils);
                    if spoils != ObjectGuid::EMPTY {
                        self.do_respawn_gameobject(spoils, 60);
                    }
                }
                // Stores `DATA_THELDREN`: at raw index 12.
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[12] = data;
                }
            }
            BRD_TYPE_NAGMARA => {
                // Stores `TYPE_NAGMARA`: at raw index 13.
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[13] = data;
                }
            }
            BRD_TYPE_BRIDGE => {
                // Stores `TYPE_BRIDGE`: at raw index 14.
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[14] = data;
                }
            }
            BRD_TYPE_PLUGGER => {
                // `if (uiData == SPECIAL)` ale-theft counting.
                let mut data = data;
                if data == BRD_SPECIAL {
                    let plugger = self
                        .brd_get_data64(BRD_DATA_PLUGGER)
                        .unwrap_or(ObjectGuid::EMPTY);
                    if !plugger.is_empty() && self.creatures.contains_key(&plugger) {
                        let count = if let Some(s) = self.blackrock_depths_mut() {
                            s.stolen_ales += 1;
                            s.stolen_ales
                        } else {
                            0
                        };
                        if count == 3 {
                            data = IN_PROGRESS;
                        }
                    }
                }
                // Stores `TYPE_PLUGGER`: at raw index 15.
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[15] = data;
                }
            }
            BRD_TYPE_QUEST_JAIL_BREAK => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[16] = data;
                }
            }
            BRD_TYPE_JAIL_DUGHAL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[17] = data;
                }
            }
            BRD_TYPE_JAIL_SUPPLY_ROOM => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[18] = data;
                }
            }
            BRD_TYPE_JAIL_TOBIAS => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[19] = data;
                }
            }
            BRD_GO_JAIL_DOOR_DUGHAL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.door_dughal_opened = data != 0;
                }
            }
            BRD_GO_JAIL_DOOR_TOBIAS => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.door_tobias_opened = data != 0;
                }
            }
            BRD_GO_JAIL_DOOR_CREST => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.door_crest_opened = data != 0;
                }
            }
            BRD_GO_JAIL_DOOR_JAZ => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.door_jaz_opened = data != 0;
                }
            }
            BRD_GO_JAIL_DOOR_SHILL => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.door_shill_opened = data != 0;
                }
            }
            BRD_GO_JAIL_DOOR_SUPPLY => {
                if let Some(s) = self.blackrock_depths_mut() {
                    s.door_supply_opened = data != 0;
                }
            }
            BRD_EVENT_BAR_PATRONS => {
                self.brd_handle_bar_patrons(data);
            }
            BRD_TYPE_FLAMELASH => {
                if data == BRD_NOT_STARTED || data == BRD_FAIL || data == DONE {
                    for i in 0..BRD_DWARF_RUNES_MAX {
                        let rune = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.dwarf_runes[i]);
                        // `ResetDoorOrButton`: close; `use_door` only opens.
                        if rune != ObjectGuid::EMPTY && self.go_state(rune) == GO_STATE_ACTIVE {
                            let _ = self.object_set_field(
                                rune,
                                u32::from(offsets::GAMEOBJECT_STATE),
                                GO_STATE_READY,
                            );
                        }
                    }
                    if let Some(s) = self.blackrock_depths_mut() {
                        s.spirit_timers = [5_000; BRD_DWARF_RUNES_MAX];
                    }
                    let spirits = self
                        .blackrock_depths()
                        .map_or(Vec::new(), |s| s.burning_spirits.clone());
                    for guid in spirits {
                        let in_combat = self.ai_in_combat(guid);
                        // Missing objects read as not-in-combat, like the
                        // `GetCreature` null path.
                        if !in_combat || data != DONE {
                            // `DespawnOrUnsummon`.
                            self.despawn_creature_now(guid, 0);
                        }
                        if let Some(s) = self.blackrock_depths_mut() {
                            s.burning_spirits.retain(|g| *g != guid);
                        }
                    }
                } else if data == IN_PROGRESS {
                    for i in 0..BRD_DWARF_RUNES_MAX {
                        let rune = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.dwarf_runes[i]);
                        if rune != ObjectGuid::EMPTY {
                            self.use_door(rune);
                        }
                    }
                }
                if let Some(s) = self.blackrock_depths_mut() {
                    s.encounter[20] = data;
                }
            }
            _ => return false,
        }
        // `if (uiData == DONE)` save shape : separator
        // form over indices 0-19, so no trailing space.
        if data == DONE
            && let Some(s) = self.blackrock_depths_mut()
        {
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                e[0],
                e[1],
                e[2],
                e[3],
                e[4],
                e[5],
                e[6],
                e[7],
                e[8],
                e[9],
                e[10],
                e[11],
                e[12],
                e[13],
                e[14],
                e[15],
                e[16],
                e[17],
                e[18],
                e[19]
            );
        }
        true
    }

    /// `instance_blackrock_depths::GetData`.
    pub(crate) fn brd_get_data(&self, field: u32) -> Option<u32> {
        let s = self.blackrock_depths()?;
        match field {
            BRD_TYPE_RING_OF_LAW => Some(s.encounter[0]),
            BRD_TYPE_VAULT => Some(s.encounter[1]),
            BRD_TYPE_ROCKNOT => {
                // `if (m_auiEncounter[2] == IN_PROGRESS && m_uiBarAleCount == 3)
                // return SPECIAL`.
                if s.encounter[2] == IN_PROGRESS && s.bar_ale_count == 3 {
                    Some(BRD_SPECIAL)
                } else {
                    Some(s.encounter[2])
                }
            }
            BRD_TYPE_TOMB_OF_SEVEN => Some(s.encounter[3]),
            BRD_TYPE_LYCEUM => Some(s.encounter[4]),
            BRD_TYPE_IRON_HALL => Some(s.encounter[5]),
            BRD_TYPE_THUNDERBREW => Some(s.encounter[6]),
            BRD_TYPE_RELIC_COFFER => Some(s.encounter[7]),
            BRD_TYPE_DOOMGRIP => Some(s.encounter[8]),
            BRD_TYPE_RIBBLY => Some(s.encounter[9]),
            BRD_DATA_ARGELMACH_AGGRO => Some(s.encounter[10]),
            BRD_TYPE_PATROL => Some(s.encounter[11]),
            BRD_DATA_THELDREN => Some(s.encounter[12]),
            BRD_TYPE_NAGMARA => Some(s.encounter[13]),
            BRD_TYPE_BRIDGE => Some(s.encounter[14]),
            BRD_TYPE_PLUGGER => Some(s.encounter[15]),
            BRD_TYPE_QUEST_JAIL_BREAK => Some(s.encounter[16]),
            BRD_TYPE_JAIL_DUGHAL => Some(s.encounter[17]),
            BRD_TYPE_JAIL_SUPPLY_ROOM => Some(s.encounter[18]),
            BRD_TYPE_JAIL_TOBIAS => Some(s.encounter[19]),
            BRD_GO_JAIL_DOOR_DUGHAL => Some(u32::from(s.door_dughal_opened)),
            BRD_GO_JAIL_DOOR_TOBIAS => Some(u32::from(s.door_tobias_opened)),
            BRD_GO_JAIL_DOOR_CREST => Some(u32::from(s.door_crest_opened)),
            BRD_GO_JAIL_DOOR_JAZ => Some(u32::from(s.door_jaz_opened)),
            BRD_GO_JAIL_DOOR_SHILL => Some(u32::from(s.door_shill_opened)),
            BRD_GO_JAIL_DOOR_SUPPLY => Some(u32::from(s.door_supply_opened)),
            BRD_TYPE_FLAMELASH => Some(s.encounter[20]),
            _ => None,
        }
    }

    /// `instance_blackrock_depths::GetData64` . A stored GUID
    /// is returned only when non-empty; the returns 0 otherwise.
    pub(crate) fn brd_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.blackrock_depths()?;
        let guid = match field {
            BRD_DATA_EMPEROR => s.emperor,
            BRD_DATA_PRINCESS => s.princess,
            BRD_DATA_PHALANX => s.phalanx,
            BRD_DATA_HATEREL => s.haterel,
            BRD_DATA_ANGERREL => s.angerrel,
            BRD_DATA_VILEREL => s.vilerel,
            BRD_DATA_GLOOMREL => s.gloomrel,
            BRD_DATA_SEETHREL => s.seethrel,
            BRD_DATA_DOOMREL => s.doomrel,
            BRD_DATA_DOPEREL => s.doperel,
            BRD_DATA_ARENA1 => s.arena_door_1,
            BRD_DATA_ARENA2 => s.arena_door_2,
            BRD_DATA_ARENA3 => s.arena_door_3,
            BRD_DATA_ARENA4 => s.arena_door_4,
            BRD_DATA_GO_BAR_KEG => s.bar_keg,
            BRD_DATA_GO_BAR_KEG_TRAP => s.bar_keg_trap,
            BRD_DATA_GO_BAR_DOOR => s.bar_door,
            BRD_DATA_GO_CHALICE => s.spectral_chalice,
            BRD_DATA_GO_TOMB_EXIT => s.tomb_exit,
            BRD_DATA_ROCKNOT => s.rocknot,
            BRD_DATA_NAGMARA => s.nagmara,
            BRD_DATA_PLUGGER => s.plugger_spazzring,
            BRD_NPC_OGRABISI => s.ograbisi,
            BRD_NPC_SHILL => s.shill,
            BRD_NPC_CREST => s.crest,
            BRD_NPC_JAZ => s.jaz,
            BRD_GO_JAIL_DOOR_SUPPLY => s.jail_supply_room,
            BRD_GO_JAIL_SUPPLY_CRATE => s.jail_supply_crate,
            BRD_GO_DWARF_RUNE_A01 => s.dwarf_runes[0],
            BRD_GO_DWARF_RUNE_B01 => s.dwarf_runes[1],
            BRD_GO_DWARF_RUNE_C01 => s.dwarf_runes[2],
            BRD_GO_DWARF_RUNE_D01 => s.dwarf_runes[3],
            BRD_GO_DWARF_RUNE_E01 => s.dwarf_runes[4],
            BRD_GO_DWARF_RUNE_F01 => s.dwarf_runes[5],
            BRD_GO_DWARF_RUNE_G01 => s.dwarf_runes[6],
            BRD_DATA_ARENA_CHALLENGER => s.challenger_player,
            BRD_NPC_GRIMSTONE => s.grimstone,
            _ => return None,
        };
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_blackrock_depths::Update`.
    pub(super) fn brd_update(&mut self, diff_ms: u32) {
        if self.blackrock_depths().map_or(0, |s| s.dagran_timer_ms) != 0 {
            let timer = self.blackrock_depths().map_or(0, |s| s.dagran_timer_ms);
            if let Some(s) = self.blackrock_depths_mut() {
                s.dagran_timer_ms = timer.saturating_sub(diff_ms);
            }
        }

        // Every second some patrons do one random emote if not hostile
        // ; the re-arm is 1250 ms while `Initialize` sets 2000.
        if self
            .blackrock_depths()
            .map_or(0, |s| s.patron_emote_timer_ms)
            != 0
        {
            let timer = self
                .blackrock_depths()
                .map_or(0, |s| s.patron_emote_timer_ms);
            if timer <= diff_ms {
                self.brd_handle_bar_patrons(BRD_PATRON_EMOTE);
                if let Some(s) = self.blackrock_depths_mut() {
                    s.patron_emote_timer_ms = 1250;
                }
            } else if let Some(s) = self.blackrock_depths_mut() {
                s.patron_emote_timer_ms = timer - diff_ms;
            }
        }

        if self.blackrock_depths().map_or(0, |s| s.patrol_timer_ms) != 0 {
            let timer = self.blackrock_depths().map_or(0, |s| s.patrol_timer_ms);
            if timer <= diff_ms {
                match self.brd_get_data(BRD_TYPE_PATROL) {
                    Some(IN_PROGRESS) => self.brd_handle_bar_patrol(1),
                    Some(BRD_SPECIAL) => self.brd_handle_bar_patrol(2),
                    _ => {}
                }
            } else if let Some(s) = self.blackrock_depths_mut() {
                s.patrol_timer_ms = timer - diff_ms;
            }
        }

        if self.brd_get_data(BRD_TYPE_FLAMELASH) == Some(IN_PROGRESS) {
            for i in 0..BRD_DWARF_RUNES_MAX {
                let timer = self.blackrock_depths().map_or(0, |s| s.spirit_timers[i]);
                if timer < diff_ms {
                    let flamelash = self
                        .blackrock_depths()
                        .map_or(ObjectGuid::EMPTY, |s| s.flamelash);
                    if self.creatures.contains_key(&flamelash) {
                        let rune = self
                            .blackrock_depths()
                            .map_or(ObjectGuid::EMPTY, |s| s.dwarf_runes[i]);
                        if let Some(rune_pos) = self.object_position(rune) {
                            let count = self
                                .blackrock_depths()
                                .map_or(0, |s| s.burning_spirits.len());
                            if count < BRD_BURNING_SPIRIT_MAX {
                                // `GetMap->SummonCreature(..., TEMPSUMMON_
                                // TIMED_OR_DEAD_DESPAWN, 60000)`.
                                if let Some(spirit) = self.summon_creature(
                                    BRD_NPC_BURNING_SPIRIT,
                                    rune_pos,
                                    flamelash,
                                    BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                                    60_000,
                                ) {
                                    // `SetWalk(false)` = run.
                                    self.set_walk(spirit, false);
                                    // `MoveFollow(pFlamelash, 0, 0)`
                                    // (`instance_blackrock_depths.cpp:1257`, S19e).
                                    self.creature_move_follow(spirit, flamelash, 0.0, 0.0);
                                    if let Some(s) = self.blackrock_depths_mut() {
                                        if !s.burning_spirits.contains(&spirit) {
                                            s.burning_spirits.push(spirit);
                                        }
                                    }
                                    let delay = self.spell_rng().irand(15_000, 30_000) as u32;
                                    if let Some(s) = self.blackrock_depths_mut() {
                                        s.spirit_timers[i] = delay;
                                    }
                                }
                            } else if let Some(s) = self.blackrock_depths_mut() {
                                s.spirit_timers[i] = 1_000;
                            }
                        }
                    }
                } else if let Some(s) = self.blackrock_depths_mut() {
                    s.spirit_timers[i] -= diff_ms;
                }
            }
        }
    }

    /// `instance_blackrock_depths::Save` : the cached string,
    /// refreshed in `brd_set_data` whenever the passed-in data is DONE.
    pub(super) fn brd_save(&self) -> Option<String> {
        self.blackrock_depths().map(|s| s.save_string.clone())
    }

    /// `instance_blackrock_depths::Load` . Only the first 20
    /// values are streamed (flamelash keeps its `Initialize` value); every
    /// `IN_PROGRESS` entry resets to `NOT_STARTED`. The C++ null-`in` check
    /// has no Rust equivalent (`&str` is never null).
    pub(super) fn brd_load(&mut self, data: &str) {
        let mut loaded = [0u32; BRD_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = BRD_NOT_STARTED;
            }
        }
        if let Some(s) = self.blackrock_depths_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                e[0],
                e[1],
                e[2],
                e[3],
                e[4],
                e[5],
                e[6],
                e[7],
                e[8],
                e[9],
                e[10],
                e[11],
                e[12],
                e[13],
                e[14],
                e[15],
                e[16],
                e[17],
                e[18],
                e[19]
            );
        }
    }

    // ------------------------------------------------ instance: dire maul

    /// `instance_dire_maul::OnCreatureCreate`.
    pub(super) fn dm_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            DM_NPC_IMMOL_THAR => {
                if let Some(s) = self.dire_maul_mut() {
                    s.immol_thar = guid;
                }
                // `set_flag`s while the cristal event is
                // unfinished.
                if self.dm_get_data(DM_TYPE_CRISTAL_EVENT) != Some(DONE) {
                    self.dm_set_unit_flag(guid, DM_UNIT_FLAG_NOT_SELECTABLE);
                    self.dm_set_unit_flag(guid, DM_UNIT_FLAG_SPAWNING);
                }
            }
            DM_NPC_TORTHELDRIN => {
                if let Some(s) = self.dire_maul_mut() {
                    s.tortheldrin = guid;
                }
            }
            DM_NPC_RESTE_MANA | DM_NPC_ARCANE_ABERRATION => {
                // Create refires on respawn, so dedupe (batch-5 rule).
                let known = self
                    .dire_maul()
                    .is_some_and(|s| s.cristal_mobs.contains(&guid));
                if !known {
                    if let Some(s) = self.dire_maul_mut() {
                        s.cristal_mobs.push(guid);
                    }
                }
            }
            DM_NPC_IMMOL_THAR_GARDIEN => {
                let known = self
                    .dire_maul()
                    .is_some_and(|s| s.immol_thar_gardiens.contains(&guid));
                if !known {
                    if let Some(s) = self.dire_maul_mut() {
                        s.immol_thar_gardiens.push(guid);
                    }
                }
            }
            DM_NPC_GUARD_SLIPKIK => {
                if let Some(s) = self.dire_maul_mut() {
                    s.slipkik = guid;
                }
            }
            DM_NPC_KING_GORDOK => {
                if let Some(s) = self.dire_maul_mut() {
                    s.king_gordok = guid;
                }
            }
            DM_NPC_CHORUSH => {
                if let Some(s) = self.dire_maul_mut() {
                    s.chorush = guid;
                }
                if self.dm_get_data(DM_TYPE_GORDOK_TRIBUTE) == Some(DONE) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                        35,
                    );
                    // `SetStandState(UNIT_STAND_STATE_SIT)` (== 1).
                    self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, 1);
                }
            }
            _ => {}
        }
    }

    /// `instance_dire_maul::OnObjectCreate`.
    pub(super) fn dm_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            DM_GO_BROKEN_TRAP => {
                if let Some(s) = self.dire_maul_mut() {
                    s.broken_trap = guid;
                }
            }
            DM_GO_CRUMBLE_WALL => {
                if let Some(s) = self.dire_maul_mut() {
                    s.crumble_wall = guid;
                }
                if self.dm_get_data(DM_TYPE_ALZZIN) == Some(DONE) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            DM_GO_CORRUPT_VINE => {
                if let Some(s) = self.dire_maul_mut() {
                    s.corrupt_vine = guid;
                }
                if self.dm_get_data(DM_TYPE_ALZZIN) == Some(DONE) {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            DM_GO_FELVINE_SHARD => {
                if let Some(s) = self.dire_maul_mut() {
                    s.felvine_shards.push(guid);
                }
            }
            DM_GO_DOOR_ALZZIN_IN => {
                if let Some(s) = self.dire_maul_mut() {
                    s.door_alzzin_in = guid;
                }
            }
            DM_GO_CRISTAL_1_EVENT
            | DM_GO_CRISTAL_2_EVENT
            | DM_GO_CRISTAL_3_EVENT
            | DM_GO_CRISTAL_4_EVENT
            | DM_GO_CRISTAL_5_EVENT => {
                let slot = match entry {
                    DM_GO_CRISTAL_1_EVENT => 0,
                    DM_GO_CRISTAL_2_EVENT => 1,
                    DM_GO_CRISTAL_3_EVENT => 2,
                    DM_GO_CRISTAL_4_EVENT => 3,
                    _ => 4,
                };
                if let Some(s) = self.dire_maul_mut() {
                    s.cristals[slot] = guid;
                }
            }
            DM_GO_FORCE_FIELD => {
                if let Some(s) = self.dire_maul_mut() {
                    s.force_field = guid;
                }
            }
            DM_GO_MAGIC_VORTEX => {
                if let Some(s) = self.dire_maul_mut() {
                    s.magic_vortex = guid;
                }
            }
            DM_GO_GORDOK_TRIBUTE_0
            | DM_GO_GORDOK_TRIBUTE_1
            | DM_GO_GORDOK_TRIBUTE_2
            | DM_GO_GORDOK_TRIBUTE_3
            | DM_GO_GORDOK_TRIBUTE_4
            | DM_GO_GORDOK_TRIBUTE_5
            | DM_GO_GORDOK_TRIBUTE_6 => {
                let slot = match entry {
                    DM_GO_GORDOK_TRIBUTE_0 => 0,
                    DM_GO_GORDOK_TRIBUTE_1 => 1,
                    DM_GO_GORDOK_TRIBUTE_2 => 2,
                    DM_GO_GORDOK_TRIBUTE_3 => 3,
                    DM_GO_GORDOK_TRIBUTE_4 => 4,
                    DM_GO_GORDOK_TRIBUTE_5 => 5,
                    _ => 6,
                };
                if let Some(s) = self.dire_maul_mut() {
                    s.tribute[slot] = guid;
                }
            }
            DM_GO_RITUAL_CANDLE_AURA => {
                if let Some(s) = self.dire_maul_mut() {
                    s.ritual_candle_aura = guid;
                }
            }
            _ => {}
        }
    }

    /// `instance_dire_maul::OnCreatureDeath`.
    pub(super) fn dm_on_creature_death(&mut self, victim: ObjectGuid) {
        let Some(entry) = self.object_entry(victim) else {
            return;
        };
        match entry {
            DM_NPC_ALZZIN => {
                self.dm_set_data(DM_TYPE_ALZZIN, DONE);
            }
            DM_NPC_IMMOL_THAR => {
                // `monster_yell(SAY_IMMOL_THAR_DEAD)`.
                let herald = self
                    .dire_maul()
                    .map_or(ObjectGuid::EMPTY, |s| s.tortheldrin);
                if herald != ObjectGuid::EMPTY {
                    self.do_script_text(DM_SAY_IMMOL_THAR_DEAD, herald, None, -1);
                }
            }
            DM_NPC_GUARD_MOLDAR => {
                self.dm_set_data(DM_TYPE_MOLDAR, DONE);
                if self.dm_get_data(DM_TYPE_GORDOK_TRIBUTE) != Some(DONE) {
                    self.dm_set_data(DM_TYPE_GORDOK_TRIBUTE, DM_SPECIAL);
                }
            }
            DM_NPC_GUARD_FENGUS
            | DM_NPC_GUARD_SLIPKIK
            | DM_NPC_CAPTAIN_KROMCRUSH
            | DM_NPC_CHORUSH => {
                if self.dm_get_data(DM_TYPE_GORDOK_TRIBUTE) != Some(DONE) {
                    self.dm_set_data(DM_TYPE_GORDOK_TRIBUTE, DM_SPECIAL);
                }
            }
            DM_NPC_KING_GORDOK => {
                // `TEMPSUMMON_DEAD_DESPAWN, 3000000`.
                let at = Position::new(693.44, 480.806, 28.175, 0.027_57);
                let _ = self.summon_creature(
                    DM_NPC_MIZZLE_THE_CRAFTY,
                    at,
                    victim,
                    DM_TEMPSUMMON_DEAD_DESPAWN,
                    3_000_000,
                );
                // Chorush follow-up (`instance_dire_maul.cpp:179-185`):
                // `pChorush->SetFactionTemporary(FACTION_FRIENDLY, 0)`
                // plus the 5000ms-delayed `DoScriptText(SAY_KING_DEAD)`
                // (`AddLambdaEventAtOffset`, here the one-shot
                // `king_dead_say_ms` timer drained in `chorush_update`).
                let chorush = self.dire_maul().map_or(ObjectGuid::EMPTY, |s| s.chorush);
                if !chorush.is_empty() && self.unit_is_alive(chorush) {
                    // `FACTION_FRIENDLY` (`dire_maul.h:53`), `TEMPFACTION_NONE`
                    // arm: no restore rule, via the S6 temporary-faction
                    // stage.
                    self.set_faction_temporary(chorush, 35, crate::state::TEMPFACTION_NONE);
                    if let Some(s) = self.chorush_state_mut(chorush) {
                        s.king_dead_say_ms = Some(5000);
                    }
                }
            }
            _ => {}
        }
    }

    /// `instance_dire_maul::SetData` . Returns true when
    /// the instance script owns the field.
    /// `instance_dire_maul::OnPlayerEnter`.
    /// The broken-trap re-arm (`SummonGameObject`
    /// `GO_FIXED_TRAP` + `Delete`) has no
    /// temp-GO-summon helper; only the key sweep is implemented (trap
    /// half recorded as remainder).
    pub(super) fn dm_on_player_enter(&mut self, player: ObjectGuid) {
        // Prevent instance reset exploit.
        let has_key = self
            .players
            .get(&player)
            .is_some_and(|e| e.player.quest_item_count(DM_ITEM_GORDOK_INNER_DOOR_KEY) >= 1);
        if has_key && self.dm_get_data(DM_TYPE_MOLDAR) != Some(DONE) {
            self.destroy_player_item_count(player, DM_ITEM_GORDOK_INNER_DOOR_KEY, 1);
        }
        if self.dm_get_data(DM_TYPE_BROKEN_TRAP) == Some(DONE) {
            let _trap = self
                .dire_maul()
                .map_or(ObjectGuid::EMPTY, |s| s.broken_trap);
        }
    }

    /// `instance_dire_maul::OnPlayerLeave` (;
    /// the courtyard-key destroy is commented out in the
    ///).
    pub(super) fn dm_on_player_leave(&mut self, player: ObjectGuid) {
        self.remove_auras_due_to_spell(player, DM_SPELL_KING_OF_GORDOK);
    }

    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn dm_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            DM_TYPE_CRISTAL_EVENT => {
                if data == DONE {
                    // Open the force field + magic vortex.
                    let force = self
                        .dire_maul()
                        .map_or(ObjectGuid::EMPTY, |s| s.force_field);
                    if force != ObjectGuid::EMPTY {
                        self.use_door(force);
                    }
                    let vortex = self
                        .dire_maul()
                        .map_or(ObjectGuid::EMPTY, |s| s.magic_vortex);
                    if vortex != ObjectGuid::EMPTY {
                        self.use_door(vortex);
                    }
                    // Free Immol'Thar and rouse his guardians.
                    let immol_thar = self.dire_maul().map_or(ObjectGuid::EMPTY, |s| s.immol_thar);
                    if immol_thar != ObjectGuid::EMPTY {
                        self.dm_remove_unit_flag(immol_thar, DM_UNIT_FLAG_NOT_SELECTABLE);
                        self.dm_remove_unit_flag(immol_thar, DM_UNIT_FLAG_SPAWNING);
                        self.dm_remove_unit_flag(immol_thar, DM_UNIT_FLAG_IMMUNE_TO_NPC);
                        let gardiens: Vec<ObjectGuid> = self
                            .dire_maul()
                            .map_or(Vec::new(), |s| s.immol_thar_gardiens.clone());
                        let mut has_yelled = false;
                        for gardien in gardiens {
                            let alive = self
                                .creatures
                                .get(&gardien)
                                .is_some_and(|c| c.unit.is_alive());
                            if !alive {
                                continue;
                            }
                            self.dm_remove_unit_flag(gardien, DM_UNIT_FLAG_NOT_SELECTABLE);
                            self.dm_remove_unit_flag(gardien, DM_UNIT_FLAG_SPAWNING);
                            self.dm_remove_unit_flag(gardien, DM_UNIT_FLAG_IMMUNE_TO_NPC);
                            // `GetDistance > 100.0f` skip.
                            let far = match (
                                self.object_position(gardien),
                                self.object_position(immol_thar),
                            ) {
                                (Some(a), Some(b)) => crate::visibility::dist3d(a, b) > 100.0,
                                _ => true,
                            };
                            if far {
                                continue;
                            }
                            let _ = self.object_set_field(
                                gardien,
                                u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                                100,
                            );
                            if !has_yelled {
                                self.do_script_text(DM_SAY_FREE_IMMOLTHAR, gardien, None, -1);
                                has_yelled = true;
                            }
                            // `AI->AttackStart(pImmolThar)`
                            // (`instance_dire_maul.cpp:282`, S19e).
                            self.attack_start(gardien, immol_thar);
                        }
                    }
                }
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_CRISTAL_EVENT as usize] = data;
                }
            }
            DM_TYPE_IMMOL_THAR => {
                if data == DONE {
                    // `tortheldrin->SetFactionTemporary(14,
                    // TEMPFACTION_RESTORE_RESPAWN)`
                    // (`instance_dire_maul.cpp:300`) via the S6
                    // temporary-faction stage.
                    let herald = self
                        .dire_maul()
                        .map_or(ObjectGuid::EMPTY, |s| s.tortheldrin);
                    if herald != ObjectGuid::EMPTY {
                        self.dm_remove_unit_flag(herald, DM_UNIT_FLAG_IMMUNE_TO_PLAYER);
                        self.set_faction_temporary(
                            herald,
                            14,
                            crate::state::TEMPFACTION_RESTORE_RESPAWN,
                        );
                    }
                }
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_IMMOL_THAR as usize] = data;
                }
            }
            DM_TYPE_BOSS_ZEVRIM => {
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_BOSS_ZEVRIM as usize] = data;
                }
            }
            DM_DATA_TENDRIS_AGGRO => {
                // Case body is empty : own the field,
                // store nothing.
            }
            DM_TYPE_SPEAK_ECORCEFER => {
                if data == DONE {
                    let door = self
                        .dire_maul()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_alzzin_in);
                    if door != ObjectGuid::EMPTY {
                        self.use_door(door);
                    }
                }
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_SPEAK_ECORCEFER as usize] = data;
                }
            }
            DM_TYPE_GORDOK_TRIBUTE => {
                if data == DM_SPECIAL {
                    // Guards report SPECIAL on death , then
                    // the recurses into `SetData(IN_PROGRESS)`.
                    if let Some(s) = self.dire_maul_mut() {
                        s.guard_alive_count = s.guard_alive_count.wrapping_sub(1);
                    }
                    self.dm_set_data(DM_TYPE_GORDOK_TRIBUTE, IN_PROGRESS);
                    if let Some(s) = self.dire_maul_mut() {
                        s.encounter[DM_TYPE_GORDOK_TRIBUTE as usize] = DM_SPECIAL;
                    }
                } else if data == DONE {
                    // Early return when already respawned :
                    // skips the store and the save below, like the.
                    if self.dire_maul().is_some_and(|s| s.tribute_respawned) {
                        return true;
                    }
                    let guard_status = self.dire_maul().map_or(0, |s| s.guard_alive_count);
                    let tribute =
                        self.dire_maul()
                            .map_or(ObjectGuid::EMPTY, |s| match guard_status {
                                0 => s.tribute[6],
                                1 => s.tribute[5],
                                2 => s.tribute[4],
                                3 => s.tribute[3],
                                4 => s.tribute[2],
                                5 => s.tribute[1],
                                6 => s.tribute[0],
                                _ => ObjectGuid::EMPTY,
                            });
                    // `DoRespawnGameObject(tribute)` (default
                    // `MINUTE` = 60s): reachable selection above implemented.
                    if !tribute.is_empty() {
                        self.do_respawn_gameobject(tribute, 60);
                    }
                    if let Some(s) = self.dire_maul_mut() {
                        s.tribute_respawned = true;
                        s.encounter[DM_TYPE_GORDOK_TRIBUTE as usize] = DONE;
                    }
                } else if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_GORDOK_TRIBUTE as usize] = data;
                }
            }
            DM_TYPE_BROKEN_TRAP => {
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_BROKEN_TRAP as usize] = data;
                }
            }
            DM_TYPE_GORDOK_OGRE_SUIT => {
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_GORDOK_OGRE_SUIT as usize] = data;
                }
            }
            DM_TYPE_CHORUSH_EQUIPMENT => {
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_CHORUSH_EQUIPMENT as usize] = data;
                }
            }
            DM_TYPE_MOLDAR => {
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[DM_TYPE_MOLDAR as usize] = data;
                }
            }
            DM_TYPE_ALZZIN => {
                if data == DM_SPECIAL {
                    let wall = self
                        .dire_maul()
                        .map_or(ObjectGuid::EMPTY, |s| s.crumble_wall);
                    if wall != ObjectGuid::EMPTY {
                        self.use_door(wall);
                    }
                } else if data == DONE {
                    let vine = self
                        .dire_maul()
                        .map_or(ObjectGuid::EMPTY, |s| s.corrupt_vine);
                    if vine != ObjectGuid::EMPTY {
                        self.use_door(vine);
                    }
                    // `DoRespawnGameObject(guid)` per felvine shard (cpp
                    // 401-405, default `MINUTE` = 60s) via
                    // `do_respawn_gameobject` below.
                    let shards: Vec<ObjectGuid> = self
                        .dire_maul()
                        .map_or(Vec::new(), |s| s.felvine_shards.clone());
                    for shard in shards {
                        // `DoRespawnGameObject(guid)` per shard (cpp
                        // 401-405, default `MINUTE` = 60s).
                        if !shard.is_empty() {
                            self.do_respawn_gameobject(shard, 60);
                        }
                    }
                }
                if let Some(s) = self.dire_maul_mut() {
                    s.encounter[field as usize] = data;
                }
            }
            DM_DATA_TANNIN_LOOTED => {
                if let Some(s) = self.dire_maul_mut() {
                    s.tannin_looted = data != 0;
                }
            }
            _ => return false,
        }
        // Save refresh on ANY field set DONE : fixed
        // 10-slot stream, separator form, no trailing space.
        if data == DONE {
            if let Some(s) = self.dire_maul_mut() {
                let e = s.encounter;
                s.save_string = format!(
                    "{} {} {} {} {} {} {} {} {} {}",
                    e[1], e[2], e[3], e[4], e[6], e[7], e[8], e[9], e[10], e[11]
                );
            }
        }
        true
    }

    /// `instance_dire_maul::SetData64` . Returns true
    /// when the instance script owns the field.
    pub(super) fn dm_set_data64(&mut self, field: u32, data: ObjectGuid) -> bool {
        if field == DM_DATA_DREADSTEED_RITUAL_PLAYER {
            if let Some(s) = self.dire_maul_mut() {
                s.ritual_player = data;
            }
            return true;
        }
        if field != DM_TYPE_CRISTAL_EVENT {
            return false;
        }
        if self.dm_get_data(DM_TYPE_CRISTAL_EVENT) == Some(DM_NOT_STARTED) {
            self.dm_sort_cristal_event_mobs();
        }
        if self.dm_get_data(DM_TYPE_CRISTAL_EVENT) != Some(IN_PROGRESS) {
            return true;
        }
        // Drop the dead mob from every pending room.
        if let Some(s) = self.dire_maul_mut() {
            for i in 0..DM_MAX_CRISTALS {
                if s.cristals[i].is_empty() {
                    continue;
                }
                s.cristals_sorted[i].retain(|g| *g != data);
            }
        }
        let mut open_rooms = 0u32;
        let mut doors: Vec<(usize, ObjectGuid)> = Vec::new();
        if let Some(s) = self.dire_maul() {
            for i in 0..DM_MAX_CRISTALS {
                if s.cristals[i].is_empty() {
                    continue;
                }
                if s.cristals_sorted[i].is_empty() {
                    doors.push((i, s.cristals[i]));
                } else {
                    open_rooms += 1;
                }
            }
        }
        for (i, door) in doors {
            self.use_door(door);
            if let Some(s) = self.dire_maul_mut() {
                s.cristals[i] = ObjectGuid::EMPTY;
            }
        }
        if open_rooms == 0 {
            self.dm_set_data(DM_TYPE_CRISTAL_EVENT, DONE);
        }
        true
    }

    /// `instance_dire_maul::GetData`.
    pub(crate) fn dm_get_data(&self, field: u32) -> Option<u32> {
        if field == DM_DATA_TANNIN_LOOTED {
            return Some(u32::from(self.dire_maul()?.tannin_looted));
        }
        let s = self.dire_maul()?;
        // `assert(uiType < INSTANCE_DIRE_MAUL_MAX_ENCOUNTER)`.
        if field as usize >= DM_MAX_ENCOUNTER {
            return None;
        }
        Some(s.encounter[field as usize])
    }

    /// `instance_dire_maul::GetData64`.
    pub(super) fn dm_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.dire_maul()?;
        let guid = match field {
            DM_NPC_GUARD_SLIPKIK => s.slipkik,
            DM_NPC_CHORUSH => s.chorush,
            DM_NPC_KING_GORDOK => s.king_gordok,
            DM_NPC_IMMOL_THAR => s.immol_thar,
            DM_NPC_TORTHELDRIN => s.tortheldrin,
            DM_GO_FORCE_FIELD => s.force_field,
            DM_GO_MAGIC_VORTEX => s.magic_vortex,
            DM_GO_RITUAL_CANDLE_AURA => s.ritual_candle_aura,
            DM_DATA_DREADSTEED_RITUAL_PLAYER => s.ritual_player,
            _ => return None,
        };
        (!guid.is_empty()).then_some(guid)
    }

    /// `instance_dire_maul::Save` (header line 119): the returns
    /// the cached `strInstData`, refreshed in `set_data`.
    pub(super) fn dm_save(&self) -> Option<String> {
        self.dire_maul().map(|s| s.save_string.clone())
    }

    /// `instance_dire_maul::Load`.
    pub(super) fn dm_load(&mut self, data: &str) {
        const SLOTS: [usize; 10] = [1, 2, 3, 4, 6, 7, 8, 9, 10, 11];
        let toks: Vec<u32> = data
            .split_whitespace()
            .map(|t| t.parse().unwrap_or(0))
            .collect();
        if let Some(s) = self.dire_maul_mut() {
            for (k, slot) in SLOTS.iter().enumerate() {
                s.encounter[*slot] = toks.get(k).copied().unwrap_or(0);
            }
            for value in &mut s.encounter {
                if *value == IN_PROGRESS {
                    *value = DM_NOT_STARTED;
                }
            }
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {}",
                e[1], e[2], e[3], e[4], e[6], e[7], e[8], e[9], e[10], e[11]
            );
        }
    }

    /// `instance_dire_maul::GetChoRushEquipment` (cpp
    /// 522-531); its caller is the unported
    /// `boss_chorush` creature script.
    pub fn dm_chorush_equipment(&mut self) -> u8 {
        if let Some(cached) = self.dm_get_data(DM_TYPE_CHORUSH_EQUIPMENT) {
            if cached != 0 {
                return cached as u8;
            }
        }
        let rolled = self.spell_rng().irand(1, 3) as u8;
        self.dm_set_data(DM_TYPE_CHORUSH_EQUIPMENT, u32::from(rolled));
        rolled
    }

    /// `instance_dire_maul::DoSortCristalsEventMobs`: bucket each cristal-event mob into its nearest rune room
    /// (alive + within 20.0), then open the event (`IN_PROGRESS`).
    fn dm_sort_cristal_event_mobs(&mut self) {
        if self.dm_get_data(DM_TYPE_CRISTAL_EVENT) != Some(DM_NOT_STARTED) {
            return;
        }
        for i in 0..DM_MAX_CRISTALS {
            let rune = self
                .dire_maul()
                .map_or(ObjectGuid::EMPTY, |s| s.cristals[i]);
            let Some(center) = self.object_position(rune) else {
                continue;
            };
            let mobs: Vec<ObjectGuid> = self
                .creatures
                .values()
                .filter(|c| {
                    self.dire_maul()
                        .is_some_and(|s| s.cristal_mobs.contains(&c.unit.guid()))
                        && c.unit.is_alive()
                        && crate::visibility::dist3d(c.unit.world.position(), center) <= 20.0
                })
                .map(|c| c.unit.guid())
                .collect();
            if let Some(s) = self.dire_maul_mut() {
                s.cristals_sorted[i] = mobs;
            }
        }
        self.dm_set_data(DM_TYPE_CRISTAL_EVENT, IN_PROGRESS);
    }

    /// `SetFlag(UNIT_FIELD_FLAGS, ...)` via the existing field helpers
    /// (`object_set_field` covers units; no flag helper exists on `Map`).
    fn dm_set_unit_flag(&mut self, guid: ObjectGuid, flag: u32) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), flags | flag);
    }

    /// `RemoveFlag(UNIT_FIELD_FLAGS, ...)` via the existing field helpers.
    fn dm_remove_unit_flag(&mut self, guid: ObjectGuid, flag: u32) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), flags & !flag);
    }

    // ------------------------------------------------ instance: blackwing lair

    /// `SetFlag(UNIT_FIELD_FLAGS, ...)` via the existing field helpers (no
    /// flag helper on `Map`; same shape as `st_set_unit_flag`).
    fn bwl_set_unit_flag(&mut self, guid: ObjectGuid, flag: u32) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), flags | flag);
    }

    /// `RemoveFlag(UNIT_FIELD_FLAGS, ...)` via the existing field helpers.
    fn bwl_remove_unit_flag(&mut self, guid: ObjectGuid, flag: u32) {
        let flags = self.object_get_field(guid, offsets::UNIT_FIELD_FLAGS);
        let _ = self.object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), flags & !flag);
    }

    /// Firemaw/Ebonroc/Flamegor all DONE (536 gate).
    fn bwl_drakes_done(&self) -> bool {
        self.blackwing_lair().is_some_and(|s| {
            s.encounter[BWL_TYPE_FIREMAW as usize] == DONE
                && s.encounter[BWL_TYPE_EBONROC as usize] == DONE
                && s.encounter[BWL_TYPE_FLAMEGOR as usize] == DONE
        })
    }

    /// `instance_blackwing_lair::RespawnEggs`
    /// (`instance_blackwing_lair.cpp:858-876`, S19e): delete the eggs
    /// in 250 ft, then re-summon one per `EggSpawnCoords`.
    fn bwl_respawn_eggs(&mut self) {
        let razorgore = self
            .blackwing_lair()
            .map_or(ObjectGuid::EMPTY, |s| s.razorgore);
        let Some(src_pos) = self.object_position(razorgore) else {
            return;
        };
        // `GetGameObjectListWithEntryInGrid(eggs, GO_BLACK_DRAGON_EGG, 250.0f)`.
        let eggs: Vec<ObjectGuid> = self
            .gameobjects
            .keys()
            .copied()
            .filter(|g| self.object_entry(*g) == Some(BWL_GO_BLACK_DRAGON_EGG))
            .filter(|g| {
                self.object_position(*g)
                    .is_some_and(|p| crate::visibility::dist3d(p, src_pos) <= 250.0)
            })
            .collect();
        for egg in eggs {
            self.despawn_gameobject_now(egg);
        }
        // `pCreature->SummonGameObject(GO_BLACK_DRAGON_EGG, ...)` per
        // `EggSpawnCoords`.
        for spot in BWL_EGG_SPAWN {
            let at = Position::new(spot[0], spot[1], spot[2], spot[3]);
            self.create_dynamic_gameobject(BWL_GO_BLACK_DRAGON_EGG, at, [0.0; 4]);
        }
    }

    /// `instance_blackwing_lair::OnCreatureCreate`.
    /// `OnCreatureRespawn` DONE-gated removals re-enter through
    /// this hook (molten-core precedent): they match the create arms except
    /// where noted below. The whelp FAIL show/unflag arm rides
    /// along (a no-op for fresh spawns). The orb-trigger respawn delete
    /// (`instance_blackwing_lair.cpp:310`, S19e) rides along for
    /// duplicate creates; a same-guid respawn re-store is the folded-hook
    /// boundary (recorded).
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn bwl_on_creature_create(&mut self, guid: ObjectGuid) {
        // Lazy `Initialize` color roll.
        if self.blackwing_lair().is_some_and(|s| !s.colors_rolled) {
            let breath = self.spell_rng().irand(0, 19) as u32;
            let color = self.spell_rng().irand(0, 19) as u32;
            if let Some(s) = self.blackwing_lair_mut() {
                s.chrom_breath = breath;
                s.nef_color = color;
                s.colors_rolled = true;
            }
        }
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            BWL_NPC_RAZORGORE => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.razorgore = guid;
                }
            }
            BWL_NPC_VAELASTRASZ => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.vaelastrasz = guid;
                }
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_VAELASTRASZ as usize])
                    == DONE
                {
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            BWL_NPC_LASHLAYER => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.lashlayer = guid;
                }
            }
            BWL_NPC_FIREMAW => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.firemaw = guid;
                }
            }
            BWL_NPC_EBONROC => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.ebonroc = guid;
                }
            }
            BWL_NPC_FLAMEGOR => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.flamegor = guid;
                }
            }
            BWL_NPC_CHROMAGGUS => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.chromaggus = guid;
                }
            }
            BWL_NPC_NEFARIAN => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.nefarian = guid;
                }
            }
            BWL_NPC_LORD_NEFARIAN => {
                // `IsTemporarySummon` == membership in `summons` (blackrock
                // precedent); the Vael-event Nefarian is skipped.
                if !self.summons.contains_key(&guid) {
                    if let Some(s) = self.blackwing_lair_mut() {
                        s.nefarius = guid;
                    }
                    if self
                        .blackwing_lair()
                        .map_or(0, |s| s.encounter[BWL_TYPE_NEFARIAN as usize])
                        == DONE
                    {
                        self.despawn_creature_now(guid, u32::MAX);
                    }
                }
            }
            BWL_NPC_GRETHOK_THE_CONTROLLER => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.gretok = guid;
                }
                // No break, intended : falls into the guardsman gate.
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_RAZORGORE as usize])
                    == DONE
                {
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            BWL_NPC_BLACKWING_GUARDSMAN => {
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_RAZORGORE as usize])
                    == DONE
                {
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            BWL_NPC_ORB_OF_DOMINATION => {
                // Respawn delete (`instance_blackwing_lair.cpp:310`,
                // S19e): a second live trigger is a respawn duplicate.
                let known = self
                    .blackwing_lair()
                    .map_or(ObjectGuid::EMPTY, |s| s.trigger);
                if !known.is_empty() && known != guid {
                    self.despawn_creature_now(guid, u32::MAX);
                } else if let Some(s) = self.blackwing_lair_mut() {
                    s.trigger = guid;
                }
            }
            BWL_NPC_CORRUPTED_GREEN_WHELP
            | BWL_NPC_CORRUPTED_BLUE_WHELP
            | BWL_NPC_CORRUPTED_RED_WHELP
            | BWL_NPC_CORRUPTED_BRONZE_WHELP => {
                // Recorded deviation (S19e,
                // `instance_blackwing_lair.cpp:321-345`): the
                // `SetEntry`/`UpdateEntry` color swap + `AddAura`
                // immunity have no helper; `RemoveAllAuras` is the
                // reachable part.
                self.remove_all_auras(guid);
                let lashlayer = self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_LASHLAYER as usize]);
                if lashlayer == DONE {
                    self.despawn_creature_now(guid, u32::MAX);
                } else if lashlayer == IN_PROGRESS {
                    // Respawn IN_PROGRESS arm (`instance_blackwing_lair.cpp:348-354`,
                    // S19e): hide + flags + `ForcedDespawn(1000)`. The
                    // create arm's `DeleteLater` is not applied so the
                    // FAIL arm below can still recover these whelps.
                    self.set_visibility(guid, UnitVisibility::Off);
                    self.bwl_set_unit_flag(
                        guid,
                        BWL_UNIT_FLAG_NOT_SELECTABLE
                            | BWL_UNIT_FLAG_SPAWNING
                            | BWL_UNIT_FLAG_IMMUNE_TO_NPC,
                    );
                    self.despawn_creature_after(guid, 1000, u32::MAX);
                } else if lashlayer == BWL_FAIL {
                    // Respawn FAIL arm.
                    self.set_visibility(guid, UnitVisibility::On);
                    self.bwl_remove_unit_flag(
                        guid,
                        BWL_UNIT_FLAG_NOT_SELECTABLE
                            | BWL_UNIT_FLAG_SPAWNING
                            | BWL_UNIT_FLAG_IMMUNE_TO_NPC,
                    );
                }
            }
            BWL_NPC_DEATH_TALON_SEETHER
            | BWL_NPC_DEATH_TALON_WYRMKIN
            | BWL_NPC_DEATH_TALON_FLAMESCALE => {
                // The commented-out entry-swap block is dead in
                // the; only the DONE-gated removal is implemented.
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_LASHLAYER as usize])
                    == DONE
                {
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            BWL_NPC_DEATH_TALON_CAPTAIN
            | BWL_NPC_DEATH_TALON_HATCHER
            | BWL_NPC_BLACKWING_TASKMASTER => {
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_LASHLAYER as usize])
                    == DONE
                {
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            BWL_NPC_BLACKWING_TECHNICIAN => {
                // `GetPositionZ < 420.0f`.
                if self.object_position(guid).is_some_and(|p| p.z < 420.0) {
                    if self
                        .blackwing_lair()
                        .map_or(0, |s| s.encounter[BWL_TYPE_VAEL_EVENT as usize])
                        == DONE
                    {
                        self.despawn_creature_now(guid, u32::MAX);
                        // `break` skips the drake gate;
                        // nothing follows the match, so return is equivalent.
                        return;
                    }
                    if self
                        .blackwing_lair()
                        .map_or(0, |s| s.encounter[BWL_TYPE_RAZORGORE as usize])
                        != DONE
                    {
                        self.bwl_set_unit_flag(guid, BWL_UNIT_FLAG_SPAWNING);
                    }
                    // Create refires on respawn, so dedupe the push.
                    let known = self
                        .blackwing_lair()
                        .is_some_and(|s| s.vael_gobs.contains(&guid));
                    if !known {
                        if let Some(s) = self.blackwing_lair_mut() {
                            s.vael_gobs.push(guid);
                        }
                    }
                    // No break, intended : falls into the drake gate
                    // below, duplicated here since Rust has no fallthrough.
                    if self.bwl_drakes_done() {
                        self.despawn_creature_now(guid, u32::MAX);
                    }
                } else if self.bwl_drakes_done() {
                    self.despawn_creature_now(guid, u32::MAX);
                }
            }
            BWL_NPC_BLACKWING_WARLOCK
            | BWL_NPC_BLACKWING_SPELLBINDER
            | BWL_NPC_DEATH_TALON_WYRMGUARD
            | BWL_NPC_DEATH_TALON_OVERSEER
                if self.bwl_drakes_done() =>
            {
                self.despawn_creature_now(guid, u32::MAX);
            }
            _ => {}
        }
    }

    /// `instance_blackwing_lair::OnObjectCreate`.
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn bwl_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            BWL_GO_DOOR_RAZORGORE_ENTER => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.door_razorgore_enter = guid;
                }
            }
            BWL_GO_DOOR_RAZORGORE_EXIT => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.door_razorgore_exit = guid;
                }
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_RAZORGORE as usize])
                    == DONE
                {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BWL_GO_DOOR_NEFARIAN => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.door_nefarian = guid;
                }
            }
            BWL_GO_DOOR_CHROMAGGUS_ENTER => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.door_chromaggus_enter = guid;
                }
            }
            BWL_GO_DOOR_CHROMAGGUS_SIDE => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.door_chromaggus_side = guid;
                }
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_CHROMAGGUS as usize])
                    == DONE
                {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BWL_GO_DOOR_CHROMAGGUS_EXIT => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.door_chromaggus_exit = guid;
                }
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_CHROMAGGUS as usize])
                    == DONE
                {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BWL_GO_DOOR_VAELASTRASZ => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.door_vaelastrasz = guid;
                }
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_VAELASTRASZ as usize])
                    == DONE
                {
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        GO_STATE_ACTIVE,
                    );
                }
            }
            BWL_GO_DOOR_LASHLAYER => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.door_lashlayer = guid;
                }
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_LASHLAYER as usize])
                    == DONE
                {
                    self.despawn_gameobject_now(guid);
                }
            }
            BWL_GO_ORB_OF_DOMINATION => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.orb_of_domination = guid;
                }
                // No break, intended : falls into the egg DONE-gate.
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_RAZORGORE as usize])
                    == DONE
                {
                    self.despawn_gameobject_now(guid);
                }
            }
            BWL_GO_BLACK_DRAGON_EGG => {
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_RAZORGORE as usize])
                    == DONE
                {
                    self.despawn_gameobject_now(guid);
                }
            }
            BWL_GO_SUPPRESSION_ENGINE
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_LASHLAYER as usize])
                    == DONE =>
            {
                self.despawn_gameobject_now(guid);
            }
            _ => {}
        }
    }

    /// `instance_blackwing_lair::OnCreatureEnterCombat`.
    pub(super) fn bwl_on_creature_enter_combat(&mut self, creature: ObjectGuid) {
        let Some(entry) = self.object_entry(creature) else {
            return;
        };
        match entry {
            BWL_NPC_GRETHOK_THE_CONTROLLER | BWL_NPC_BLACKWING_GUARDSMAN => {
                // Writes `m_auiEncounter` directly, not via `SetData`: no save refresh.
                // NOT_STARTED
                if self
                    .blackwing_lair()
                    .map_or(0, |s| s.encounter[BWL_TYPE_RAZORGORE as usize])
                    == 0
                {
                    if let Some(s) = self.blackwing_lair_mut() {
                        s.encounter[BWL_TYPE_RAZORGORE as usize] = IN_PROGRESS;
                    }
                }
                let razorgore = self
                    .blackwing_lair()
                    .map_or(ObjectGuid::EMPTY, |s| s.razorgore);
                if self
                    .creatures
                    .get(&razorgore)
                    .is_some_and(|c| c.unit.is_alive() && !c.unit.is_in_combat())
                {
                    self.set_in_combat_with_zone(razorgore);
                }
            }
            BWL_NPC_RAZORGORE => {
                let gretok = self
                    .blackwing_lair()
                    .map_or(ObjectGuid::EMPTY, |s| s.gretok);
                if self
                    .creatures
                    .get(&gretok)
                    .is_some_and(|c| c.unit.is_alive() && !c.unit.is_in_combat())
                {
                    self.set_in_combat_with_zone(gretok);
                }
            }
            _ => {}
        }
    }

    /// `instance_blackwing_lair::OnCreatureEvade` (cpp
    /// 286-303): `AddAura(ADD_AURA_PERMANENT)` the color
    /// immunity (direct holder application; the immunity
    /// spells carry indefinite duration).
    pub(super) fn bwl_on_creature_evade(&mut self, creature: ObjectGuid) {
        let spell = match self.object_entry(creature) {
            Some(BWL_NPC_CORRUPTED_GREEN_WHELP) => BWL_SPELL_NATURE_IMMUNITY,
            Some(BWL_NPC_CORRUPTED_BLUE_WHELP) => BWL_SPELL_FROST_IMMUNITY,
            Some(BWL_NPC_CORRUPTED_RED_WHELP) => BWL_SPELL_FIRE_IMMUNITY,
            Some(BWL_NPC_CORRUPTED_BRONZE_WHELP) => BWL_SPELL_ARCANE_IMMUNITY,
            _ => return,
        };
        self.apply_aura_by_id(creature, spell, creature);
    }

    /// `instance_blackwing_lair::OnCreatureDeath`.
    pub(super) fn bwl_on_creature_death(&mut self, victim: ObjectGuid) {
        if self.object_entry(victim) != Some(BWL_NPC_RAZORGORE) {
            return;
        }
        if self
            .blackwing_lair()
            .map_or(0, |s| s.encounter[BWL_TYPE_RAZORGORE as usize])
            != BWL_FAIL
        {
            return;
        }
        let razorgore = self
            .blackwing_lair()
            .map_or(ObjectGuid::EMPTY, |s| s.razorgore);
        if !razorgore.is_empty() {
            self.do_script_text(BWL_SAY_DEATH, razorgore, None, -1);
        }
    }

    /// `instance_blackwing_lair::SetData` . Returns true when the
    /// instance script owns the field (exemplar convention; C++ returns void).
    /// `DoUseDoorOrButton` toggles: opening rides `use_door`,
    /// closing an ACTIVE door writes `GO_STATE_READY` (`use_door` only opens).
    #[allow(clippy::too_many_lines)] // one SetData port
    pub(crate) fn bwl_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            BWL_DATA_SCEPTER_RUN_TIME => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.scepter_run_time = data;
                }
            }
            BWL_TYPE_RAZORGORE => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_RAZORGORE as usize] = data;
                }
                if data == IN_PROGRESS {
                    let door = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_razorgore_enter);
                    // Toggles when the door is ACTIVE :
                    // that closes it, so write READY.
                    if door != ObjectGuid::EMPTY && self.go_state(door) == GO_STATE_ACTIVE {
                        let _ = self.object_set_field(
                            door,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                    }
                } else if data == BWL_FAIL {
                    if let Some(s) = self.blackwing_lair_mut() {
                        s.how_egg = 0;
                    }
                    self.bwl_respawn_eggs();
                    self.bwl_set_data(BWL_DATA_EGG, BWL_FAIL);
                    let door = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_razorgore_enter);
                    if door != ObjectGuid::EMPTY && self.go_state(door) != GO_STATE_ACTIVE {
                        self.use_door(door);
                    }
                } else if data == DONE {
                    let exit = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_razorgore_exit);
                    if exit != ObjectGuid::EMPTY && self.go_state(exit) != GO_STATE_ACTIVE {
                        self.use_door(exit);
                    }
                    let enter = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_razorgore_enter);
                    if enter != ObjectGuid::EMPTY && self.go_state(enter) != GO_STATE_ACTIVE {
                        self.use_door(enter);
                    }
                    // `RemoveFlag(UNIT_FIELD_FLAGS, UNIT_FLAG_SPAWNING)` on
                    // every vael technician.
                    let gobs = self
                        .blackwing_lair()
                        .map_or(Vec::new(), |s| s.vael_gobs.clone());
                    for gob in gobs {
                        self.bwl_remove_unit_flag(gob, BWL_UNIT_FLAG_SPAWNING);
                    }
                }
            }
            BWL_TYPE_VAELASTRASZ => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_VAELASTRASZ as usize] = data;
                }
                if data == IN_PROGRESS {
                    let door = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_razorgore_exit);
                    // Toggles when ACTIVE : close it.
                    if door != ObjectGuid::EMPTY && self.go_state(door) == GO_STATE_ACTIVE {
                        let _ = self.object_set_field(
                            door,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                    }
                } else if data == DONE {
                    let exit = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_razorgore_exit);
                    if exit != ObjectGuid::EMPTY && self.go_state(exit) != GO_STATE_ACTIVE {
                        self.use_door(exit);
                    }
                    let door = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_vaelastrasz);
                    if door != ObjectGuid::EMPTY && self.go_state(door) != GO_STATE_ACTIVE {
                        self.use_door(door);
                    }
                } else if data == BWL_FAIL {
                    let exit = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_razorgore_exit);
                    if exit != ObjectGuid::EMPTY && self.go_state(exit) != GO_STATE_ACTIVE {
                        self.use_door(exit);
                    }
                }
            }
            BWL_TYPE_LASHLAYER => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_LASHLAYER as usize] = data;
                }
                if data == DONE {
                    let door = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_lashlayer);
                    if door != ObjectGuid::EMPTY && self.go_state(door) != GO_STATE_ACTIVE {
                        self.use_door(door);
                    }
                }
            }
            BWL_TYPE_FIREMAW => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_FIREMAW as usize] = data;
                }
            }
            BWL_TYPE_EBONROC => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_EBONROC as usize] = data;
                }
            }
            BWL_TYPE_FLAMEGOR => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_FLAMEGOR as usize] = data;
                }
            }
            BWL_TYPE_CHROMAGGUS => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_CHROMAGGUS as usize] = data;
                }
                if data == DONE {
                    let door = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_chromaggus_exit);
                    if door != ObjectGuid::EMPTY && self.go_state(door) != GO_STATE_ACTIVE {
                        self.use_door(door);
                    }
                }
            }
            BWL_TYPE_NEFARIAN => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_NEFARIAN as usize] = data;
                }
                if data == DONE || data == BWL_FAIL {
                    let door = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_nefarian);
                    if door != ObjectGuid::EMPTY && self.go_state(door) != GO_STATE_ACTIVE {
                        self.use_door(door);
                    }
                }
                if data == IN_PROGRESS {
                    let door = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.door_nefarian);
                    // Toggles when ACTIVE : close it.
                    if door != ObjectGuid::EMPTY && self.go_state(door) == GO_STATE_ACTIVE {
                        let _ = self.object_set_field(
                            door,
                            u32::from(offsets::GAMEOBJECT_STATE),
                            GO_STATE_READY,
                        );
                    }
                }
            }
            BWL_TYPE_VAEL_EVENT => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_VAEL_EVENT as usize] = data;
                }
                if data == DONE {
                    // `MonsterMoveWithSpeed(-7608, -888, 432, 10.0, run,
                    // MOVE_PATHFINDING)` ; `-10.0` keeps facing. The
                    // `bYelled` flag is write-only: dropped.
                    let gobs = self
                        .blackwing_lair()
                        .map_or(Vec::new(), |s| s.vael_gobs.clone());
                    for gob in gobs {
                        if self.creatures.contains_key(&gob) {
                            let dest = Position::new(-7_608.0, -888.0, 432.0, 0.0);
                            self.creature_move_point(
                                gob,
                                0,
                                dest,
                                BWL_MOVE_PATHFINDING,
                                10.0,
                                -10.0,
                            );
                        }
                    }
                }
            }
            BWL_DATA_EGG => {
                if data == IN_PROGRESS {
                    // `++m_auiData[DATA_HOW_EGG] >= EGGS_COUNT`.
                    if let Some(s) = self.blackwing_lair_mut() {
                        s.how_egg = s.how_egg.wrapping_add(1);
                        if s.how_egg >= BWL_EGGS_COUNT {
                            // `m_auiData[DATA_EGG] = DONE`: no storable slot
                            // (see the `how_egg` field note).
                        }
                    }
                } else if data == BWL_FAIL {
                    let trigger = self
                        .blackwing_lair()
                        .map_or(ObjectGuid::EMPTY, |s| s.trigger);
                    if trigger != ObjectGuid::EMPTY {
                        self.despawn_creature_now(trigger, 0);
                    }
                    // `m_auiData[DATA_EGG] = FAIL` : no slot either.
                    if let Some(s) = self.blackwing_lair_mut() {
                        s.trigger = ObjectGuid::EMPTY;
                    }
                }
            }
            BWL_TYPE_SCEPTER_RUN => {
                if let Some(s) = self.blackwing_lair_mut() {
                    s.encounter[BWL_TYPE_SCEPTER_RUN as usize] = data;
                }
            }
            BWL_DATA_SCEPTER_CHAMPION => {
                // Stores the `uint32` argument into the `uint64` slot
                // (the boss passes a player guid, narrowed to its low bits;
                // player raws are counter-only, so it round-trips).
                if let Some(s) = self.blackwing_lair_mut() {
                    s.scepter_champion = ObjectGuid::from_raw(u64::from(data));
                }
            }
            BWL_GOSSIP_OPTION_NEFARIUS => {
                // F6 (JEF-290 S19e appendix):
                // `NefariusGossipOptionClicked`
                // (`boss_victor_nefarius.cpp:587-591`) sets the boss-AI
                // `NefaEventStart` flag; the boss guid rides the stored
                // `nefarius` slot (`DATA_NEFARIUS_GUID` counterpart,
                // `instance_blackwing_lair.cpp:778`).
                // Exact missing driver (no open end): nothing writes this
                // field yet — neither a Nefarius gossip-select route nor
                // the scepter-run completion driver (the oracle likewise
                // has no in-tree `SetData(GOSSIP_OPTION_NEFARIUS)` caller).
                if let Some(nefarius) = self.blackwing_lair().map(|s| s.nefarius)
                    && !nefarius.is_empty()
                    && let Some(s) = self.victor_nefarius_state_mut(nefarius)
                {
                    s.nefa_event_start = true;
                }
            }
            _ => return false,
        }
        // Condition copied exactly : the
        // `DATA_SCEPTER_CHAMPION == uiData` arm compares the value, not the
        // field.
        if data == DONE || field == BWL_TYPE_SCEPTER_RUN || BWL_DATA_SCEPTER_CHAMPION == data {
            if let Some(s) = self.blackwing_lair_mut() {
                let e = s.encounter;
                s.save_string = format!(
                    "{} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                    e[0],
                    e[1],
                    e[2],
                    e[3],
                    e[4],
                    e[5],
                    e[6],
                    e[7],
                    e[8],
                    s.chrom_breath,
                    s.nef_color,
                    e[9],
                    s.scepter_run_time,
                    s.scepter_champion.raw()
                );
            }
        }
        true
    }

    /// `instance_blackwing_lair::GetData`.
    pub(crate) fn bwl_get_data(&self, field: u32) -> Option<u32> {
        let s = self.blackwing_lair()?;
        // Returns 0 past the encounter array; Rust returns None.
        if field < BWL_MAX_ENCOUNTER as u32 {
            Some(s.encounter[field as usize])
        } else {
            None
        }
    }

    /// `instance_blackwing_lair::GetData64`. The returns 0
    /// when unset; Rust returns `None` (ii, S19e). Scalar slots
    /// (`DATA_EGG`, `DATA_HOW_EGG`, breath/color, run time) cannot ride
    /// `Option<ObjectGuid>` by type; they live in the `u32` fields above.
    pub(super) fn bwl_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        let s = self.blackwing_lair()?;
        match field {
            BWL_DATA_RAZORGORE_GUID => (!s.razorgore.is_empty()).then_some(s.razorgore),
            BWL_DATA_VAELASTRASZ_GUID => (!s.vaelastrasz.is_empty()).then_some(s.vaelastrasz),
            BWL_DATA_LASHLAYER_GUID => (!s.lashlayer.is_empty()).then_some(s.lashlayer),
            BWL_DATA_FIREMAW_GUID => (!s.firemaw.is_empty()).then_some(s.firemaw),
            BWL_DATA_EBONROC_GUID => (!s.ebonroc.is_empty()).then_some(s.ebonroc),
            BWL_DATA_FLAMEGOR_GUID => (!s.flamegor.is_empty()).then_some(s.flamegor),
            BWL_DATA_CHROMAGGUS_GUID => (!s.chromaggus.is_empty()).then_some(s.chromaggus),
            BWL_DATA_NEFARIAN_GUID => (!s.nefarian.is_empty()).then_some(s.nefarian),
            BWL_DATA_NEFARIUS_GUID => (!s.nefarius.is_empty()).then_some(s.nefarius),
            BWL_DATA_GRETOK_GUID => (!s.gretok.is_empty()).then_some(s.gretok),
            BWL_DATA_TRIGGER_GUID => (!s.trigger.is_empty()).then_some(s.trigger),
            BWL_DATA_ORB_DOMINATION_GUID => {
                (!s.orb_of_domination.is_empty()).then_some(s.orb_of_domination)
            }
            BWL_DATA_DOOR_RAZORGORE_ENTER => {
                (!s.door_razorgore_enter.is_empty()).then_some(s.door_razorgore_enter)
            }
            BWL_DATA_DOOR_RAZORGORE_EXIT => {
                (!s.door_razorgore_exit.is_empty()).then_some(s.door_razorgore_exit)
            }
            BWL_DATA_DOOR_VAELASTRASZ => {
                (!s.door_vaelastrasz.is_empty()).then_some(s.door_vaelastrasz)
            }
            BWL_DATA_DOOR_LASHLAYER => (!s.door_lashlayer.is_empty()).then_some(s.door_lashlayer),
            BWL_DATA_DOOR_CHROMAGGUS_ENTER => {
                (!s.door_chromaggus_enter.is_empty()).then_some(s.door_chromaggus_enter)
            }
            BWL_DATA_DOOR_CHROMAGGUS_EXIT => {
                (!s.door_chromaggus_exit.is_empty()).then_some(s.door_chromaggus_exit)
            }
            BWL_DATA_DOOR_CHROMAGGUS_SIDE => {
                (!s.door_chromaggus_side.is_empty()).then_some(s.door_chromaggus_side)
            }
            BWL_DATA_DOOR_NEFARIAN => (!s.door_nefarian.is_empty()).then_some(s.door_nefarian),
            BWL_DATA_SCEPTER_CHAMPION => {
                (!s.scepter_champion.is_empty()).then_some(s.scepter_champion)
            }
            _ => None,
        }
    }

    /// `instance_blackwing_lair::IsEncounterInProgress`: scepter-run status is excluded by design.
    pub(super) fn bwl_is_encounter_in_progress(&self) -> bool {
        self.blackwing_lair()
            .is_some_and(|s| s.encounter[..(BWL_TYPE_VAEL_EVENT as usize)].contains(&IN_PROGRESS))
    }

    /// `instance_blackwing_lair::CheckConditionCriteriaMeet`
    /// (`instance_blackwing_lair.cpp:800-826`, S19e). Recorded deviation:
    /// the WIN arm compares `scepterChampion` to the asking player, but
    /// this dispatcher carries no player, so WIN reads false.
    pub(super) fn bwl_check_condition(&self, _map_id: u32, condition_id: u32) -> bool {
        let Some(s) = self.blackwing_lair() else {
            return false;
        };
        // No scepter run attempted.
        if s.scepter_champion.is_empty() {
            return false;
        }
        match condition_id {
            BWL_CONDITION_SCEPTER_FAIL => s.encounter[BWL_TYPE_SCEPTER_RUN as usize] == BWL_FAIL,
            _ => false,
        }
    }

    /// `instance_blackwing_lair::Save` : returns the cached string.
    pub(super) fn bwl_save(&self) -> Option<String> {
        self.blackwing_lair().map(|s| s.save_string.clone())
    }

    /// `instance_blackwing_lair::Load`. The null-`chrIn`
    /// check has no Rust equivalent (`&str` is never null). `IN_PROGRESS`
    /// resets everywhere except `TYPE_SCEPTER_RUN`.
    pub(super) fn bwl_load(&mut self, data: &str) {
        let mut vals = [0u64; 14];
        for (slot, tok) in vals.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        if let Some(s) = self.blackwing_lair_mut() {
            for (i, v) in vals[..9].iter().enumerate() {
                s.encounter[i] = *v as u32;
            }
            s.chrom_breath = vals[9] as u32;
            s.nef_color = vals[10] as u32;
            s.colors_rolled = true;
            s.encounter[BWL_TYPE_SCEPTER_RUN as usize] = vals[11] as u32;
            s.scepter_run_time = vals[12] as u32;
            s.scepter_champion = ObjectGuid::from_raw(vals[13]);
            for i in 0..BWL_MAX_ENCOUNTER {
                if i != BWL_TYPE_SCEPTER_RUN as usize && s.encounter[i] == IN_PROGRESS {
                    s.encounter[i] = 0; // NOT_STARTED
                }
            }
            // Refresh the cached save string (S16), after the
            // scrub so no loaded IN_PROGRESS leaks into it.
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                e[0],
                e[1],
                e[2],
                e[3],
                e[4],
                e[5],
                e[6],
                e[7],
                e[8],
                s.chrom_breath,
                s.nef_color,
                e[9],
                s.scepter_run_time,
                s.scepter_champion.raw()
            );
        }
    }

    // ------------------------------------------------ instance: naxxramas

    /// Heigan entrance-door guid (S19d, `boss_heigan.cpp:200,209,451`):
    /// the `UpdateAutomaticBossEntranceDoor(GO_PLAG_HEIG_ENTRY_DOOR, ...)`
    /// target. Implemented (S19d).
    pub(crate) fn naxx_heig_entry_door(&self) -> ObjectGuid {
        self.naxxramas()
            .map_or(ObjectGuid::EMPTY, |s| s.heig_entry_door)
    }

    pub(crate) fn naxx_encounter(&self, index: u32) -> u32 {
        self.naxxramas()
            .map_or(0, |s| s.encounter.get(index as usize).copied().unwrap_or(0))
    }

    /// Area-trigger once-flags (`m_faerlinaHaveGreeted` /
    /// `m_thaddiusHaveGreeted` / `m_haveDoneDKWingIntro`,
    /// `instance_naxxramas.cpp:1383-1411`, S19e): returns `true`
    /// exactly once per slot (marks it), `false` once claimed.
    pub(crate) fn naxx_claim_greet(&mut self, slot: u32) -> bool {
        let Some(s) = self.naxxramas_mut() else {
            return false;
        };
        let flag = match slot {
            NAX_GREET_FAERLINA => &mut s.faerlina_greeted,
            NAX_GREET_THADDIUS => &mut s.thaddius_greeted,
            NAX_GREET_DK_WING_INTRO => &mut s.dk_wing_intro_done,
            _ => return false,
        };
        if *flag {
            return false;
        }
        *flag = true;
        true
    }

    /// `EventMap::ScheduleEvent` subset: at most one pending arm per
    /// event id (the re-arms each id before it can fire twice).
    pub(crate) fn naxx_schedule_event(&mut self, id: u32, ms: u32) {
        if let Some(s) = self.naxxramas_mut() {
            s.events.retain(|(eid, _)| *eid != id);
            s.events.push((id, ms));
        }
    }

    /// `UpdateAutomaticBossEntranceDoor(go, uiData, requiredPreBossData)`: closes when `IN_PROGRESS`/`SPECIAL`, otherwise
    /// opens. `None` = the `-1` sentinel (no precondition).
    fn naxx_update_automatic_boss_entrance_door(
        &mut self,
        go: ObjectGuid,
        data: u32,
        required: Option<u32>,
    ) {
        if required.is_some_and(|r| r != DONE) {
            return;
        }
        if go.is_empty() {
            return;
        }
        if data == IN_PROGRESS || data == NAX_SPECIAL {
            // `SetFlag(GAMEOBJECT_FLAGS, GO_FLAG_NO_INTERACT)` +
            // `SetGoState(GO_STATE_READY)`.
            let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
            let _ = self.object_set_field(
                go,
                u32::from(offsets::GAMEOBJECT_FLAGS),
                flags | NAX_GO_FLAG_NO_INTERACT,
            );
            let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_READY);
        } else {
            // `SetGoState(GO_STATE_ACTIVE)`.
            let _ =
                self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        }
    }

    /// `UpdateManualDoor`: `DONE` unlocks.
    fn naxx_update_manual_door(&mut self, go: ObjectGuid, data: u32) {
        if go.is_empty() {
            return;
        }
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            if data == DONE {
                flags & !NAX_GO_FLAG_LOCKED
            } else {
                flags | NAX_GO_FLAG_LOCKED
            },
        );
    }

    /// `UpdateBossGate`: `GO_STATE_ACTIVE` iff `DONE`.
    fn naxx_update_boss_gate(&mut self, go: ObjectGuid, data: u32) {
        if go.is_empty() {
            return;
        }
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_STATE),
            if data == DONE {
                GO_STATE_ACTIVE
            } else {
                GO_STATE_READY
            },
        );
    }

    /// `SetTeleporterVisualState`.
    fn naxx_set_teleporter_visual_state(&mut self, go: ObjectGuid, data: u32) {
        self.naxx_update_boss_gate(go, data);
    }

    /// `SetTeleporterState`.
    fn naxx_set_teleporter_state(&mut self, go: ObjectGuid, data: u32) {
        if go.is_empty() {
            return;
        }
        self.naxx_set_teleporter_visual_state(go, data);
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            if data == DONE {
                flags & !NAX_GO_FLAG_NO_INTERACT
            } else {
                flags | NAX_GO_FLAG_NO_INTERACT
            },
        );
    }

    /// `GetNumEndbossDead`.
    fn naxx_get_num_endboss_dead(&self) -> u32 {
        [
            NAX_TYPE_MAEXXNA,
            NAX_TYPE_THADDIUS,
            NAX_TYPE_FOUR_HORSEMEN,
            NAX_TYPE_LOATHEB,
        ]
        .iter()
        .filter(|&&f| self.naxx_encounter(f) == DONE)
        .count() as u32
    }

    /// `WingsAreCleared`.
    pub(crate) fn naxx_wings_are_cleared(&self) -> bool {
        (0..NAX_TYPE_SAPPHIRON).all(|i| self.naxx_encounter(i) == DONE)
    }

    /// `UpdateTeleporters`.
    fn naxx_update_teleporters(&mut self, encounter_type: u32, data: u32) {
        let (eye_boss, eye_ramp, portal) = match self.naxxramas() {
            Some(s) => match encounter_type {
                NAX_TYPE_MAEXXNA => (s.arac_eye_boss, s.arac_eye_ramp, s.arac_portal),
                NAX_TYPE_THADDIUS => (s.cons_eye_boss, s.cons_eye_ramp, s.cons_portal),
                NAX_TYPE_LOATHEB => (s.plag_eye_boss, s.plag_eye_ramp, s.plag_portal),
                NAX_TYPE_FOUR_HORSEMEN => (s.mili_eye_boss, s.mili_eye_ramp, s.mili_portal),
                _ => return,
            },
            None => return,
        };
        self.naxx_set_teleporter_visual_state(eye_boss, data);
        self.naxx_set_teleporter_visual_state(eye_ramp, data);
        self.naxx_set_teleporter_state(portal, data);
        let hub = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.hub_portal);
        if hub.is_empty() {
            return;
        }
        // `WingsAreCleared` gate.
        let _ = self.object_set_field(
            hub,
            u32::from(offsets::GAMEOBJECT_STATE),
            if self.naxx_wings_are_cleared() {
                GO_STATE_ACTIVE
            } else {
                GO_STATE_READY
            },
        );
    }

    /// `instance_naxxramas::OnCreatureCreate` , with the
    /// tail `OnCreatureRespawn` call folded in (no distinct dispatcher):
    /// a respawned boss whose encounter is `DONE` is removed again, plus
    /// the Gothik-trash sweep . `AddObjectToRemoveList`
    /// is the immediate `despawn_creature_now` (precedent).
    #[allow(clippy::too_many_lines)] // one override body
    pub(super) fn naxx_on_creature_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            NAX_NPC_THADDIUS => {
                if let Some(s) = self.naxxramas_mut() {
                    s.thaddius = guid;
                }
            }
            NAX_NPC_MOGRAINE => {
                if let Some(s) = self.naxxramas_mut() {
                    s.mograine = guid;
                }
            }
            NAX_NPC_ZELIEK => {
                if let Some(s) = self.naxxramas_mut() {
                    s.zeliek = guid;
                }
            }
            NAX_NPC_THANE => {
                if let Some(s) = self.naxxramas_mut() {
                    s.thane = guid;
                }
            }
            NAX_NPC_BLAUMEUX => {
                if let Some(s) = self.naxxramas_mut() {
                    s.blaumeux = guid;
                }
            }
            NAX_NPC_KELTHUZAD => {
                if let Some(s) = self.naxxramas_mut() {
                    s.kelthuzad = guid;
                }
            }
            // Other-stored bosses (Anub'Rekhan, Faerlina, Maexxna,
            // Patchwerk, Grobbulus, Gluth, Noth, Heigan, Loatheb,
            // Razuvious, Gothik, Sapphiron, Mr. Bigglesworth) are dropped
            // (ii, S19e): written to `m_mNpcEntryGuidStore` but never read
            // by the implemented methods.
            // `NPC_SUB_BOSS_TRIGGER` (`instance_naxxramas.cpp:390-393`):
            // collected while Gothik is not `IN_PROGRESS`; feeds
            // `SetGothTriggers` at aggro (S12 trigger store).
            NAX_NPC_SUB_BOSS_TRIGGER => {
                if self.naxx_encounter(NAX_TYPE_GOTHIK) != IN_PROGRESS
                    && let Some(s) = self.naxxramas_mut()
                    && !s.goth_trigger_list.contains(&guid)
                {
                    s.goth_trigger_list.push(guid);
                }
            }
            NAX_NPC_SEWAGE_SLIME => {
                // `SetWanderDistance(30.0f)`.
                if let Some(c) = self.creatures.get_mut(&guid) {
                    c.wander_distance = 30.0;
                }
            }
            NAX_NPC_BILE_SLUDGE => {
                // Overflow hack : past 20 nearby sludges
                // the newcomer despawns (count includes itself).
                if let Some(center) = self.object_position(guid) {
                    let count = self
                        .creatures
                        .values()
                        .filter(|c| {
                            c.info.entry == NAX_NPC_BILE_SLUDGE
                                && crate::visibility::dist3d(c.unit.world.position(), center)
                                    <= 50.0
                        })
                        .count();
                    if count > 20 {
                        self.despawn_creature_now(guid, u32::MAX);
                    }
                }
            }
            _ => {}
        }
        // 4HM dead-boss auto-respawn
        // (`instance_naxxramas.cpp:409-415`, S19e).
        if matches!(
            entry,
            NAX_NPC_MOGRAINE | NAX_NPC_ZELIEK | NAX_NPC_THANE | NAX_NPC_BLAUMEUX
        ) && self.naxx_encounter(NAX_TYPE_FOUR_HORSEMEN) != DONE
            && !self.unit_is_alive(guid)
        {
            self.respawn_creature(guid);
        }
        let respawn_field = match entry {
            NAX_NPC_ANUB_REKHAN => Some(NAX_TYPE_ANUB_REKHAN),
            NAX_NPC_FAERLINA => Some(NAX_TYPE_FAERLINA),
            NAX_NPC_MAEXXNA => Some(NAX_TYPE_MAEXXNA),
            NAX_NPC_PATCHWERK => Some(NAX_TYPE_PATCHWERK),
            NAX_NPC_GROBBULUS => Some(NAX_TYPE_GROBBULUS),
            NAX_NPC_GLUTH => Some(NAX_TYPE_GLUTH),
            NAX_NPC_THADDIUS => Some(NAX_TYPE_THADDIUS),
            NAX_NPC_NOTH => Some(NAX_TYPE_NOTH),
            NAX_NPC_HEIGAN => Some(NAX_TYPE_HEIGAN),
            NAX_NPC_LOATHEB => Some(NAX_TYPE_LOATHEB),
            NAX_NPC_RAZUVIOUS => Some(NAX_TYPE_RAZUVIOUS),
            NAX_NPC_GOTHIK => Some(NAX_TYPE_GOTHIK),
            NAX_NPC_ZELIEK | NAX_NPC_THANE | NAX_NPC_BLAUMEUX | NAX_NPC_MOGRAINE => {
                Some(NAX_TYPE_FOUR_HORSEMEN)
            }
            NAX_NPC_SAPPHIRON => Some(NAX_TYPE_SAPPHIRON),
            NAX_NPC_KELTHUZAD => Some(NAX_TYPE_KELTHUZAD),
            _ => None,
        };
        let mut forced_despawn = respawn_field.is_some_and(|f| self.naxx_encounter(f) == DONE);
        if !forced_despawn && self.naxx_encounter(NAX_TYPE_GOTHIK) == DONE {
            forced_despawn = matches!(
                entry,
                NAX_NPC_UNHOLY_AXE
                    | NAX_NPC_UNHOLY_STAFF
                    | NAX_NPC_UNHOLY_SWORDS
                    | NAX_NPC_NECRO_KNIGHT
                    | NAX_NPC_DEATH_KNIGHT_CAPTAIN
                    | NAX_NPC_DEATH_KNIGHT_CAVALIER
            ) || guid.counter() == 88_470;
        }
        if forced_despawn {
            self.despawn_creature_now(guid, u32::MAX);
        }
    }

    /// `instance_naxxramas::OnObjectCreate`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn naxx_on_object_create(&mut self, guid: ObjectGuid) {
        let Some(entry) = self.object_entry(guid) else {
            return;
        };
        match entry {
            NAX_GO_ARAC_ANUB_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.anub_door = guid;
                }
            }
            NAX_GO_ARAC_ANUB_GATE => {
                if let Some(s) = self.naxxramas_mut() {
                    s.anub_gate = guid;
                }
            }
            NAX_GO_ARAC_FAER_WEB => {
                if let Some(s) = self.naxxramas_mut() {
                    s.faer_web = guid;
                }
            }
            NAX_GO_ARAC_FAER_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.faer_door = guid;
                }
            }
            NAX_GO_ARAC_MAEX_INNER_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.maex_inner_door = guid;
                }
            }
            NAX_GO_ARAC_MAEX_OUTER_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.maex_outer_door = guid;
                }
            }
            NAX_GO_PLAG_NOTH_ENTRY_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.noth_entry_door = guid;
                }
            }
            NAX_GO_PLAG_NOTH_EXIT_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.noth_exit_door = guid;
                }
            }
            NAX_GO_PLAG_HEIG_ENTRY_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.heig_entry_door = guid;
                }
            }
            NAX_GO_PLAG_HEIG_OLD_EXIT_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.heig_old_exit_door = guid;
                }
            }
            NAX_GO_PLAG_LOAT_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.loat_door = guid;
                }
            }
            NAX_GO_MILI_GOTH_ENTRY_GATE => {
                if let Some(s) = self.naxxramas_mut() {
                    s.goth_entry_gate = guid;
                }
            }
            NAX_GO_MILI_GOTH_EXIT_GATE => {
                if let Some(s) = self.naxxramas_mut() {
                    s.goth_exit_gate = guid;
                }
            }
            NAX_GO_MILI_GOTH_COMBAT_GATE => {
                // Store + `GO_STATE_ACTIVE` on create
                // (`instance_naxxramas.cpp:578-580`); the encounter
                // arms (`SetData` IN_PROGRESS/SPECIAL/FAIL/DONE)
                // re-drive the state from there.
                if let Some(s) = self.naxxramas_mut() {
                    s.goth_combat_gate = guid;
                }
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    GO_STATE_ACTIVE,
                );
            }
            NAX_GO_MILI_HORSEMEN_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.horsemen_door = guid;
                }
            }
            NAX_GO_CONS_PATH_EXIT_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.cons_path_exit_door = guid;
                }
            }
            NAX_GO_CONS_GLUT_EXIT_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.cons_glut_exit_door = guid;
                }
            }
            NAX_GO_CONS_THAD_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.cons_thad_door = guid;
                }
            }
            NAX_GO_KELTHUZAD_WATERFALL_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.kel_waterfall_door = guid;
                }
            }
            NAX_GO_KELTHUZAD_DOOR => {
                if let Some(s) = self.naxxramas_mut() {
                    s.kel_door = guid;
                }
            }
            NAX_GO_ARAC_EYE_RAMP => {
                if let Some(s) = self.naxxramas_mut() {
                    s.arac_eye_ramp = guid;
                }
            }
            NAX_GO_ARAC_EYE_BOSS => {
                if let Some(s) = self.naxxramas_mut() {
                    s.arac_eye_boss = guid;
                }
            }
            NAX_GO_ARAC_PORTAL => {
                if let Some(s) = self.naxxramas_mut() {
                    s.arac_portal = guid;
                }
            }
            NAX_GO_PLAG_EYE_RAMP => {
                if let Some(s) = self.naxxramas_mut() {
                    s.plag_eye_ramp = guid;
                }
            }
            NAX_GO_PLAG_EYE_BOSS => {
                if let Some(s) = self.naxxramas_mut() {
                    s.plag_eye_boss = guid;
                }
            }
            NAX_GO_PLAG_PORTAL => {
                if let Some(s) = self.naxxramas_mut() {
                    s.plag_portal = guid;
                }
            }
            NAX_GO_MILI_EYE_RAMP => {
                if let Some(s) = self.naxxramas_mut() {
                    s.mili_eye_ramp = guid;
                }
            }
            NAX_GO_MILI_EYE_BOSS => {
                if let Some(s) = self.naxxramas_mut() {
                    s.mili_eye_boss = guid;
                }
            }
            NAX_GO_MILI_PORTAL => {
                if let Some(s) = self.naxxramas_mut() {
                    s.mili_portal = guid;
                }
            }
            NAX_GO_CONS_EYE_RAMP => {
                if let Some(s) = self.naxxramas_mut() {
                    s.cons_eye_ramp = guid;
                }
            }
            NAX_GO_CONS_EYE_BOSS => {
                if let Some(s) = self.naxxramas_mut() {
                    s.cons_eye_boss = guid;
                }
            }
            NAX_GO_CONS_PORTAL => {
                if let Some(s) = self.naxxramas_mut() {
                    s.cons_portal = guid;
                }
            }
            NAX_GO_HUB_PORTAL => {
                if let Some(s) = self.naxxramas_mut() {
                    s.hub_portal = guid;
                }
            }
            NAX_GO_CHEST_HORSEMEN => {
                // Stored for the Four-Horsemen DONE `DoRespawnGameObject`
                // (`instance_naxxramas.cpp:472-473,876`, S19e).
                if let Some(s) = self.naxxramas_mut() {
                    s.horsemen_chest = guid;
                }
            }
            // `GO_PLAG_SLIME01/02_DOOR` are stored by the oracle but never
            // read (ii, S19e); the guid is dropped.
            NAX_GO_HEIGAN_TRAP_MIN..=NAX_GO_HEIGAN_TRAP_MAX | NAX_GO_HEIGAN_TRAP_EXTRA => {
                // Heigan trap entries (`GAMEOBJECT_TYPE_TRAP`,
                // `instance_naxxramas.cpp:477-480`, S19e) feed the trap
                // list read by `boss_heigan`.
                let is_trap = self
                    .gameobjects
                    .get(&guid)
                    .is_some_and(|g| g.info.go_type == crate::gameobjects::GO_TYPE_TRAP);
                if is_trap
                    && let Some(s) = self.naxxramas_mut()
                    && !s.heigan_traps.contains(&guid)
                {
                    s.heigan_traps.push(guid);
                }
            }
            _ => {}
        }
        match entry {
            NAX_GO_ARAC_ANUB_DOOR => {
                // `RemoveFlag(GAMEOBJECT_FLAGS,
                // GO_FLAG_NO_INTERACT | GO_FLAG_IN_USE)`.
                let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    flags & !(NAX_GO_FLAG_NO_INTERACT | NAX_GO_FLAG_IN_USE),
                );
            }
            NAX_GO_ARAC_ANUB_GATE => {
                let data = self.naxx_encounter(NAX_TYPE_ANUB_REKHAN);
                self.naxx_update_manual_door(guid, data);
                if data == DONE {
                    let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                    let _ = self.object_set_field(
                        guid,
                        u32::from(offsets::GAMEOBJECT_FLAGS),
                        flags & !NAX_GO_FLAG_NO_INTERACT,
                    );
                }
            }
            NAX_GO_ARAC_FAER_WEB | NAX_GO_ARAC_MAEX_INNER_DOOR => {
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    GO_STATE_ACTIVE,
                );
            }
            NAX_GO_ARAC_FAER_DOOR => {
                let data = self.naxx_encounter(NAX_TYPE_FAERLINA);
                self.naxx_update_manual_door(guid, data);
                let flags = self.object_get_field(guid, offsets::GAMEOBJECT_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_FLAGS),
                    if data == DONE {
                        flags & !NAX_GO_FLAG_NO_INTERACT
                    } else {
                        flags | NAX_GO_FLAG_NO_INTERACT
                    },
                );
            }
            NAX_GO_ARAC_MAEX_OUTER_DOOR => {
                self.naxx_update_boss_gate(guid, self.naxx_encounter(NAX_TYPE_FAERLINA));
            }
            NAX_GO_PLAG_NOTH_ENTRY_DOOR => {
                self.naxx_update_automatic_boss_entrance_door(
                    guid,
                    self.naxx_encounter(NAX_TYPE_NOTH),
                    None,
                );
            }
            NAX_GO_PLAG_NOTH_EXIT_DOOR | NAX_GO_PLAG_HEIG_EXIT_DOOR => {
                self.naxx_update_boss_gate(guid, self.naxx_encounter(NAX_TYPE_NOTH));
            }
            NAX_GO_PLAG_HEIG_ENTRY_DOOR => {
                self.naxx_update_automatic_boss_entrance_door(
                    guid,
                    self.naxx_encounter(NAX_TYPE_HEIGAN),
                    None,
                );
            }
            NAX_GO_PLAG_HEIG_OLD_EXIT_DOOR | NAX_GO_PLAG_LOAT_DOOR => {
                self.naxx_update_boss_gate(guid, self.naxx_encounter(NAX_TYPE_HEIGAN));
            }
            NAX_GO_MILI_GOTH_ENTRY_GATE => {
                // Set from the Razuvious encounter.
                self.naxx_update_automatic_boss_entrance_door(
                    guid,
                    self.naxx_encounter(NAX_TYPE_RAZUVIOUS),
                    None,
                );
            }
            NAX_GO_MILI_GOTH_EXIT_GATE => {
                self.naxx_update_boss_gate(guid, self.naxx_encounter(NAX_TYPE_GOTHIK));
            }
            NAX_GO_MILI_HORSEMEN_DOOR => {
                self.naxx_update_manual_door(guid, self.naxx_encounter(NAX_TYPE_GOTHIK));
            }
            NAX_GO_CONS_PATH_EXIT_DOOR => {
                self.naxx_update_boss_gate(guid, self.naxx_encounter(NAX_TYPE_PATCHWERK));
            }
            NAX_GO_CONS_GLUT_EXIT_DOOR => {
                // Fallthrough : boss gate AND
                // manual door, both from the Gluth encounter.
                let data = self.naxx_encounter(NAX_TYPE_GLUTH);
                self.naxx_update_boss_gate(guid, data);
                self.naxx_update_manual_door(guid, data);
            }
            NAX_GO_CONS_THAD_DOOR => {
                self.naxx_update_manual_door(guid, self.naxx_encounter(NAX_TYPE_GLUTH));
            }
            NAX_GO_KELTHUZAD_WATERFALL_DOOR | NAX_GO_KELTHUZAD_DOOR => {
                self.naxx_update_boss_gate(guid, self.naxx_encounter(NAX_TYPE_SAPPHIRON));
            }
            NAX_GO_ARAC_EYE_RAMP | NAX_GO_ARAC_EYE_BOSS => {
                self.naxx_set_teleporter_visual_state(guid, self.naxx_encounter(NAX_TYPE_MAEXXNA));
            }
            NAX_GO_PLAG_EYE_RAMP | NAX_GO_PLAG_EYE_BOSS => {
                self.naxx_set_teleporter_visual_state(guid, self.naxx_encounter(NAX_TYPE_LOATHEB));
            }
            NAX_GO_MILI_EYE_RAMP | NAX_GO_MILI_EYE_BOSS => {
                self.naxx_set_teleporter_visual_state(
                    guid,
                    self.naxx_encounter(NAX_TYPE_FOUR_HORSEMEN),
                );
            }
            NAX_GO_CONS_EYE_RAMP | NAX_GO_CONS_EYE_BOSS => {
                self.naxx_set_teleporter_visual_state(guid, self.naxx_encounter(NAX_TYPE_THADDIUS));
            }
            NAX_GO_ARAC_PORTAL => {
                self.naxx_set_teleporter_state(guid, self.naxx_encounter(NAX_TYPE_MAEXXNA));
            }
            NAX_GO_PLAG_PORTAL => {
                self.naxx_set_teleporter_state(guid, self.naxx_encounter(NAX_TYPE_LOATHEB));
            }
            NAX_GO_MILI_PORTAL => {
                self.naxx_set_teleporter_state(guid, self.naxx_encounter(NAX_TYPE_FOUR_HORSEMEN));
            }
            NAX_GO_CONS_PORTAL => {
                self.naxx_set_teleporter_state(guid, self.naxx_encounter(NAX_TYPE_THADDIUS));
            }
            NAX_GO_KT_WINDOW_1 | NAX_GO_KT_WINDOW_2 | NAX_GO_KT_WINDOW_3 | NAX_GO_KT_WINDOW_4 => {
                self.naxx_update_boss_gate(guid, self.naxx_encounter(NAX_TYPE_KELTHUZAD));
            }
            NAX_GO_CONS_NOX_TESLA_FEUGEN | NAX_GO_CONS_NOX_TESLA_STALAGG => {
                // Inverted: live while Thaddius lives.
                let data = self.naxx_encounter(NAX_TYPE_THADDIUS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::GAMEOBJECT_STATE),
                    if data == DONE {
                        GO_STATE_READY
                    } else {
                        GO_STATE_ACTIVE
                    },
                );
            }
            // Crash recovery : Sapphiron `SPECIAL`
            // already set, fight not done — summon and consume the
            // spawner. `DeleteLater` is the immediate
            // `despawn_gameobject_now` (precedent).
            NAX_GO_SAPPHIRON_SPAWN
                if self.naxx_encounter(NAX_TYPE_SAPPHIRON) == NAX_SPECIAL
                    && self.naxx_encounter(NAX_TYPE_SAPPHIRON) != DONE =>
            {
                let pos = Position::new(
                    NAX_SAPPHIRON_POS[0],
                    NAX_SAPPHIRON_POS[1],
                    NAX_SAPPHIRON_POS[2],
                    NAX_SAPPHIRON_POS[3],
                );
                self.summon_creature(NAX_NPC_SAPPHIRON, pos, guid, NAX_TEMPSUMMON_DEAD_DESPAWN, 0);
                self.despawn_gameobject_now(guid);
            }
            _ => {}
        }
    }

    /// `instance_naxxramas::OnCreatureDeath`.
    /// `ForcedDespawn` delays / `DeleteLater` collapse to the immediate
    /// `despawn_creature_now` (precedent). Recorded deviation (S19e,
    /// `instance_naxxramas.cpp:1239`): the `MR_BIGGLESWORTH_KILLS`
    /// statistics counter has no Map seam (instance statistics are not
    /// modeled).
    pub(super) fn naxx_on_creature_death(&mut self, victim: ObjectGuid) {
        let Some(entry) = self.object_entry(victim) else {
            return;
        };
        match entry {
            NAX_NPC_MR_BIGGLESWORTH => {
                if self.naxx_encounter(NAX_TYPE_KELTHUZAD) != DONE {
                    self.naxx_schedule_event(NAX_EVENT_BIGGLESWORTH_DIED_YELL, 1_000);
                }
            }
            // Bats/grub/beast `ForcedDespawn(10000)` ,
            // slime `ForcedDespawn(30000)` , totem
            // `DeleteLater`: all collapse to the immediate
            // `despawn_creature_now` (precedent).
            NAX_NPC_FRENZIED_BAT
            | NAX_NPC_PLAGUED_BAT
            | NAX_NPC_MUTATED_GRUB
            | NAX_NPC_PLAGUE_BEAST
            | NAX_NPC_EMBALMING_SLIME
            | NAX_NPC_LIGHTNING_TOTEM => {
                self.despawn_creature_now(victim, u32::MAX);
            }
            _ => {}
        }
    }

    /// `instance_naxxramas::OnCreatureEnterCombat`: a pulled sewage slime calls every idle slime in 100 yd.
    pub(super) fn naxx_on_creature_enter_combat(&mut self, creature: ObjectGuid) {
        if self.object_entry(creature) != Some(NAX_NPC_SEWAGE_SLIME) {
            return;
        }
        let Some(center) = self.object_position(creature) else {
            return;
        };
        let slimes: Vec<ObjectGuid> = self
            .creatures
            .values()
            .filter(|c| {
                c.info.entry == NAX_NPC_SEWAGE_SLIME
                    && crate::visibility::dist3d(c.unit.world.position(), center) <= 100.0
            })
            .map(|c| c.unit.guid())
            .collect();
        for slime in slimes {
            // `!pC->IsInCombat`.
            if self.unit_victim(slime).is_none() {
                let _ = self.cast_spell(
                    slime,
                    NAX_SPELL_SEWAGE_SLIME_AGGRO,
                    CastTarget::SelfCast,
                    CastOptions {
                        triggered: true,
                        ..Default::default()
                    },
                );
            }
        }
    }

    /// `instance_naxxramas::Update` : the
    /// `EventMap` rides `NaxxramasState::events`; the two
    /// `Initialize` schedules run lazily on the first
    /// tick because the state constructor has no rng (same
    /// justification as the `zg_create` lazy arm).
    pub(super) fn naxx_update(&mut self, diff_ms: u32) {
        if !self.naxxramas().is_some_and(|s| s.events_initialized) {
            let scream_ms = self.spell_rng().irand(120_000, 300_000) as u32;
            self.naxx_schedule_event(NAX_EVENT_THADDIUS_SCREAM, scream_ms);
            self.naxx_schedule_event(NAX_EVENT_SUMMON_FROGGER_WAVE, 6_000);
            if let Some(s) = self.naxxramas_mut() {
                s.events_initialized = true;
            }
        }
        let due: Vec<u32> = self.naxxramas_mut().map_or(Vec::new(), |s| {
            for (_, remaining) in &mut s.events {
                *remaining = remaining.saturating_sub(diff_ms);
            }
            let mut due = Vec::new();
            s.events.retain(|(id, remaining)| {
                if *remaining == 0 {
                    due.push(*id);
                    false
                } else {
                    true
                }
            });
            due
        });
        for event in due {
            self.naxx_handle_event(event);
        }
    }

    /// One `Update` event arm.
    #[allow(clippy::too_many_lines)]
    fn naxx_handle_event(&mut self, event: u32) {
        match event {
            NAX_EVENT_BIGGLESWORTH_DIED_YELL => {
                let kt = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.kelthuzad);
                if !kt.is_empty() {
                    // `DoOrSimulateScriptTextForThisInstance`.
                    self.do_script_text(NAX_KELTHUZAD_SAY_CAT_DIED, kt, None, -1);
                }
            }
            NAX_EVENT_THADDIUS_SCREAM => {
                if self.naxx_encounter(NAX_TYPE_THADDIUS) != DONE {
                    let state = self.naxx_encounter(NAX_TYPE_THADDIUS);
                    if state != IN_PROGRESS && state != NAX_SPECIAL {
                        let shout = NAX_THADDIUS_SAY_SCREAM1 + self.spell_rng().irand(0, 3);
                        let thaddius = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.thaddius);
                        if !thaddius.is_empty() {
                            self.do_script_text(shout, thaddius, None, -1);
                        }
                    }
                    let next = self.spell_rng().irand(300_000, 600_000) as u32;
                    self.naxx_schedule_event(NAX_EVENT_THADDIUS_SCREAM, next);
                }
            }
            NAX_EVENT_WINGBOSS_DEAD => {
                // `KELTHUZAD_SAY_TAUNT1 + GetNumEndbossDead - 1`
                //.
                let dead = i32::try_from(self.naxx_get_num_endboss_dead()).unwrap_or(0);
                let kt = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.kelthuzad);
                if !kt.is_empty() {
                    self.do_script_text(NAX_KELTHUZAD_SAY_TAUNT1 + dead - 1, kt, None, -1);
                }
            }
            NAX_EVENT_KT_LK_DIALOGUE_1 => {
                let kt = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.kelthuzad);
                if !kt.is_empty() {
                    self.do_script_text(NAX_SAY_SAPP_DIALOG1, kt, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_KT_LK_DIALOGUE_2, 5_000);
            }
            NAX_EVENT_KT_LK_DIALOGUE_2 => {
                // Lich King has no stored guid (never in the create
                // registry); resolve by entry like the storage
                // lookup.
                if let Some(lich) = self.find_creature_by_entry(NAX_NPC_LICH_KING) {
                    self.do_script_text(NAX_SAY_SAPP_DIALOG2_LICH, lich, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_KT_LK_DIALOGUE_3, 16_500);
            }
            NAX_EVENT_KT_LK_DIALOGUE_3 => {
                let kt = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.kelthuzad);
                if !kt.is_empty() {
                    self.do_script_text(NAX_SAY_SAPP_DIALOG3, kt, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_KT_LK_DIALOGUE_4, 6_000);
            }
            NAX_EVENT_KT_LK_DIALOGUE_4 => {
                if let Some(lich) = self.find_creature_by_entry(NAX_NPC_LICH_KING) {
                    self.do_script_text(NAX_SAY_SAPP_DIALOG4_LICH, lich, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_KT_LK_DIALOGUE_5, 8_000);
            }
            NAX_EVENT_KT_LK_DIALOGUE_5 => {
                let kt = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.kelthuzad);
                if !kt.is_empty() {
                    self.do_script_text(NAX_SAY_SAPP_DIALOG5, kt, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_KT_LK_DIALOGUE_GATE_OPEN, 5_500);
            }
            NAX_EVENT_KT_LK_DIALOGUE_GATE_OPEN => {
                // `UpdateBossGate(GO_KELTHUZAD_DOOR, DONE)`.
                let door = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.kel_door);
                self.naxx_update_boss_gate(door, DONE);
            }
            // DK-wing intro chain (`instance_naxxramas.cpp:1343-1357`,
            // S19e): Zeliek -> Mograine -> Blaumeux taunts after
            // `SAY_KORT_TAUNT1`, same schedule-and-speak shape as the
            // KT/LK dialogue chain.
            NAX_EVENT_DKWING_INTRO_2 => {
                let zeliek = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.zeliek);
                if !zeliek.is_empty() {
                    self.do_script_text(NAX_SAY_ZELI_TAUNT3, zeliek, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_DKWING_INTRO_3, 5_000);
            }
            NAX_EVENT_DKWING_INTRO_3 => {
                let mograine = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.mograine);
                if !mograine.is_empty() {
                    self.do_script_text(NAX_SAY_MOG_TAUNT3, mograine, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_DKWING_INTRO_4, 6_200);
            }
            NAX_EVENT_DKWING_INTRO_4 => {
                let blaumeux = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.blaumeux);
                if !blaumeux.is_empty() {
                    self.do_script_text(NAX_SAY_BLAU_TAUNT3, blaumeux, None, -1);
                }
            }
            NAX_EVENT_SUMMON_FROGGER_WAVE => {
                // Living-poison wave , repeating every 6s.
                let waves = [
                    (
                        [3_128.66, -3_121.27, 293.341, 4.738_93],
                        [3_129.63, -3_157.652, 293.32, 4.738_93],
                    ),
                    (
                        [3_154.58, -3_126.18, 293.591, 4.430_20],
                        [3_144.894, -3_159.587, 293.32, 4.430_20],
                    ),
                    (
                        [3_175.28, -3_134.76, 293.437, 4.244_92],
                        [3_159.51, -3_166.001, 293.27, 4.244_92],
                    ),
                ];
                for (spawn_p, dest_p) in &waves {
                    let spawn = Position::new(spawn_p[0], spawn_p[1], spawn_p[2], spawn_p[3]);
                    if let Some(frogger) = self.summon_creature(
                        NAX_NPC_LIVING_POISON,
                        spawn,
                        ObjectGuid::EMPTY,
                        NAX_TEMPSUMMON_TIMED_DESPAWN,
                        13_000,
                    ) {
                        let dest = Position::new(dest_p[0], dest_p[1], dest_p[2], dest_p[3]);
                        self.creature_move_point(frogger, 0, dest, 0, 0.0, dest_p[3]);
                    }
                }
                self.naxx_schedule_event(NAX_EVENT_SUMMON_FROGGER_WAVE, 6_000);
            }
            NAX_EVENT_4HM_DIALOGUE_1 => {
                let zeliek = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.zeliek);
                if !zeliek.is_empty() {
                    self.do_script_text(NAX_SAY_4HM_DIALOGUE_1, zeliek, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_4HM_DIALOGUE_2, 7_000);
            }
            NAX_EVENT_4HM_DIALOGUE_2 => {
                let blaumeux = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.blaumeux);
                if !blaumeux.is_empty() {
                    self.do_script_text(NAX_SAY_4HM_DIALOGUE_2, blaumeux, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_4HM_DIALOGUE_3, 7_000);
            }
            NAX_EVENT_4HM_DIALOGUE_3 => {
                let mograine = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.mograine);
                if !mograine.is_empty() {
                    self.do_script_text(NAX_SAY_4HM_DIALOGUE_3, mograine, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_4HM_DIALOGUE_4, 7_000);
            }
            NAX_EVENT_4HM_DIALOGUE_4 => {
                let blaumeux = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.blaumeux);
                if !blaumeux.is_empty() {
                    self.do_script_text(NAX_SAY_4HM_DIALOGUE_4, blaumeux, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_4HM_DIALOGUE_5, 7_000);
            }
            NAX_EVENT_4HM_DIALOGUE_5 => {
                let zeliek = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.zeliek);
                if !zeliek.is_empty() {
                    self.do_script_text(NAX_SAY_4HM_DIALOGUE_5, zeliek, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_4HM_DIALOGUE_6, 6_000);
            }
            NAX_EVENT_4HM_DIALOGUE_6 => {
                let thane = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.thane);
                if !thane.is_empty() {
                    self.do_script_text(NAX_SAY_4HM_DIALOGUE_6, thane, None, -1);
                }
                self.naxx_schedule_event(NAX_EVENT_4HM_DIALOGUE_7, 7_000);
            }
            NAX_EVENT_4HM_DIALOGUE_7 => {
                let mograine = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.mograine);
                if !mograine.is_empty() {
                    self.do_script_text(NAX_SAY_4HM_DIALOGUE_7, mograine, None, -1);
                }
            }
            NAX_EVENT_SPAWN_SAPPHIRON => {
                // `GetPlayerInMap`: any player summons.
                let player = self.players.keys().copied().next();
                if let Some(summoner) = player {
                    let pos = Position::new(
                        NAX_SAPPHIRON_POS[0],
                        NAX_SAPPHIRON_POS[1],
                        NAX_SAPPHIRON_POS[2],
                        NAX_SAPPHIRON_POS[3],
                    );
                    self.summon_creature(
                        NAX_NPC_SAPPHIRON,
                        pos,
                        summoner,
                        NAX_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    );
                }
            }
            _ => {}
        }
    }

    /// `instance_naxxramas::OnPlayerDeath` (cpp
    /// 1203-1228): corpse scarabs while Anub'Rekhan is in
    /// progress. `SelectAttackingTarget(RANDOM)` has no
    /// helper; the scarabs take Anub'Rekhan's current
    /// victim instead (recorded deviation).
    pub(super) fn naxx_on_player_death(&mut self, player: ObjectGuid) {
        if self.naxx_encounter(NAX_TYPE_ANUB_REKHAN) != IN_PROGRESS {
            return;
        }
        let Some(anub) = self.find_creature_by_entry(NAX_NPC_ANUB_REKHAN) else {
            return;
        };
        let Some(pos) = self.object_position(player) else {
            return;
        };
        self.send_spell_go_simple(anub, 28_864, player);
        let target = self.unit_victim(anub);
        for _ in 0..5 {
            // `TEMPSUMMON_CORPSE_DESPAWN`:.
            if let Some(scarab) = self.summon_creature(16_698, pos, anub, 5, 0) {
                self.set_in_combat_with_zone(scarab);
                if let Some(target) = target {
                    self.attack_start(scarab, target);
                    self.add_threat(scarab, target, 5000.0);
                }
            }
        }
    }

    /// `instance_naxxramas::SetData` . Recorded deviation (S19e,
    /// `instance_naxxramas.cpp:1036-1047`): the `FAIL` wipe-counter block
    /// (`IncrementWipeCounter`, including the 4HM special case) is
    /// dropped; instance statistics are not modeled on `Map`.
    #[allow(clippy::too_many_lines)]
    pub(super) fn naxx_set_data(&mut self, field: u32, data: u32) -> bool {
        match field {
            NAX_TYPE_ANUB_REKHAN => {
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_ANUB_REKHAN as usize] = data;
                }
                let door = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.anub_door);
                // `SetGoState(READY)` on pull, `ACTIVE` otherwise
                // : closing an ACTIVE door must write
                // `READY`, so no `use_door` toggle here.
                if !door.is_empty() {
                    let _ = self.object_set_field(
                        door,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        if data == IN_PROGRESS {
                            GO_STATE_READY
                        } else {
                            GO_STATE_ACTIVE
                        },
                    );
                }
                let gate = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.anub_gate);
                self.naxx_update_manual_door(gate, data);
            }
            NAX_TYPE_FAERLINA => {
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_FAERLINA as usize] = data;
                }
                let web = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.faer_web);
                self.naxx_update_automatic_boss_entrance_door(web, data, None);
                let door = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.faer_door);
                self.naxx_update_manual_door(door, data);
                let outer = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.maex_outer_door);
                self.naxx_update_boss_gate(outer, data);
                // Locked-door `NO_INTERACT` hackfix.
                if !door.is_empty() {
                    let flags = self.object_get_field(door, offsets::GAMEOBJECT_FLAGS);
                    let _ = self.object_set_field(
                        door,
                        u32::from(offsets::GAMEOBJECT_FLAGS),
                        if data == DONE {
                            flags & !NAX_GO_FLAG_NO_INTERACT
                        } else {
                            flags | NAX_GO_FLAG_NO_INTERACT
                        },
                    );
                }
            }
            NAX_TYPE_MAEXXNA => {
                if data == DONE {
                    self.naxx_schedule_event(NAX_EVENT_WINGBOSS_DEAD, 10_000);
                }
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_MAEXXNA as usize] = data;
                }
                let inner = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.maex_inner_door);
                self.naxx_update_automatic_boss_entrance_door(
                    inner,
                    data,
                    Some(self.naxx_encounter(NAX_TYPE_FAERLINA)),
                );
                self.naxx_update_teleporters(NAX_TYPE_MAEXXNA, data);
            }
            NAX_TYPE_NOTH => {
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_NOTH as usize] = data;
                }
                let entry = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.noth_entry_door);
                self.naxx_update_automatic_boss_entrance_door(entry, data, None);
                let exit = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.noth_exit_door);
                self.naxx_update_boss_gate(exit, data);
                let heig = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.heig_entry_door);
                self.naxx_update_boss_gate(heig, data);
            }
            NAX_TYPE_HEIGAN => {
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_HEIGAN as usize] = data;
                }
                // Entry door is boss-script controlled.
                let loat = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.loat_door);
                self.naxx_update_boss_gate(loat, data);
                let old = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.heig_old_exit_door);
                self.naxx_update_boss_gate(old, data);
            }
            NAX_TYPE_LOATHEB => {
                if data == DONE {
                    self.naxx_schedule_event(NAX_EVENT_WINGBOSS_DEAD, 10_000);
                }
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_LOATHEB as usize] = data;
                }
                let loat = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.loat_door);
                self.naxx_update_automatic_boss_entrance_door(
                    loat,
                    data,
                    Some(self.naxx_encounter(NAX_TYPE_HEIGAN)),
                );
                self.naxx_update_teleporters(NAX_TYPE_LOATHEB, data);
            }
            NAX_TYPE_RAZUVIOUS => {
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_RAZUVIOUS as usize] = data;
                }
                let gate = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.goth_entry_gate);
                self.naxx_update_boss_gate(gate, data);
            }
            NAX_TYPE_GOTHIK => {
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_GOTHIK as usize] = data;
                }
                let entry = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.goth_entry_gate);
                self.naxx_update_automatic_boss_entrance_door(entry, data, None);
                let exit = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.goth_exit_gate);
                self.naxx_update_boss_gate(exit, data);
                let combat = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.goth_combat_gate);
                if !combat.is_empty() {
                    let _ = self.object_set_field(
                        combat,
                        u32::from(offsets::GAMEOBJECT_STATE),
                        match data {
                            IN_PROGRESS => GO_STATE_READY,
                            // `SPECIAL`, `FAIL`, `DONE` all open
                            //.
                            _ => GO_STATE_ACTIVE,
                        },
                    );
                }
                if data == DONE {
                    // Dialogue starts here; the comment is unsure
                    // whether it belongs to the 4HM door instead
                    //.
                    self.naxx_schedule_event(NAX_EVENT_4HM_DIALOGUE_1, 10_000);
                }
                let horse = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.horsemen_door);
                self.naxx_update_manual_door(horse, data);
            }
            NAX_TYPE_FOUR_HORSEMEN => {
                if data == DONE {
                    self.naxx_schedule_event(NAX_EVENT_WINGBOSS_DEAD, 10_000);
                }
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_FOUR_HORSEMEN as usize] = data;
                }
                let horse = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.horsemen_door);
                self.naxx_update_automatic_boss_entrance_door(
                    horse,
                    data,
                    Some(self.naxx_encounter(NAX_TYPE_GOTHIK)),
                );
                self.naxx_update_teleporters(NAX_TYPE_FOUR_HORSEMEN, data);
                if data == NAX_SPECIAL {
                    let ready = if let Some(s) = self.naxxramas_mut() {
                        s.horsemen_death_counter += 1;
                        s.horsemen_death_counter >= 4
                    } else {
                        false
                    };
                    if ready {
                        return self.naxx_set_data(field, DONE);
                    }
                } else if data == NAX_FAIL {
                    if let Some(s) = self.naxxramas_mut() {
                        s.horsemen_death_counter = 0;
                    }
                    // Dead-boss `Respawn` loop
                    // (`instance_naxxramas.cpp:866-872`, S19e).
                    for entry in [
                        NAX_NPC_MOGRAINE,
                        NAX_NPC_ZELIEK,
                        NAX_NPC_THANE,
                        NAX_NPC_BLAUMEUX,
                    ] {
                        if let Some(dead) = self.find_creature_by_entry(entry)
                            && !self.unit_is_alive(dead)
                        {
                            self.respawn_creature(dead);
                        }
                    }
                } else if data == DONE {
                    // `DoRespawnGameObject(m_uiHorsemenChestGUID)`
                    // (`instance_naxxramas.cpp:876`, S19e; default
                    // `MINUTE` in `ScriptedInstance.h:46`).
                    let chest = self
                        .naxxramas()
                        .map_or(ObjectGuid::EMPTY, |s| s.horsemen_chest);
                    if chest != ObjectGuid::EMPTY {
                        self.do_respawn_gameobject(chest, 60);
                    }
                    let zeliek = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.zeliek);
                    if !zeliek.is_empty()
                        && let Some(center) = self.object_position(zeliek)
                    {
                        // Leftover spirit adds.
                        let spirits: Vec<ObjectGuid> = self
                            .creatures
                            .values()
                            .filter(|c| {
                                matches!(c.info.entry, 16_775..=16_778)
                                    && crate::visibility::dist3d(c.unit.world.position(), center)
                                        <= 300.0
                            })
                            .map(|c| c.unit.guid())
                            .collect();
                        for spirit in spirits {
                            // `DeleteLater`.
                            self.despawn_creature_now(spirit, u32::MAX);
                        }
                    }
                    // Recorded deviation (S19e,
                    // `instance_naxxramas.cpp:883-896`): Argent Dawn +100
                    // to every player has no flat rep-grant seam on `Map`
                    // (`modify_reputation` is crate-private).
                }
            }
            NAX_TYPE_PATCHWERK => {
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_PATCHWERK as usize] = data;
                }
                let path = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.cons_path_exit_door);
                self.naxx_update_boss_gate(path, data);
            }
            NAX_TYPE_GROBBULUS => {
                let path = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.cons_path_exit_door);
                self.naxx_update_automatic_boss_entrance_door(
                    path,
                    data,
                    Some(self.naxx_encounter(NAX_TYPE_PATCHWERK)),
                );
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_GROBBULUS as usize] = data;
                }
            }
            NAX_TYPE_GLUTH => {
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_GLUTH as usize] = data;
                }
                let exit = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.cons_glut_exit_door);
                self.naxx_update_boss_gate(exit, data);
                let thad = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.cons_thad_door);
                self.naxx_update_manual_door(thad, data);
            }
            NAX_TYPE_THADDIUS => {
                // Same-state writes are ignored.
                if data == self.naxx_encounter(NAX_TYPE_THADDIUS) {
                    return true;
                }
                if data == DONE {
                    self.naxx_schedule_event(NAX_EVENT_WINGBOSS_DEAD, 10_000);
                }
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_THADDIUS as usize] = data;
                }
                let thad = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.cons_thad_door);
                self.naxx_update_automatic_boss_entrance_door(
                    thad,
                    data,
                    Some(self.naxx_encounter(NAX_TYPE_GLUTH)),
                );
                self.naxx_update_teleporters(NAX_TYPE_THADDIUS, data);
            }
            NAX_TYPE_SAPPHIRON => {
                if data == DONE {
                    self.naxx_schedule_event(NAX_EVENT_KT_LK_DIALOGUE_1, 12_000);
                }
                if data == NAX_SPECIAL {
                    self.naxx_schedule_event(NAX_EVENT_SPAWN_SAPPHIRON, NAX_SPAWN_ANIM_TIMER_MS);
                }
                if let Some(s) = self.naxxramas_mut() {
                    s.encounter[NAX_TYPE_SAPPHIRON as usize] = data;
                }
                let fall = self
                    .naxxramas()
                    .map_or(ObjectGuid::EMPTY, |s| s.kel_waterfall_door);
                self.naxx_update_boss_gate(fall, data);
            }
            NAX_TYPE_KELTHUZAD => {
                let door = self.naxxramas().map_or(ObjectGuid::EMPTY, |s| s.kel_door);
                self.naxx_update_automatic_boss_entrance_door(
                    door,
                    data,
                    Some(self.naxx_encounter(NAX_TYPE_SAPPHIRON)),
                );
                match data {
                    NAX_SPECIAL => {
                        // Encounter starts only with every player near
                        // the chamber center ; otherwise
                        // the write is dropped entirely.
                        if self.players.is_empty() {
                            return true;
                        }
                        let (cx, cy) = self
                            .naxxramas()
                            .map_or((0.0, 0.0), |s| (s.chamber_x, s.chamber_y));
                        let mut can_begin = true;
                        for player in self.players.keys().copied().collect::<Vec<_>>() {
                            let near = self.object_position(player).is_some_and(|p| {
                                let dx = p.x - cx;
                                let dy = p.y - cy;
                                dx * dx + dy * dy <= 15.0 * 15.0
                            });
                            if !near {
                                can_begin = false;
                                break;
                            }
                        }
                        if can_begin && let Some(s) = self.naxxramas_mut() {
                            s.encounter[NAX_TYPE_KELTHUZAD as usize] = IN_PROGRESS;
                        }
                    }
                    NAX_FAIL => {
                        if let Some(s) = self.naxxramas_mut() {
                            s.encounter[NAX_TYPE_KELTHUZAD as usize] = NAX_NOT_STARTED;
                        }
                    }
                    _ => {
                        if let Some(s) = self.naxxramas_mut() {
                            s.encounter[NAX_TYPE_KELTHUZAD as usize] = data;
                        }
                    }
                }
            }
            _ => return false,
        }
        // Save refresh : ANY field reaching `DONE`,
        // plus Sapphiron `SPECIAL`, re-streams the whole array with a
        // trailing space (`<< i << ' '`).
        if data == DONE || (data == NAX_SPECIAL && field == NAX_TYPE_SAPPHIRON) {
            if let Some(s) = self.naxxramas_mut() {
                let e = s.encounter;
                s.save_string = format!(
                    "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} ",
                    e[0],
                    e[1],
                    e[2],
                    e[3],
                    e[4],
                    e[5],
                    e[6],
                    e[7],
                    e[8],
                    e[9],
                    e[10],
                    e[11],
                    e[12],
                    e[13],
                    e[14]
                );
            }
        }
        true
    }

    /// `instance_naxxramas::GetData`.
    pub(super) fn naxx_get_data(&self, field: u32) -> Option<u32> {
        let s = self.naxxramas()?;
        match field {
            NAX_TYPE_ANUB_REKHAN => Some(s.encounter[NAX_TYPE_ANUB_REKHAN as usize]),
            NAX_TYPE_FAERLINA => Some(s.encounter[NAX_TYPE_FAERLINA as usize]),
            NAX_TYPE_MAEXXNA => Some(s.encounter[NAX_TYPE_MAEXXNA as usize]),
            NAX_TYPE_NOTH => Some(s.encounter[NAX_TYPE_NOTH as usize]),
            NAX_TYPE_HEIGAN => Some(s.encounter[NAX_TYPE_HEIGAN as usize]),
            NAX_TYPE_LOATHEB => Some(s.encounter[NAX_TYPE_LOATHEB as usize]),
            NAX_TYPE_RAZUVIOUS => Some(s.encounter[NAX_TYPE_RAZUVIOUS as usize]),
            NAX_TYPE_GOTHIK => Some(s.encounter[NAX_TYPE_GOTHIK as usize]),
            NAX_TYPE_FOUR_HORSEMEN => Some(s.encounter[NAX_TYPE_FOUR_HORSEMEN as usize]),
            NAX_TYPE_PATCHWERK => Some(s.encounter[NAX_TYPE_PATCHWERK as usize]),
            NAX_TYPE_GROBBULUS => Some(s.encounter[NAX_TYPE_GROBBULUS as usize]),
            NAX_TYPE_GLUTH => Some(s.encounter[NAX_TYPE_GLUTH as usize]),
            NAX_TYPE_THADDIUS => Some(s.encounter[NAX_TYPE_THADDIUS as usize]),
            NAX_TYPE_SAPPHIRON => Some(s.encounter[NAX_TYPE_SAPPHIRON as usize]),
            NAX_TYPE_KELTHUZAD => Some(s.encounter[NAX_TYPE_KELTHUZAD as usize]),
            _ => None,
        }
    }

    /// `instance_naxxramas::GetData64` : unimplemented
    /// (logs + returns 0).
    #[allow(clippy::unused_self)] // one override body
    pub(super) fn naxx_get_data64(&self, _field: u32) -> Option<ObjectGuid> {
        None
    }

    /// `instance_naxxramas::IsEncounterInProgress`.
    pub(super) fn naxx_is_encounter_in_progress(&self) -> bool {
        self.naxxramas().is_some_and(|s| {
            s.encounter
                .iter()
                .any(|&v| v == IN_PROGRESS || v == NAX_SPECIAL)
        })
    }

    /// `instance_naxxramas::Save` (+ 1053-1065): the cached
    /// stream refreshed by `naxx_set_data`.
    pub(super) fn naxx_save(&self) -> Option<String> {
        self.naxxramas().map(|s| s.save_string.clone())
    }

    /// `instance_naxxramas::Load` : `IN_PROGRESS`
    /// resets to `NOT_STARTED`; a loaded Thaddius `SPECIAL` becomes
    /// `FAIL`.
    pub(super) fn naxx_load(&mut self, data: &str) {
        let mut loaded = [0u32; NAX_MAX_ENCOUNTER];
        for (slot, tok) in loaded.iter_mut().zip(data.split_whitespace()) {
            *slot = tok.parse().unwrap_or(0);
        }
        for value in &mut loaded {
            if *value == IN_PROGRESS {
                *value = NAX_NOT_STARTED;
            }
        }
        if loaded[NAX_TYPE_THADDIUS as usize] == NAX_SPECIAL {
            loaded[NAX_TYPE_THADDIUS as usize] = NAX_FAIL;
        }
        if let Some(s) = self.naxxramas_mut() {
            s.encounter = loaded;
            // Refresh the cached save string (S16).
            let e = s.encounter;
            s.save_string = format!(
                "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} ",
                e[0],
                e[1],
                e[2],
                e[3],
                e[4],
                e[5],
                e[6],
                e[7],
                e[8],
                e[9],
                e[10],
                e[11],
                e[12],
                e[13],
                e[14]
            );
        }
    }
}

// ---- leftover instance consts ----

// Deadmines ids.
pub(crate) const TYPE_DEFIAS_ENDDOOR: u32 = 1;
pub(crate) const DATA_DEFIAS_DOOR: u32 = 2;
pub(crate) const INST_SAY_ALARM1: i32 = 1148;
pub(crate) const INST_SAY_ALARM2: i32 = 1149;
const GO_DOOR1: u32 = 13965;
const GO_DOOR2: u32 = 16400;
const GO_DOOR3: u32 = 16399;
pub(crate) const GUN_POWDER_EVENT: u32 = 5000;
const GO_IRON_CLAD: u32 = 16397;
pub(crate) const GO_DMF_CHEST: u32 = 180_024;
const NPC_MR_SMITE: u32 = 646;
const NPC_SNEED: u32 = 643;
const NPC_RHAHKZOR: u32 = 644;
const NPC_GILDNID: u32 = 1763;
// EncounterState
pub(crate) const IN_PROGRESS: u32 = 1;
pub(crate) const DONE: u32 = 3;

// enums.
const SFK_TYPE_FREE_NPC: u32 = 1;
const SFK_TYPE_RETHILGORE: u32 = 2;
const SFK_TYPE_FENRUS: u32 = 3;
const SFK_TYPE_NANDOS: u32 = 4;
const SFK_TYPE_INTRO: u32 = 5;
const SFK_TYPE_VOIDWALKER: u32 = 6;
const SFK_NPC_BARON_SILVERLAINE: u32 = 3887;
const SFK_NPC_CMD_SPRINGVALE: u32 = 4278;
const SFK_NPC_ASH: u32 = 3850;
const SFK_NPC_ADA: u32 = 3849;
const SFK_NPC_ARUGAL: u32 = 10000;
const SFK_NPC_FENRUS: u32 = 4274;
const SFK_NPC_VINCENT: u32 = 4444;
const SFK_NPC_NANDOS: u32 = 3927;
const SFK_NPC_WOLF_GUARD: u32 = 3854;
const SFK_GO_COURTYARD_DOOR: u32 = 18895;
const SFK_GO_SORCERER_DOOR: u32 = 18972;
const SFK_GO_ARUGAL_DOOR: u32 = 18971;
const SFK_SOUND_FENRUS_AGGRO: u32 = 6017;

// Wailing Caverns ids.
const WC_TYPE_ANACONDRA: u32 = 0;
const WC_TYPE_COBRAHN: u32 = 1;
const WC_TYPE_PYTHAS: u32 = 2;
const WC_TYPE_SERPENTIS: u32 = 3;
const WC_TYPE_DISCIPLE: u32 = 4;
const WC_TYPE_MUTANUS: u32 = 5;
const WC_DATA_NARALEX: u32 = 6;
const WC_YELL_AFTER_GOSSIP: i32 = 2101;
const WC_SERPENTIS_YELL: i32 = 2102;
const WC_GO_DMF_CHEST: u32 = 180_055;
// `EncounterState` values with no `content.rs` home yet.
const WC_NOT_STARTED: u32 = 0;
const WC_SPECIAL: u32 = 4;
// Creature entries used by.
const WC_NPC_DISCIPLE: u32 = 3678;
const WC_NPC_NARALEX: u32 = 3679;
const WC_NPC_SERPENTIS: u32 = 3673;
const WC_NPC_ANACONDRA: u32 = 3671;
const WC_NPC_DRUID: u32 = 3840;
const WC_NPC_KRESH: u32 = 3653;
// `CreatureType::CRITTER`.
const WC_CREATURE_TYPE_CRITTER: u32 = 8;
// `INTERACTION_DISTANCE`.
const WC_INTERACTION_DISTANCE: f32 = 5.0;

// enums.
const RFK_TYPE_AGATHELOS: u32 = 1;
const RFK_GO_AGATHELOS_WARD: u32 = 21099;
const RFK_NPC_WARD_KEEPER: u32 = 4625;
const RFK_NPC_AGATHELOS: u32 = 4422;

// enums.

/// `eData::BOSS_TUTEN_KASH`.
const RFD_BOSS_TUTEN_KASH: u32 = 0;
/// `eData::DATA_GONG_WAVES`.
pub(crate) const RFD_DATA_GONG_WAVES: u32 = 1;
/// `eData::EXTINGUISH_FIRES`.
pub(crate) const RFD_EXTINGUISH_FIRES: u32 = 2;
/// `eData64::DATA_GONG`.
const RFD_DATA_GONG: u32 = 0;
/// `eGameObject::GO_GONG`.
const RFD_GO_GONG: u32 = 148_917;
/// `eGameObject::GO_IDOL_CUP_FIRE`.
const RFD_GO_IDOL_CUP_FIRE: u32 = 151_952;
/// `eCreature::CREATURE_TOMB_FIEND`.
const RFD_CREATURE_TOMB_FIEND: u32 = 7349;
/// `eCreature::CREATURE_TOMB_REAVER`.
const RFD_CREATURE_TOMB_REAVER: u32 = 7351;
/// `eCreature::CREATURE_TUTEN_KASH`.
const RFD_CREATURE_TUTEN_KASH: u32 = 7355;
/// `GO_FLAG_NO_INTERACT` . No flag helper
/// exists on `Map`, so set/clear goes through the `GAMEOBJECT_FLAGS`
/// word with the existing field helpers.
const RFD_GO_FLAG_NO_INTERACT: u32 = 0x10;
/// `MOVE_PATHFINDING` ; same bit as `motion.rs`.
pub(crate) const RFD_MOVE_PATHFINDING: u32 = 0x001;
/// Default `Object::SummonCreature` summon type
/// `TEMPSUMMON_DEAD_DESPAWN`); despawn time default there is 25000 ms
/// (only meaningful for timed kinds; kind 7 ignores it on our side).
pub(crate) const RFD_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;

// + `.cpp` enums.
pub(crate) const ONY_DATA_ONYXIA_EVENT: u32 = 0;
const ONY_GO_WHELP_SPAWNER: u32 = 176_510;
const ONY_SPELL_SUMMON_WHELP: u32 = 17_646;

// enums.
const MAR_TYPE_LARVA_SPEWER: u32 = 0;
pub(crate) const MAR_TYPE_CELEBRAS: u32 = 1;
const MAR_NPC_SPEWED_LARVA: u32 = 13533;
pub(crate) const MAR_NPC_CELEBRAS_REDEEMED: u32 = 13716;
const MAR_GO_HEALED_CELEBRIAN_VINE: u32 = 178_904;
const MAR_GO_VYLESTEM_VINE: u32 = 178_905;
const MAR_GO_LARVA_SPEWER: u32 = 178_559;
/// `GOState::GO_STATE_ACTIVE_ALTERNATIVE` ;
/// content.rs only defines `GO_STATE_ACTIVE`/`GO_STATE_READY`.
const MAR_GO_STATE_ACTIVE_ALTERNATIVE: u32 = 2;
/// `INTERACTION_DISTANCE`.
const MAR_INTERACTION_DISTANCE: f32 = 5.0;

// GO entries.
const SCH_GO_GATE_KIRTONOS: u32 = 175_570;
const SCH_GO_BRAZIER_KIRTONOS: u32 = 175_564;
const SCH_GO_GATE_GANDLING: u32 = 177_374;
const SCH_GO_GATE_MALICIA: u32 = 177_375;
const SCH_GO_GATE_THEOLEN: u32 = 177_377;
const SCH_GO_GATE_POLKELT: u32 = 177_376;
const SCH_GO_GATE_RAVENIAN: u32 = 177_372;
const SCH_GO_GATE_BAROV: u32 = 177_373;
const SCH_GO_GATE_ILLUCIA: u32 = 177_371;
const SCH_GO_VIEWING_ROOM_DOOR: u32 = 175_167;
// sound.
// NPC entries.
pub(crate) const SCH_NPC_KIRTONOS: u32 = 10_506;
const SCH_NPC_GANDLING: u32 = 1853;
const SCH_NPC_VECTUS: u32 = 10_432;
const SCH_NPC_MARDUKE: u32 = 10_433;
// TYPE_/DATA_ fields.
pub(crate) const SCH_TYPE_GANDLING: u32 = 0;
pub(crate) const SCH_TYPE_THEOLEN: u32 = 1;
pub(crate) const SCH_TYPE_MALICIA: u32 = 2;
pub(crate) const SCH_TYPE_ILLUCIABAROV: u32 = 3;
pub(crate) const SCH_TYPE_ALEXEIBAROV: u32 = 4;
pub(crate) const SCH_TYPE_POLKELT: u32 = 5;
pub(crate) const SCH_TYPE_RAVENIAN: u32 = 6;
pub(crate) const SCH_TYPE_KIRTONOS: u32 = 7;
pub(crate) const SCH_TYPE_VIEWING_ROOM_DOOR: u32 = 14;
const SCH_TYPE_DARKREAVER: u32 = 15;
const SCH_MAX_ENCOUNTER: usize = 16;
pub(crate) const SCH_DATA_VECTUS: u32 = 16;
pub(crate) const SCH_DATA_MARDUKE: u32 = 17;
// `EncounterState` values with no `content.rs`
// home yet (`IN_PROGRESS`/`DONE` already exist there).
pub(crate) const SCH_NOT_STARTED: u32 = 0;
const SCH_FAIL: u32 = 2;
const SCH_SPECIAL: u32 = 4;
// `TEMPSUMMON_DEAD_DESPAWN` ; same kind value as
// `RFD_TEMPSUMMON_DEAD_DESPAWN`.
pub(crate) const SCH_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;

// enums.
pub(crate) const GNO_MAX_GNOME_FACES: usize = 6;
const GNO_MAX_EXPLOSIVES_PER_SIDE: usize = 2;
pub(crate) const GNO_TYPE_GRUBBIS: u32 = 0;
pub(crate) const GNO_TYPE_THERMAPLUGG: u32 = 1;
pub(crate) const GNO_TYPE_EXPLOSIVE_CHARGE: u32 = 2;
pub(crate) const GNO_DATA_EXPLOSIVE_CHARGE_1: u32 = 1;
pub(crate) const GNO_DATA_EXPLOSIVE_CHARGE_2: u32 = 2;
pub(crate) const GNO_DATA_EXPLOSIVE_CHARGE_3: u32 = 3;
pub(crate) const GNO_DATA_EXPLOSIVE_CHARGE_4: u32 = 4;
pub(crate) const GNO_DATA_EXPLOSIVE_CHARGE_USE: u32 = 5;
const GNO_NPC_BLASTMASTER_SHORTFUSE: u32 = 7998;
const GNO_NPC_ALARM_A_BOMB_2600: u32 = 7897;
const GNO_GO_RED_ROCKET: u32 = 103_820;
pub(crate) const GNO_GO_CAVE_IN_NORTH: u32 = 146_085;
pub(crate) const GNO_GO_CAVE_IN_SOUTH: u32 = 146_086;
const GNO_GO_EXPLOSIVE_CHARGE: u32 = 144_065;
const GNO_GO_THE_FINAL_CHAMBER: u32 = 142_207;
const GNO_GO_GNOME_FACE_1: u32 = 142_211;
const GNO_GO_GNOME_FACE_2: u32 = 142_210;
const GNO_GO_GNOME_FACE_3: u32 = 142_209;
const GNO_GO_GNOME_FACE_4: u32 = 142_208;
const GNO_GO_GNOME_FACE_5: u32 = 142_213;
const GNO_GO_GNOME_FACE_6: u32 = 142_212;
/// `EncounterState::FAIL` ; `content.rs` only
/// defines `IN_PROGRESS`/`DONE`.
pub(crate) const GNO_FAIL: u32 = 2;
/// `GO_FLAG_LOCKED` ; same set/clear-through-
/// `GAMEOBJECT_FLAGS` pattern as `RFD_GO_FLAG_NO_INTERACT`.
const GNO_GO_FLAG_LOCKED: u32 = 0x02;

// `zfEntries`.
const ZF_ENTRY_ZUMRAH: u32 = 7271;
pub(crate) const ZF_ENTRY_BLY: u32 = 7604;
pub(crate) const ZF_ENTRY_RAVEN: u32 = 7605;
pub(crate) const ZF_ENTRY_ORO: u32 = 7606;
pub(crate) const ZF_ENTRY_WEEGLI: u32 = 7607;
pub(crate) const ZF_ENTRY_MURTA: u32 = 7608;
pub(crate) const ZF_ENTRY_UKORZ: u32 = 7267;
pub(crate) const ZF_GO_END_DOOR: u32 = 146_084;
pub(crate) const ZF_EVENT_PYRAMID: u32 = 1;
// (Header `EVENT_GAHZRILLA` = 2 has no SetData/GetData arm.)
pub(crate) const ZF_EVENT_END_DOOR: u32 = 3;
const ZF_EVENT_ZUMRAH: u32 = 4;
const ZF_EVENT_ANTUSUL: u32 = 5;

// `zfPyramidPhases`.
pub(crate) const ZF_PYRAMID_NOT_STARTED: u32 = 0;
// (`PYRAMID_CAGES_OPEN` = 1: set externally, no Update arm.)
pub(crate) const ZF_PYRAMID_ARRIVED_AT_STAIR: u32 = 2;
pub(crate) const ZF_PYRAMID_WAVE_1: u32 = 3;
const ZF_PYRAMID_PRE_WAVE_2: u32 = 4;
const ZF_PYRAMID_WAVE_2: u32 = 5;
const ZF_PYRAMID_PRE_WAVE_3: u32 = 6;
const ZF_PYRAMID_WAVE_3: u32 = 7;
pub(crate) const ZF_PYRAMID_KILLED_ALL_TROLLS: u32 = 8;

// (`#define NPC_GAHZRILLA`).
const ZF_NPC_GAHZRILLA: u32 = 7273;

// `EncounterState::NOT_STARTED` ; `content.rs`
// only defines `IN_PROGRESS`/`DONE` so far.
pub(crate) const ZF_NOT_STARTED: u32 = 0;

// `TEMPSUMMON_DEAD_DESPAWN` (default `Object::SummonCreature` summon type;
// same kind value as `RFD_TEMPSUMMON_DEAD_DESPAWN`; kind 7 ignores the
// despawn delay on our side, matching the default of 25000 ms).
const ZF_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;

// `MOVE_PATHFINDING` / `MOVE_WALK_MODE` / `MOVE_RUN_MODE`
// ; same bits as `motion.rs`.
pub(crate) const ZF_MOVE_PATHFINDING: u32 = 0x001;
pub(crate) const ZF_MOVE_WALK_MODE: u32 = 0x002;
const ZF_MOVE_RUN_MODE: u32 = 0x004;

// `pyramidSpawns` (54 rows):
// wave id, creature entry, x, y (z is always 8.87, o always 0.0).
const ZF_PYRAMID_SPAWNS: [[f32; 4]; 54] = [
    [1.0, 7789.0, 1894.64, 1206.29],
    [1.0, 7787.0, 1890.08, 1218.68],
    [1.0, 8876.0, 1883.76, 1222.3],
    [1.0, 7789.0, 1874.18, 1221.24],
    [1.0, 7787.0, 1892.28, 1225.49],
    [1.0, 7788.0, 1889.94, 1212.21],
    [1.0, 7787.0, 1879.02, 1223.06],
    [1.0, 7789.0, 1874.45, 1204.44],
    [1.0, 8876.0, 1898.23, 1217.97],
    [1.0, 7787.0, 1882.07, 1225.7],
    [1.0, 8877.0, 1896.46, 1205.62],
    [1.0, 7787.0, 1886.97, 1225.86],
    [1.0, 7787.0, 1894.72, 1221.91],
    [1.0, 7787.0, 1883.5, 1218.25],
    [1.0, 7787.0, 1886.93, 1221.4],
    [1.0, 8876.0, 1889.82, 1222.51],
    [1.0, 7788.0, 1893.07, 1215.26],
    [1.0, 7788.0, 1878.57, 1214.16],
    [1.0, 7788.0, 1883.74, 1212.35],
    [1.0, 8877.0, 1877.0, 1207.27],
    [1.0, 8877.0, 1873.63, 1204.65],
    [1.0, 8876.0, 1877.4, 1216.41],
    [1.0, 8877.0, 1899.63, 1202.52],
    [2.0, 7789.0, 1902.83, 1223.41],
    [2.0, 8876.0, 1889.82, 1222.51],
    [2.0, 7787.0, 1883.5, 1218.25],
    [2.0, 7788.0, 1883.74, 1212.35],
    [2.0, 8877.0, 1877.0, 1207.27],
    [2.0, 7787.0, 1890.08, 1218.68],
    [2.0, 7789.0, 1894.64, 1206.29],
    [2.0, 8876.0, 1877.4, 1216.41],
    [2.0, 7787.0, 1892.28, 1225.49],
    [2.0, 7788.0, 1893.07, 1215.26],
    [2.0, 8877.0, 1896.46, 1205.62],
    [2.0, 7789.0, 1874.45, 1204.44],
    [2.0, 7789.0, 1874.18, 1221.24],
    [2.0, 7787.0, 1879.02, 1223.06],
    [2.0, 8876.0, 1898.23, 1217.97],
    [2.0, 7787.0, 1882.07, 1225.7],
    [2.0, 8877.0, 1873.63, 1204.65],
    [2.0, 7787.0, 1886.97, 1225.86],
    [2.0, 7788.0, 1878.57, 1214.16],
    [2.0, 7787.0, 1894.72, 1221.91],
    [2.0, 7787.0, 1886.93, 1221.4],
    [2.0, 8876.0, 1883.76, 1222.3],
    [2.0, 7788.0, 1889.94, 1212.21],
    [2.0, 8877.0, 1899.63, 1202.52],
    [3.0, 7788.0, 1878.57, 1214.16],
    [3.0, 7787.0, 1894.72, 1221.91],
    [3.0, 7787.0, 1886.93, 1221.4],
    [3.0, 8876.0, 1883.76, 1222.3],
    [3.0, 7788.0, 1889.94, 1212.21],
    [3.0, 7275.0, 1889.23, 1207.72],
    [3.0, 7796.0, 1879.77, 1207.96],
];

// enums.
const BFD_DATA_SHRINE1: u32 = 1;
const BFD_DATA_SHRINE2: u32 = 2;
const BFD_DATA_SHRINE3: u32 = 3;
const BFD_DATA_SHRINE4: u32 = 4;
const BFD_DATA_TWILIGHT_LORD_KELRIS: u32 = 5;
const BFD_DATA_SHRINE_OF_GELIHAST: u32 = 6;
const BFD_DATA_MAINDOOR: u32 = 8;
pub(crate) const BFD_TYPE_KELRIS: u32 = 10;
// `GO_FLAG_NO_INTERACT`.
pub(crate) const BFD_GO_FLAG_NO_INTERACT: u32 = 0x10;
pub(crate) const BFD_TYPE_SHRINE: u32 = 11;
const BFD_TYPE_AQUANIS: u32 = 12;
const BFD_NPC_BARON_AQUANIS: u32 = 12_876;
const BFD_NPC_AKUMAI_SERVANT: u32 = 4978;
const BFD_NPC_AKUMAI_SNAPJAW: u32 = 4825;
const BFD_NPC_MURKSHALLOW_SNAPCLAW: u32 = 4815;
const BFD_NPC_MURKSHALLOW_SOFTSHELL: u32 = 4977;
const BFD_GO_PORTAL_DOOR: u32 = 21_117;
const BFD_GO_SHRINE_1: u32 = 21_118;
const BFD_GO_SHRINE_2: u32 = 21_119;
const BFD_GO_SHRINE_3: u32 = 21_120;
const BFD_GO_SHRINE_4: u32 = 21_121;
const BFD_ENCOUNTER_KELRIS: u32 = 0;
const BFD_ENCOUNTER_SHRINE: u32 = 1;
const BFD_ENCOUNTER_AQUANIS: u32 = 2;
const BFD_MAX_ENCOUNTER: usize = 3;
/// Hardcoded in the `.cpp`, absent from the header:
/// Kelris entry (`OnCreatureCreate`).
const BFD_NPC_TWILIGHT_LORD_KELRIS: u32 = 4832;
/// Hardcoded in `OnObjectCreate` (/140).
const BFD_GO_SHRINE_OF_GELIHAST: u32 = 103_015;
const BFD_GO_ALTAR_OF_THE_DEEPS: u32 = 103_016;
/// `Summoned Demon` visual cast on wave spawns.
const BFD_SPELL_SUMMONED_DEMON_VISUAL: u32 = 7741;
/// `TEMPSUMMON_DEAD_DESPAWN` ; same kind value as
/// `RFD_TEMPSUMMON_DEAD_DESPAWN` / `SCH_TEMPSUMMON_DEAD_DESPAWN`.
const BFD_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
/// `INTERACTION_DISTANCE` ; same value as
/// `WC_INTERACTION_DISTANCE` / `MAR_INTERACTION_DISTANCE`.
const BFD_INTERACTION_DISTANCE: f32 = 5.0;

/// One `Locations` row.
#[derive(Clone, Copy, Debug)]
struct BfdSpawnLocation {
    x: f32,
    y: f32,
    z: f32,
    o: f32,
}

/// `aSpawnLocations`.
const BFD_SPAWN_LOCATIONS: [BfdSpawnLocation; 6] = [
    BfdSpawnLocation {
        x: -768.949,
        y: -174.413,
        z: -25.87,
        o: 3.09,
    },
    BfdSpawnLocation {
        x: -768.888,
        y: -164.238,
        z: -25.87,
        o: 3.09,
    },
    BfdSpawnLocation {
        x: -768.951,
        y: -153.911,
        z: -25.88,
        o: 3.09,
    },
    BfdSpawnLocation {
        x: -867.782,
        y: -174.352,
        z: -25.87,
        o: 6.27,
    },
    BfdSpawnLocation {
        x: -867.875,
        y: -164.089,
        z: -25.87,
        o: 6.27,
    },
    BfdSpawnLocation {
        x: -867.859,
        y: -153.927,
        z: -25.88,
        o: 6.27,
    },
];

/// One `PosCount` row.
#[derive(Clone, Copy, Debug)]
struct BfdPosCount {
    count: u8,
    summon_position: u8,
}

/// One `SummonInformation` row.
#[derive(Clone, Copy, Debug)]
struct BfdSummonInfo {
    wave_index: u8,
    npc_entry: u32,
    slots: [BfdPosCount; 3],
}

/// `aWaveSummonInformation`.
const BFD_WAVE_SUMMON_INFORMATION: [BfdSummonInfo; 7] = [
    BfdSummonInfo {
        wave_index: 0,
        npc_entry: BFD_NPC_AKUMAI_SNAPJAW,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 0,
            },
            BfdPosCount {
                count: 1,
                summon_position: 1,
            },
            BfdPosCount {
                count: 1,
                summon_position: 5,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 0,
        npc_entry: BFD_NPC_AKUMAI_SNAPJAW,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 4,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 1,
        npc_entry: BFD_NPC_AKUMAI_SERVANT,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 1,
            },
            BfdPosCount {
                count: 1,
                summon_position: 4,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 2,
        npc_entry: BFD_NPC_MURKSHALLOW_SNAPCLAW,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 0,
            },
            BfdPosCount {
                count: 1,
                summon_position: 2,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 2,
        npc_entry: BFD_NPC_MURKSHALLOW_SNAPCLAW,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 3,
            },
            BfdPosCount {
                count: 1,
                summon_position: 4,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 3,
        npc_entry: BFD_NPC_MURKSHALLOW_SOFTSHELL,
        slots: [
            BfdPosCount {
                count: 2,
                summon_position: 0,
            },
            BfdPosCount {
                count: 1,
                summon_position: 1,
            },
            BfdPosCount {
                count: 1,
                summon_position: 2,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 3,
        npc_entry: BFD_NPC_MURKSHALLOW_SOFTSHELL,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 3,
            },
            BfdPosCount {
                count: 1,
                summon_position: 4,
            },
            BfdPosCount {
                count: 2,
                summon_position: 5,
            },
        ],
    },
];

// encounter / data fields.
const SM_MAX_ENCOUNTER: usize = 2;
const SM_TYPE_MOGRAINE_AND_WHITE_EVENT: u32 = 1;
const SM_TYPE_ASHBRINGER_EVENT: u32 = 2;
const SM_DATA_MOGRAINE: u32 = 2;
const SM_DATA_WHITEMANE: u32 = 3;
const SM_DATA_DOOR_WHITEMANE: u32 = 4;
pub(crate) const SM_DATA_VORREL: u32 = 5;
const SM_DATA_DOOR_CHAPEL: u32 = 6;

// `AshbringerEventMisc` NPC entries referenced by the instance overrides.
const SM_NPC_SCARLET_SORCERER: u32 = 4294;
const SM_NPC_SCARLET_MYRIDON: u32 = 4295;
const SM_NPC_SCARLET_DEFENDER: u32 = 4298;
const SM_NPC_SCARLET_CHAPLAIN: u32 = 4299;
const SM_NPC_SCARLET_WIZARD: u32 = 4300;
const SM_NPC_SCARLET_CENTURION: u32 = 4301;
const SM_NPC_SCARLET_CHAMPION: u32 = 4302;
const SM_NPC_SCARLET_ABBOT: u32 = 4303;
const SM_NPC_SCARLET_MONK: u32 = 4540;
const SM_NPC_FAIRBANKS: u32 = 4542;
const SM_NPC_COMMANDER_MOGRAINE: u32 = 3976;
const SM_NPC_INQUISITOR_WHITEMANE: u32 = 3977;
const SM_NPC_HIGHLORD_MOGRAINE: u32 = 16062;
pub(crate) const SM_NPC_VORREL_SENGUTZ: u32 = 3981;

// `AshbringerEventMisc` gameobjects referenced by the instance overrides.
const SM_GO_CHAPEL_DOOR: u32 = 104_591;
const SM_GO_HIGH_INQUISITOR_DOOR: u32 = 104_600;

// Broadcast texts referenced by the instance overrides.
const SM_SAY_COMMANDER1: i32 = 12390;
const SM_SAY_COMMANDER2: i32 = 12470;
const SM_SAY_COMMANDER3: i32 = 12472;
const SM_SAY_ASHBRINGER1: i32 = 12469;
const SM_SAY_ASHBRINGER2: i32 = 12471;
const SM_SAY_ASHBRINGER3: i32 = 12473;
const SM_YELL_WHITEMANE: i32 = 2973;

// Spells cast by the instance script itself.
const SM_SPELL_FORGIVENESS: u32 = 28697;
// `SPELL_AB_EFFECT_000`: the Corrupted Ashbringer proc
// that triggers the apparition event.
pub(crate) const SM_SPELL_AB_EFFECT: u32 = 28441;
const SM_SPELL_MOGRAINE_COMETH_DND: u32 = 28688;

// `STAGE_MOGRAINE_*` (`AshbringerEventMisc`); note `DONE` here is 4,
// not the `EncounterState::DONE` (3) used by the Ashbringer arm.
const SM_STAGE_MOGRAINE_NOT_STARTED: u32 = 0;
const SM_STAGE_MOGRAINE_IN_PROGRESS: u32 = 1;
const SM_STAGE_MOGRAINE_DIED_ONCE: u32 = 2;
const SM_STAGE_MOGRAINE_REVIVED: u32 = 3;
const SM_STAGE_MOGRAINE_DONE: u32 = 4;

// `eEvents` (`EventMap` ids for the Ashbringer apparition).
const SM_EVENT_KNEEL: u32 = 1;
const SM_EVENT_TALK1: u32 = 2;
const SM_EVENT_SUMMON: u32 = 3;
const SM_EVENT_TALK2: u32 = 4;
const SM_EVENT_STAND: u32 = 5;
const SM_EVENT_TALK3: u32 = 6;
const SM_EVENT_TALK4: u32 = 7;
const SM_EVENT_SECOND_DOUBT: u32 = 8;
const SM_EVENT_POINT: u32 = 9;
const SM_EVENT_ROAR: u32 = 10;
const SM_EVENT_TALK5: u32 = 11;
const SM_EVENT_SPELL: u32 = 12;
const SM_EVENT_FORGIVEN: u32 = 13;
const SM_EVENT_DESPAWN: u32 = 14;

// `MOVE_PATHFINDING` / `MOVE_RUN_MODE` ; same bits as
// `motion.rs` (mirrors `ZF_MOVE_*`).
const SM_MOVE_PATHFINDING: u32 = 0x001;
const SM_MOVE_RUN_MODE: u32 = 0x004;

// `TEMPSUMMON_TIMED_DESPAWN`.
const SM_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;

// `EMOTE_STATE_STAND` for `HandleEmoteCommand`.
const SM_EMOTE_STATE_STAND: u32 = 26;
// `Emote` enum (`SharedDefines.h:477,494,513`) for `HandleEmote`.
const SM_EMOTE_ONESHOT_QUESTION: u32 = 6;
const SM_EMOTE_ONESHOT_POINT: u32 = 25;
const SM_EMOTE_ONESHOT_BATTLEROAR: u32 = 53;
// `MODEL_HIGHLORD_MOGRAINE` (`instance_scarlet_monastery.cpp:63`).
const SM_MODEL_HIGHLORD_MOGRAINE: u32 = 16_180;

// Mechanical transcription of /
// (`eastern_kingdoms/stranglethorn_vale/zulgurub/`) for `content.rs`.
// Shape mirrors the `ShadowfangKeepState` exemplar: module consts,
// `ZulGurubState` + `new` (mirrors `Initialize`), one
// `impl Map` method per C++ override. `DONE`/`IN_PROGRESS` already
// exist in `content.rs` and are not redefined. Accessors
// (`zul_gurub` / `zul_gurub_mut`), `InstanceState` / `InstanceKind`
// variants and `instance_*` dispatchers are left to the integrator.

// enums.
const ZG_MAX_ENCOUNTER: usize = 13;
// `EncounterState::SPECIAL` ; `content.rs`
// only defines `DONE`/`IN_PROGRESS`.
const ZG_SPECIAL: u32 = 4;
const ZG_TYPE_HAKKAR_POWER: u32 = 0;
pub(crate) const ZG_TYPE_ARLOKK: u32 = 1;
pub(crate) const ZG_TYPE_JEKLIK: u32 = 2;
pub(crate) const ZG_TYPE_VENOXIS: u32 = 3;
pub(crate) const ZG_TYPE_MARLI: u32 = 4;
pub(crate) const ZG_TYPE_OHGAN: u32 = 5;
pub(crate) const ZG_TYPE_THEKAL: u32 = 6;
const ZG_TYPE_THEKAL_DEATH_TIME: u32 = 7;
const ZG_TYPE_THEKAL_REZ_TIME: u32 = 8;
pub(crate) const ZG_TYPE_HAKKAR: u32 = 9;
pub(crate) const ZG_TYPE_RANDOM_BOSS: u32 = 10;
pub(crate) const ZG_TYPE_JINDO: u32 = 11;
pub(crate) const ZG_TYPE_GAHZRANKA: u32 = 12;
pub(crate) const ZG_DATA_JINDO: u32 = 13;
const ZG_DATA_LORKHAN: u32 = 14;
const ZG_DATA_THEKAL: u32 = 15;
const ZG_DATA_ZATH: u32 = 16;
const ZG_DATA_HAKKAR: u32 = 17;
pub(crate) const ZG_DATA_GAHZRANKA: u32 = 18;
const ZG_DATA_THEKAL_NEED_REZ: u32 = 19;
const ZG_SPELL_THEKAL_RESURRECTION: u32 = 24_173;
const ZG_SPELL_HAKKAR_POWER: u32 = 24_692;
const ZG_NPC_LORKHAN: u32 = 11_347;
const ZG_NPC_ZATH: u32 = 11_348;
const ZG_NPC_THEKAL: u32 = 14_509;
const ZG_NPC_JINDO: u32 = 11_380;
// Edge-boss rolls (`instance_zulgurub.cpp:27-30`).
const ZG_BOSS_GRILEK: u32 = 15_082;
const ZG_BOSS_HAZZARAH: u32 = 15_083;
const ZG_BOSS_RENATAKI: u32 = 15_084;
const ZG_BOSS_WUSHOOLAY: u32 = 15_085;
const ZG_NPC_HAKKAR: u32 = 14_834;
const ZG_NPC_VENOXIS: u32 = 14_507;
pub(crate) const ZG_NPC_ARLOKK: u32 = 14_515;
const ZG_NPC_MARLI: u32 = 14_510;
const ZG_NPC_RAZZASHI_SKITTERER: u32 = 14_880;
const ZG_NPC_RAZZASHI_VENOMBROOD: u32 = 14_532;
const ZG_NPC_HAKARI_SHADOWCASTER: u32 = 11_338;
const ZG_NPC_RAZZASHI_BROODWIDOW: u32 = 11_370;
const ZG_NPC_GAHZRANKA: u32 = 15_114;
pub(crate) const ZG_NPC_JEKLIK: u32 = 14_517;
const ZG_NPC_NIGHTMARE_ILLUSION: u32 = 15_163;

// encounters.
pub(crate) const ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR: u32 = 0;
pub(crate) const ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS: u32 = 1;
pub(crate) const ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS: u32 = 2;
const ULD_ULDAMAN_MAX_ENCOUNTER: u32 = 3;
// data fields.
const ULD_DATA_KEEPERS_ALTAR: u32 = 10;
const ULD_DATA_ANCIENT_DOOR: u32 = 11;
const ULD_DATA_ARCHAEDAS_ALTAR: u32 = 12;
// gameobjects.
const ULD_GO_ALTAR_ARCHAEDAS: u32 = 133_234;
const ULD_GO_ALTAR_KEEPERS: u32 = 130_511;
const ULD_GO_IRONAYA_SEAL_DOOR: u32 = 124_372;
const ULD_GO_ARCHAEDAS_TEMPLE_DOOR: u32 = 141_869;
const ULD_GO_ALTAR_OF_THE_KEEPER_TEMPLE_DOOR: u32 = 124_367;
const ULD_GO_ANCIENT_VAULT_DOOR: u32 = 124_369;
const ULD_GO_KEYSTONE: u32 = 124_371;
// creatures.
const ULD_NPC_ARCHAEDAS: u32 = 2748;
const ULD_NPC_STONE_KEEPER: u32 = 4857;
const ULD_NPC_EARTHEN_HALLSHAPER: u32 = 7077;
const ULD_NPC_EARTHEN_GUARDIAN: u32 = 7076;
const ULD_NPC_IRONAYA: u32 = 7228;
pub(crate) const ULD_NPC_EARTHEN_CUSTODIAN: u32 = 7309;
pub(crate) const ULD_NPC_VAULT_WARDER: u32 = 10_120;
// spells used by the instance script.
pub(crate) const ULD_SPELL_STONED: u32 = 10_255;
pub(crate) const ULD_SPELL_AWAKEN_EARTHEN_DWARF: u32 = 10_259;
pub(crate) const ULD_SPELL_ARCHAEDAS_AWAKEN: u32 = 10_347;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS`/`DONE` already exist there).
pub(crate) const ULD_NOT_STARTED: u32 = 0;
pub(crate) const ULD_FAIL: u32 = 2;
// `GO_FLAG_NO_INTERACT` / `GO_FLAG_INTERACT_COND`
// ; same set/clear-through-`GAMEOBJECT_FLAGS`
// pattern as `RFD_GO_FLAG_NO_INTERACT`.
const ULD_GO_FLAG_NO_INTERACT: u32 = 0x10;
pub(crate) const ULD_GO_FLAG_INTERACT_COND: u32 = 0x04;
// `UNIT_FLAG_IMMUNE_TO_PLAYER` / `UNIT_FLAG_IMMUNE_TO_NPC` /
// `UNIT_FLAG_NOT_SELECTABLE` ; read-modify-write
// through `UNIT_FIELD_FLAGS` (no flag helper on `Map`).
pub(crate) const ULD_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
pub(crate) const ULD_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
pub(crate) const ULD_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
/// Frozen-stone bitmask used by `SetFrozenState` / `RespawnMinion` checks.
pub(crate) const ULD_UNIT_FLAG_FROZEN: u32 =
    ULD_UNIT_FLAG_IMMUNE_TO_PLAYER | ULD_UNIT_FLAG_IMMUNE_TO_NPC | ULD_UNIT_FLAG_NOT_SELECTABLE;

// TYPE_ fields. Obsolete ACID-handled types 1-3
// (`TYPE_ATALARION_OBSOLET`, `TYPE_PROTECTORS_OBS`, `TYPE_JAMMALAN_OBS`)
// are never referenced by the script and are dropped.
const ST_TYPE_SECRET_CIRCLE: u32 = 4;
const ST_TYPE_PROTECTORS: u32 = 5;
const ST_TYPE_JAMMALAN: u32 = 6;
const ST_TYPE_MALFURION: u32 = 7;
const ST_TYPE_AVATAR: u32 = 8;
const ST_TYPE_ERANIKUS: u32 = 9;
const ST_TYPE_ETERNAL_FLAME: u32 = 10;
// encounter size.
const ST_MAX_ENCOUNTER: usize = 6;
// statue count.
const ST_MAX_STATUES: u32 = 6;
// NPC entries.
const ST_NPC_ATALARION: u32 = 8580;
const ST_NPC_DREAMSCYTH: u32 = 5721;
const ST_NPC_WEAVER: u32 = 5720;
const ST_NPC_JAMMALAN: u32 = 5710;
const ST_NPC_AVATAR_OF_HAKKAR: u32 = 8443;
const ST_NPC_SHADE_OF_ERANIKUS: u32 = 5709;
const ST_NPC_ZOLO: u32 = 5712;
const ST_NPC_GASHER: u32 = 5713;
const ST_NPC_LORO: u32 = 5714;
const ST_NPC_HUKKU: u32 = 5715;
const ST_NPC_ZULLOR: u32 = 5716;
const ST_NPC_MIJAN: u32 = 5717;
const ST_NPC_SHADE_OF_HAKKAR: u32 = 8440;
// Jammalain-hall wave mobs (inline literals there).
const ST_NPC_MUMMIFIED_ATALAI: u32 = 5263;
const ST_NPC_ATALAI_DEATHWALKER: u32 = 5271;
const ST_NPC_ATALAI_HIGH_PRIEST: u32 = 5273;
// Eranikus-hall wave mobs (inline literals there).
const ST_NPC_NIGHTMARE_SCALEBANE: u32 = 5277;
const ST_NPC_NIGHTMARE_WYRMKIN: u32 = 5280;
const ST_NPC_NIGHTMARE_WHELP: u32 = 8319;
const ST_NPC_NIGHTMARE_WANDERER: u32 = 5283;
// GO entries.
const ST_GO_IDOL_OF_HAKKAR: u32 = 148_838;
const ST_GO_ATALAI_STATUE_1: u32 = 148_830;
const ST_GO_ATALAI_STATUE_2: u32 = 148_831;
const ST_GO_ATALAI_STATUE_3: u32 = 148_832;
const ST_GO_ATALAI_STATUE_4: u32 = 148_833;
const ST_GO_ATALAI_STATUE_5: u32 = 148_834;
const ST_GO_ATALAI_STATUE_6: u32 = 148_835;
const ST_GO_ATALAI_LIGHT: u32 = 148_883;
const ST_GO_ATALAI_LIGHT_BIG: u32 = 148_937;
const ST_GO_ATALAI_TRAP_1: u32 = 177_484;
const ST_GO_ATALAI_TRAP_2: u32 = 177_485;
const ST_GO_ATALAI_TRAP_3: u32 = 148_837;
const ST_GO_JAMMALAN_BARRIER: u32 = 149_431;
// script texts.
const ST_SAY_JAMMALAN_INTRO: i32 = 4490;
const ST_SAY_DREAMSCYTHE_INTRO: i32 = 4364;
const ST_SAY_DREAMSCYTHE_AGGRO: i32 = 6220;
const ST_SAY_ATALALARION_AGGRO: i32 = 6216;
const ST_SAY_ATALALARION_SPAWN: i32 = 4485;
// `EncounterState` values with no `content.rs`
// home yet (`IN_PROGRESS`/`DONE` already exist there).
const ST_NOT_STARTED: u32 = 0;
const ST_SPECIAL: u32 = 4;
/// `GO_FLAG_NO_INTERACT` ; same set/clear-
/// through-`GAMEOBJECT_FLAGS` pattern as `RFD_GO_FLAG_NO_INTERACT`.
const ST_GO_FLAG_NO_INTERACT: u32 = 0x10;
/// `UNIT_FLAG_SPAWNING`.
const ST_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
/// `UNIT_FLAG_IMMUNE_TO_NPC`.
const ST_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
/// `UNIT_FLAG_NOT_SELECTABLE`.
pub(crate) const ST_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
/// `UNIT_STAND_STATE_SLEEP` ; `STAND` reuses the
/// existing `STAND_STATE_STAND` in `content.rs`.
const ST_STAND_STATE_SLEEP: u8 = 3;
/// `INTERACTION_DISTANCE` ; same value as
/// `WC_INTERACTION_DISTANCE` / `MAR_INTERACTION_DISTANCE`.
const ST_INTERACTION_DISTANCE: f32 = 5.0;
/// Required statue activation order (`m_atalaiStatueEntries`).
const ST_ATALAI_STATUE_ORDER: [u32; 6] = [
    ST_GO_ATALAI_STATUE_1,
    ST_GO_ATALAI_STATUE_2,
    ST_GO_ATALAI_STATUE_3,
    ST_GO_ATALAI_STATUE_4,
    ST_GO_ATALAI_STATUE_5,
    ST_GO_ATALAI_STATUE_6,
];

// (`kalimdor/silithus/ruins_of_ahnqiraj/`) for
// `RuinsOfAhnqirajState` + `new` (mirrors `Initialize`),
// one `impl Map` method per C++ override. `DONE`/`IN_PROGRESS` already
// exist in `content.rs` and are not redefined. Accessors
// (`ruins_of_ahnqiraj` / `ruins_of_ahnqiraj_mut`), `InstanceState` /
// `InstanceKind` variants and `instance_*` dispatchers are left to the

// enums.
const AQ20_MAX_ENCOUNTER: usize = 7;
pub(crate) const AQ20_TYPE_KURINNAXX: u32 = 0;
const AQ20_TYPE_GENERAL_ANDOROV: u32 = 1;
const AQ20_TYPE_RAJAXX: u32 = 2;
pub(crate) const AQ20_TYPE_BURU: u32 = 3;
pub(crate) const AQ20_TYPE_MOAM: u32 = 4;
pub(crate) const AQ20_TYPE_AYAMISS: u32 = 5;
pub(crate) const AQ20_TYPE_OSSIRIAN: u32 = 6;
pub(crate) const AQ20_TYPE_QIRAJI_GLADIATOR: u32 = 8;
const AQ20_DATA_KURINNAXX: u32 = 0;
const AQ20_DATA_RAJAXX: u32 = 1;
pub(crate) const AQ20_DATA_BURU: u32 = 2;
const AQ20_DATA_AYAMISS: u32 = 3;
const AQ20_DATA_MOAM: u32 = 4;
const AQ20_DATA_OSSIRIAN: u32 = 5;
const AQ20_DATA_ANDOROV: u32 = 6;
const AQ20_DATA_QEEZ: u32 = 7;
const AQ20_DATA_TUUBID: u32 = 8;
const AQ20_DATA_DRENN: u32 = 9;
const AQ20_DATA_XURREM: u32 = 10;
const AQ20_DATA_YEGGETH: u32 = 11;
const AQ20_DATA_PAKKON: u32 = 12;
const AQ20_DATA_ZERRAN: u32 = 13;
const AQ20_DATA_YEGGETH_SHIELD: u32 = 16;
const AQ20_NPC_MOAM: u32 = 15_340;
/// `OBJ_LARGE_OBSIDIAN_CHUNK` 181069 / `OBJ_SMALL_OBSIDIAN_CHUNK`
/// 181068 (header lines 50-51): `JustDied` obsidian summons.
pub(crate) const AQ20_GO_LARGE_OBSIDIAN_CHUNK: u32 = 181_069;
pub(crate) const AQ20_GO_SMALL_OBSIDIAN_CHUNK: u32 = 181_068;
const AQ20_NPC_AYAMISS: u32 = 15_369;
pub(crate) const AQ20_NPC_OSSIRIAN: u32 = 15_339;
const AQ20_NPC_BURU: u32 = 15_370;
const AQ20_NPC_RAJAXX: u32 = 15_341;
const AQ20_NPC_SWARMGUARD_NEEDLER: u32 = 15_344;
const AQ20_NPC_KURINNAXX: u32 = 15_348;
const AQ20_NPC_COLONEL_ZERRAN: u32 = 15_385;
const AQ20_NPC_MAJOR_YEGGETH: u32 = 15_386;
const AQ20_NPC_QIRAJI_WARRIOR: u32 = 15_387;
const AQ20_NPC_MAJOR_PAKKON: u32 = 15_388;
const AQ20_NPC_CAPTAIN_DRENN: u32 = 15_389;
const AQ20_GO_AQ_DOOR: u32 = 176_149;
const AQ20_ANDOROV_DB_GUID: u32 = 301_311;
const AQ20_GO_OSSIAN_CRYSTAL: u32 = 180_619;
// `CrystalSpawn` (`ruins_of_ahnqiraj.h:101-111`; central spawn first).
const AQ20_CRYSTAL_SPAWN: [[f32; 3]; 11] = [
    [-9_407.164, 1_959.241, 85.559],
    [-9_357.932, 1_930.597, 85.556_2],
    [-9_383.113, 2_011.043, 85.556_4],
    [-9_243.36, 1_979.04, 85.556],
    [-9_281.68, 1_886.66, 85.555_8],
    [-9_241.8, 1_806.39, 85.555_7],
    [-9_366.78, 1_781.76, 85.556_1],
    [-9_297.669, 1_747.256, 85.556_6],
    [-9_430.37, 1_786.86, 85.557],
    [-9_187.088, 1_940.501, 85.556_4],
    [-9_406.73, 1_863.13, 85.555_8],
];
const AQ20_NPC_CAPTAIN_XURREM: u32 = 15_390;
pub(crate) const AQ20_NPC_CAPTAIN_TUUBID: u32 = 15_392;
const AQ20_NPC_CAPTAIN_QEEZ: u32 = 15_391;
const AQ20_NPC_KALDOREI_ELITE: u32 = 15_473;
const AQ20_NPC_GENERAL_ANDOROV: u32 = 15_471;
// `ANDOROV_START_SCRIPT`.
const AQ20_ANDOROV_START_SCRIPT: u32 = 154_710;
// `AQ_RESPAWN_15_MINUTES` / `AQ_RESPAWN_FOUR_DAYS`
// (`ruins_of_ahnqiraj.h:189-190`, non-`DEBUG_MODE`).
const AQ20_RESPAWN_15_MINUTES: u32 = 900;
pub(crate) const AQ20_RESPAWN_FOUR_DAYS: u32 = 345_600;
// `EncounterState` values with no `content.rs`
// home yet (`IN_PROGRESS`/`DONE` already exist there).
pub(crate) const AQ20_NOT_STARTED: u32 = 0;
pub(crate) const AQ20_FAIL: u32 = 2;
const AQ20_SPECIAL: u32 = 4;
// `UNIT_FLAG_IMMUNE_TO_NPC` ; set/clear goes
// through `UNIT_FIELD_FLAGS` with the existing field helpers (no flag
// helper on `Map`), same pattern as `ULD_UNIT_FLAG_IMMUNE_TO_NPC`.
const AQ20_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
// `UNIT_NPC_FLAG_GOSSIP` / `UNIT_NPC_FLAG_VENDOR`
// (`/655`); same read-modify-write pattern through
// `UNIT_NPC_FLAGS`.
const AQ20_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
const AQ20_UNIT_NPC_FLAG_VENDOR: u32 = 0x04;

// encounter types.
pub(crate) const MC_TYPE_SULFURON: u32 = 0;
pub(crate) const MC_TYPE_GEDDON: u32 = 1;
pub(crate) const MC_TYPE_SHAZZRAH: u32 = 2;
pub(crate) const MC_TYPE_GOLEMAGG: u32 = 3;
pub(crate) const MC_TYPE_GARR: u32 = 4;
pub(crate) const MC_TYPE_MAGMADAR: u32 = 5;
pub(crate) const MC_TYPE_GEHENNAS: u32 = 6;
pub(crate) const MC_TYPE_LUCIFRON: u32 = 7;
pub(crate) const MC_TYPE_MAJORDOMO: u32 = 8;
pub(crate) const MC_TYPE_RAGNAROS: u32 = 9;
// : `INSTANCE_MC_MAX_ENCOUNTER`.
const MC_INSTANCE_MC_MAX_ENCOUNTER: usize = 10;
// data fields (`DATA_BOSSES_DEAD_CHECK` is commented
// out in the header; no const emitted).
const MC_DATA_SULFURON: u32 = 11;
pub(crate) const MC_DATA_GOLEMAGG: u32 = 12;
pub(crate) const MC_DATA_GARR: u32 = 13;
const MC_DATA_MAJORDOMO: u32 = 14;
pub(crate) const MC_DATA_RUNE_ACTIVE_0: u32 = 16;
pub(crate) const MC_DATA_RUNE_ACTIVE_1: u32 = 17;
pub(crate) const MC_DATA_RUNE_ACTIVE_2: u32 = 18;
pub(crate) const MC_DATA_RUNE_ACTIVE_3: u32 = 19;
pub(crate) const MC_DATA_RUNE_ACTIVE_4: u32 = 20;
pub(crate) const MC_DATA_RUNE_ACTIVE_5: u32 = 21;
pub(crate) const MC_DATA_RUNE_ACTIVE_6: u32 = 22;
pub(crate) const MC_DATA_DOMO_SPAWNED: u32 = 23;
// `go_rune_MC` (instance cpp): Majordomo text,
// summon kinds, crash-recovery field writes.
pub(crate) const MC_SAY_RUNES_DESTROYED: i32 = 7_566;
pub(crate) const MC_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
pub(crate) const MC_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
// `UNIT_FLAG_PET_RENAME | UNIT_FLAG_IMMUNE_TO_PLAYER
// | UNIT_FLAG_IN_COMBAT`.
pub(crate) const MC_DOMO_RECOVERY_FLAGS: u32 = 0x10 | 0x100 | 0x0008_0000;
// `UNIT_NPC_FLAG_GOSSIP`.
pub(crate) const MC_UNIT_NPC_FLAG_GOSSIP: u32 = 0x1;
// creatures referenced by the instance overrides.
// Dropped header NPCs (ii, S19e; `instance_molten_core.cpp:26`): their
// create arms would only store a never-read GUID: LUCIFRON 12118,
// MAGMADAR 11982, GEHENNAS 12259, GEDDON 12056, SHAZZRAH 12264,
// RAGNAROS 11502.
const MC_NPC_SULFURON: u32 = 12_098;
const MC_NPC_GOLEMAGG: u32 = 11_988;
const MC_NPC_GARR: u32 = 12_057;
pub(crate) const MC_NPC_MAJORDOMO: u32 = 12_018;
const MC_NPC_FLAMEWAKER: u32 = 11_661;
const MC_NPC_FLAMEWAKER_PRIEST: u32 = 11_662;
const MC_NPC_FLAMEWAKER_PROTECTOR: u32 = 12_119;
pub(crate) const MC_NPC_FLAMEWAKER_HEALER: u32 = 11_663;
pub(crate) const MC_NPC_FLAMEWAKER_ELITE: u32 = 11_664;
pub(crate) const MC_NPC_CORE_HOUND: u32 = 11_671;
const MC_NPC_ANCIENT_CORE_HOUND: u32 = 11_673;
pub(crate) const MC_NPC_CORE_RAGER: u32 = 11_672;
pub(crate) const MC_NPC_FIRESWORN: u32 = 12_099;
const MC_NPC_LAVA_SURGER: u32 = 12_101;
const MC_NPC_LAVA_SPAWN: u32 = 12_265;
// gameobjects referenced by the instance overrides.
const MC_RUNE_SULFURON: u32 = 176_951;
const MC_RUNE_GEDDON: u32 = 176_952;
const MC_RUNE_SHAZZRAH: u32 = 176_953;
const MC_RUNE_GOLEMAGG: u32 = 176_954;
const MC_RUNE_GARR: u32 = 176_955;
const MC_RUNE_MAGMADAR: u32 = 176_956;
const MC_RUNE_GEHENNAS: u32 = 176_957;
const MC_RUNE_MAJORDOMO: u32 = 179_703;
const MC_GO_HOT_COALS: u32 = 177_000;
// Rune fire-anim gameobjects, hardcoded in `Update` ,
// indexed by rune slot (SULFURON..GEHENNAS).
const MC_GO_RUNE_FIRE_ANIM: [u32; 7] = [
    178_187, 178_188, 178_189, 178_190, 178_191, 178_192, 178_193,
];
// : `MAX_LAVA_SPAWNS`.
const MC_MAX_LAVA_SPAWNS: usize = 18;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS`/`DONE` already exist there).
pub(crate) const MC_NOT_STARTED: u32 = 0;
const MC_SPECIAL: u32 = 4;
// `GO_FLAG_IN_USE` ; set through
// `GAMEOBJECT_FLAGS` (no flag helper on `Map`).
pub(crate) const MC_GO_FLAG_IN_USE: u32 = 0x01;

// `instance_blackrock_spire` class only). Shape mirrors
// the `ShadowfangKeepState` exemplar: module consts, `BlackrockSpireState` +
// `new` (mirrors `Initialize`), one `impl Map` method per C++
// override. `DONE`/`IN_PROGRESS`/`GO_STATE_ACTIVE`/`GO_STATE_READY` already
// exist in `content.rs` and are not redefined. Accessors
// (`blackrock_spire` / `blackrock_spire_mut`), `InstanceState` /
// `InstanceKind` variants and `instance_*` dispatchers are left to the
// `InstanceKind::BlackrockSpire`.

// TYPE_ fields.
pub(crate) const BRS_TYPE_ROOM_EVENT: u32 = 0;
const BRS_TYPE_EMBERSEER: u32 = 1;
const BRS_TYPE_FLAMEWREATH: u32 = 2; // Only summon once per instance
const BRS_TYPE_STADIUM: u32 = 3;
const BRS_TYPE_VALTHALAK: u32 = 4; // Only summon once per instance
const BRS_TYPE_EVENT_DOOR_UBRS: u32 = 5; // UBRS door event
const BRS_TYPE_SOLAKAR: u32 = 6; // Rookery event
const BRS_TYPE_DRAKKISATH: u32 = 7;
const BRS_MAX_ENCOUNTER: usize = 8;
const BRS_MAX_ROOMS: usize = 7;
const BRS_MAX_STADIUM_WAVES: u32 = 7;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS`/`DONE` already exist there).
const BRS_NOT_STARTED: u32 = 0;
const BRS_FAIL: u32 = 2;
// NPC entries. Dropped (S19e): `NPC_BANNOK_GRIMAXE` is only an
// `UpdateEntry` target (recorded deviation, no helper on `Map`) and
// `NPC_BLACKHAND_INCANCERATOR` only feeds `GetIncanceratorGUIDList`,
// which has no `Map` dispatcher and no callers (ii).
const BRS_NPC_SCARSHIELD_INFILTRATOR: u32 = 10_299;
const BRS_NPC_BLACKHAND_SUMMONER: u32 = 9818;
const BRS_NPC_BLACKHAND_VETERAN: u32 = 9819;
const BRS_NPC_BLACKHAND_ELITE: u32 = 10_317;
const BRS_NPC_LORD_VICTOR_NEFARIUS: u32 = 10_162;
const BRS_NPC_REND_BLACKHAND: u32 = 10_429;
const BRS_NPC_GYTH: u32 = 10_339;
const BRS_NPC_SOLAKAR: u32 = 10_264;
const BRS_NPC_ROOKERY_GUARDIAN: u32 = 10_258;
const BRS_NPC_ROOKERY_HATCHER: u32 = 10_683;
const BRS_NPC_DRAKKISATH: u32 = 10_363;
const BRS_NPC_THE_BEAST: u32 = 10_430;
const BRS_NPC_CHROMATIC_WHELP: u32 = 10_442; // Gyth arena event
const BRS_NPC_CHROMATIC_DRAGON: u32 = 10_447;
const BRS_NPC_BLACKHAND_HANDLER: u32 = 10_742;
const BRS_NPC_FIREBRAND_GRUNT: u32 = 9259;
// gameobjects. `GO_DOORS` (175_705) is dropped: the
// only stores it and the header leaves it to a boss script
// that does not exist in this. `GO_FATHER_FLAME` (175_245) is dropped:
// the stores it but only reads it in commented-out code.
// `GO_ROOKERY_EGG` (175_124) is dropped with its list (see below).
const BRS_GO_EMBERSEER_IN: u32 = 175_244;
const BRS_GO_EMBERSEER_OUT: u32 = 175_153;
const BRS_GO_GYTH_ENTRY_DOOR: u32 = 164_726;
const BRS_GO_GYTH_COMBAT_DOOR: u32 = 175_185;
const BRS_GO_GYTH_EXIT_DOOR: u32 = 175_186;
const BRS_GO_DRAKKISATH_DOOR1: u32 = 175_946;
const BRS_GO_DRAKKISATH_DOOR2: u32 = 175_947;
const BRS_GO_BLACKROCK_ALTAR: u32 = 175_706;
const BRS_GO_ROOM_7_RUNE: u32 = 175_194;
const BRS_GO_ROOM_3_RUNE: u32 = 175_195;
const BRS_GO_ROOM_6_RUNE: u32 = 175_196;
const BRS_GO_ROOM_1_RUNE: u32 = 175_197;
const BRS_GO_ROOM_5_RUNE: u32 = 175_198;
const BRS_GO_ROOM_2_RUNE: u32 = 175_199;
const BRS_GO_ROOM_4_RUNE: u32 = 175_200;
const BRS_GO_DOOR_URBS: u32 = 164_725;
const BRS_GO_BRAZIER01: u32 = 175_528;
const BRS_GO_BRAZIER02: u32 = 175_529;
const BRS_GO_BRAZIER03: u32 = 175_530;
const BRS_GO_BRAZIER04: u32 = 175_531;
const BRS_GO_BRAZIER05: u32 = 175_532;
const BRS_GO_BRAZIER06: u32 = 175_533;
// `TEMPSUMMON_DEAD_DESPAWN` ; same kind value as
// `RFD_TEMPSUMMON_DEAD_DESPAWN` / `SCH_TEMPSUMMON_DEAD_DESPAWN` /
// `ZF_TEMPSUMMON_DEAD_DESPAWN`.
pub(crate) const BRS_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
// Script texts referenced by implemented arms . Dropped:
// `SAY_NEFARIUS_INTRO_1`:, `SAY_NEFARIUS_INTRO_2`:,
// `SAY_NEFARIUS_LOSE1`:, `SAY_REND_ATTACK`: — all are only
// `StartNextDialogueText` arguments (F6 dialogue runner below).
const BRS_SAY_NEFARIUS_INTRO_1: i32 = 5635;
const BRS_SAY_NEFARIUS_INTRO_2: i32 = 5640;
const BRS_SAY_NEFARIUS_LOSE1: i32 = 5709;
const BRS_SAY_REND_ATTACK: i32 = 5722;
const BRS_SAY_NEFARIUS_WARCHIEF: i32 = 5720;
const BRS_SAY_NEFARIUS_PACING: i32 = 5721;
const BRS_SAY_NEFARIUS_VICTORY: i32 = 5824;
const BRS_SAY_NEFARIUS_TAUNT1: i32 = 5665;
const BRS_SAY_NEFARIUS_TAUNT2: i32 = 5671;
const BRS_SAY_NEFARIUS_TAUNT3: i32 = 5666;
const BRS_SAY_NEFARIUS_TAUNT4: i32 = 5667;
const BRS_SAY_NEFARIUS_TAUNT5: i32 = 5668;
const BRS_SAY_NEFARIUS_TAUNT6: i32 = 5669;
const BRS_SAY_NEFARIUS_TAUNT7: i32 = 5664;
const BRS_SAY_NEFARIUS_TAUNT8: i32 = 5719;
const BRS_SAY_REND_TAUNT1: i32 = 5672;
const BRS_SAY_REND_TAUNT2: i32 = 5678;
const BRS_SAY_REND_TAUNT3: i32 = 5673;
const BRS_SAY_REND_TAUNT4: i32 = 5674;
// Local cpp enum.
const BRS_SAY_ROOKERY_EVENT_START: i32 = 5538;
// Stadium spectator entries (`aStadiumSpectators`).
const BRS_SPECTATOR_ENTRIES: [u32; 12] = [
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_ELITE,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_ELITE,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
];
// Stadium spectator spawn positions (x/y/z/o).
#[allow(clippy::approx_constant)] // Spawn-table literals
const BRS_SPECTATOR_SPAWNS: [[f32; 4]; 12] = [
    [163.320_9, -340.981_8, 111.021_6, 4.818_223],
    [164.247_1, -339.031_3, 111.036_8, 1.413_717],
    [161.124, -339.517_8, 111.038_1, 3.001_966],
    [162.504_5, -337.810_1, 111.036_7, 4.136_43],
    [160.989_6, -337.771_5, 111.036_8, 1.117_011],
    [161.834_7, -335.792_3, 111.035_2, 2.286_381],
    [113.972_6, -366.080_5, 116.919_5, 6.252_025],
    [112.724_5, -368.963_5, 116.930_7, 4.677_482],
    [110.575_7, -368.212_3, 116.927_8, 4.310_963],
    [109.334_3, -366.478_5, 116.926_1, 2.740_167],
    [110.133_1, -363.982_4, 116.927_2, 0.523_598_8],
    [111.997_1, -363.094_8, 116.929, 5.951_573],
];
// Stadium spectator target positions (x/y/z/o).
const BRS_SPECTATOR_TARGETS: [[f32; 4]; 12] = [
    [160.619, -395.826, 121.975_2, -1.502_597],
    [162.142_8, -395.117_5, 121.975_1, -1.677_53],
    [158.682_2, -395.709_7, 121.975_3, -1.787_977],
    [164.384, -395.378_7, 121.975_1, -1.502_597],
    [156.966_9, -395.218_8, 121.975_2, -1.678_662],
    [166.251_5, -395.036_6, 121.975, -1.791_467],
    [143.814, -396.709_2, 121.975_3, -1.401_36],
    [145.389_3, -396.195_9, 121.975_2, -1.419_479],
    [142.159_8, -396.028_4, 121.975_2, -1.661_444],
    [147.727_4, -396.304_2, 121.975_3, -1.401_36],
    [139.944_6, -396.727_7, 121.975_3, -1.428_414],
    [149.375_4, -395.749_7, 121.975_3, -1.714_769],
];
// Stadium positions (x/y/z/o): 0 dragons, 1 Gyth, 2 center,
// 3 Nefarius summon, 4 Rend summon, 5 Nefarius move, 6 Rend move.
#[allow(clippy::approx_constant)] // Spawn-table literals
const BRS_STADIUM_LOCS: [[f32; 4]; 7] = [
    [210.00, -420.30, 110.94, 3.14],
    [211.762, -397.58, 111.18, 4.74],
    [163.62, -420.33, 110.47, 0.0],
    [164.63, -444.04, 121.97, 3.22],
    [161.01, -443.73, 121.97, 6.26],
    [164.64, -443.30, 121.97, 1.61],
    [165.74, -466.46, 116.80, 0.0],
];
// Stadium wave composition (`aStadiumEventNpcs`).
const BRS_STADIUM_EVENT_NPCS: [[u32; 5]; 7] = [
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        0,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        0,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
        0,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
        0,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
    ],
];

//.
// `vmangos-rs/crates/mangos-map/src/content.rs`:
// module consts, `TempleOfAhnqirajState` + `new`
// (mirroring `Initialize`), and ONE `impl Map` block
// with `aq40_*` methods. NOT included here (integrator
// variant + `for_script("instance_temple_of_ahnqiraj")`
// arm, the `temple_of_ahnqiraj` /
// `temple_of_ahnqiraj_mut` accessors, or dispatcher
// `GO_STATE_READY`, and `STAND_STATE_STAND` already live
// in `content.rs` and are reused, not redefined.

// encounter fields.
pub(crate) const AQ40_TYPE_SKERAM: u32 = 0;
pub(crate) const AQ40_TYPE_SARTURA: u32 = 1;
pub(crate) const AQ40_TYPE_FANKRISS: u32 = 2;
pub(crate) const AQ40_TYPE_HUHURAN: u32 = 3;
pub(crate) const AQ40_TYPE_TWINS: u32 = 4;
pub(crate) const AQ40_TYPE_CTHUN: u32 = 5;
pub(crate) const AQ40_TYPE_BUG_TRIO: u32 = 6;
pub(crate) const AQ40_TYPE_VISCIDUS: u32 = 7;
pub(crate) const AQ40_TYPE_OURO: u32 = 8;
const AQ40_MAX_ENCOUNTER: usize = 10;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS` / `DONE` already exist there).
pub(crate) const AQ40_NOT_STARTED: u32 = 0;
pub(crate) const AQ40_FAIL: u32 = 2;
pub(crate) const AQ40_SPECIAL: u32 = 4;

// Creature entries referenced by the implemented methods
// (`OnCreatureCreate` storage arms for twin/eye/portal/
// yauj/vem/kri bosses are dropped: bosses re-resolve via
// `find_creature_by_entry`, Deadmines precedent).
const AQ40_NPC_ANUBISATH_SENTINEL: u32 = 15_264;
const AQ40_NPC_OBSIDIAN_ERADICATOR: u32 = 15_262;
const AQ40_NPC_QIRAJI_BRAINWASHER: u32 = 15_247;
const AQ40_NPC_VEKNISS_GUARDIAN: u32 = 15_233;
const AQ40_NPC_VEKNISS_WARRIOR: u32 = 15_230;
const AQ40_NPC_SARTURA_S_ROYAL_GUARD: u32 = 15_984;
const AQ40_NPC_VEKNISS_DRONE: u32 = 15_300;
const AQ40_NPC_VEKNISS_SOLDIER: u32 = 15_229;
const AQ40_NPC_VEKNISS_HIVE_CRAWLER: u32 = 15_240;
const AQ40_NPC_VEKNISS_WASP: u32 = 15_236;
const AQ40_NPC_QIRAJI_LASHER: u32 = 15_249;
const AQ40_NPC_VEKNISS_STINGER: u32 = 15_235;
const AQ40_NPC_ANUBISATH_DEFENDER: u32 = 15_277;
const AQ40_NPC_QIRAJI_SCARAB: u32 = 15_316;
const AQ40_NPC_QIRAJI_SCORPION: u32 = 15_317;
pub(crate) const AQ40_NPC_OURO_SCARAB: u32 = 15_718;
const AQ40_NPC_QIRAJI_MINDSLAYER: u32 = 15_246;
const AQ40_NPC_QIRAJI_SLAYER: u32 = 15_250;
const AQ40_NPC_QIRAJI_CHAMPION: u32 = 15_252;
const AQ40_NPC_ANUBISATH_WARDER: u32 = 15_311;
const AQ40_NPC_OBSIDIAN_NULLIFIER: u32 = 15_312;
const AQ40_NPC_MASTERS_EYE: u32 = 15_963;
const AQ40_NPC_CAELESTRASZ: u32 = 15_379;
const AQ40_NPC_BATTLEGUARD_SARTURA: u32 = 15_116;
pub(crate) const AQ40_NPC_OURO_SPAWNER: u32 = 15_957;
pub(crate) const AQ40_NPC_CTHUN: u32 = 15_727;

// Gameobject entries read by the implemented methods.
pub(crate) const AQ40_GO_SKERAM_GATE: u32 = 180_636;
pub(crate) const AQ40_GO_TWINS_ENTER_DOOR: u32 = 180_634;
pub(crate) const AQ40_GO_TWINS_EXIT_DOOR: u32 = 180_635;
const AQ40_GO_GRASP_OF_CTHUN: u32 = 180_745;

// Stomach spells (`eStomachSpells`; `SPELL_PORT_OUT_STOMACH`
// is defined but never used: dropped).
const AQ40_SPELL_PUNT_UPWARD: u32 = 26_224;
const AQ40_SPELL_EXIT_STOMACH_KNOCKBACK: u32 = 26_230;
const AQ40_SPELL_DIGESTIVE_ACID: u32 = 26_476;
const AQ40_EXIT_KNOCKBACK_CREATURE: u32 = 15_800;
pub(crate) const AQ40_PUNT_CREATURE: u32 = 15_922;
pub(crate) const AQ40_SPELL_QUAKE: u32 = 26_093;

// C'thun whisper range endpoints (; the six texts
// between them are only named by the range: dropped).
const AQ40_SAY_CTHUN_WHISPER_1: i32 = -1_531_033;
const AQ40_SAY_CTHUN_WHISPER_8: i32 = -1_531_040;

// C'thun whisper pacing.
const AQ40_CTHUN_WHISPER_MUTE_DURATION: u32 = 600_000;
const AQ40_CTHUN_FIRST_WHISPER: u32 = 90_000;
const AQ40_CTHUN_WHISPER_FREQ_MIN: u32 = 30_000;
const AQ40_CTHUN_WHISPER_FREQ_MAX: u32 = 60_000;

// `StomachTimers` rates (header `eStomachSpells` block).
const AQ40_STOMACH_PUNT_CAST_TIME: u32 = 3000;
const AQ40_STOMACH_ACID_REFRESH_RATE: u32 = 5000;

// Area triggers served by this script.
const AQ40_AREATRIGGER_TWIN_EMPERORS: u32 = 4047;
const AQ40_AREATRIGGER_SARTURA: u32 = 4052;
const AQ40_AREATRIGGER_STOMACH_GROUND: u32 = 4033;
const AQ40_AREATRIGGER_STOMACH_AIR: u32 = 4034;
const AQ40_AREATRIGGER_CTHUN_KNOCKBACK: u32 = 4036;

// `TEMPSUMMON_TIMED_DESPAWN`.
const AQ40_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
// `UNIT_NPC_FLAG_GOSSIP` ; set through
// the existing `UNIT_NPC_FLAGS` field helpers (no flag
// helper exists on `Map`).
const AQ40_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;

// ---- `impl Map` instance dispatchers ----

impl Map {
    /// `InstanceData::OnCreatureCreate` dispatch.
    pub(crate) fn instance_on_creature_create(&mut self, guid: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_on_creature_create(guid),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_on_creature_create(guid),
            Some(InstanceKind::WailingCaverns) => self.wc_on_creature_create(guid),
            Some(InstanceKind::RazorfenKraul) => self.rfk_on_creature_create(guid),
            Some(InstanceKind::Maraudon) => self.mar_on_creature_create(guid),
            Some(InstanceKind::Scholomance) => self.sch_on_creature_create(guid),
            Some(InstanceKind::Gnomeregan) => self.gno_on_creature_create(guid),
            Some(InstanceKind::ZulFarrak) => self.zf_on_creature_create(guid),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_on_creature_create(guid),
            Some(InstanceKind::ScarletMonastery) => self.sm_on_creature_create(guid),
            Some(InstanceKind::ZulGurub) => self.zg_on_creature_create(guid),
            Some(InstanceKind::Uldaman) => self.uld_on_creature_create(guid),
            Some(InstanceKind::SunkenTemple) => self.st_on_creature_create(guid),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_on_creature_create(guid),
            Some(InstanceKind::MoltenCore) => self.mc_on_creature_create(guid),
            Some(InstanceKind::BlackrockSpire) => self.brs_on_creature_create(guid),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_on_creature_create(guid),
            Some(InstanceKind::Stratholme) => self.strat_on_creature_create(guid),
            Some(InstanceKind::BlackrockDepths) => self.brd_on_creature_create(guid),
            Some(InstanceKind::DireMaul) => self.dm_on_creature_create(guid),
            Some(InstanceKind::BlackwingLair) => self.bwl_on_creature_create(guid),
            Some(InstanceKind::Naxxramas) => self.naxx_on_creature_create(guid),
            Some(InstanceKind::RazorfenDowns | InstanceKind::OnyxiaLair) | None => {}
        }
    }

    /// `InstanceData::OnObjectCreate` dispatch.
    pub(crate) fn instance_on_object_create(&mut self, guid: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_on_object_create(guid),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_on_object_create(guid),
            Some(InstanceKind::WailingCaverns) => self.wc_on_object_create(guid),
            Some(InstanceKind::RazorfenKraul) => self.rfk_on_object_create(guid),
            Some(InstanceKind::RazorfenDowns) => self.rfd_on_object_create(guid),
            Some(InstanceKind::OnyxiaLair) => self.ony_on_object_create(guid),
            Some(InstanceKind::Maraudon) => self.mar_on_object_create(guid),
            Some(InstanceKind::Scholomance) => self.sch_on_object_create(guid),
            Some(InstanceKind::Gnomeregan) => self.gno_on_object_create(guid),
            Some(InstanceKind::ZulFarrak) => self.zf_on_object_create(guid),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_on_object_create(guid),
            Some(InstanceKind::ScarletMonastery) => self.sm_on_object_create(guid),
            Some(InstanceKind::Uldaman) => self.uld_on_object_create(guid),
            Some(InstanceKind::SunkenTemple) => self.st_on_object_create(guid),
            Some(InstanceKind::MoltenCore) => self.mc_on_object_create(guid),
            Some(InstanceKind::BlackrockSpire) => self.brs_on_object_create(guid),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_on_object_create(guid),
            Some(InstanceKind::Stratholme) => self.strat_on_object_create(guid),
            Some(InstanceKind::BlackrockDepths) => self.brd_on_object_create(guid),
            Some(InstanceKind::DireMaul) => self.dm_on_object_create(guid),
            Some(InstanceKind::BlackwingLair) => self.bwl_on_object_create(guid),
            Some(InstanceKind::Naxxramas) => self.naxx_on_object_create(guid),
            Some(InstanceKind::ZulGurub | InstanceKind::RuinsOfAhnqiraj) | None => {}
        }
    }

    /// `InstanceData::OnCreatureDeath` dispatch.
    pub(crate) fn instance_on_creature_death(&mut self, victim: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_on_creature_death(victim),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_on_creature_death(victim),
            Some(InstanceKind::Scholomance) => self.sch_on_creature_death(victim),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_on_creature_death(victim),
            Some(InstanceKind::ScarletMonastery) => self.sm_on_creature_death(victim),
            Some(InstanceKind::ZulGurub) => self.zg_on_creature_death(victim),
            Some(InstanceKind::SunkenTemple) => self.st_on_creature_death(victim),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_on_creature_death(victim),
            Some(InstanceKind::BlackrockSpire) => self.brs_on_creature_death(victim),
            Some(InstanceKind::Stratholme) => self.strat_on_creature_death(victim),
            Some(InstanceKind::BlackrockDepths) => self.brd_on_creature_death(victim),
            Some(InstanceKind::DireMaul) => self.dm_on_creature_death(victim),
            Some(InstanceKind::BlackwingLair) => self.bwl_on_creature_death(victim),
            Some(InstanceKind::Naxxramas) => self.naxx_on_creature_death(victim),
            _ => {}
        }
    }

    /// `InstanceData::OnCreatureEnterCombat`
    /// dispatch (fires from `SetInCombatWith`
    /// on first combat entry).
    pub(crate) fn instance_on_creature_enter_combat(&mut self, creature: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::ShadowfangKeep) => {
                self.sfk_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::SunkenTemple) => {
                self.st_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::RuinsOfAhnqiraj) => {
                self.aq20_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::MoltenCore) => {
                self.mc_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::BlackwingLair) => {
                self.bwl_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::Naxxramas) => {
                self.naxx_on_creature_enter_combat(creature);
            }
            _ => {}
        }
    }

    /// `InstanceData::SetData` dispatch.
    /// `InstanceData::OnCreatureEvade` dispatch (base enter-evade mode).
    pub(crate) fn instance_on_creature_evade(&mut self, creature: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_on_creature_evade(creature),
            Some(InstanceKind::BlackrockSpire) => self.brs_on_creature_evade(creature),
            Some(InstanceKind::BlackwingLair) => self.bwl_on_creature_evade(creature),
            _ => {}
        }
    }

    pub fn instance_set_data(&mut self, field: u32, data: u32) -> bool {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_set_data(field, data),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_set_data(field, data),
            Some(InstanceKind::WailingCaverns) => self.wc_set_data(field, data),
            Some(InstanceKind::RazorfenKraul) => self.rfk_set_data(field, data),
            Some(InstanceKind::RazorfenDowns) => self.rfd_set_data(field, data),
            Some(InstanceKind::OnyxiaLair) => self.ony_set_data(field, data),
            Some(InstanceKind::Maraudon) => self.mar_set_data(field, data),
            Some(InstanceKind::Scholomance) => self.sch_set_data(field, data),
            Some(InstanceKind::Gnomeregan) => self.gno_set_data(field, data),
            Some(InstanceKind::ZulFarrak) => self.zf_set_data(field, data),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_set_data(field, data),
            Some(InstanceKind::ScarletMonastery) => self.sm_set_data(field, data),
            Some(InstanceKind::ZulGurub) => self.zg_set_data(field, data),
            Some(InstanceKind::Uldaman) => self.uld_set_data(field, data),
            Some(InstanceKind::SunkenTemple) => self.st_set_data(field, data),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_set_data(field, data),
            Some(InstanceKind::MoltenCore) => self.mc_set_data(field, data),
            Some(InstanceKind::BlackrockSpire) => self.brs_set_data(field, data),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_set_data(field, data),
            Some(InstanceKind::Stratholme) => self.strat_set_data(field, data),
            Some(InstanceKind::BlackrockDepths) => self.brd_set_data(field, data),
            Some(InstanceKind::DireMaul) => self.dm_set_data(field, data),
            Some(InstanceKind::BlackwingLair) => self.bwl_set_data(field, data),
            Some(InstanceKind::Naxxramas) => self.naxx_set_data(field, data),
            None => false,
        }
    }

    /// `InstanceData::GetData` dispatch.
    #[must_use]
    pub fn instance_get_data(&self, field: u32) -> Option<u32> {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_get_data(field),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_get_data(field),
            Some(InstanceKind::WailingCaverns) => self.wc_get_data(field),
            Some(InstanceKind::RazorfenKraul) => self.rfk_get_data(field),
            Some(InstanceKind::RazorfenDowns) => self.rfd_get_data(field),
            Some(InstanceKind::OnyxiaLair) => self.ony_get_data(field),
            Some(InstanceKind::Maraudon) => self.mar_get_data(field),
            Some(InstanceKind::Scholomance) => self.sch_get_data(field),
            Some(InstanceKind::Gnomeregan) => self.gno_get_data(field),
            Some(InstanceKind::ZulFarrak) => self.zf_get_data(field),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_get_data(field),
            Some(InstanceKind::ScarletMonastery) => self.sm_get_data(field),
            Some(InstanceKind::ZulGurub) => self.zg_get_data(field),
            Some(InstanceKind::Uldaman) => self.uld_get_data(field),
            Some(InstanceKind::SunkenTemple) => self.st_get_data(field),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_get_data(field),
            Some(InstanceKind::MoltenCore) => self.mc_get_data(field),
            Some(InstanceKind::BlackrockSpire) => self.brs_get_data(field),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_get_data(field),
            Some(InstanceKind::Stratholme) => self.strat_get_data(field),
            Some(InstanceKind::BlackrockDepths) => self.brd_get_data(field),
            Some(InstanceKind::DireMaul) => self.dm_get_data(field),
            Some(InstanceKind::BlackwingLair) => self.bwl_get_data(field),
            Some(InstanceKind::Naxxramas) => self.naxx_get_data(field),
            None => None,
        }
    }

    /// `InstanceData::GetData64` dispatch.
    #[must_use]
    pub fn instance_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_get_data64(field),
            Some(InstanceKind::WailingCaverns) => self.wc_get_data64(field),
            Some(InstanceKind::RazorfenDowns) => self.rfd_get_data64(field),
            Some(InstanceKind::Maraudon) => self.mar_get_data64(field),
            Some(InstanceKind::Scholomance) => self.sch_get_data64(field),
            Some(InstanceKind::Gnomeregan) => self.gno_get_data64(field),
            Some(InstanceKind::ZulFarrak) => self.zf_get_data64(field),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_get_data64(field),
            Some(InstanceKind::ScarletMonastery) => self.sm_get_data64(field),
            Some(InstanceKind::ZulGurub) => self.zg_get_data64(field),
            Some(InstanceKind::Uldaman) => self.uld_get_data64(field),
            Some(InstanceKind::SunkenTemple) => self.st_get_data64(field),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_get_data64(field),
            Some(InstanceKind::MoltenCore) => self.mc_get_data64(field),
            Some(InstanceKind::BlackrockSpire) => self.brs_get_data64(field),
            Some(InstanceKind::Stratholme) => self.strat_get_data64(field),
            Some(InstanceKind::BlackrockDepths) => self.brd_get_data64(field),
            Some(InstanceKind::DireMaul) => self.dm_get_data64(field),
            Some(InstanceKind::BlackwingLair) => self.bwl_get_data64(field),
            Some(InstanceKind::Naxxramas) => self.naxx_get_data64(field),
            _ => None,
        }
    }

    /// `InstanceData::Update` dispatch.
    pub(crate) fn instance_update(&mut self, diff_ms: u32) {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_update(diff_ms),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_update(diff_ms),
            Some(InstanceKind::Maraudon) => self.mar_update(diff_ms),
            Some(InstanceKind::ZulFarrak) => self.zf_update(diff_ms),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_update(diff_ms),
            Some(InstanceKind::ScarletMonastery) => self.sm_update(diff_ms),
            Some(InstanceKind::ZulGurub) => self.zg_update(diff_ms),
            Some(InstanceKind::Uldaman) => self.uld_update(diff_ms),
            Some(InstanceKind::SunkenTemple) => self.st_update(diff_ms),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_update(diff_ms),
            Some(InstanceKind::MoltenCore) => self.mc_update(diff_ms),
            Some(InstanceKind::BlackrockSpire) => self.brs_update(diff_ms),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_update(diff_ms),
            Some(InstanceKind::Stratholme) => self.strat_update(diff_ms),
            Some(InstanceKind::BlackrockDepths) => self.brd_update(diff_ms),
            Some(InstanceKind::Naxxramas) => self.naxx_update(diff_ms),
            _ => {}
        }
    }

    /// `InstanceData::Save` dispatch.
    #[must_use]
    pub fn instance_save(&self) -> Option<String> {
        match self.instance_kind() {
            Some(InstanceKind::ShadowfangKeep) => self.sfk_save(),
            Some(InstanceKind::WailingCaverns) => self.wc_save(),
            Some(InstanceKind::RazorfenDowns) => self.rfd_save(),
            Some(InstanceKind::Maraudon) => self.mar_save(),
            Some(InstanceKind::Scholomance) => self.sch_save(),
            Some(InstanceKind::Gnomeregan) => self.gno_save(),
            Some(InstanceKind::ZulFarrak) => self.zf_save(),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_save(),
            Some(InstanceKind::ScarletMonastery) => self.sm_save(),
            Some(InstanceKind::ZulGurub) => self.zg_save(),
            Some(InstanceKind::Uldaman) => self.uld_save(),
            Some(InstanceKind::SunkenTemple) => self.st_save(),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_save(),
            Some(InstanceKind::MoltenCore) => self.mc_save(),
            Some(InstanceKind::BlackrockSpire) => self.brs_save(),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_save(),
            Some(InstanceKind::Stratholme) => self.strat_save(),
            Some(InstanceKind::BlackrockDepths) => self.brd_save(),
            Some(InstanceKind::DireMaul) => self.dm_save(),
            Some(InstanceKind::BlackwingLair) => self.bwl_save(),
            Some(InstanceKind::Naxxramas) => self.naxx_save(),
            _ => None,
        }
    }

    /// `InstanceData::Load` dispatch.
    pub fn instance_load(&mut self, data: &str) {
        match self.instance_kind() {
            Some(InstanceKind::ShadowfangKeep) => self.sfk_load(data),
            Some(InstanceKind::WailingCaverns) => self.wc_load(data),
            Some(InstanceKind::RazorfenKraul) => self.rfk_load(data),
            Some(InstanceKind::RazorfenDowns) => self.rfd_load(data),
            Some(InstanceKind::Maraudon) => self.mar_load(data),
            Some(InstanceKind::Scholomance) => self.sch_load(data),
            Some(InstanceKind::Gnomeregan) => self.gno_load(data),
            Some(InstanceKind::ZulFarrak) => self.zf_load(data),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_load(data),
            Some(InstanceKind::ScarletMonastery) => self.sm_load(data),
            Some(InstanceKind::ZulGurub) => self.zg_load(data),
            Some(InstanceKind::Uldaman) => self.uld_load(data),
            Some(InstanceKind::SunkenTemple) => self.st_load(data),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_load(data),
            Some(InstanceKind::MoltenCore) => self.mc_load(data),
            Some(InstanceKind::BlackrockSpire) => self.brs_load(data),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_load(data),
            Some(InstanceKind::Stratholme) => self.strat_load(data),
            Some(InstanceKind::BlackrockDepths) => self.brd_load(data),
            Some(InstanceKind::DireMaul) => self.dm_load(data),
            Some(InstanceKind::BlackwingLair) => self.bwl_load(data),
            Some(InstanceKind::Naxxramas) => self.naxx_load(data),
            _ => {}
        }
    }

    /// `InstanceData::SetData64` dispatch.
    pub fn instance_set_data64(&mut self, field: u32, data: ObjectGuid) -> bool {
        match self.instance_kind() {
            Some(InstanceKind::Uldaman) => self.uld_set_data64(field, data),
            Some(InstanceKind::SunkenTemple) => self.st_set_data64(field, data),
            Some(InstanceKind::BlackrockSpire) => self.brs_set_data64(field, data),
            Some(InstanceKind::DireMaul) => self.dm_set_data64(field, data),
            _ => false,
        }
    }

    /// `InstanceData::IsEncounterInProgress` dispatch (
    /// base returns false; only overriding instances answer).
    #[must_use]
    pub fn instance_is_encounter_in_progress(&self) -> bool {
        match self.instance_kind() {
            Some(InstanceKind::ZulGurub) => self.zg_is_encounter_in_progress(),
            Some(InstanceKind::Uldaman) => self.uld_is_encounter_in_progress(),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_is_encounter_in_progress(),
            Some(InstanceKind::MoltenCore) => self.mc_is_encounter_in_progress(),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_is_encounter_in_progress(),
            Some(InstanceKind::Stratholme) => self.strat_is_encounter_in_progress(),
            Some(InstanceKind::BlackwingLair) => self.bwl_is_encounter_in_progress(),
            Some(InstanceKind::Naxxramas) => self.naxx_is_encounter_in_progress(),
            _ => false,
        }
    }

    /// `ZoneScript::CheckConditionCriteriaMeet` dispatch
    /// (player/source are unused by every implemented override).
    #[must_use]
    pub fn instance_check_condition(&self, map_id: u32, condition_id: u32) -> bool {
        match self.instance_kind() {
            Some(InstanceKind::ZulGurub) => self.zg_check_condition(map_id, condition_id),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_check_condition(map_id, condition_id),
            Some(InstanceKind::BlackwingLair) => self.bwl_check_condition(map_id, condition_id),
            _ => false,
        }
    }

    /// `ZoneScript::OnCreatureSpellHit` dispatch
    ///.
    pub(crate) fn instance_on_creature_spell_hit(
        &mut self,
        caster: ObjectGuid,
        receiver: ObjectGuid,
        spell_id: u32,
    ) {
        if self.instance_kind() == Some(InstanceKind::ScarletMonastery) {
            self.sm_on_creature_spell_hit(caster, receiver, spell_id);
        }
    }

    /// `ZoneScript::OnPlayerEnter` dispatch (fires on
    /// instance binding in `Map::Add(Player*)`).
    pub(crate) fn instance_on_player_enter(&mut self, player: ObjectGuid) {
        if self.instance_kind() == Some(InstanceKind::DireMaul) {
            self.dm_on_player_enter(player);
        }
    }

    /// `ZoneScript::OnPlayerLeave` dispatch (fires on
    /// `Map::Remove(Player*)` before removal).
    pub(crate) fn instance_on_player_leave(&mut self, player: ObjectGuid) {
        if self.instance_kind() == Some(InstanceKind::DireMaul) {
            self.dm_on_player_leave(player);
        }
    }

    /// `ZoneScript::OnPlayerDeath` dispatch.
    pub(crate) fn instance_on_player_death(&mut self, player: ObjectGuid) {
        if self.instance_kind() == Some(InstanceKind::Naxxramas) {
            self.naxx_on_player_death(player);
        }
    }

    /// `InstanceData::CustomSpellCasted` dispatch; the
    /// only call site is the hardcoded spell 27517
    /// dummy arm.
    pub(crate) fn instance_custom_spell_casted(&mut self, spell_id: u32, caster: ObjectGuid) {
        if self.instance_kind() != Some(InstanceKind::BlackrockDepths) || spell_id != 27_517 {
            return;
        }
        if !caster.is_player() {
            return;
        }
        let fresh = match self.blackrock_depths_mut() {
            Some(s) if !s.is_theldren_invocated => {
                s.is_theldren_invocated = true;
                true
            }
            _ => false,
        };
        if fresh {
            self.brd_begin_theldren_event(caster);
        }
    }
}

#[cfg(test)]
mod s6b_king_death_tests {
    //! S6b: the king-death Chorush follow-up rides the instance death
    //! handler (`instance_dire_maul::OnCreatureDeath`, oracle
    //! `instance_dire_maul.cpp:176-187`), not a per-boss hook.
    use std::sync::Arc;

    use mangos_guid::ObjectGuid;
    use mangos_movement::movement_info::Position;
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

    use crate::WorldRng;
    use crate::content::InstanceState;
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    use super::{DM_NPC_CHORUSH, DM_NPC_KING_GORDOK, DM_NPC_MIZZLE_THE_CRAFTY};

    const KING_FACTION: u32 = 100;
    const CHORUSH_FACTION: u32 = 90;

    fn info(entry: u32, faction: u32, script: &str) -> CreatureInfo {
        CreatureInfo {
            entry,
            faction,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            detection_range: 25.0,
            level_min: 60,
            level_max: 60,
            inhabit_type: 1,
            script_name: script.to_string(),
            ..Default::default()
        }
    }

    fn fixture() -> (Map, ObjectGuid, ObjectGuid) {
        let mut stores = WorldStores::empty();
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
            info(DM_NPC_KING_GORDOK, KING_FACTION, "boss_king_gordok"),
            info(DM_NPC_CHORUSH, CHORUSH_FACTION, "boss_chorush"),
            info(DM_NPC_MIZZLE_THE_CRAFTY, KING_FACTION, ""),
        ]);
        stores.display_addons =
            DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
                display_id: 100,
                ..Default::default()
            }]);
        let mut map = Map::new(
            0,
            1,
            MapConfig::default(),
            Arc::new(stores),
            WorldRng::from_seed(6),
        );
        map.instance = InstanceState::for_script("instance_dire_maul");
        let at = Position::new(0.0, 0.0, 0.0, 0.0);
        let king = map
            .summon_creature(DM_NPC_KING_GORDOK, at, ObjectGuid::EMPTY, 0, 0)
            .expect("summon king");
        let chorush = map
            .summon_creature(DM_NPC_CHORUSH, at, ObjectGuid::EMPTY, 0, 0)
            .expect("summon chorush");
        map.ensure_ai(king);
        map.ensure_ai(chorush);
        map.dm_on_creature_create(chorush);
        (map, king, chorush)
    }

    /// King death stages friendly faction on the live Chorush, arms the
    /// 5s say, and summons Mizzle.
    #[test]
    fn king_death_stages_chorush_faction_say_and_mizzle() {
        let (mut map, king, chorush) = fixture();
        map.dm_on_creature_death(king);
        assert_eq!(
            map.unit_faction_template_id(chorush),
            35,
            "Chorush goes friendly (FACTION_FRIENDLY, dire_maul.h:53)"
        );
        assert!(
            map.chorush_state_mut(chorush)
                .is_some_and(|s| s.king_dead_say_ms == Some(5000)),
            "king-death say armed for 5s"
        );
        assert!(
            map.find_creature_by_entry(DM_NPC_MIZZLE_THE_CRAFTY)
                .is_some(),
            "Mizzle summoned at the death spot"
        );
        // The one-shot say drains on the next update (OOC: no victim).
        map.chorush_update(chorush, 5000);
        assert!(
            map.chorush_state_mut(chorush)
                .is_some_and(|s| s.king_dead_say_ms.is_none()),
            "say timer disarms after firing"
        );
    }

    /// A dead Chorush gets no faction write (the kill path drops its AI,
    /// so the say arm is unreachable by construction).
    #[test]
    fn king_death_skips_dead_chorush() {
        let (mut map, king, chorush) = fixture();
        map.kill_unit(chorush, None);
        assert!(!map.unit_is_alive(chorush));
        map.dm_on_creature_death(king);
        assert_eq!(
            map.unit_faction_template_id(chorush),
            CHORUSH_FACTION,
            "dead Chorush keeps its template faction"
        );
        assert!(
            !map.ai.contains_key(&chorush),
            "kill drops the AI, so no say can arm"
        );
    }
}
