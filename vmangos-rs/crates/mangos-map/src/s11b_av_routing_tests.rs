//! S11b AV entry-id routing tests (`battleground_alterac.cpp:1347-1365`):
//! the quartermaster/warmaster/renferal/thurloga ids were scrambled
//! (`TERAVAINE`/`WARMASTER_CMD` swapped, `QUARTERMASTER`/`RENFERAL` rotated),
//! misrouting the blood-collector hello. These tests pin the corrected
//! routing: both quartermasters take the QM menu, Renferal and Thurloga
//! take the world-boss branch. No DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_world_data::battlegrounds::WorldSafeLoc;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::battlegrounds::BgState;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

const QM_HORDE: u32 = 12097;
const QM_ALLIANCE: u32 = 12096;
const RENFERAL: u32 = 13442;
const THURLOGA: u32 = 13236;
const QM_SPAWN: u32 = 300_101;
const QM_A_SPAWN: u32 = 300_102;
const RENFERAL_SPAWN: u32 = 300_103;
const THURLOGA_SPAWN: u32 = 300_104;
const HOME_X: f32 = -8948.0;
const HOME_Y: f32 = -130.0;
const HOME_Z: f32 = 83.5;
const FLAG_QUESTGIVER: u32 = 0x02;
const FLAG_VENDOR: u32 = 0x04;
const ACTION_TRADE: u32 = 3;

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

#[allow(clippy::too_many_lines)] // one full CharacterRow test literal
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S11b{guid}"),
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
        name: format!("S11b{entry}"),
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }
}

fn stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(QM_HORDE),
        template(QM_ALLIANCE),
        template(RENFERAL),
        template(THURLOGA),
    ]);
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
        spawn_at(QM_HORDE, QM_SPAWN),
        spawn_at(QM_ALLIANCE, QM_A_SPAWN),
        spawn_at(RENFERAL, RENFERAL_SPAWN),
        spawn_at(THURLOGA, THURLOGA_SPAWN),
    ]);
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
    qm_horde: ObjectGuid,
    qm_alliance: ObjectGuid,
    renferal: ObjectGuid,
    thurloga: ObjectGuid,
}

fn setup() -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(stores());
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
    let qm_horde = map
        .spawn_creature(QM_SPAWN, &RespawnTimes::default())
        .expect("qm spawn");
    let qm_alliance = map
        .spawn_creature(QM_A_SPAWN, &RespawnTimes::default())
        .expect("qm-a spawn");
    let renferal = map
        .spawn_creature(RENFERAL_SPAWN, &RespawnTimes::default())
        .expect("renferal spawn");
    let thurloga = map
        .spawn_creature(THURLOGA_SPAWN, &RespawnTimes::default())
        .expect("thurloga spawn");
    let _ = map.drain_events();
    Fixture {
        map,
        player,
        qm_horde,
        qm_alliance,
        renferal,
        thurloga,
    }
}

fn set_flags(map: &mut Map, npc: ObjectGuid, flags: u32) {
    let _ = map.object_set_field(npc, u32::from(offsets::UNIT_NPC_FLAGS), flags);
}

fn live_av(map: &mut Map) {
    let safe = WorldSafeLoc {
        id: 0,
        map_id: 30,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        orientation: 0.0,
    };
    map.bg = Some(Box::new(BgState {
        bg_type_id: 1,
        status: 0,
        bracket_id: 0,
        client_instance_id: 0,
        name: String::new(),
        winner: 0,
        start_time_ms: 0,
        end_time_ms: 0,
        level_min: 0,
        level_max: 0,
        min_players_per_team: 0,
        max_players_per_team: 0,
        alliance_win_spell: 0,
        alliance_lose_spell: 0,
        horde_win_spell: 0,
        horde_lose_spell: 0,
        team_start: [safe; 2],
        player_skin_ref_loot_id: 0,
        players: HashMap::new(),
        scores: HashMap::new(),
        players_count: [0; 2],
        invited: [0; 2],
        team_scores: [0; 2],
        events: 0,
        start_delay_time_ms: 0,
        start_delay_times: [0; 4],
        start_message_ids: [0; 4],
        buff_change: false,
        premature_countdown: false,
        premature_countdown_timer_ms: 0,
        final_score: None,
        active_events: HashMap::new(),
        event_objects: HashMap::new(),
        bg_objects: Vec::new(),
        bg_go_blueprints: HashMap::new(),
        creature_spawn_modes: HashMap::new(),
        kind: crate::battlegrounds::BgKind::Av(Box::default()),
        create_unix: 0,
    }));
}

/// Both quartermaster entries route to the QM menu (text 6255 with the
/// vendor item); the scrambled ids sent 12097 down the plain menu.
#[test]
fn quartermasters_route_to_qm_menu() {
    let mut fx = setup();
    for npc in [fx.qm_horde, fx.qm_alliance] {
        set_flags(&mut fx.map, npc, FLAG_QUESTGIVER | FLAG_VENDOR);
        let menu = fx
            .map
            .npc_av_blood_collector_gossip_hello(fx.player, npc)
            .expect("qm menu");
        assert_eq!(menu.text_id, 6255);
        assert!(
            menu.items.iter().any(|item| item.action == ACTION_TRADE),
            "vendor item on the QM menu"
        );
    }
}

/// Renferal (13442) and Thurloga (13236) route to the world-boss branch
/// in a live AV (one challenge item); the scrambled ids sent Renferal
/// down the plain menu and Thurloga to the QM menu.
#[test]
fn renferal_and_thurloga_route_to_world_boss_branch() {
    let mut fx = setup();
    live_av(&mut fx.map);
    for npc in [fx.renferal, fx.thurloga] {
        set_flags(&mut fx.map, npc, FLAG_QUESTGIVER);
        let menu = fx
            .map
            .npc_av_blood_collector_gossip_hello(fx.player, npc)
            .expect("world-boss menu");
        assert_eq!(menu.items.len(), 1, "one world-boss challenge item");
    }
}
