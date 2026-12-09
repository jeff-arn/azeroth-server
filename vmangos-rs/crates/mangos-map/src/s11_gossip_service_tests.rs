//! S11 gossip-service wiring tests: escort accept dispatch
//! (`npc_melizza_brimbuzzle`, `desolace.cpp`), the Kindal delayed-unpause
//! follower arm (`feralas.cpp:852-880`), escort pause/max-distance helpers,
//! and the Kwee world-state/event gate (`npcs_special.cpp:1989-2008`).
//! Oracle references are the SD2 files above plus `ScriptedEscortAI.cpp`
//! / `ScriptedFollowerAI.cpp`. No DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::script_waypoints::{ScriptWaypoint, ScriptWaypointStore};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureSpawn, GameObjectSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::escort::{EscortKind, STATE_ESCORT_ESCORTING, STATE_ESCORT_PAUSED, STATE_FOLLOW_PAUSED};
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

const MELIZZA_ENTRY: u32 = 1221;
const MELIZZA_SPAWN_LOW: u32 = 300_021;
const KINDAL_ENTRY: u32 = 1222;
const KINDAL_SPAWN_LOW: u32 = 300_022;
const KWEE_ENTRY: u32 = 1223;
const KWEE_SPAWN_LOW: u32 = 300_023;
const COLLECTOR_ENTRY: u32 = 1224;
const COLLECTOR_SPAWN_LOW: u32 = 300_024;
const COLLECTOR_QUEST: u32 = 9241;
const PLANT_CORRUPTED: u32 = 164_885;
const PLANT_CLEANSED: u32 = 164_881;
const PLANT_SPAWN_LOW: u32 = 300_031;
const QUEST_GET_ME_OUT_OF_HERE: u32 = 6132;
const QUEST_FREEDOM_FOR_ALL_CREATURES: u32 = 2969;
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

fn test_load(guid: u32) -> CharacterLoad {
    #[allow(clippy::too_many_lines)] // one full CharacterRow test literal
    fn row(guid: u32) -> CharacterRow {
        CharacterRow {
            guid,
            account: 42,
            name: format!("S11{guid}"),
            race: 1,
            class: 1,
            gender: 0,
            level: 12,
            xp: 0,
            money: 100,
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
            power1: 0,
            power2: 0,
            power3: 0,
            power4: 100,
            power5: 0,
            explored_zones: String::new(),
            ammo_id: 0,
            action_bars: 0,
            world_phase_mask: 1,
            create_time: 0,
            instance: 0,
            zone: 0,
        }
    }
    CharacterLoad {
        row: row(guid),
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

fn template(entry: u32, script: &str) -> CreatureInfo {
    CreatureInfo {
        entry,
        name: format!("S11{entry}"),
        script_name: script.to_string(),
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }
}

fn s11_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(MELIZZA_ENTRY, "npc_melizza_brimbuzzle"),
        template(KINDAL_ENTRY, "npc_kindal_moonweaver"),
        template(KWEE_ENTRY, "npc_kwee_peddlefeet"),
        template(COLLECTOR_ENTRY, "npc_AQwar_collector"),
    ]);
    let mut collector_quest = QuestTemplate {
        entry: COLLECTOR_QUEST,
        method: 2,
        min_level: 1,
        ..Default::default()
    };
    collector_quest.req_item_ids = [8831, 0, 0, 0];
    collector_quest.req_item_counts = [20, 0, 0, 0];
    stores.quest_templates = QuestTemplates::from_entries([collector_quest]);
    stores.quest_relations = mangos_world_data::quest_template::QuestRelations::from_maps_for_tests(
        vec![],
        vec![(COLLECTOR_ENTRY, vec![COLLECTOR_QUEST])],
        vec![],
        vec![],
    );
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    let spawn_at = |entry: u32, low: u32| {
        let mut spawn = CreatureSpawn::default();
        spawn.creature_id[0] = entry;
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
        spawn_at(MELIZZA_ENTRY, MELIZZA_SPAWN_LOW),
        spawn_at(KINDAL_ENTRY, KINDAL_SPAWN_LOW),
        spawn_at(KWEE_ENTRY, KWEE_SPAWN_LOW),
        spawn_at(COLLECTOR_ENTRY, COLLECTOR_SPAWN_LOW),
    ]);
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![
        GameObjectInfo {
            id: PLANT_CORRUPTED,
            name: "S11plant".into(),
            script_name: "go_corrupted_plant".into(),
            ..Default::default()
        },
        GameObjectInfo {
            id: PLANT_CLEANSED,
            name: "S11cleansed".into(),
            ..Default::default()
        },
    ]);
    stores.spawns.insert_gameobject_for_tests(
        PLANT_SPAWN_LOW,
        GameObjectSpawn {
            id: PLANT_CORRUPTED,
            position: WorldLocation {
                map_id: 0,
                x: HOME_X,
                y: HOME_Y,
                z: HOME_Z,
                o: 0.0,
            },
            spawntimesecsmin: 3600,
            spawntimesecsmax: 3600,
            ..Default::default()
        },
    );
    let waypoint = |id: f32| ScriptWaypoint {
        point_id: id as u32,
        x: HOME_X + id,
        y: HOME_Y,
        z: HOME_Z,
        wait_time_ms: 0,
    };
    stores.script_waypoints = ScriptWaypointStore::from_entries_for_tests(vec![(
        MELIZZA_ENTRY,
        vec![waypoint(1.0), waypoint(2.0)],
    )]);
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
    melizza: ObjectGuid,
    kindal: ObjectGuid,
    kwee: ObjectGuid,
    collector: ObjectGuid,
}

