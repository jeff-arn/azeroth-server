//! F3 (JEF-290 D51 + D56/D57) script/pet lanes: the kill-path
//! raid-group gate, the `TEMP_SUMMON` countDead unique gate,
//! the direct-save-while-stashed path, and the far-teleport
//! unsummon. Oracle cites are per-test; no DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_db::pet::PetRow;
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_entities::{
    PET_SAVE_AS_CURRENT, PET_SAVE_NOT_IN_SLOT, PET_TYPE_HUNTER, PET_TYPE_SUMMON,
};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::update_field_table::offsets;
use mangos_scripts_engine::{SF_GENERAL_ABORT_ON_FAILURE, ScriptInfo, command};
use mangos_spells::entry::{DurationEntry, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::pet_data::PetStores;
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::quest_template::{
    QUEST_FLAGS_RAID, QUEST_TYPE_RAID, QuestTemplate, QuestTemplates,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::pets::PetState;
use crate::stores::WorldStores;

const HOME: (f32, f32, f32) = (-8_948.0, -130.0, 83.5);

const KILL_ENTRY: u32 = 12_001;
const KILL_QUEST: u32 = 13_001;
const RAID_TYPE_QUEST: u32 = 13_002;
const RAID_FLAG_QUEST: u32 = 13_003;
const TALK_QUEST: u32 = 13_004;

const PET_NUMBER: u32 = 7;
const OTHER_PET_NUMBER: u32 = 11;
const PERM_SPELL: u32 = 9_002;

const F3_SPAWN_LOW: u32 = 300_001;

/// Respawnable summon types (`ObjectDefines.h:104`).
const TIMED_OR_DEAD_DESPAWN: i32 = 1;
const TIMED_DESPAWN: i32 = 3;
const MANUAL_DESPAWN: i32 = 8;

/// Unique-limit flags (`ScriptCommands.h:379-380`).
const UNIQUE: i32 = 0x04;
const UNIQUE_TEMP: i32 = 0x08;

fn creature_info() -> CreatureInfo {
    CreatureInfo {
        entry: KILL_ENTRY,
        faction: 14,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        detection_range: 25.0,
        level_min: 60,
        level_max: 60,
        inhabit_type: 1,
        creature_type: 1,
        pet_family: 1,
        static_flags1: 0x10,
        ..Default::default()
    }
}

#[allow(clippy::cast_possible_wrap)] // test entry ids are small
fn quest_template(quest: u32, quest_type: u32, quest_flags: u32) -> QuestTemplate {
    QuestTemplate {
        entry: quest,
        method: 2,
        quest_type,
        quest_flags,
        req_creature_or_go_ids: [KILL_ENTRY as i32, 0, 0, 0],
        req_creature_or_go_counts: [2, 0, 0, 0],
        ..Default::default()
    }
}

fn f3_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![creature_info()]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    let mut spawn = CreatureSpawn::default();
    spawn.creature_id[0] = KILL_ENTRY;
    spawn.spawntimesecsmin = 3600;
    spawn.spawntimesecsmax = 3600;
    spawn.position = WorldLocation {
        map_id: 0,
        x: HOME.0,
        y: HOME.1,
        z: HOME.2,
        o: 0.0,
    };
    stores.spawns = SpawnData::from_creatures_for_tests(vec![(F3_SPAWN_LOW, spawn)]);
    stores.quest_templates = QuestTemplates::from_entries(vec![
        quest_template(KILL_QUEST, 0, 0),
        quest_template(RAID_TYPE_QUEST, QUEST_TYPE_RAID, 0),
        quest_template(RAID_FLAG_QUEST, 0, QUEST_FLAGS_RAID),
        quest_template(TALK_QUEST, 0, 0),
    ]);
    stores.pets = PetStores::default();
    stores.spells.spells.insert(
        PERM_SPELL,
        SpellEntry {
            id: PERM_SPELL,
            ..Default::default()
        },
    );
    stores.spells.tables.durations.insert(
        98,
        DurationEntry {
            duration: 30_000,
            duration_per_level: 0,
            max_duration: 30_000,
        },
    );
    stores
}

fn create_info() -> PlayerCreateInfo {
    PlayerCreateInfo {
        map_id: 0,
        area_id: 14,
        position_x: HOME.0,
        position_y: HOME.1,
        position_z: HOME.2,
        orientation: 0.0,
        display_id_m: 51,
        display_id_f: 52,
    }
}

fn class_levels() -> Vec<PlayerClassLevelInfo> {
    vec![
        PlayerClassLevelInfo {
            basehealth: 100,
            basemana: 100
        };
        60
    ]
}

fn player_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([((1, 3), create_info())]),
        HashMap::from([(1, class_levels())]),
        HashMap::from([((1, 3), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn player_load(guid: u32, pets: Vec<PetRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("F3{guid}"),
            race: 1,
            class: 3,
            gender: 0,
            level: 60,
            xp: 0,
            money: 0,
            skin: 1,
            face: 2,
            hair_style: 3,
            hair_color: 4,
            facial_hair: 5,
            bank_bag_slots: 0,
            character_flags: 0,
            position_x: HOME.0,
            position_y: HOME.1,
            position_z: HOME.2,
            map: 0,
            orientation: 0.0,
            known_taxi_mask: String::new(),
            played_time_total: 60,
            played_time_level: 60,
            rest_bonus: 0.0,
            logout_time: 0,
            reset_talents_multiplier: 0,
            reset_talents_time: 0,
            transport_guid: 0,
            transport_x: 0.0,
            transport_y: 0.0,
            transport_z: 0.0,
            transport_o: 0.0,
            extra_flags: 0,
            stable_slots: 0,
            death_expire_time: 0,
            current_taxi_path: String::new(),
            honor_rank_points: 0.0,
            honor_highest_rank: 0,
            honor_standing: 0,
            honor_last_week_hk: 0,
            honor_last_week_cp: 0.0,
            honor_stored_hk: 0,
            honor_stored_dk: 0,
            watched_faction: -1,
            drunk: 0,
            health: 100,
            power1: 100,
            power2: 0,
            power3: 0,
            power4: 0,
            power5: 0,
            explored_zones: String::new(),
            ammo_id: 0,
            action_bars: 0,
            world_phase_mask: 0xFFFF_FFFF,
            create_time: 0,
            instance: 0,
            zone: 0,
        },
        group_id: None,
        bound_instances: vec![],
        auras: vec![],
        spells: vec![],
        quest_status: vec![],
        honor_cp: vec![],
        reputation: vec![],
        inventory: Vec::<InventoryRow>::new(),
        item_loot: vec![],
        actions: vec![],
        social: vec![],
        homebind: None,
        spell_cooldowns: vec![],
        guild: None,
        bg_data: None,
        account_data: vec![],
        skills: vec![],
        mails: vec![],
        mailed_items: vec![],
        forgotten_skills: vec![],
        pets,
    }
}

fn materialize(guid: u32, infos: &PlayerInfos, pets: Vec<PetRow>) -> Player {
    let inputs = MaterializeInputs {
        infos,
        race: None,
        power_type: 1,
        display_scale: 1.0,
        model: None,
        saved_map_known: true,
        saved_map_is_instance: false,
        max_money: mangos_entities::player::MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: None,
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(player_load(guid, pets), &inputs).expect("materialize")
}

fn pet_row(id: u32, pet_type: u32) -> PetRow {
    PetRow {
        id,
        entry: KILL_ENTRY,
        owner_guid: 0,
        level: 60,
        slot: 0,
        name: format!("F3Pet{id}"),
        created_by_spell: PERM_SPELL,
        pet_type,
        // Zero health loads as JustDied (`apply_pet_row`
        // death-on-load); live-pet tests need nonzero.
        current_health: 100,
        current_mana: 100,
        ..Default::default()
    }
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup() -> Fixture {
    let infos = player_infos();
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(f3_stores()),
        WorldRng::from_seed(93),
    );
    let player = materialize(71, &infos, vec![]).unit.guid();
    map.add_player(
        materialize(71, &infos, vec![]),
        &RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = map.drain_events();
    Fixture { map, player }
}

fn setup_with_pet(pet_type: u32) -> (Fixture, ObjectGuid) {
    let infos = player_infos();
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(f3_stores()),
        WorldRng::from_seed(93),
    );
    let player_guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, 71);
    map.add_player(
        materialize(71, &infos, vec![pet_row(PET_NUMBER, pet_type)]),
        &RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    map.load_current_pet(player_guid);
    let pet = map.pet_of(player_guid).expect("pet loads as current");
    let _ = map.drain_events();
    (
        Fixture {
            map,
            player: player_guid,
        },
        pet,
    )
}

fn set_quest(map: &mut Map, player: ObjectGuid, quest: u32) {
    let slot = {
        let entry = map.players.get(&player).expect("player");
        (0..20u16).find(|&s| {
            entry
                .player
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_QUEST_LOG_1_1 + s * 3)
                == 0
        })
    };
    let entry = map.players.get_mut(&player).expect("player");
    entry.player.set_quest_status(quest, 3);
    if let Some(slot) = slot {
        entry.player.set_quest_slot(slot, quest, 0);
    }
}

fn mob_count(map: &Map, player: ObjectGuid, quest: u32) -> u32 {
    map.players
        .get(&player)
        .expect("player")
        .player
        .quest_row(quest)
        .expect("row")
        .mob_count[0]
}

fn has_packet_for(events: &[MapEvent], player: ObjectGuid, opcode: u16) -> bool {
    events.iter().any(|e| match e {
        MapEvent::Packet { to, packet } => *to == player && packet.opcode() == opcode,
        _ => false,
    })
}

fn set_raid(map: &mut Map, player: ObjectGuid, is_raid: bool) {
    let entry = map.players.get_mut(&player).expect("player");
    entry.player.group_id = Some(7);
    entry.player.group_is_raid = is_raid;
}

/// Kill-path raid gate (`Player.cpp:13921`): a raid member
/// earns no credit on a quest that is not allowed in raid.
#[test]
fn raid_group_blocks_normal_kill_credit() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, KILL_QUEST);
    set_raid(&mut fx.map, fx.player, true);
    fx.map
        .quest_kill_credit_one(fx.player, ObjectGuid::EMPTY, KILL_ENTRY);
    assert_eq!(mob_count(&fx.map, fx.player, KILL_QUEST), 0);
    let events = fx.map.drain_events();
    assert!(
        !has_packet_for(&events, fx.player, opcode_id::SMSG_QUESTUPDATE_ADD_KILL),
        "blocked credit must not emit the kill packet"
    );
}

