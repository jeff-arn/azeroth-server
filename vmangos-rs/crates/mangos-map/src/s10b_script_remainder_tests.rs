//! S10b DB-script remainder tests: item (17/40), taxi (30),
//! meetingstone (36), game-event (53), guardian (56), the map-event
//! trigger store with commands 61-66/69 (plus target types 22-24),
//! script fan-out (68/90/92), GO summon (76), fly (77), the
//! creature-group narrows (78/79), and command state (88) through the
//! real `script_command_start_direct` dispatch. Oracle references are
//! `ScriptCommands.cpp` family arms, `Map::StartScriptedEvent` plus
//! `ScriptedEvent` in `Map.h`/`Map.cpp`, and the 22-24 target arms in
//! `ScriptMgr.cpp`. No DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::MovementFlags;
use mangos_protocol::opcode_table::opcode_id;
use mangos_scripts_engine::{Condition, script_target};
use mangos_scripts_engine::{SF_GENERAL_ABORT_ON_FAILURE, ScriptInfo, command, condition_type};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::game_events::{GameEventData, GameEvents};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemPrototypes};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};
use mangos_world_data::taxi::{TaxiNode, TaxiPath, TaxiPathNode, TaxiStore};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::pets::{COMMAND_STAY, PetState};
use crate::stores::WorldStores;

const ITEM_ID: u32 = 5001;
const TAXI_PATH_ID: u32 = 91;
const TAXI_NODE_A: u32 = 7;
const TAXI_NODE_B: u32 = 8;
const GAME_EVENT_ID: u32 = 5;
const TALKER_ENTRY: u32 = 12_001;
const GUARD_ENTRY: u32 = 12_002;
const OTHER_ENTRY: u32 = 12_003;
const TALKER_SPAWN_LOW: u32 = 300_001;
const PET_SPAWN_LOW: u32 = 300_002;
const GO_ENTRY: u32 = 9001;
const GENERIC_OK: u32 = 7001;
const GENERIC_FAIL: u32 = 7002;
const ALWAYS_TRUE_COND: u32 = 9101;
const GENERIC_OK_I32: i32 = 7001;
const GENERIC_FAIL_I32: i32 = 7002;
const ALWAYS_TRUE_COND_I32: i32 = 9101;
const HOME_X: f32 = -8948.0;
const HOME_Y: f32 = -130.0;
const HOME_Z: f32 = 83.5;