fn setup() -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s11_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(11),
    );
    let player = materialize(71, &infos).unit.guid();
    map.add_player(
        materialize(71, &infos),
        &RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let melizza = map
        .spawn_creature(MELIZZA_SPAWN_LOW, &RespawnTimes::default())
        .expect("melizza spawn");
    let kindal = map
        .spawn_creature(KINDAL_SPAWN_LOW, &RespawnTimes::default())
        .expect("kindal spawn");
    let kwee = map
        .spawn_creature(KWEE_SPAWN_LOW, &RespawnTimes::default())
        .expect("kwee spawn");
    let collector = map
        .spawn_creature(COLLECTOR_SPAWN_LOW, &RespawnTimes::default())
        .expect("collector spawn");
    let _ = map.drain_events();
    Fixture {
        map,
        player,
        melizza,
        kindal,
        kwee,
        collector,
    }
}

fn escort_state(map: &Map, creature: ObjectGuid) -> Option<u32> {
    map.escorts.get(&creature).map(|kind| match kind {
        EscortKind::Escort(d) => d.state,
        EscortKind::Follower(d) => d.state,
    })
}

/// Quest 6132 accept starts Melizza's escort (`desolace.cpp`);
/// any other quest id is ignored.
#[test]
fn melizza_accept_starts_escort() {
    let mut fx = setup();
    fx.map
        .quest_script_on_accept(fx.player, fx.melizza, QUEST_GET_ME_OUT_OF_HERE + 1);
    assert_eq!(escort_state(&fx.map, fx.melizza), None);
    fx.map
        .quest_script_on_accept(fx.player, fx.melizza, QUEST_GET_ME_OUT_OF_HERE);
    assert!(fx.map.escort_has_state(fx.melizza, STATE_ESCORT_ESCORTING));
}

/// Pause + max-distance helpers act on the running escort.
#[test]
fn escort_pause_and_max_distance() {
    let mut fx = setup();
    fx.map
        .quest_script_on_accept(fx.player, fx.melizza, QUEST_GET_ME_OUT_OF_HERE);
    fx.map.escort_set_paused(fx.melizza, true);
    assert!(fx.map.escort_has_state(fx.melizza, STATE_ESCORT_PAUSED));
    fx.map.escort_set_max_distance(fx.melizza, 60.0);
    let dist = fx.map.escorts.get(&fx.melizza).and_then(|kind| match kind {
        EscortKind::Escort(d) => Some(d.max_player_distance),
        EscortKind::Follower(_) => None,
    });
    assert_eq!(dist, Some(60.0));
    fx.map.escort_set_paused(fx.melizza, false);
    assert!(!fx.map.escort_has_state(fx.melizza, STATE_ESCORT_PAUSED));
}