/// Raid-type quests (`QUEST_TYPE_RAID = 62`) advance in raid.
#[test]
fn raid_group_allows_raid_type_quest() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, RAID_TYPE_QUEST);
    set_raid(&mut fx.map, fx.player, true);
    fx.map
        .quest_kill_credit_one(fx.player, ObjectGuid::EMPTY, KILL_ENTRY);
    assert_eq!(mob_count(&fx.map, fx.player, RAID_TYPE_QUEST), 1);
}

/// Raid-flagged quests (`QUEST_FLAGS_RAID = 0x40`) advance in raid.
#[test]
fn raid_group_allows_raid_flag_quest() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, RAID_FLAG_QUEST);
    set_raid(&mut fx.map, fx.player, true);
    fx.map
        .quest_kill_credit_one(fx.player, ObjectGuid::EMPTY, KILL_ENTRY);
    assert_eq!(mob_count(&fx.map, fx.player, RAID_FLAG_QUEST), 1);
}

/// A normal (non-raid) group still credits; the gate only
/// reads the raid flag.
#[test]
fn normal_group_still_credits() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, KILL_QUEST);
    set_raid(&mut fx.map, fx.player, false);
    fx.map
        .quest_kill_credit_one(fx.player, ObjectGuid::EMPTY, KILL_ENTRY);
    assert_eq!(mob_count(&fx.map, fx.player, KILL_QUEST), 1);
}

