//! S14 persistence tests (JEF-287): the saved-variable and instance-data
//! save/load round trip plus the S13 pet-slot prove-equivalent.
//!
//! Oracle cites: `ObjectMgr::Get/Set/InitSavedVariable`,
//! `ObjectMgr::_SaveVariable`, `ObjectMgr::LoadSavedVariable`,
//! `ObjectMgr::SaveVariables` (`ObjectMgr.cpp:530-660`,
//! `World.cpp:1321`, `World.cpp:2070-2075`); `InstanceData::SaveToDB`
//! and the map-unload/load arms (`InstanceData.cpp:26-40`,
//! `Map.cpp:1955-1990`, `Map.cpp:3417`); the pet-stash member
//! (`Player.h:1304/1331-1332`, `Player.cpp:213`,
//! `Player.cpp:20654-20682`, `Pet.cpp:174-203/432-443/1024`).
//! No DB, no client: map-level set/event/seed cycles, the blob
//! codec, and the materialize init-0 pin.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{PlayerCreateInfo, PlayerInfos};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

const STV_WINNER: u32 = 30_056;
const KWEE_HORDE: u32 = 2_207;

/// Continent + one dungeon in the template store (36 Deadmines).
fn s14_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.maps = MapStore::from_entries_for_tests(vec![
        MapEntry {
            id: 0,
            parent: 0,
            map_type: map_type::COMMON,
            linked_zone: 0,
            max_players: 0,
            reset_delay: 0,
            ghost_entrance_map: -1,
            ghost_entrance_x: 0.0,
            ghost_entrance_y: 0.0,
            name: String::new(),
            script_name: String::new(),
        },
        MapEntry {
            id: 36,
            parent: 0,
            map_type: map_type::INSTANCE,
            linked_zone: 0,
            max_players: 5,
            reset_delay: 1,
            ghost_entrance_map: -1,
            ghost_entrance_x: 0.0,
            ghost_entrance_y: 0.0,
            name: "Deadmines".to_string(),
            script_name: "instance_deadmines".to_string(),
        },
    ]);
    stores
}

fn s14_map(map_id: u32, instance_id: u32) -> Map {
    Map::new(
        map_id,
        instance_id,
        MapConfig::default(),
        Arc::new(s14_stores()),
        WorldRng::from_seed(14),
    )
}

fn save_events(map: &mut Map) -> Vec<MapEvent> {
    std::mem::take(&mut map.events)
}

/// `SetSavedVariable`: the live copy updates and a `SaveVariable`
/// event carries the row write (S14 immediate-persist shape).
#[test]
fn saved_var_set_updates_live_and_emits_save() {
    let mut map = s14_map(0, 0);
    map.set_saved_variable(STV_WINNER, 1);
    assert_eq!(map.get_saved_variable(STV_WINNER, 0), 1);
    assert_eq!(map.get_saved_variable(9_999, 7), 7);
    let events = save_events(&mut map);
    assert_eq!(events.len(), 1);
    let MapEvent::SaveVariable { index, value } = &events[0] else {
        panic!("expected SaveVariable, got {:?}", events[0]);
    };
    assert_eq!((*index, *value), (STV_WINNER, 1));
}

/// Oracle no-change early return (`ObjectMgr.cpp:585`): setting the
/// same value emits nothing (no write amplification).
#[test]
fn saved_var_unchanged_value_emits_nothing() {
    let mut map = s14_map(0, 0);
    map.set_saved_variable(KWEE_HORDE, 4);
    assert_eq!(save_events(&mut map).len(), 1);
    map.set_saved_variable(KWEE_HORDE, 4);
    assert!(save_events(&mut map).is_empty());
    map.set_saved_variable(KWEE_HORDE, 5);
    assert_eq!(save_events(&mut map).len(), 1);
}

/// `InitSavedVariable`: absent inserts (and persists), present keeps
/// the loaded value untouched.
#[test]
fn saved_var_init_only_fills_absent() {
    let mut map = s14_map(0, 0);
    map.init_saved_variable(STV_WINNER, 1);
    assert_eq!(map.get_saved_variable(STV_WINNER, 0), 1);
    assert_eq!(save_events(&mut map).len(), 1);
    map.set_saved_variable(STV_WINNER, 9);
    assert_eq!(save_events(&mut map).len(), 1);
    map.init_saved_variable(STV_WINNER, 1);
    assert_eq!(map.get_saved_variable(STV_WINNER, 0), 9);
    assert!(save_events(&mut map).is_empty());
}