/// Kindal accept arms the 3 s delayed unpause (`feralas.cpp:852-880`);
/// the follower tick fires it once the deadline passes.
#[test]
fn kindal_accept_arms_delayed_unpause() {
    let mut fx = setup();
    fx.map
        .quest_script_on_accept(fx.player, fx.kindal, QUEST_FREEDOM_FOR_ALL_CREATURES);
    let (paused, armed) = fx
        .map
        .escorts
        .get(&fx.kindal)
        .map(|kind| match kind {
            EscortKind::Follower(d) => (d.state & STATE_FOLLOW_PAUSED != 0, d.unpause_at_ms),
            EscortKind::Escort(_) => (false, None),
        })
        .expect("kindal follows");
    assert!(paused, "accept pauses follow");
    assert!(armed.is_some(), "accept arms the unpause timer");
    fx.map.now_ms += 3001;
    fx.map.update_escorts(100);
    let (paused, armed) = fx
        .map
        .escorts
        .get(&fx.kindal)
        .map(|kind| match kind {
            EscortKind::Follower(d) => (d.state & STATE_FOLLOW_PAUSED != 0, d.unpause_at_ms),
            EscortKind::Escort(_) => (false, None),
        })
        .expect("kindal still follows");
    assert!(!paused, "tick fires the delayed unpause");
    assert_eq!(armed, None, "timer is one-shot");
}

/// Corrupted-plant reward swaps the corrupted GO for the cleansed
/// entry (`felwood.cpp`): the plant GO despawns and entry 164881
/// appears at the same spot.
#[test]
fn corrupted_plant_rewarded_swaps_entries() {
    use mangos_protocol::update_field_table::offsets;
    let mut fx = setup();
    let go_entry = |map: &Map, guid: ObjectGuid| {
        map.gameobjects.get(&guid).map(|go| {
            go.world
                .object
                .values()
                .get_u32(offsets::OBJECT_FIELD_ENTRY)
        })
    };
    // Cell activation on `add_player` already materialized the
    // grid-registered plant spawn; find it by entry.
    let plant = fx
        .map
        .gameobjects
        .iter()
        .find(|(_, go)| {
            go.world
                .object
                .values()
                .get_u32(offsets::OBJECT_FIELD_ENTRY)
                == PLANT_CORRUPTED
        })
        .map(|(guid, _)| *guid)
        .expect("plant spawned by cell activation");
    assert_eq!(go_entry(&fx.map, plant), Some(PLANT_CORRUPTED));
    fx.map.go_quest_script_on_rewarded(fx.player, plant, 933);
    assert!(
        fx.map.gameobjects.values().all(|go| {
            go.world
                .object
                .values()
                .get_u32(offsets::OBJECT_FIELD_ENTRY)
                != PLANT_CORRUPTED
        }),
        "corrupted plant despawns"
    );
    assert!(
        fx.map.gameobjects.values().any(|go| {
            go.world
                .object
                .values()
                .get_u32(offsets::OBJECT_FIELD_ENTRY)
                == PLANT_CLEANSED
        }),
        "cleansed plant summoned"
    );
}

/// AQ collector hello indexes the gossip text by the collector's
/// resource (`world_event_wareffort.cpp:560-588`): the 8831 turn-in
/// quest resolves to row 1, whose alliance progress text is 7835 —
/// not the row-0 fallback.
#[test]
fn aq_collector_hello_indexes_resource_row() {
    let mut fx = setup();
    let menu = fx
        .map
        .gossip_script_on_hello(fx.player, fx.collector)
        .expect("collector menu");
    assert_eq!(menu.text_id, 7835);
}

/// Kwee hello shows the tie menu outside the love event and stays
/// silent while event 8 runs (`npcs_special.cpp:1989-2008`).
#[test]
fn kwee_hello_event_gate() {
    let mut fx = setup();
    let menu = fx
        .map
        .gossip_script_on_hello(fx.player, fx.kwee)
        .expect("kwee menu outside the event");
    assert_eq!(menu.text_id, 8320);
    let states = fx
        .map
        .drain_events()
        .iter()
        .filter(|e| matches!(e, MapEvent::Packet { .. }))
        .count();
    assert_eq!(states, 8, "world states 2200-2207");
    fx.map.active_game_events.insert(8);
    assert!(fx.map.gossip_script_on_hello(fx.player, fx.kwee).is_none());
}