/// Solo (no group) still credits: the `!GetGroup()` arm.
#[test]
fn solo_still_credits() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, KILL_QUEST);
    fx.map
        .quest_kill_credit_one(fx.player, ObjectGuid::EMPTY, KILL_ENTRY);
    assert_eq!(mob_count(&fx.map, fx.player, KILL_QUEST), 1);
}

/// Talk credit (`TalkedToCreature`) has no raid gate: a raid
/// member still advances. Guards against over-gating.
#[test]
fn talk_credit_ignores_raid_gate() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, TALK_QUEST);
    set_raid(&mut fx.map, fx.player, true);
    fx.map
        .talked_to_creature(fx.player, KILL_ENTRY, ObjectGuid::EMPTY);
    assert_eq!(mob_count(&fx.map, fx.player, TALK_QUEST), 1);
}

fn temp_summon_info(flags: i32, despawn_type: i32) -> ScriptInfo {
    ScriptInfo {
        id: 930_001,
        delay: 0,
        command: command::TEMP_SUMMON,
        condition_id: 0,
        datalong: [KILL_ENTRY, 0, 0, 100],
        data_flags: SF_GENERAL_ABORT_ON_FAILURE,
        dataint: [flags, 0, -1, despawn_type],
        target_type: 0,
        target_param1: 0,
        target_param2: 0,
        x: HOME.0,
        y: HOME.1,
        z: HOME.2,
        o: 0.0,
    }
}