/// Boot seed replaces the live copy wholesale and emits nothing
/// (the rows are already in the DB).
#[test]
fn saved_var_seed_replaces_without_events() {
    let mut map = s14_map(0, 0);
    map.set_saved_variable(STV_WINNER, 1);
    assert_eq!(save_events(&mut map).len(), 1);
    map.seed_saved_variables(&HashMap::from([(KWEE_HORDE, 3)]));
    assert_eq!(map.get_saved_variable(STV_WINNER, 0), 0);
    assert_eq!(map.get_saved_variable(KWEE_HORDE, 0), 3);
    assert!(save_events(&mut map).is_empty());
}

/// Save→load cycle: seed a fresh map from boot rows, mutate (each
/// set emits its row write), then replay the emitted rows into
/// another fresh map — the live copies agree.
#[test]
fn saved_var_save_load_cycle_round_trips() {
    let boot = HashMap::from([(STV_WINNER, 1), (KWEE_HORDE, 7)]);
    let mut map = s14_map(0, 0);
    map.seed_saved_variables(&boot);
    map.set_saved_variable(KWEE_HORDE, 8);
    map.set_saved_variable(2_200, 2);
    let mut replay: HashMap<u32, u32> = boot;
    for event in save_events(&mut map) {
        let MapEvent::SaveVariable { index, value } = event else {
            panic!("expected SaveVariable, got {event:?}");
        };
        replay.insert(index, value);
    }
    let mut reloaded = s14_map(0, 0);
    reloaded.seed_saved_variables(&replay);
    assert_eq!(reloaded.get_saved_variable(STV_WINNER, 0), 1);
    assert_eq!(reloaded.get_saved_variable(KWEE_HORDE, 0), 8);
    assert_eq!(reloaded.get_saved_variable(2_200, 0), 2);
    assert!(reloaded.events.is_empty());
}

/// Blob codec round trip over both stores, with deterministic
/// (sorted) output regardless of insertion order.
#[test]
fn instance_blob_round_trips_both_stores_sorted() {
    let data = HashMap::from([(9, 90), (2, 20), (5, 50)]);
    let data64 = HashMap::from([(u32::MAX, u64::MAX), (3, 30)]);
    let blob = Map::encode_instance_data_blob(&data, &data64);
    assert_eq!(
        blob,
        "32 2 20 32 5 50 32 9 90 64 3 30 64 4294967295 18446744073709551615 "
    );
    let (back, back64) = Map::decode_instance_data_blob(&blob);
    assert_eq!(back, data);
    assert_eq!(back64, data64);
}

/// Malformed input never half-applies: truncated tails, unknown
/// widths, and bad numbers are dropped; valid triples survive.
#[test]
fn instance_blob_drops_malformed_triples() {
    let (data, data64) = Map::decode_instance_data_blob("32 1 10 99 2 20 32 xx 30 64 4 yy 32 5");
    assert_eq!(data, HashMap::from([(1, 10)]));
    assert!(data64.is_empty());
    let (empty, empty64) = Map::decode_instance_data_blob("");
    assert!(empty.is_empty() && empty64.is_empty());
    let (seeded, _) = Map::decode_instance_data_blob("32 1 10 32 1 99 ");
    assert_eq!(seeded, HashMap::from([(1, 99)]));
}

/// Instanced maps persist the generic store (`UPDATE instance SET
/// data`; the payload decodes back to the live stores).
#[test]
fn instance_data_save_emits_on_instanced_map() {
    let mut map = s14_map(36, 5);
    map.instance_data.insert(7, 70);
    map.instance_data64.insert(8, 80);
    map.save_instance_data();
    let events = save_events(&mut map);
    assert_eq!(events.len(), 1);
    let MapEvent::SaveInstanceData {
        map_id,
        instance_id,
        data,
    } = &events[0]
    else {
        panic!("expected SaveInstanceData, got {:?}", events[0]);
    };
    assert_eq!((*map_id, *instance_id), (36, 5));
    let (back, back64) = Map::decode_instance_data_blob(data);
    assert_eq!(back, HashMap::from([(7, 70)]));
    assert_eq!(back64, HashMap::from([(8, 80)]));
}