fn test_infos() -> mangos_world_data::player_info::PlayerInfos {
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 1),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 14,
                position_x: HOME_X,
                position_y: HOME_Y,
                position_z: HOME_Z,
                orientation: 0.0,
                display_id_m: 51,
                display_id_f: 52,
            },
        )]),
        HashMap::from([(
            1,
            vec![
                PlayerClassLevelInfo {
                    basehealth: 100,
                    basemana: 100
                };
                60
            ],
        )]),
        HashMap::from([((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S10b{guid}"),
            race: 1,
            class: 1,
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
            position_x: HOME_X,
            position_y: HOME_Y,
            position_z: HOME_Z,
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
        pets: Vec::new(),
    }
}

fn materialize(guid: u32, infos: &mangos_world_data::player_info::PlayerInfos) -> Player {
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
    Player::materialize(test_load(guid), &inputs).expect("materialize")
}

fn template(entry: u32) -> CreatureInfo {
    CreatureInfo {
        entry,
        name: format!("S10b{entry}"),
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }
}

fn generic_step(id: u32) -> ScriptInfo {
    ScriptInfo {
        id,
        delay: 0,
        command: command::TALK,
        condition_id: 0,
        datalong: [0; 4],
        data_flags: 0,
        dataint: [0; 4],
        target_type: 0,
        target_param1: 0,
        target_param2: 0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        o: 0.0,
    }
}

#[allow(clippy::too_many_lines)] // one store row per covered family
fn s10b_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(TALKER_ENTRY),
        template(GUARD_ENTRY),
        template(OTHER_ENTRY),
        template(70),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    let spawn_at = |low_entry: u32, low: u32| {
        let mut spawn = CreatureSpawn::default();
        spawn.creature_id[0] = low_entry;
        spawn.spawntimesecsmin = 3600;
        spawn.spawntimesecsmax = 3600;
        spawn.position = WorldLocation {
            map_id: 0,
            x: HOME_X,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        };
        (low, spawn)
    };
    stores.spawns = SpawnData::from_creatures_for_tests(vec![
        spawn_at(TALKER_ENTRY, TALKER_SPAWN_LOW),
        spawn_at(GUARD_ENTRY, PET_SPAWN_LOW),
    ]);
    stores.item_prototypes = ItemPrototypes::from_entries_for_tests(HashMap::from([(
        ITEM_ID,
        ItemPrototype {
            item_id: ITEM_ID,
            class: 0,
            subclass: 0,
            inventory_type: 0,
            stackable: 20,
            max_count: 0,
            buy_count: 1,
            ..Default::default()
        },
    )]));
    let node = |id: u32, x: f32| TaxiNode {
        id,
        map_id: 0,
        x,
        y: HOME_Y,
        z: HOME_Z,
        mount_creature_id: [70, 70],
    };
    let vertex = |index: u32, x: f32| TaxiPathNode {
        path: TAXI_PATH_ID,
        index,
        map_id: 0,
        x,
        y: HOME_Y,
        z: HOME_Z,
        action_flag: 0,
        delay: 0,
    };
    stores.taxi = TaxiStore::from_parts_for_tests(
        vec![node(TAXI_NODE_A, HOME_X), node(TAXI_NODE_B, HOME_X + 10.0)],
        vec![TaxiPath {
            id: TAXI_PATH_ID,
            from: TAXI_NODE_A,
            to: TAXI_NODE_B,
            price: 10,
        }],
        vec![vertex(0, HOME_X), vertex(1, HOME_X + 10.0)],
    );
    stores.game_events = GameEvents::from_fixtures_for_tests(
        vec![(
            GAME_EVENT_ID as u16,
            GameEventData {
                length_min: 1,
                ..Default::default()
            },
        )],
        vec![],
        vec![],
    );
    stores.gameobject_templates =
        GameObjectTemplates::from_entries_for_tests(vec![GameObjectInfo {
            id: GO_ENTRY,
            name: "S10bGO".into(),
            ..Default::default()
        }]);
    stores
        .scripts
        .generic_scripts
        .insert(GENERIC_OK, vec![generic_step(GENERIC_OK)]);
    stores
        .scripts
        .generic_scripts
        .insert(GENERIC_FAIL, vec![generic_step(GENERIC_FAIL)]);
    stores.scripts.conditions.insert(
        ALWAYS_TRUE_COND,
        Condition {
            entry: ALWAYS_TRUE_COND,
            cond_type: condition_type::NONE,
            values: [0; 4],
            flags: 0,
        },
    );
    stores
}

fn mk(cmd: u32, d: [u32; 4], ints: [i32; 4], abort: bool) -> ScriptInfo {
    ScriptInfo {
        id: 901_001,
        delay: 0,
        command: cmd,
        condition_id: 0,
        datalong: d,
        data_flags: if abort {
            SF_GENERAL_ABORT_ON_FAILURE
        } else {
            0
        },
        dataint: ints,
        target_type: 0,
        target_param1: 0,
        target_param2: 0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        o: 0.0,
    }
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
    mate: ObjectGuid,
    talker: ObjectGuid,
}

fn setup() -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s10b_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(10),
    );
    let player = materialize(71, &infos).unit.guid();
    let mate = materialize(72, &infos).unit.guid();
    for p in [materialize(71, &infos), materialize(72, &infos)] {
        map.add_player(p, &RespawnTimes::default(), 1_800_000_000, 0);
    }
    let talker = map
        .spawn_creature(TALKER_SPAWN_LOW, &RespawnTimes::default())
        .expect("talk spawn");
    let _ = map.drain_events();
    Fixture {
        map,
        player,
        mate,
        talker,
    }
}

fn inv_count(map: &Map, player: ObjectGuid, item_id: u32) -> u32 {
    map.players.get(&player).map_or(0, |e| {
        e.player
            .deferred
            .inventory
            .iter()
            .filter(|r| r.item.item_id == item_id)
            .map(|r| r.item.count)
            .sum()
    })
}

fn packet_to(events: &[MapEvent], to: ObjectGuid, opcode: u16) -> bool {
    events.iter().any(|e| match e {
        MapEvent::Packet { to: dest, packet } => *dest == to && packet.opcode() == opcode,
        _ => false,
    })
}

fn scheduled_sources(map: &Map, script_id: u32) -> Vec<ObjectGuid> {
    map.script_schedule
        .values()
        .filter(|s| s.info.id == script_id)
        .map(|s| s.source)
        .collect()
}

/// `CREATE_ITEM` stores the granted stacks and pushes
/// `SMSG_ITEM_PUSH_RESULT` (`ScriptCommand_CreateItem`, target
/// player first).
#[test]
fn create_item_stores_and_pushes() {
    let mut fx = setup();
    let info = mk(command::CREATE_ITEM, [ITEM_ID, 3, 0, 0], [0; 4], false);
    let abort = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!abort);
    assert_eq!(inv_count(&fx.map, fx.player, ITEM_ID), 3);
    let events = fx.map.drain_events();
    assert!(packet_to(
        &events,
        fx.player,
        opcode_id::SMSG_ITEM_PUSH_RESULT
    ));
}

