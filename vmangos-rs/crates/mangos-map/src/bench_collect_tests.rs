//! Substrate slice 1: live loot/gather pilot mechanism pins.
//!
//! `Map::bench_collect_sweep` is the bench-only composition of the real
//! loot path (open window + autostore takes through the packet-handler
//! entry points). These tests prove the composition end to end on both
//! arms with quest credit: a tapped dead beast loots a quest item into
//! inventory and flips the quest log, and a READY chest of the arranged
//! entries does the same. Drop-rate RNG stays on the bench (both
//! fixtures use chance 100); the live legs own the variance.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, QuestStatusRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates, TYPE_CHEST};
use mangos_world_data::loot::{LootStore, LootStoreItem};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::spawn_support::RespawnTimes;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use mangos_world_data::spawns::{CreatureSpawn, GameObjectSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::gameobjects::{GO_LOOT_READY, GoRuntime};
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

/// Quest item stand-in (stackable so the grant plans a destination).
const QITEM: u32 = 7001;
/// Quest requiring one of the item.
const QUEST: u32 = 9001;
/// Body loot template id.
const BODY_LOOT: u32 = 701;
/// Chest loot template id.
const CHEST_LOOT: u32 = 703;
/// Creature entry / spawn guid low.
const BEAST_ENTRY: u32 = 7002;
const BEAST_SPAWN: u32 = 4201;
/// Chest entry / spawn guid low.
const CHEST_ENTRY: u32 = 702;
const CHEST_SPAWN: u32 = 4202;

const PX: f32 = -8948.0;
const PY: f32 = -130.0;
const PZ: f32 = 83.5;

fn quest_row() -> QuestStatusRow {
    QuestStatusRow {
        quest: QUEST,
        status: 3,
        rewarded: 0,
        explored: 0,
        timer: 0,
        mob_count: [0; 4],
        item_count: [0; 4],
        reward_choice: 0,
    }
}

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Sweep{guid}"),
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
            position_x: PX,
            position_y: PY,
            position_z: PZ,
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
            world_phase_mask: 0,
            create_time: 0,
            instance: 0,
            zone: 0,
        },
        group_id: None,
        bound_instances: vec![],
        auras: vec![],
        spells: vec![],
        quest_status: vec![quest_row()],
        honor_cp: vec![],
        reputation: vec![],
        inventory: vec![],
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

fn quest_item() -> LootStoreItem {
    LootStoreItem {
        itemid: QITEM,
        chance: 100.0,
        mincount_or_ref: 1,
        group: 0,
        needs_quest: true,
        maxcount: 1,
        condition_id: 0,
    }
}

fn stores_with(beast: bool, chest: bool) -> WorldStores {
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };
    let mut stores = WorldStores::empty();
    stores
        .item_prototypes
        .insert_for_tests(mangos_world_data::item_prototype::ItemPrototype {
            item_id: QITEM,
            stackable: 20,
            ..Default::default()
        });
    stores.quest_templates = QuestTemplates::from_entries(vec![QuestTemplate {
        entry: QUEST,
        method: 2,
        req_item_ids: [QITEM, 0, 0, 0],
        req_item_counts: [1, 0, 0, 0],
        ..Default::default()
    }]);
    if beast {
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
            entry: BEAST_ENTRY,
            name: "Sweepbeast".into(),
            faction: 35,
            creature_type: 1,
            unit_class: 1,
            display_id: [49, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            loot_id: BODY_LOOT,
            ..Default::default()
        }]);
        stores.loot.creature =
            LootStore::from_fixtures_for_tests(vec![(BODY_LOOT, quest_item())], true);
        stores.display_addons =
            DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
                display_id: 49,
                bounding_radius: 0.5,
                combat_reach: 1.5,
                speed_walk: 2.5,
                speed_run: 7.0,
                gender: 0,
                display_id_other_gender: 0,
            }]);
    }
    if chest {
        let mut data = [0i32; 24];
        data[1] = i32::try_from(CHEST_LOOT).expect("loot id fits");
        stores.gameobject_templates =
            GameObjectTemplates::from_entries_for_tests(vec![GameObjectInfo {
                id: CHEST_ENTRY,
                go_type: TYPE_CHEST,
                display_id: 100,
                name: "Sweepchest".into(),
                data,
                ..Default::default()
            }]);
        stores.loot.gameobject =
            LootStore::from_fixtures_for_tests(vec![(CHEST_LOOT, quest_item())], true);
    }
    let infos = PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 1),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 14,
                position_x: PX,
                position_y: PY,
                position_z: PZ,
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
    );
    stores.player_infos = infos;
    stores
}

fn materialize(
    guid: u32,
    infos: &mangos_world_data::player_info::PlayerInfos,
    quests: &QuestTemplates,
) -> Player {
    let inputs = MaterializeInputs {
        infos,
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
        quest_templates: Some(quests),
        taxi: None,
    };
    Player::materialize(test_load(guid), &inputs).expect("materialize")
}

fn beast_fixture() -> (Map, ObjectGuid) {
    let mut stores = stores_with(true, false);
    let mut spawn = CreatureSpawn::default();
    spawn.creature_id[0] = BEAST_ENTRY;
    spawn.spawntimesecsmin = 3600;
    spawn.spawntimesecsmax = 3600;
    spawn.position = WorldLocation {
        map_id: 0,
        x: PX,
        y: PY,
        z: PZ,
        o: 0.0,
    };
    stores.spawns = SpawnData::from_creatures_for_tests(vec![(BEAST_SPAWN, spawn)]);
    let stores = Arc::new(stores);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let respawns = RespawnTimes::default();
    let owner = materialize(7, &stores.player_infos, &stores.quest_templates)
        .unit
        .guid();
    map.add_player(
        materialize(7, &stores.player_infos, &stores.quest_templates),
        &respawns,
        1_800_000_000,
        0,
    );
    let creature = map.spawn_creature(BEAST_SPAWN, &respawns).expect("spawn");
    map.tap_creature(creature, owner);
    map.generate_creature_loot(creature, Some(owner));
    map.creatures
        .get_mut(&creature)
        .expect("beast")
        .unit
        .death_state = DeathState::Dead;
    (map, owner)
}