fn spawn_source(fx: &mut Fixture) -> ObjectGuid {
    let source = fx
        .map
        .spawn_creature(F3_SPAWN_LOW, &RespawnTimes::default())
        .expect("summon source spawns");
    let _ = fx.map.drain_events();
    source
}

fn kill_creature(fx: &mut Fixture, guid: ObjectGuid) {
    fx.map
        .creatures
        .get_mut(&guid)
        .expect("creature")
        .unit
        .death_state = DeathState::Dead;
}

/// UNIQUE + manual-despawn counts the dead same-entry
/// creature: the summon aborts (`ScriptCommands.cpp:429`).
#[test]
fn unique_manual_despawn_counts_dead() {
    let mut fx = setup();
    let source = spawn_source(&mut fx);
    kill_creature(&mut fx, source);
    let info = temp_summon_info(UNIQUE, MANUAL_DESPAWN);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(source), None);
    assert!(
        aborted,
        "dead same-entry creature must trip the unique limit"
    );
}

/// UNIQUE + timed-or-dead (not respawnable) ignores the
/// corpse: the summon proceeds.
#[test]
fn unique_timed_or_dead_ignores_corpse() {
    let mut fx = setup();
    let source = spawn_source(&mut fx);
    kill_creature(&mut fx, source);
    let before = fx.map.creatures.len();
    let info = temp_summon_info(UNIQUE, TIMED_OR_DEAD_DESPAWN);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(source), None);
    assert!(!aborted, "corpse must not trip the limit for type 1");
    assert_eq!(
        fx.map.creatures.len(),
        before + 1,
        "summon proceeds past the corpse"
    );
}

/// `UNIQUE_TEMP` + manual-despawn ignores a dead *regular*
/// creature: only temp summons count for the 0x08 arm.
#[test]
fn unique_temp_manual_ignores_dead_regular() {
    let mut fx = setup();
    let source = spawn_source(&mut fx);
    kill_creature(&mut fx, source);
    let before = fx.map.creatures.len();
    let info = temp_summon_info(UNIQUE_TEMP, MANUAL_DESPAWN);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(source), None);
    assert!(
        !aborted,
        "dead regular creature must not trip the unique-temp limit"
    );
    assert_eq!(
        fx.map.creatures.len(),
        before + 1,
        "summon proceeds past the regular corpse"
    );
}

