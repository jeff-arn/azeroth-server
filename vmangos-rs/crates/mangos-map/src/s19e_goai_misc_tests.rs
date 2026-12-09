//! S19e GO-AI misc dispositions: oracle-cited loopback pins for
//! `content/go_ai.rs` (JEF-280/JEF-282 remainder).
//!
//! - Jeevee AI latches on map 429, not 289 (`content.rs:822-826`).
//! - Repair-bot teaches only at grand-master engineering
//!   (`go_ai.cpp` repair arm).
//! - Theka table credits quest 2936 (`go_ai.cpp` theka arm).
//! - Thunderbrew keg needs the BRD instance (early-out pin).
//! - Plugger mug needs the BRD instance (early-out pin).
//! - Darrowshire trigger skips the wave with no eligible defenders.
//! - Immune users are denied on opted-in GOs; others dismount
//!   (`GameObject.cpp:1353-1367`).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::content::CreatureScriptAi;
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

const HOME_X: f32 = -1000.0;
const HOME_Y: f32 = -1000.0;
const HOME_Z: f32 = 50.0;

/// Quest credited by the Theka table.
const THEKA_QUEST_SACRED_MALLET: u32 = 2936;
/// `UNIT_FLAG_IMMUNE` (`UnitDefines.h:572`).
const UNIT_FLAG_IMMUNE: u32 = 0x8000_0000;

fn faction_tpl(id: u32, our: u32, friendly: u32, hostile: u32) -> FactionTemplateEntry {
    FactionTemplateEntry {
        id,
        faction: id,
        faction_flags: 0,
        our_mask: our,
        friendly_mask: friendly,
        hostile_mask: hostile,
        enemy_factions: [0; 4],
        friend_factions: [0; 4],
    }
}

fn template(entry: u32, script: &str, faction: u32) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        script_name: script.to_string(),
        ..Default::default()
    }
}

fn go_info(entry: u32, go_type: u32, script: &str) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type,
        display_id: 100,
        name: format!("S19GO{entry}"),
        script_name: script.to_string(),
        flags: 0,
        ..Default::default()
    }
}

fn go_info_data(entry: u32, go_type: u32, script: &str, data: [i32; 24]) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type,
        display_id: 100,
        name: format!("S19GO{entry}"),
        script_name: script.to_string(),
        flags: 0,
        data,
        ..Default::default()
    }
}