#[test]
fn corpse_arm_takes_quest_item_and_credits_quest() {
    let (mut map, owner) = beast_fixture();
    let taken = map.bench_collect_sweep(owner, &[QITEM], &[]);
    assert_eq!(taken, vec![(QITEM, 1)]);
    let entry = map.players.get(&owner).expect("owner");
    assert_eq!(entry.player.quest_item_count(QITEM), 1);
    // The store hook completes the deliver quest live.
    assert_eq!(entry.player.quest_status(QUEST), 1);
}

#[test]
fn sweep_ignores_unwanted_items() {
    let (mut map, owner) = beast_fixture();
    let taken = map.bench_collect_sweep(owner, &[4242], &[]);
    assert!(taken.is_empty());
    let entry = map.players.get(&owner).expect("owner");
    assert_eq!(entry.player.quest_item_count(QITEM), 0);
}

#[test]
fn unswept_corpse_targets_out_of_range_dead() {
    use mangos_movement::movement_info::Position;

    let (mut map, owner) = beast_fixture();
    // Corpse at the owner's feet is sweep-covered: no approach target.
    assert!(map.bench_nearest_unswept_corpse(owner, 30.0).is_none());
    let beast = *map.creatures.keys().next().expect("beast");
    // Drag it 20y out: the pilot must walk to it.
    let far = Position::new(PX + 20.0, PY, PZ, 0.0);
    map.teleport_creature_in_map(beast, far);
    let hit = map
        .bench_nearest_unswept_corpse(owner, 30.0)
        .expect("far corpse");
    assert!((hit.0 - (PX + 20.0)).abs() < 0.01);
    // Beyond the pilot's walk-out: left to hotspot steering.
    assert!(map.bench_nearest_unswept_corpse(owner, 10.0).is_none());
}

#[test]
fn evade_force_stops_attackers_oracle_remove_all_attackers() {
    let (mut map, owner) = beast_fixture();
    let beast = *map.creatures.keys().next().expect("beast");
    // Resurrect the fixture beast: a live evader with the player on
    // its victim tail, the R2S2 421 latch shape.
    map.creatures
        .get_mut(&beast)
        .expect("beast")
        .unit
        .death_state = DeathState::Alive;
    map.players
        .get_mut(&owner)
        .expect("owner")
        .player
        .unit
        .melee_victim = Some(beast);
    map.enter_evade_mode(beast);
    // The oracle's `RemoveAllAttackers`: no attacker keeps the evader
    // as its victim, so nobody's `in_combat` latches.
    assert_eq!(
        map.players
            .get(&owner)
            .expect("owner")
            .player
            .unit
            .melee_victim,
        None
    );
    assert_eq!(
        map.creatures.get(&beast).expect("beast").unit.melee_victim,
        None
    );
}

#[test]
fn kill_unit_force_stops_attackers_oracle_combat_stop() {
    let (mut map, owner) = beast_fixture();
    let beast = *map.creatures.keys().next().expect("beast");
    map.creatures
        .get_mut(&beast)
        .expect("beast")
        .unit
        .death_state = DeathState::Alive;
    map.players
        .get_mut(&owner)
        .expect("owner")
        .player
        .unit
        .melee_victim = Some(beast);
    map.kill_unit(beast, Some(owner));
    // The killer keeps no corpse victim: `in_combat` drops.
    assert_eq!(
        map.players
            .get(&owner)
            .expect("owner")
            .player
            .unit
            .melee_victim,
        None
    );
}

#[test]
fn chest_arm_takes_quest_item_and_credits_quest() {
    let mut stores = stores_with(false, true);
    stores.spawns = SpawnData::from_gameobjects_for_tests(vec![(
        CHEST_SPAWN,
        GameObjectSpawn {
            id: CHEST_ENTRY,
            spawntimesecsmin: 3600,
            spawntimesecsmax: 3600,
            position: WorldLocation {
                map_id: 0,
                x: PX,
                y: PY,
                z: PZ,
                o: 0.0,
            },
            ..Default::default()
        },
    )]);
    let stores = Arc::new(stores);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(9),
    );
    let respawns = RespawnTimes::default();
    let owner = materialize(11, &stores.player_infos, &stores.quest_templates)
        .unit
        .guid();
    map.add_player(
        materialize(11, &stores.player_infos, &stores.quest_templates),
        &respawns,
        1_800_000_000,
        0,
    );
    // The map spawns gameobjects at creation; find the arranged chest.
    let chest = map
        .gameobjects
        .iter()
        .find(|(_, go)| go.info.id == CHEST_ENTRY)
        .map(|(guid, _)| *guid)
        .expect("chest");
    map.go_runtime.insert(
        chest,
        GoRuntime {
            loot_state: GO_LOOT_READY,
            ..GoRuntime::default()
        },
    );
    let taken = map.bench_collect_sweep(owner, &[QITEM], &[CHEST_ENTRY]);
    assert_eq!(taken, vec![(QITEM, 1)]);
    let entry = map.players.get(&owner).expect("owner");
    assert_eq!(entry.player.quest_item_count(QITEM), 1);
    assert_eq!(entry.player.quest_status(QUEST), 1);
}