/// `UNIQUE_TEMP` + manual-despawn counts a dead *summon*:
/// the summon aborts.
#[test]
fn unique_temp_manual_counts_dead_summon() {
    let mut fx = setup();
    let source = spawn_source(&mut fx);
    let pos = Position::new(HOME.0, HOME.1, HOME.2, 0.0);
    let summon = fx
        .map
        .summon_creature(KILL_ENTRY, pos, source, 1, 0)
        .expect("seed summon");
    assert!(fx.map.summons.contains_key(&summon));
    kill_creature(&mut fx, summon);
    let info = temp_summon_info(UNIQUE_TEMP, MANUAL_DESPAWN);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(source), None);
    assert!(aborted, "dead temp summon must trip the unique-temp limit");
}

/// UNIQUE + timed-despawn (respawnable type 3) counts the
/// corpse: the summon aborts.
#[test]
fn unique_timed_despawn_counts_dead() {
    let mut fx = setup();
    let source = spawn_source(&mut fx);
    kill_creature(&mut fx, source);
    let info = temp_summon_info(UNIQUE, TIMED_DESPAWN);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(source), None);
    assert!(
        aborted,
        "dead same-entry creature must trip the limit for type 3"
    );
}

fn save_modes(events: &[MapEvent]) -> Vec<u32> {
    events
        .iter()
        .filter_map(|e| match e {
            MapEvent::SavePet { mode, .. } => Some(*mode),
            _ => None,
        })
        .collect()
}

/// Direct save of a live pet writes as-current and leaves
/// the pet in the world (`Player::SaveToDB` pet half).
#[test]
fn direct_save_live_pet_as_current() {
    let (mut fx, pet) = setup_with_pet(PET_TYPE_HUNTER);
    assert!(
        fx.map.unit_is_alive(pet),
        "fixture pet must load alive (nonzero row health)"
    );
    fx.map.save_pet_direct(fx.player);
    assert_eq!(save_modes(&fx.map.drain_events()), [PET_SAVE_AS_CURRENT]);
    assert_eq!(
        fx.map.pet_of(fx.player),
        Some(pet),
        "direct save must not unsummon"
    );
}

/// Direct save while a *different* pet sits stashed skips
/// hunter saves entirely (`Pet.cpp:433`).
#[test]
fn direct_save_stashed_skips_hunter() {
    let (mut fx, pet) = setup_with_pet(PET_TYPE_HUNTER);
    fx.map
        .players
        .get_mut(&fx.player)
        .expect("player")
        .player
        .temporary_unsummoned_pet_number = OTHER_PET_NUMBER;
    fx.map.save_pet_direct(fx.player);
    assert!(
        save_modes(&fx.map.drain_events()).is_empty(),
        "hunter direct save with a stashed pet must write nothing"
    );
    assert_eq!(
        fx.map.pet_of(fx.player),
        Some(pet),
        "skipped save must not unsummon"
    );
}

/// Direct save while a *different* pet sits stashed
/// downgrades non-hunter pets to not-in-slot.
#[test]
fn direct_save_stashed_downgrades_summon() {
    let (mut fx, pet) = setup_with_pet(PET_TYPE_SUMMON);
    fx.map
        .players
        .get_mut(&fx.player)
        .expect("player")
        .player
        .temporary_unsummoned_pet_number = OTHER_PET_NUMBER;
    fx.map.save_pet_direct(fx.player);
    assert_eq!(save_modes(&fx.map.drain_events()), [PET_SAVE_NOT_IN_SLOT]);
    assert_eq!(
        fx.map.pet_of(fx.player),
        Some(pet),
        "downgraded save must not unsummon"
    );
}

/// Direct save of a dead pet never writes as-current.
#[test]
fn direct_save_dead_pet_not_current() {
    let (mut fx, pet) = setup_with_pet(PET_TYPE_HUNTER);
    fx.map
        .creatures
        .get_mut(&pet)
        .expect("pet creature")
        .unit
        .death_state = DeathState::Dead;
    fx.map.save_pet_direct(fx.player);
    assert_eq!(save_modes(&fx.map.drain_events()), [PET_SAVE_NOT_IN_SLOT]);
}