/// `CREATE_ITEM` with an unknown item id is a silent no-op,
/// never an abort (the `StoreNewItem` null arm).
#[test]
fn create_item_unknown_item_silent() {
    let mut fx = setup();
    let info = mk(command::CREATE_ITEM, [999_999, 1, 0, 0], [0; 4], true);
    let abort = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!abort);
    assert_eq!(inv_count(&fx.map, fx.player, 999_999), 0);
}

/// `CREATE_ITEM` with no player aborts
/// (`ToPlayer(target) || ToPlayer(source)` miss).
#[test]
fn create_item_no_player_aborts() {
    let mut fx = setup();
    let info = mk(command::CREATE_ITEM, [ITEM_ID, 1, 0, 0], [0; 4], true);
    let abort = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), None);
    assert!(abort);
}

/// `REMOVE_ITEM` destroys stacks and emits the persist event
/// (`ScriptCommand_RemoveItem` + `DestroyItemCount`).
#[test]
fn remove_item_destroys_and_persists() {
    let mut fx = setup();
    let grant = mk(command::CREATE_ITEM, [ITEM_ID, 3, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&grant, None, Some(fx.player))
    );
    let remove = mk(command::REMOVE_ITEM, [ITEM_ID, 2, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&remove, Some(fx.player), None)
    );
    assert_eq!(inv_count(&fx.map, fx.player, ITEM_ID), 1);
    let events = fx.map.drain_events();
    assert!(events.iter().any(|e| matches!(
        e,
        MapEvent::ItemCountsChanged { player, changes }
        if *player == fx.player && !changes.is_empty()
    )));
}

/// `REMOVE_ITEM` with no player aborts.
#[test]
fn remove_item_no_player_aborts() {
    let mut fx = setup();
    let info = mk(command::REMOVE_ITEM, [ITEM_ID, 1, 0, 0], [0; 4], true);
    let abort = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), None);
    assert!(abort);
}

/// `SEND_TAXI_PATH` starts the path-id flight
/// (`Player::ActivateTaxiPathTo(path, nocheck)`): the reply is
/// `ERR_TAXIOK` and both nodes land in the destinations.
#[test]
fn taxi_path_starts_flight() {
    let mut fx = setup();
    fx.map.modify_money(fx.player, 10_000);
    let info = mk(
        command::SEND_TAXI_PATH,
        [TAXI_PATH_ID, 0, 0, 0],
        [0; 4],
        false,
    );
    let abort = fx
        .map
        .script_command_start_direct(&info, Some(fx.player), None);
    assert!(!abort);
    let entry = fx.map.players.get(&fx.player).expect("player");
    assert_eq!(
        entry.player.taxi_destinations,
        vec![TAXI_NODE_A, TAXI_NODE_B]
    );
    let events = fx.map.drain_events();
    let replies: Vec<u32> = events
        .iter()
        .filter_map(|e| match e {
            MapEvent::Packet { to: dest, packet }
                if *dest == fx.player && packet.opcode() == opcode_id::SMSG_ACTIVATETAXIREPLY =>
            {
                let body = packet.body();
                (body.len() >= 4)
                    .then(|| u32::from_le_bytes(body[0..4].try_into().unwrap_or([0; 4])))
            }
            _ => None,
        })
        .collect();
    assert!(replies.contains(&0));
}

/// `SEND_TAXI_PATH` with an unknown path id aborts.
#[test]
fn taxi_unknown_path_aborts() {
    let mut fx = setup();
    let info = mk(command::SEND_TAXI_PATH, [424_242, 0, 0, 0], [0; 4], true);
    let abort = fx
        .map
        .script_command_start_direct(&info, Some(fx.player), None);
    assert!(abort);
}

/// `SEND_TAXI_PATH` with no player aborts.
#[test]
fn taxi_no_player_aborts() {
    let mut fx = setup();
    let info = mk(
        command::SEND_TAXI_PATH,
        [TAXI_PATH_ID, 0, 0, 0],
        [0; 4],
        true,
    );
    let abort = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), None);
    assert!(abort);
}

/// `MEETINGSTONE` with a player is a validated no-op
/// (permanent deviation: no LFG queue exists).
#[test]
fn meetingstone_present_noop() {
    let mut fx = setup();
    let info = mk(command::MEETINGSTONE, [14, 0, 0, 0], [0; 4], false);
    let abort = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!abort);
    assert!(fx.map.drain_events().is_empty());
}

