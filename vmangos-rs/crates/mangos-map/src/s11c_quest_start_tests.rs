//! S11c quest-start tests: the `quest_start_scripts` store plus the
//! executor. Covers `scripts_start_quest_start` scheduling and
//! end-to-end execution through `scripts_process`. Unlike the quest-end
//! side (`Player::RewardQuest`, gated on the hook return), the oracle
//! accept path (`Player::AddQuest`,
//! `vmangos/src/game/Objects/Player.cpp:12790-12806`) discards the
//! `OnQuestAccept` hook return, so a nonzero `StartScript` always fires
//! the DB script after the hook. The World accept-path gate itself
//! (nonzero fires, zero skips) is covered by
//! `quest_start_onset_round_trip` in `mangosd/tests/loopback.rs`.
//! Oracle loader reference is `ScriptMgr::LoadQuestStartScripts`
//! (`vmangos/src/game/ScriptMgr.cpp:1456-1478`). No DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_scripts_engine::{ScriptInfo, command};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemPrototypes};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

const QUEST_START_SCRIPT: u32 = 9201;
const GRANT_ITEM_ID: u32 = 5002;
const GIVER_ENTRY: u32 = 1301;
const GIVER_SPAWN_LOW: u32 = 300_201;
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
            name: format!("S11c{guid}"),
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
            reset_talents_multiplier: 0,
            reset_talents_time: 0,
            logout_time: 0,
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

fn quest_start_step() -> ScriptInfo {
    ScriptInfo {
        id: QUEST_START_SCRIPT,
        delay: 0,
        command: command::CREATE_ITEM,
        condition_id: 0,
        datalong: [GRANT_ITEM_ID, 3, 0, 0],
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

fn s11c_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: GIVER_ENTRY,
        name: format!("S11c{GIVER_ENTRY}"),
        script_name: String::new(),
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    let mut spawn = CreatureSpawn::default();
    spawn.creature_id[0] = GIVER_ENTRY;
    spawn.spawntimesecsmin = 3600;
    spawn.spawntimesecsmax = 3600;
    spawn.position = WorldLocation {
        map_id: 0,
        x: HOME_X,
        y: HOME_Y,
        z: HOME_Z,
        o: 0.0,
    };
    stores.spawns = SpawnData::from_creatures_for_tests(vec![(GIVER_SPAWN_LOW, spawn)]);
    stores.item_prototypes = ItemPrototypes::from_entries_for_tests(HashMap::from([(
        GRANT_ITEM_ID,
        ItemPrototype {
            item_id: GRANT_ITEM_ID,
            class: 0,
            subclass: 0,
            inventory_type: 0,
            stackable: 20,
            max_count: 0,
            buy_count: 1,
            ..Default::default()
        },
    )]));
    stores
        .scripts
        .quest_start_scripts
        .insert(QUEST_START_SCRIPT, vec![quest_start_step()]);
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup() -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s11c_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(11),
    );
    let player = materialize(72, &infos).unit.guid();
    map.add_player(
        materialize(72, &infos),
        &RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = map.drain_events();
    Fixture { map, player }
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

/// A known `quest_start_scripts` id schedules its steps with the giver
/// as source and the player as target (`Map::ScriptsStart`).
#[test]
fn quest_start_known_id_schedules_with_giver_and_player() {
    let mut fx = setup();
    let giver = fx
        .map
        .spawn_creature(GIVER_SPAWN_LOW, &RespawnTimes::default())
        .expect("spawn");
    fx.map
        .scripts_start_quest_start(QUEST_START_SCRIPT, giver, fx.player);
    let scheduled: Vec<_> = fx
        .map
        .script_schedule
        .values()
        .filter(|s| s.info.id == QUEST_START_SCRIPT)
        .collect();
    assert_eq!(scheduled.len(), 1);
    assert_eq!(scheduled[0].source, giver);
    assert_eq!(scheduled[0].target, fx.player);
}

/// An unknown script id schedules nothing (the oracle `ScriptsStart`
/// miss arm).
#[test]
fn quest_start_unknown_id_schedules_nothing() {
    let mut fx = setup();
    let giver = fx
        .map
        .spawn_creature(GIVER_SPAWN_LOW, &RespawnTimes::default())
        .expect("spawn");
    fx.map.scripts_start_quest_start(999_999, giver, fx.player);
    assert!(fx.map.script_schedule.is_empty());
}

/// The scheduled quest-start steps execute through `scripts_process`
/// end to end (store -> schedule -> executor).
#[test]
fn quest_start_scheduled_steps_execute() {
    let mut fx = setup();
    let giver = fx
        .map
        .spawn_creature(GIVER_SPAWN_LOW, &RespawnTimes::default())
        .expect("spawn");
    fx.map
        .scripts_start_quest_start(QUEST_START_SCRIPT, giver, fx.player);
    fx.map.scripts_process();
    assert_eq!(inv_count(&fx.map, fx.player, GRANT_ITEM_ID), 3);
}