/// Far teleport stashes and unsummons the pet before the
/// cross-map event (`TeleportTo:2038`, `SwitchInstance:1802`).
#[test]
fn far_teleport_stashes_and_unsummons_pet() {
    let (mut fx, _) = setup_with_pet(PET_TYPE_HUNTER);
    let dest = Position::new(1.0, 2.0, 3.0, 0.0);
    fx.map.emit_far_teleport(fx.player, 1, dest);
    assert_eq!(
        fx.map.pet_of(fx.player),
        None,
        "far teleport must unsummon the pet"
    );
    assert_eq!(
        fx.map.players[&fx.player]
            .player
            .temporary_unsummoned_pet_number,
        PET_NUMBER,
        "far teleport must stash the pet number"
    );
    let events = fx.map.drain_events();
    assert!(
        events.iter().any(|e| matches!(
            e,
            MapEvent::TeleportPlayer { player, map_id: 1, .. } if *player == fx.player
        )),
        "far teleport must still emit the transfer"
    );
    assert!(
        !save_modes(&events).is_empty(),
        "unsummon must persist the stashed pet"
    );
}

/// Far teleport without a pet just emits the transfer.
#[test]
fn far_teleport_without_pet_just_emits() {
    let mut fx = setup();
    let dest = Position::new(1.0, 2.0, 3.0, 0.0);
    fx.map.emit_far_teleport(fx.player, 1, dest);
    let events = fx.map.drain_events();
    assert!(
        events.iter().any(|e| matches!(
            e,
            MapEvent::TeleportPlayer { player, map_id: 1, .. } if *player == fx.player
        )),
        "transfer must emit with no pet out"
    );
    assert!(save_modes(&events).is_empty(), "no pet means no pet save");
}

// Batch-5a red legs (JEF-453, coordinator-written, #[ignore]d for
// fixer adoption). Each asserts the FIXED behavior and fails on
// current code; quoted RED values recorded by the coordinator run.
fn pet_mindamage_of(map: &mut Map, pet: ObjectGuid) -> f32 {
    map.creatures
        .get_mut(&pet)
        .expect("pet creature")
        .unit
        .world
        .object
        .values()
        .get_f32(offsets::UNIT_FIELD_MINDAMAGE)
}

fn set_pet_happiness(map: &mut Map, pet: ObjectGuid, happiness: u32) {
    map.creatures
        .get_mut(&pet)
        .expect("pet creature")
        .unit
        .set_power(mangos_spells::defines::power::HAPPINESS as usize, happiness);
}

// EXC-DRV-29: hunter-pet white-swing damage must scale with happiness
// (x1.25 HAPPY / x0.75 UNHAPPY, `Pet::UpdateDamagePhysical`,
// `StatSystem.cpp:1077-1096`).
#[test]
fn probe_drv29_pet_melee_follows_happiness() {
    let (mut fx, pet) = setup_with_pet(PET_TYPE_HUNTER);
    assert!(
        fx.map.pets.get(&pet).is_some_and(PetState::is_hunter),
        "fixture must be a hunter pet"
    );
    fx.map
        .creatures
        .get_mut(&pet)
        .expect("pet creature")
        .unit
        .set_power(mangos_spells::defines::power::HAPPINESS as usize, 700_000);
    fx.map.refresh_weapon_damage_fields(pet);
    let happy = pet_mindamage_of(&mut fx.map, pet);
    assert!(happy > 0.0, "fixture must give nonzero pet damage");
    fx.map
        .creatures
        .get_mut(&pet)
        .expect("pet creature")
        .unit
        .set_power(mangos_spells::defines::power::HAPPINESS as usize, 200_000);
    fx.map.refresh_weapon_damage_fields(pet);
    let unhappy = pet_mindamage_of(&mut fx.map, pet);
    assert!(
        (happy - unhappy).abs() > 0.001,
        "HAPPY ({happy}) vs UNHAPPY ({unhappy}) pet damage must differ"
    );
}