/// `MEETINGSTONE` with no player aborts.
#[test]
fn meetingstone_missing_aborts() {
    let mut fx = setup();
    let info = mk(command::MEETINGSTONE, [14, 0, 0, 0], [0; 4], true);
    let abort = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), None);
    assert!(abort);
}

/// `GAME_EVENT` toggles one event in the active set
/// (map spawn/data halves).
#[test]
fn game_event_start_stop() {
    let mut fx = setup();
    let start = mk(command::GAME_EVENT, [GAME_EVENT_ID, 1, 0, 0], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&start, None, None));
    assert!(fx.map.active_game_events.contains(&(GAME_EVENT_ID as u16)));
    let stop = mk(command::GAME_EVENT, [GAME_EVENT_ID, 0, 0, 0], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&stop, None, None));
    assert!(!fx.map.active_game_events.contains(&(GAME_EVENT_ID as u16)));
}

/// `GAME_EVENT` with an unknown id stays silent, never aborts.
#[test]
fn game_event_unknown_silent() {
    let mut fx = setup();
    let info = mk(command::GAME_EVENT, [999_999, 1, 0, 0], [0; 4], true);
    assert!(!fx.map.script_command_start_direct(&info, None, None));
    assert!(fx.map.active_game_events.is_empty());
}

/// `REMOVE_GUARDIANS` removes only the matching entry, and
/// everything with entry 0 (`RemoveGuardiansWithEntry` +
/// `RemoveGuardians` over owned temp summons).
#[test]
fn guardian_entry_filter() {
    let mut fx = setup();
    let pos = fx.map.object_position(fx.talker).expect("talker pos");
    let guard = fx
        .map
        .summon_creature(GUARD_ENTRY, pos, fx.talker, 0, 0)
        .expect("guard summon");
    let other = fx
        .map
        .summon_creature(OTHER_ENTRY, pos, fx.talker, 0, 0)
        .expect("other summon");
    let remove_other = mk(
        command::REMOVE_GUARDIANS,
        [OTHER_ENTRY, 0, 0, 0],
        [0; 4],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&remove_other, Some(fx.talker), None)
    );
    assert!(!fx.map.creatures.contains_key(&other));
    assert!(fx.map.creatures.contains_key(&guard));
    let remove_all = mk(command::REMOVE_GUARDIANS, [0, 0, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&remove_all, Some(fx.talker), None)
    );
    assert!(!fx.map.creatures.contains_key(&guard));
}

/// `REMOVE_GUARDIANS` needs a unit source.
#[test]
fn guardian_requires_unit_aborts() {
    let mut fx = setup();
    let info = mk(command::REMOVE_GUARDIANS, [0, 0, 0, 0], [0; 4], true);
    let abort = fx.map.script_command_start_direct(&info, None, None);
    assert!(abort);
}

/// `START_MAP_EVENT` stores the row, a duplicate start aborts,
/// `END_MAP_EVENT` fires the success script, and the tick erases
/// the row (`StartScriptedEvent` + `EndEvent` + update pass).
#[test]
fn map_event_start_end_lifecycle() {
    let mut fx = setup();
    let start = mk(
        command::START_MAP_EVENT,
        [50, 3600, 0, 0],
        [0, GENERIC_OK_I32, 0, 0],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&start, Some(fx.talker), Some(fx.player))
    );
    assert!(fx.map.scripted_events.contains_key(&50));
    let dup = mk(
        command::START_MAP_EVENT,
        [50, 3600, 0, 0],
        [0, GENERIC_OK_I32, 0, 0],
        true,
    );
    assert!(
        fx.map
            .script_command_start_direct(&dup, Some(fx.talker), Some(fx.player))
    );
    let end_missing = mk(command::END_MAP_EVENT, [51, 1, 0, 0], [0; 4], true);
    assert!(fx.map.script_command_start_direct(&end_missing, None, None));
    let end = mk(command::END_MAP_EVENT, [50, 1, 0, 0], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&end, None, None));
    assert!(scheduled_sources(&fx.map, GENERIC_OK).contains(&fx.talker));
    fx.map.update_scripted_events();
    assert!(!fx.map.scripted_events.contains_key(&50));
}

/// An expired event ends with failure: the failure script fires
/// and the row leaves on the tick.
#[test]
fn map_event_expiry_fires_failure() {
    let mut fx = setup();
    fx.map.now_unix = 100;
    let start = mk(
        command::START_MAP_EVENT,
        [51, 10, 0, 0],
        [0, 0, 0, GENERIC_FAIL_I32],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&start, Some(fx.talker), Some(fx.player))
    );
    fx.map.now_unix = 111;
    fx.map.update_scripted_events();
    assert!(!fx.map.scripted_events.contains_key(&51));
    assert!(scheduled_sources(&fx.map, GENERIC_FAIL).contains(&fx.talker));
}