fn test_infos() -> PlayerInfos {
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
                    basemana: 100,
                };
                60
            ],
        )]),
        HashMap::from([((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S19G{guid}"),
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
            explored_zones: String::new(),
            ammo_id: 0,
            action_bars: 0,
            world_phase_mask: 0xFFFF_FFFF,
            create_time: 0,
            instance: 0,
            zone: 0,
            health: 5000,
            power1: 5000,
            power2: 0,
            power3: 0,
            power4: 0,
            power5: 0,
            drunk: 0,
            honor_rank_points: 0.0,
            honor_highest_rank: 0,
            honor_standing: 0,
            honor_last_week_hk: 0,
            honor_last_week_cp: 0.0,
            honor_stored_hk: 0,
            honor_stored_dk: 0,
            watched_faction: -1,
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

fn materialize(guid: u32, infos: &PlayerInfos) -> Player {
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

fn ee_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates =
        CreatureTemplates::from_entries_for_tests(vec![template(42, "npc_generic", 100)]);
    stores.factions.set_templates(vec![
        faction_tpl(1, 0x1, 0, 0),
        faction_tpl(100, 0x2, 0, 0x1),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores.maps = MapStore::from_entries_for_tests(vec![MapEntry {
        id: 0,
        parent: 0,
        map_type: map_type::COMMON,
        linked_zone: 0,
        max_players: 0,
        reset_delay: 0,
        ghost_entrance_map: 0,
        ghost_entrance_x: 0.0,
        ghost_entrance_y: 0.0,
        name: "map0".to_string(),
        script_name: String::new(),
    }]);
    let mut door_data = [0i32; 24];
    door_data[3] = 1;
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![
        go_info(9001, 5, "go_field_repair_bot_74A"),
        go_info(9002, 5, "go_table_theka"),
        go_info(9003, 5, "go_thunderbrew_laguer_keg"),
        go_info(9004, 5, "go_bar_ale_mug"),
        go_info(9005, 5, "go_darrowshire_trigger"),
        go_info(9006, 0, ""),
        go_info_data(9007, 0, "", door_data),
    ]);
    stores.quest_templates = QuestTemplates::from_entries(vec![QuestTemplate {
        entry: THEKA_QUEST_SACRED_MALLET,
        ..Default::default()
    }]);
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(ee_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, &infos);
    let player_guid = player.unit.guid();
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    if let Some(u) = map.unit_base_mut(player_guid) {
        u.set_faction_template(1);
    }
    Fixture {
        map,
        player: player_guid,
    }
}

/// Spawn a GO next to the player (inside the 10-yard use band).
fn spawn_go_near(map: &mut Map, entry: u32, summoner: ObjectGuid) -> ObjectGuid {
    map.summon_gameobject(
        summoner,
        entry,
        Position::new(HOME_X + 5.0, HOME_Y, HOME_Z, 0.0),
        [0.0; 4],
        0,
        false,
    )
    .expect("summon go")
}

/// Earliest free slot and mark it incomplete (quest-accept subset).
fn set_quest_incomplete(map: &mut Map, player: ObjectGuid, quest: u32) {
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

/// Count routed packets whose body contains `needle`.
fn count_packet_with(map: &mut Map, needle: &[u8]) -> usize {
    map.drain_events()
        .iter()
        .filter(|e| match e {
            crate::MapEvent::Packet { packet, .. } => {
                packet.body().windows(needle.len()).any(|w| w == needle)
            }
            _ => false,
        })
        .count()
}

fn count_packets(map: &mut Map) -> usize {
    map.drain_events()
        .iter()
        .filter(|e| matches!(e, crate::MapEvent::Packet { .. }))
        .count()
}

// --- Jeevee map gate (`content.rs:822-826`) ---

#[test]
fn jeevee_latches_on_map_429_only() {
    assert!(matches!(
        CreatureScriptAi::for_script_gated("npc_j_eevee", 429, 14_500),
        Some(CreatureScriptAi::JeeveeDreadsteed(_))
    ));
    assert!(matches!(
        CreatureScriptAi::for_script_gated("npc_j_eevee", 289, 14_500),
        Some(CreatureScriptAi::JeeveeScholomance(_))
    ));
    assert!(
        CreatureScriptAi::for_script_gated("npc_j_eevee", 0, 14_500).is_none(),
        "other maps get no Jeevee AI"
    );
}

// --- Repair-bot engineering gate ---

#[test]
fn repair_bot_unskilled_consumes_silently() {
    let mut fx = setup(11);
    let go = spawn_go_near(&mut fx.map, 9001, fx.player);
    fx.map.drain_events();
    fx.map.gameobject_use(fx.player, go);
    // Unskilled (no engineering rows): consumed, no teach cast packet.
    assert_eq!(count_packets(&mut fx.map), 0);
    assert!(
        !fx.map.player_knows_spell(fx.player, 22_704),
        "unskilled user learns nothing"
    );
}

// --- Theka table quest credit ---

#[test]
fn theka_table_credits_sacred_mallet() {
    let mut fx = setup(12);
    set_quest_incomplete(&mut fx.map, fx.player, THEKA_QUEST_SACRED_MALLET);
    let go = spawn_go_near(&mut fx.map, 9002, fx.player);
    fx.map.gameobject_use(fx.player, go);
    // `area_explored_or_event_happens` completion tail.
    let quest_le = THEKA_QUEST_SACRED_MALLET.to_le_bytes();
    assert!(count_packet_with(&mut fx.map, &quest_le) > 0);
}

// --- Thunderbrew / Plugger instance gates ---

#[test]
fn thunderbrew_keg_needs_brd_instance() {
    let mut fx = setup(13);
    let before = fx.map.creatures.len();
    let go = spawn_go_near(&mut fx.map, 9003, fx.player);
    fx.map.gameobject_use(fx.player, go);
    assert_eq!(fx.map.creatures.len(), before, "no Hurley without BRD");
}

#[test]
fn plugger_mug_needs_brd_instance() {
    let mut fx = setup(14);
    let go = spawn_go_near(&mut fx.map, 9004, fx.player);
    fx.map.drain_events();
    fx.map.gameobject_use(fx.player, go);
    assert_eq!(count_packets(&mut fx.map), 0);
    assert!(fx.map.creatures.is_empty());
}

// --- Darrowshire scan skip ---

#[test]
fn darrowshire_trigger_skips_wave_without_defenders() {
    let mut fx = setup(15);
    let go = spawn_go_near(&mut fx.map, 9005, fx.player);
    // No quest-5721 players: the ctor scan latches faction 0.
    fx.map.go_ai_update(1000);
    fx.map.go_ai_update(5000);
    assert!(
        fx.map.creatures.is_empty(),
        "no defenders summoned without eligible players"
    );
    let _ = go;
}

// --- Mounted / immunity gates (`GameObject.cpp:1353-1367`) ---

#[test]
fn immune_user_denied_on_opted_in_door() {
    let mut fx = setup(16);
    let go = spawn_go_near(&mut fx.map, 9007, fx.player);
    let before = fx.map.go_state(go);
    let _ = fx.map.object_set_field(
        fx.player,
        u32::from(offsets::UNIT_FIELD_FLAGS),
        UNIT_FLAG_IMMUNE,
    );
    fx.map.drain_events();
    fx.map.gameobject_use(fx.player, go);
    assert_eq!(
        fx.map.go_state(go),
        before,
        "opted-in door (data3) keeps its state under immunity"
    );
    // Control: without immunity the same use toggles the door.
    let mut fx2 = setup(116);
    let go2 = spawn_go_near(&mut fx2.map, 9007, fx2.player);
    let before2 = fx2.map.go_state(go2);
    fx2.map.drain_events();
    fx2.map.gameobject_use(fx2.player, go2);
    assert_ne!(
        fx2.map.go_state(go2),
        before2,
        "non-immune use toggles the door"
    );
}

#[test]
fn mounted_user_dismounts_on_plain_door() {
    let mut fx = setup(17);
    let go = spawn_go_near(&mut fx.map, 9006, fx.player);
    let _ = fx.map.object_set_field(
        fx.player,
        u32::from(offsets::UNIT_FIELD_MOUNTDISPLAYID),
        100,
    );
    fx.map.gameobject_use(fx.player, go);
    assert_eq!(
        fx.map
            .unit_value_u32(fx.player, offsets::UNIT_FIELD_MOUNTDISPLAYID),
        0,
        "plain door dismounts before use"
    );
}