// EXC-DRV-29 CONTENT baseline: 400000 happiness scales x1.0 —
// the HAPPY/UNHAPPY legs sit at x1.25/x0.75 against it.
#[test]
fn probe_drv29_pet_melee_content_baseline() {
    let (mut fx, pet) = setup_with_pet(PET_TYPE_HUNTER);
    assert!(
        fx.map.pets.get(&pet).is_some_and(PetState::is_hunter),
        "fixture must be a hunter pet"
    );
    set_pet_happiness(&mut fx.map, pet, 400_000);
    fx.map.refresh_weapon_damage_fields(pet);
    let content = pet_mindamage_of(&mut fx.map, pet);
    assert!(content > 0.0, "fixture must give nonzero pet damage");
    set_pet_happiness(&mut fx.map, pet, 700_000);
    fx.map.refresh_weapon_damage_fields(pet);
    let happy = pet_mindamage_of(&mut fx.map, pet);
    set_pet_happiness(&mut fx.map, pet, 200_000);
    fx.map.refresh_weapon_damage_fields(pet);
    let unhappy = pet_mindamage_of(&mut fx.map, pet);
    assert!(
        ((happy / content) - 1.25).abs() < 0.000_01,
        "HAPPY ({happy}) must be x1.25 of CONTENT ({content})"
    );
    assert!(
        ((unhappy / content) - 0.75).abs() < 0.000_01,
        "UNHAPPY ({unhappy}) must be x0.75 of CONTENT ({content})"
    );
}

// EXC-DRV-29 gate proof: a SUMMON pet's melee damage is
// happiness-invariant (`Pet::UpdateDamagePhysical` gates on
// `HUNTER_PET`, `StatSystem.cpp:1078`).
#[test]
fn probe_drv29_summon_pet_ignores_happiness() {
    let (mut fx, pet) = setup_with_pet(PET_TYPE_SUMMON);
    assert!(
        !fx.map.pets.get(&pet).is_some_and(PetState::is_hunter),
        "fixture must not be a hunter pet"
    );
    set_pet_happiness(&mut fx.map, pet, 700_000);
    fx.map.refresh_weapon_damage_fields(pet);
    let happy = pet_mindamage_of(&mut fx.map, pet);
    assert!(happy > 0.0, "fixture must give nonzero pet damage");
    set_pet_happiness(&mut fx.map, pet, 200_000);
    fx.map.refresh_weapon_damage_fields(pet);
    let unhappy = pet_mindamage_of(&mut fx.map, pet);
    assert_eq!(
        happy.to_bits(),
        unhappy.to_bits(),
        "SUMMON pet damage must ignore happiness ({happy} vs {unhappy})"
    );
}