/// A satisfied success condition fires the success script from
/// the tick (`ScriptedEvent::UpdateEvent` success arm).
#[test]
fn map_event_success_condition_fires() {
    let mut fx = setup();
    let start = mk(
        command::START_MAP_EVENT,
        [52, 3600, 0, 0],
        [ALWAYS_TRUE_COND_I32, GENERIC_OK_I32, 0, 0],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&start, Some(fx.talker), Some(fx.player))
    );
    fx.map.update_scripted_events();
    assert!(!fx.map.scripted_events.contains_key(&52));
    assert!(scheduled_sources(&fx.map, GENERIC_OK).contains(&fx.talker));
    assert!(scheduled_sources(&fx.map, GENERIC_FAIL).is_empty());
}

/// `SET_MAP_EVENT_DATA` raw/increment/decrement (floored at
/// zero) and `EDIT_MAP_EVENT` word overwrite; missing events
/// abort.
#[test]
fn map_event_data_and_edit() {
    let mut fx = setup();
    let missing = mk(command::SET_MAP_EVENT_DATA, [54, 1, 7, 0], [0; 4], true);
    assert!(fx.map.script_command_start_direct(&missing, None, None));
    let start = mk(command::START_MAP_EVENT, [54, 3600, 0, 0], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&start, None, None));
    let raw = mk(command::SET_MAP_EVENT_DATA, [54, 1, 7, 0], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&raw, None, None));
    let inc = mk(command::SET_MAP_EVENT_DATA, [54, 1, 3, 1], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&inc, None, None));
    let dec = mk(command::SET_MAP_EVENT_DATA, [54, 1, 20, 2], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&dec, None, None));
    assert_eq!(
        fx.map
            .scripted_events
            .get(&54)
            .and_then(|e| e.data.get(&1))
            .copied(),
        Some(0)
    );
    let edit = mk(
        command::EDIT_MAP_EVENT,
        [54, 0, 0, 0],
        [ALWAYS_TRUE_COND_I32, GENERIC_OK_I32, -1, -1],
        false,
    );
    assert!(!fx.map.script_command_start_direct(&edit, None, None));
    let event = fx.map.scripted_events.get(&54).expect("event");
    assert_eq!(event.success_condition, ALWAYS_TRUE_COND);
    assert_eq!(event.success_script, GENERIC_OK);
    assert_eq!(event.failure_condition, 0);
}

/// `ADD_MAP_EVENT_TARGET` adds (and refreshes) the source;
/// `REMOVE_MAP_EVENT_TARGET` self-mode drops it; missing
/// events abort both ways.
#[test]
fn map_event_targets_add_remove() {
    let mut fx = setup();
    let add_missing = mk(
        command::ADD_MAP_EVENT_TARGET,
        [55, 0, 0, 0],
        [0, 0, 0, 0],
        true,
    );
    assert!(
        fx.map
            .script_command_start_direct(&add_missing, Some(fx.talker), None)
    );
    let start = mk(command::START_MAP_EVENT, [55, 3600, 0, 0], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&start, None, None));
    let add = mk(
        command::ADD_MAP_EVENT_TARGET,
        [55, 0, 0, 0],
        [0, GENERIC_OK_I32, 0, 0],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&add, Some(fx.talker), None)
    );
    assert!(
        !fx.map
            .script_command_start_direct(&add, Some(fx.talker), None)
    );
    assert_eq!(
        fx.map
            .scripted_events
            .get(&55)
            .expect("event")
            .extra_targets
            .len(),
        1
    );
    let remove = mk(
        command::REMOVE_MAP_EVENT_TARGET,
        [55, 0, 0, 0],
        [0; 4],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&remove, Some(fx.talker), None)
    );
    assert!(
        fx.map
            .scripted_events
            .get(&55)
            .expect("event")
            .extra_targets
            .is_empty()
    );
    let remove_missing = mk(
        command::REMOVE_MAP_EVENT_TARGET,
        [56, 0, 0, 0],
        [0; 4],
        true,
    );
    assert!(
        fx.map
            .script_command_start_direct(&remove_missing, Some(fx.talker), None)
    );
}