/// Continents never emit (no writers exist there, so the oracle's
/// `UPDATE world SET data` route stays unwired — narrowing, S14).
#[test]
fn instance_data_save_skips_continent() {
    let mut map = s14_map(0, 0);
    map.instance_data.insert(7, 70);
    map.save_instance_data();
    assert!(save_events(&mut map).is_empty());
}

/// Battleground maps never emit (oracle `IsBattleGround` early
/// return in `InstanceData::SaveToDB`).
#[test]
fn instance_data_save_skips_battleground() {
    use crate::battlegrounds::{BgInit, BgState};
    use mangos_world_data::battlegrounds::WorldSafeLoc;
    let safe = WorldSafeLoc {
        id: 0,
        map_id: 30,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        orientation: 0.0,
    };
    let mut map = s14_map(30, 5);
    map.bg = Some(Box::new(BgState::new(
        BgInit {
            bg_type_id: 1,
            bracket_id: 0,
            client_instance_id: 5,
            name: String::new(),
            min_players_per_team: 0,
            max_players_per_team: 0,
            alliance_win_spell: 0,
            alliance_lose_spell: 0,
            horde_win_spell: 0,
            horde_lose_spell: 0,
            alliance_start: safe,
            horde_start: safe,
            player_skin_ref_loot_id: 0,
            level_min: 0,
            level_max: 0,
        },
        0,
    )));
    map.instance_data.insert(7, 70);
    map.save_instance_data();
    assert!(save_events(&mut map).is_empty());
}

/// Seed-then-save cycle: a loaded blob lands in the live stores and
/// re-encodes to the same triples.
#[test]
fn instance_data_seed_then_save_round_trips() {
    let mut map = s14_map(36, 5);
    map.seed_instance_data_blob("32 2 20 64 3 30 ");
    assert_eq!(map.instance_data.get(&2), Some(&20));
    assert_eq!(map.instance_data64.get(&3), Some(&30));
    assert!(map.events.is_empty());
    map.save_instance_data();
    let events = save_events(&mut map);
    assert_eq!(events.len(), 1);
    let MapEvent::SaveInstanceData { data, .. } = &events[0] else {
        panic!("expected SaveInstanceData, got {:?}", events[0]);
    };
    assert_eq!(data, "32 2 20 64 3 30 ");
}

fn player_infos() -> PlayerInfos {
    use mangos_world_data::player_info::{PlayerClassLevelInfo, PlayerLevelInfo};
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 3),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 14,
                position_x: -8_948.0,
                position_y: -130.0,
                position_z: 83.5,
                orientation: 0.0,
                display_id_m: 51,
                display_id_f: 52,
            },
        )]),
        HashMap::from([(
            3,
            vec![
                PlayerClassLevelInfo {
                    basehealth: 100,
                    basemana: 100
                };
                60
            ],
        )]),
        HashMap::from([((1, 3), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

/// S13 stash prove-equivalent (S14): the oracle keeps
/// `m_temporaryUnsummonedPetNumber` as a plain member init to 0 at
/// construct (`Player.cpp:213`) with no `SaveToDB`/`LoadFromDB` arm,
/// so materialize must init it to 0 and no pet-save row may carry
/// it (`PetRow` has no such field by construction).
#[allow(clippy::too_many_lines)] // one CharacterRow stand-in, like S13
#[test]
fn pet_stash_inits_zero_and_has_no_save_row() {
    let infos = player_infos();
    let load = CharacterLoad {
        row: CharacterRow {
            guid: 91,
            account: 42,
            name: "S1491".to_string(),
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
            position_x: -8_948.0,
            position_y: -130.0,
            position_z: 83.5,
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
        pets: vec![],
    };
    let inputs = MaterializeInputs {
        infos: &infos,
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
    let player = Player::materialize(load, &inputs).expect("materialize");
    assert_eq!(player.temporary_unsummoned_pet_number, 0);
}