// EXC-DRV-30 ARMB: owner level-up must sync pet levels
// (`Player::GiveLevel`, `Player.cpp:3250-3251`): SUMMON always-levels,
// HUNTER caps to owner (`Pet::SynchronizeLevelWithOwner`).
#[test]
fn probe_drv30_level_up_syncs_pet() {
    let infos = player_infos();
    let mut load = player_load(71, vec![]);
    load.row.level = 50;
    let mut prow = pet_row(PET_NUMBER, PET_TYPE_SUMMON);
    prow.level = 45;
    load.pets = vec![prow];
    // The shared stores carry no player infos; the map-layer XP
    // path reads the map's copy, so install this probe's table.
    let mut stores = f3_stores();
    stores.player_infos = player_infos();
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(stores),
        WorldRng::from_seed(93),
    );
    let owner_guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, 71);
    map.add_player(
        Player::materialize(
            load,
            &MaterializeInputs {
                infos: &infos,
                race: None,
                power_type: 1,
                display_scale: 1.0,
                model: None,
                saved_map_known: true,
                saved_map_is_instance: false,
                max_money: MAX_MONEY_AMOUNT,
                now_unix: 1_800_000_000,
                rest_rates: RestRates::default(),
                skills: None,
                item_prototypes: None,
                quest_templates: None,
                taxi: None,
            },
        )
        .expect("materialize"),
        &RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    map.load_current_pet(owner_guid);
    let pet = map.pet_of(owner_guid).expect("pet loads as current");
    // The load path clamps the pet to the owner level, so plant the
    // below-owner start level post-load (level-up sync is the gap
    // under test, not load).
    map.creatures
        .get_mut(&pet)
        .expect("pet creature")
        .unit
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_FIELD_LEVEL, 45);
    let pet_level = |map: &mut Map| {
        map.creatures
            .get_mut(&pet)
            .expect("pet creature")
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_LEVEL)
    };
    assert_eq!(pet_level(&mut map), 45, "fixture must start the pet at 45");
    // Enough XP to force at least one owner level, granted via
    // the map layer so the level-up emit path (pet sync) runs.
    let next = infos.xp_for_level(50);
    map.reward_quest_xp(owner_guid, next.max(1));
    let owner_level = map
        .players
        .get_mut(&owner_guid)
        .expect("owner")
        .player
        .unit
        .world
        .object
        .values()
        .get_u32(offsets::UNIT_FIELD_LEVEL);
    assert!(
        owner_level > 50,
        "fixture must level the owner, got {owner_level}"
    );
    assert_eq!(
        pet_level(&mut map),
        owner_level,
        "SUMMON pet must level with the owner to {owner_level}"
    );
}

// EXC-DRV-30 ARMB negative control: HUNTER pets cap to the
// owner level instead of always-levelling
// (`Pet::SynchronizeLevelWithOwner`, `Pet.cpp:2325-2330`).
// Hunter rows load at row level (no clamp), so both cases
// plant the start level in the row.
#[test]
fn probe_drv30_hunter_pet_caps_to_owner() {
    for (start, expected) in [(45, 45), (55, 51)] {
        let infos = player_infos();
        let mut load = player_load(71, vec![]);
        load.row.level = 50;
        let mut prow = pet_row(PET_NUMBER, PET_TYPE_HUNTER);
        prow.level = start;
        load.pets = vec![prow];
        let mut stores = f3_stores();
        stores.player_infos = player_infos();
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::new(stores),
            WorldRng::from_seed(93),
        );
        let owner_guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, 71);
        map.add_player(
            Player::materialize(
                load,
                &MaterializeInputs {
                    infos: &infos,
                    race: None,
                    power_type: 1,
                    display_scale: 1.0,
                    model: None,
                    saved_map_known: true,
                    saved_map_is_instance: false,
                    max_money: MAX_MONEY_AMOUNT,
                    now_unix: 1_800_000_000,
                    rest_rates: RestRates::default(),
                    skills: None,
                    item_prototypes: None,
                    quest_templates: None,
                    taxi: None,
                },
            )
            .expect("materialize"),
            &RespawnTimes::default(),
            1_800_000_000,
            0,
        );
        map.load_current_pet(owner_guid);
        let pet = map.pet_of(owner_guid).expect("pet loads as current");
        let pet_level = |map: &Map| {
            map.creatures
                .get(&pet)
                .expect("pet creature")
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::UNIT_FIELD_LEVEL)
        };
        assert_eq!(
            pet_level(&map),
            start,
            "fixture must start the hunter pet at {start}"
        );
        let next = infos.xp_for_level(50);
        map.reward_quest_xp(owner_guid, next.max(1));
        let owner_level = map
            .players
            .get(&owner_guid)
            .expect("owner")
            .player
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::UNIT_FIELD_LEVEL);
        assert_eq!(owner_level, 51, "fixture must level the owner to 51");
        assert_eq!(
            pet_level(&map),
            expected,
            "HUNTER pet from {start} must sit at {expected} when the owner dings 51"
        );
    }
}