/// Target types 22-24 resolve from the stored event; missing
/// events and entry misses return `None` (`ScriptMgr.cpp`
/// `GetTargetByType` arms).
#[test]
fn map_event_target_types_resolve() {
    let mut fx = setup();
    let start = mk(command::START_MAP_EVENT, [56, 3600, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&start, Some(fx.talker), Some(fx.player))
    );
    assert_eq!(
        fx.map
            .get_target_by_type(None, None, script_target::MAP_EVENT_SOURCE, 56, 0, None),
        Some(fx.talker)
    );
    assert_eq!(
        fx.map
            .get_target_by_type(None, None, script_target::MAP_EVENT_TARGET, 56, 0, None),
        Some(fx.player)
    );
    assert_eq!(
        fx.map.get_target_by_type(
            None,
            None,
            script_target::MAP_EVENT_EXTRA_TARGET,
            56,
            TALKER_ENTRY,
            None
        ),
        None
    );
    assert_eq!(
        fx.map
            .get_target_by_type(None, None, script_target::MAP_EVENT_SOURCE, 57, 0, None),
        None
    );
    let add = mk(
        command::ADD_MAP_EVENT_TARGET,
        [56, 0, 0, 0],
        [0, 0, 0, 0],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&add, Some(fx.talker), None)
    );
    assert_eq!(
        fx.map.get_target_by_type(
            None,
            None,
            script_target::MAP_EVENT_EXTRA_TARGET,
            56,
            TALKER_ENTRY,
            None
        ),
        Some(fx.talker)
    );
}

/// `START_SCRIPT_FOR_ALL` fans the generic script out to every
/// creature of the entry in radius; entry misses schedule
/// nothing (`AllWorldObjectsInRange` + entry gate).
#[test]
fn fanout_for_all_creatures() {
    let mut fx = setup();
    let info = mk(
        command::START_SCRIPT_FOR_ALL,
        [GENERIC_OK, 2, TALKER_ENTRY, 50_000],
        [0; 4],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&info, Some(fx.talker), Some(fx.player))
    );
    let sources = scheduled_sources(&fx.map, GENERIC_OK);
    assert!(!sources.is_empty());
    assert!(sources.iter().all(|s| *s == fx.talker));
    let miss = mk(
        command::START_SCRIPT_FOR_ALL,
        [GENERIC_OK, 2, 999_999, 50_000],
        [0; 4],
        false,
    );
    let before = scheduled_sources(&fx.map, GENERIC_OK).len();
    assert!(
        !fx.map
            .script_command_start_direct(&miss, Some(fx.talker), Some(fx.player))
    );
    assert_eq!(scheduled_sources(&fx.map, GENERIC_OK).len(), before);
}

/// `START_SCRIPT_FOR_ALL` needs a present source.
#[test]
fn fanout_for_all_needs_source() {
    let mut fx = setup();
    let info = mk(
        command::START_SCRIPT_FOR_ALL,
        [GENERIC_OK, 2, TALKER_ENTRY, 50_000],
        [0; 4],
        true,
    );
    assert!(fx.map.script_command_start_direct(&info, None, None));
}

/// `START_SCRIPT_ON_GROUP` fans out to same-map group members;
/// a creature source fans out to its creature-group leader and
/// members (`ScriptCommands.cpp:2461-2474`, S17 wires the store).
#[test]
fn fanout_group_members_and_creature_group() {
    let mut fx = setup();
    for guid in [fx.player, fx.mate] {
        fx.map
            .players
            .get_mut(&guid)
            .expect("player")
            .player
            .group_id = Some(7);
    }
    let info = mk(
        command::START_SCRIPT_ON_GROUP,
        [GENERIC_OK, 0, 0, 0],
        [100, 0, 0, 0],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&info, Some(fx.player), Some(fx.talker))
    );
    let sources = scheduled_sources(&fx.map, GENERIC_OK);
    assert!(sources.contains(&fx.player));
    assert!(sources.contains(&fx.mate));
    let creature = mk(
        command::START_SCRIPT_ON_GROUP,
        [GENERIC_OK, 0, 0, 0],
        [100, 0, 0, 0],
        false,
    );
    let before = scheduled_sources(&fx.map, GENERIC_OK).len();
    assert!(
        !fx.map
            .script_command_start_direct(&creature, Some(fx.talker), Some(fx.player))
    );
    let after = scheduled_sources(&fx.map, GENERIC_OK);
    assert_eq!(after.len(), before + 1);
    assert!(after.contains(&fx.talker));
    // Grouped creature source fans out to the leader and the other
    // members as well (`ScriptCommands.cpp:2461-2474`).
    let buddy = fx
        .map
        .spawn_creature(PET_SPAWN_LOW, &RespawnTimes::default())
        .expect("buddy spawn");
    fx.map
        .join_creature_group(buddy, PET_SPAWN_LOW, buddy, PET_SPAWN_LOW, 0.0, 0.0, 0);
    fx.map.join_creature_group(
        fx.talker,
        TALKER_SPAWN_LOW,
        buddy,
        PET_SPAWN_LOW,
        3.0,
        0.0,
        0,
    );
    let before = scheduled_sources(&fx.map, GENERIC_OK).len();
    assert!(
        !fx.map
            .script_command_start_direct(&creature, Some(fx.talker), Some(fx.player))
    );
    let after = scheduled_sources(&fx.map, GENERIC_OK);
    assert_eq!(after.len(), before + 2);
    assert!(after.contains(&fx.talker));
    assert!(after.contains(&buddy));
}

/// `START_SCRIPT_ON_ZONE` reaches every player in the zone, and
/// their pets with `withPets`; other zones stay silent
/// (`m_mapRefManager` arm).
#[test]
fn fanout_zone_players() {
    let mut fx = setup();
    fx.map.players.get_mut(&fx.mate).expect("mate").zone_id = 99;
    let info = mk(
        command::START_SCRIPT_ON_ZONE,
        [GENERIC_OK, 0, 1, 0],
        [0; 4],
        false,
    );
    assert!(
        !fx.map
            .script_command_start_direct(&info, Some(fx.talker), Some(fx.player))
    );
    let sources = scheduled_sources(&fx.map, GENERIC_OK);
    assert!(sources.contains(&fx.player));
    assert!(!sources.contains(&fx.mate));
}

/// `SUMMON_OBJECT` materializes the GO at the source position;
/// unknown entries are a silent no-op.
#[test]
fn summon_object_spawns_go() {
    let mut fx = setup();
    let before = fx.map.gameobjects.len();
    let info = mk(command::SUMMON_OBJECT, [GO_ENTRY, 30, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&info, Some(fx.talker), None)
    );
    assert_eq!(fx.map.gameobjects.len(), before + 1);
    let talker_pos = fx.map.object_position(fx.talker).expect("talker pos");
    assert!(fx.map.gameobjects.values().any(|go| {
        go.world
            .object
            .values()
            .get_u32(mangos_protocol::update_field_table::offsets::OBJECT_FIELD_ENTRY)
            == GO_ENTRY
            && (go.world.position().x - talker_pos.x).abs() < 0.01
    }));
    let missing = mk(command::SUMMON_OBJECT, [999_999, 30, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&missing, Some(fx.talker), None)
    );
    assert_eq!(fx.map.gameobjects.len(), before + 1);
}

/// `SET_FLY` flips the movement flag both ways
/// (`Unit::SetFly`).
#[test]
fn fly_flag_flip() {
    let mut fx = setup();
    let on = mk(command::SET_FLY, [1, 0, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&on, Some(fx.talker), None)
    );
    assert!(
        fx.map
            .creatures
            .get(&fx.talker)
            .expect("talker")
            .unit
            .world
            .movement_info
            .flags
            .has(MovementFlags::FLYING)
    );
    let off = mk(command::SET_FLY, [0, 0, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&off, Some(fx.talker), None)
    );
    assert!(
        !fx.map
            .creatures
            .get(&fx.talker)
            .expect("talker")
            .unit
            .world
            .movement_info
            .flags
            .has(MovementFlags::FLYING)
    );
}

/// `SET_FLY` needs a unit source.
#[test]
fn fly_needs_unit() {
    let mut fx = setup();
    let info = mk(command::SET_FLY, [1, 0, 0, 0], [0; 4], true);
    assert!(fx.map.script_command_start_direct(&info, None, None));
}

/// `JOIN_CREATURE_GROUP` / `LEAVE_CREATURE_GROUP` run the S17
/// formation store (`ScriptCommands.cpp:2226-2261`): the join groups
/// the source under the target and only the abort flag propagates on
/// validation failure.
#[test]
fn group_narrows_to_s17() {
    let mut fx = setup();
    let buddy = fx
        .map
        .spawn_creature(PET_SPAWN_LOW, &RespawnTimes::default())
        .expect("buddy spawn");
    let join = mk(command::JOIN_CREATURE_GROUP, [0, 0, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&join, Some(fx.talker), Some(buddy))
    );
    assert_eq!(
        fx.map.creature_group_leader_low(fx.talker),
        Some(PET_SPAWN_LOW)
    );
    let join_abort = mk(command::JOIN_CREATURE_GROUP, [0, 0, 0, 0], [0; 4], true);
    assert!(
        !fx.map
            .script_command_start_direct(&join_abort, Some(fx.talker), Some(buddy))
    );
    let join_no_source = mk(command::JOIN_CREATURE_GROUP, [0, 0, 0, 0], [0; 4], true);
    assert!(
        fx.map
            .script_command_start_direct(&join_no_source, None, Some(buddy))
    );
    let leave = mk(command::LEAVE_CREATURE_GROUP, [0, 0, 0, 0], [0; 4], true);
    assert!(
        !fx.map
            .script_command_start_direct(&leave, Some(fx.talker), None)
    );
    assert_eq!(fx.map.creature_group_leader_low(fx.talker), None);
    let leave_no_source = mk(command::LEAVE_CREATURE_GROUP, [0, 0, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&leave_no_source, None, None)
    );
}

/// `SET_COMMAND_STATE` drives a controlled pet's command state
/// via the `pet_command` seam (`HandlePetCommand` pet half).
#[test]
fn cmd_state_pet_stay() {
    let mut fx = setup();
    let pet = fx
        .map
        .spawn_creature(PET_SPAWN_LOW, &RespawnTimes::default())
        .expect("pet spawn");
    fx.map.pets.insert(
        pet,
        PetState {
            owner: fx.player,
            pet_number: 1,
            pet_type: 0,
            created_by_spell: 0,
            react_state: 0,
            command_state: 1,
            commanded_victim: None,
            action_bar: [(0, 0); 10],
            spells: vec![],
            teach_spells: vec![],
            loyalty_points: 0,
            training_points: 0,
            reset_talents_cost: 0,
            reset_talents_time: 0,
            enabled: true,
        },
    );
    let info = mk(command::SET_COMMAND_STATE, [0, 0, 0, 0], [0; 4], false);
    assert!(
        !fx.map
            .script_command_start_direct(&info, Some(pet), Some(fx.player))
    );
    assert_eq!(
        fx.map.pets.get(&pet).expect("pet").command_state,
        COMMAND_STAY
    );
}

/// `SET_COMMAND_STATE` on a non-pet creature is a silent no-op
/// (`HandlePetCommand` returns void: a charm-less creature logs
/// and returns). Only a non-creature source aborts.
#[test]
fn cmd_state_non_pet_silent() {
    let mut fx = setup();
    let info = mk(command::SET_COMMAND_STATE, [0, 0, 0, 0], [0; 4], true);
    assert!(
        !fx.map
            .script_command_start_direct(&info, Some(fx.talker), Some(fx.player))
    );
    assert!(!fx.map.pets.contains_key(&fx.talker));
}

/// `SET_COMMAND_STATE` with a non-creature source aborts.
#[test]
fn cmd_state_non_creature_aborts() {
    let mut fx = setup();
    let info = mk(command::SET_COMMAND_STATE, [0, 0, 0, 0], [0; 4], true);
    assert!(
        fx.map
            .script_command_start_direct(&info, Some(fx.player), Some(fx.talker))
    );
}

/// `ADD_MAP_EVENT_TARGET` with an out-of-world source is a silent
/// no-op (the `IsInWorld` gate inside `AddOrUpdateExtraTarget`).
#[test]
fn map_event_add_absent_source_silent() {
    use mangos_guid::HighGuid;
    let mut fx = setup();
    let start = mk(command::START_MAP_EVENT, [57, 3600, 0, 0], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&start, None, None));
    let absent = ObjectGuid::new(HighGuid::UNIT, 999_999);
    assert_ne!(absent, ObjectGuid::EMPTY);
    let add = mk(
        command::ADD_MAP_EVENT_TARGET,
        [57, 0, 0, 0],
        [0, 0, 0, 0],
        true,
    );
    assert!(!fx.map.script_command_start_direct(&add, Some(absent), None));
    assert!(
        fx.map
            .scripted_events
            .get(&57)
            .expect("event")
            .extra_targets
            .is_empty()
    );
}

/// Unknown remove-target modes, set-data types, and send targets
/// are silent no-ops (the oracle switches have no `default` arm).
#[test]
fn map_event_unknown_modes_silent() {
    let mut fx = setup();
    let start = mk(command::START_MAP_EVENT, [58, 3600, 0, 0], [0; 4], false);
    assert!(!fx.map.script_command_start_direct(&start, None, None));
    let remove = mk(
        command::REMOVE_MAP_EVENT_TARGET,
        [58, 0, 9, 0],
        [0; 4],
        true,
    );
    assert!(!fx.map.script_command_start_direct(&remove, None, None));
    let set = mk(command::SET_MAP_EVENT_DATA, [58, 1, 7, 9], [0; 4], true);
    assert!(!fx.map.script_command_start_direct(&set, None, None));
    assert!(
        fx.map
            .scripted_events
            .get(&58)
            .expect("event")
            .data
            .is_empty()
    );
    let send = mk(command::SEND_MAP_EVENT, [58, 3, 9, 0], [0; 4], true);
    assert!(!fx.map.script_command_start_direct(&send, None, None));
}
