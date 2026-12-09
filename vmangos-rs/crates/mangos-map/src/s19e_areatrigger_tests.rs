//! S19e area-trigger dispositions: oracle-cited loopback pins for
//! `area_triggers.rs` (JEF-280/JEF-282 remainder).
//!
//! - Naxx greets fire once; the DK-wing intro chains Zeliek ->
//!   Mograine -> Blaumeux (`instance_naxxramas.cpp:1343-1411`).
//! - UBRS stadium respawns dead Nefarius/Rend
//!   (`instance_blackrock_spire.cpp:814-852`).
//! - Shadowforge bridge walks the master and follows the slave
//!   (`blackrock_depths.cpp:1455-1484`).
//! - Huldar/Miran ambush: quest credit, escort screen, Saean faction
//!   + focus (`loch_modan.cpp:132-193`).
//! - Sentry Point: quest credit, Tervosh flags + arrival
//!   (`dustwallow_marsh.cpp:205-254`).
//! - Scent of Larkorwi: 60 s throttle + trigger-row summon
//!   (`ungoro_crater.cpp:333-344`).
//! - Shade of Eranikus summons at the trigger row
//!   (`sunken_temple.cpp:143-166`).
//! - Antusul ambush summons + moves (`zulfarrak.cpp:591-630`).
//! - Twilight whisper names the player (`duskwood.cpp:30-53`).
//! - Irontree gate needs a hunter (`felwood.cpp:558-577`).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_scripts_engine::chat_type;
use mangos_world_data::area_trigger::AreaTriggerEntry;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::GameObjectTemplates;
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use mangos_world_data::spawns::{CreatureSpawn, WorldLocation};

use crate::content::InstanceState;
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

const HOME_X: f32 = -1000.0;
const HOME_Y: f32 = -1000.0;
const HOME_Z: f32 = 50.0;

const MONSTER_TPL: u32 = 100;
const PLAYER_TPL: u32 = 1;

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

fn template(entry: u32, script: &str) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction: MONSTER_TPL,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        script_name: script.to_string(),
        ..Default::default()
    }
}

fn broadcast(id: u32, text: &str) -> (u32, mangos_scripts_engine::BroadcastText) {
    (
        id,
        mangos_scripts_engine::BroadcastText {
            entry: id,
            male_text: text.to_string(),
            female_text: String::new(),
            chat_type: chat_type::SAY,
            sound_id: 0,
            language_id: 0,
            emote_ids: [0; 3],
            emote_delays: [0; 3],
        },
    )
}

/// Broadcast-text + areatrigger-template rows shared by the pins.
fn seed_texts_and_triggers(stores: &mut WorldStores) {
    for (id, row) in [
        broadcast(12_852, "S19T-FAERLINA"),
        broadcast(13_091, "S19T-THADDIUS"),
        broadcast(13_038, "S19T-KORT1"),
        broadcast(13_103, "S19T-ZELI3"),
        broadcast(13_060, "S19T-MOG3"),
        broadcast(13_016, "S19T-BLAU3"),
    ] {
        stores.scripts.broadcast_texts.insert(id, row);
    }
    stores
        .area_triggers
        .insert_trigger_for_tests(trigger_row(4016, 100.0, 200.0, 300.0));
    stores
        .area_triggers
        .insert_trigger_for_tests(trigger_row(4033, 10.0, 20.0, 30.0));
    stores
        .area_triggers
        .insert_trigger_for_tests(trigger_row(4299, 10.0, 20.0, 30.0));
}

fn trigger_row(id: u32, x: f32, y: f32, z: f32) -> AreaTriggerEntry {
    AreaTriggerEntry {
        id,
        name: format!("S19T{id}"),
        map_id: 0,
        x,
        y,
        z,
        radius: 5.0,
        box_x: 0.0,
        box_y: 0.0,
        box_z: 0.0,
        box_orientation: 0.0,
        cooldown: 0,
        condition_id: 0,
        script_id: 0,
        script_name: String::new(),
    }
}

fn test_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([
            (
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
            ),
            (
                (1, 3),
                PlayerCreateInfo {
                    map_id: 0,
                    area_id: 14,
                    position_x: HOME_X,
                    position_y: HOME_Y,
                    position_z: HOME_Z,
                    orientation: 0.0,
                    display_id_m: 53,
                    display_id_f: 54,
                },
            ),
        ]),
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
        HashMap::from([
            ((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            ((1, 3), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
        ]),
        vec![400; 61],
    )
}

fn test_load(guid: u32, class: u8) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S19T{guid}"),
            race: 1,
            class,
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

fn materialize(guid: u32, class: u8, infos: &PlayerInfos) -> Player {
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
    Player::materialize(test_load(guid, class), &inputs).expect("materialize")
}

fn ee_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(15_953, "npc_faerlina"),
        template(15_928, "npc_thaddius"),
        template(16_064, "npc_thane"),
        template(16_063, "npc_zeliek"),
        template(16_062, "npc_mograine"),
        template(16_065, "npc_blaumeux"),
        template(10_162, "npc_nefarius"),
        template(10_429, "npc_rend"),
        template(8891, "npc_anvilrage"),
        template(2057, "npc_huldar"),
        template(1379, "npc_miran"),
        template(1380, "npc_saean"),
        template(1981, "npc_ambusher"),
        template(4967, "npc_archmage_tervosh"),
        template(14_524, "npc_vartrus"),
        template(14_525, "npc_stome"),
        template(14_526, "npc_hastat"),
        template(9683, "npc_mate"),
        template(15_362, "npc_malfurion"),
        template(8127, "npc_antusul"),
        template(8138, "npc_broodling"),
        template(15_625, "npc_corrupter"),
        template(12_580, "npc_windsor"),
        template(10_096, "npc_grimstone"),
    ]);
    stores.factions.set_templates(vec![
        faction_tpl(PLAYER_TPL, 0x1, 0, 0),
        faction_tpl(MONSTER_TPL, 0x2, 0, 0x1),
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
    seed_texts_and_triggers(&mut stores);
    stores.quest_templates = QuestTemplates::from_entries(vec![
        QuestTemplate {
            entry: 273,
            ..Default::default()
        },
        QuestTemplate {
            entry: 1265,
            ..Default::default()
        },
        QuestTemplate {
            entry: 4291,
            ..Default::default()
        },
        QuestTemplate {
            entry: 7632,
            ..Default::default()
        },
        QuestTemplate {
            entry: 7761,
            ..Default::default()
        },
        QuestTemplate {
            entry: 8555,
            ..Default::default()
        },
    ]);
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![]);
    // DB spawn rows so the stadium respawn arm can re-materialize Rend.
    for (low, entry) in [(100u32, 10_162u32), (101, 10_429)] {
        stores.spawns.insert_creature_for_tests(
            low,
            CreatureSpawn {
                creature_id: [entry, 0, 0, 0, 0],
                position: WorldLocation {
                    map_id: 0,
                    x: HOME_X,
                    y: HOME_Y,
                    z: HOME_Z,
                    o: 0.0,
                },
                spawntimesecsmin: 300,
                spawntimesecsmax: 300,
                ..Default::default()
            },
        );
    }
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup(seed: u64, class: u8) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(ee_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, class, &infos);
    let player_guid = player.unit.guid();
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    if let Some(u) = map.unit_base_mut(player_guid) {
        u.set_faction_template(PLAYER_TPL);
    }
    Fixture {
        map,
        player: player_guid,
    }
}

/// Summon a healthy creature stand-in with AI attached.
fn summon(map: &mut Map, entry: u32, at: (f32, f32, f32), summoner: ObjectGuid) -> ObjectGuid {
    let guid = map
        .summon_creature(entry, Position::new(at.0, at.1, at.2, 0.0), summoner, 0, 0)
        .expect("summon stand-in");
    if let Some(creature) = map.creatures.get_mut(&guid) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 5000);
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 5000);
    }
    map.ensure_ai(guid);
    guid
}

fn near(player_at: (f32, f32, f32)) -> (f32, f32, f32) {
    (player_at.0 + 5.0, player_at.1, player_at.2)
}

fn home() -> (f32, f32, f32) {
    (HOME_X, HOME_Y, HOME_Z)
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

/// Objectives done but unrewarded (`QUEST_STATUS_COMPLETE` = 1).
fn set_quest_done(map: &mut Map, player: ObjectGuid, quest: u32) {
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
    entry.player.set_quest_status(quest, 1);
    if let Some(slot) = slot {
        entry.player.set_quest_slot(slot, quest, 0);
    }
}

fn set_quest_rewarded(map: &mut Map, player: ObjectGuid, quest: u32) {
    map.players
        .get_mut(&player)
        .expect("player")
        .player
        .quest_row_or_insert(quest)
        .rewarded = 1;
}

/// Routed packets whose body contains `needle`.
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

fn count_entry(map: &Map, entry: u32) -> usize {
    map.creatures
        .values()
        .filter(|c| c.info.entry == entry)
        .count()
}

fn kill(map: &mut Map, guid: ObjectGuid) {
    use mangos_entities::unit::DeathState;
    if let Some(creature) = map.creatures.get_mut(&guid) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 0);
        creature.unit.death_state = DeathState::Dead;
    }
}

fn use_trigger(map: &mut Map, player: ObjectGuid, trigger_id: u32, name: &str) -> bool {
    map.area_trigger_script(player, trigger_id, name)
}

// --- Naxxramas greets fire once (`instance_naxxramas.cpp:1383-1400`) ---

#[test]
fn faerlina_greets_once() {
    let mut fx = setup(21, 1);
    fx.map.instance = InstanceState::for_script("instance_naxxramas");
    let faerlina = summon(&mut fx.map, 15_953, near(home()), fx.player);
    assert!(!use_trigger(&mut fx.map, fx.player, 4115, "at_naxxramas"));
    assert_eq!(count_packet_with(&mut fx.map, b"S19T-FAERLINA"), 1);
    assert!(!use_trigger(&mut fx.map, fx.player, 4115, "at_naxxramas"));
    assert_eq!(
        count_packet_with(&mut fx.map, b"S19T-FAERLINA"),
        0,
        "greet once-flag suppresses the repeat"
    );
    let _ = faerlina;
}

#[test]
fn thaddius_greets_once() {
    let mut fx = setup(22, 1);
    fx.map.instance = InstanceState::for_script("instance_naxxramas");
    let thaddius = summon(&mut fx.map, 15_928, near(home()), fx.player);
    assert!(!use_trigger(&mut fx.map, fx.player, 4113, "at_naxxramas"));
    assert_eq!(count_packet_with(&mut fx.map, b"S19T-THADDIUS"), 1);
    assert!(!use_trigger(&mut fx.map, fx.player, 4113, "at_naxxramas"));
    assert_eq!(count_packet_with(&mut fx.map, b"S19T-THADDIUS"), 0);
    let _ = thaddius;
}

// --- DK-wing intro chain (`instance_naxxramas.cpp:1343-1357,1401-1411`) ---

#[test]
fn dk_wing_intro_chains_taunts() {
    let mut fx = setup(23, 1);
    fx.map.instance = InstanceState::for_script("instance_naxxramas");
    for (entry, pos) in [
        (16_064, near(home())),
        (16_063, near(home())),
        (16_062, near(home())),
        (16_065, near(home())),
    ] {
        let guid = summon(&mut fx.map, entry, pos, fx.player);
        fx.map.instance_on_creature_create(guid);
    }
    assert!(!use_trigger(&mut fx.map, fx.player, 4117, "at_naxxramas"));
    assert_eq!(count_packet_with(&mut fx.map, b"S19T-KORT1"), 1);
    fx.map.instance_update(5_500);
    assert_eq!(count_packet_with(&mut fx.map, b"S19T-ZELI3"), 1);
    fx.map.instance_update(5_000);
    assert_eq!(count_packet_with(&mut fx.map, b"S19T-MOG3"), 1);
    fx.map.instance_update(6_200);
    assert_eq!(count_packet_with(&mut fx.map, b"S19T-BLAU3"), 1);
    // Once-flag: a second entry does not restart the intro.
    assert!(!use_trigger(&mut fx.map, fx.player, 4117, "at_naxxramas"));
    assert_eq!(count_packet_with(&mut fx.map, b"S19T-KORT1"), 0);
}

// --- UBRS stadium respawns (`instance_blackrock_spire.cpp:814-852`) ---

#[test]
fn stadium_respawns_dead_rend() {
    let mut fx = setup(24, 1);
    fx.map.instance = InstanceState::for_script("instance_blackrock_spire");
    // Boot rows already materialized both; re-resolve by low.
    let nefarius = fx
        .map
        .creatures
        .iter()
        .find(|(_, c)| c.info.entry == 10_162)
        .map(|(g, _)| *g)
        .expect("nefarius");
    let rend = fx
        .map
        .creatures
        .iter()
        .find(|(_, c)| c.info.entry == 10_429)
        .map(|(g, _)| *g)
        .expect("rend");
    fx.map.instance_on_creature_create(nefarius);
    fx.map.instance_on_creature_create(rend);
    kill(&mut fx.map, rend);
    assert!(!use_trigger(
        &mut fx.map,
        fx.player,
        2026,
        "at_blackrock_spire"
    ));
    assert!(
        fx.map.unit_is_alive(rend),
        "stadium trigger respawns dead Rend"
    );
}

// --- Shadowforge bridge walk (`blackrock_depths.cpp:1455-1484`) ---

#[test]
fn bridge_summons_and_walks_guards() {
    let mut fx = setup(25, 1);
    fx.map.instance = InstanceState::for_script("instance_blackrock_depths");
    assert!(!use_trigger(
        &mut fx.map,
        fx.player,
        0,
        "at_shadowforge_bridge"
    ));
    assert_eq!(count_entry(&fx.map, 8891), 2);
    // Done latch: a second crossing summons nothing more.
    assert!(!use_trigger(
        &mut fx.map,
        fx.player,
        0,
        "at_shadowforge_bridge"
    ));
    assert_eq!(count_entry(&fx.map, 8891), 2);
}

// --- Huldar/Miran ambush (`loch_modan.cpp:132-193`) ---

#[test]
fn huldar_ambush_turns_saean() {
    let mut fx = setup(26, 1);
    set_quest_incomplete(&mut fx.map, fx.player, 273);
    let huldar = summon(&mut fx.map, 2057, near(home()), fx.player);
    let miran = summon(&mut fx.map, 1379, near(home()), fx.player);
    let saean = summon(&mut fx.map, 1380, near(home()), fx.player);
    assert!(use_trigger(&mut fx.map, fx.player, 0, "at_huldar_miran"));
    assert_eq!(
        fx.map
            .unit_value_u32(saean, offsets::UNIT_FIELD_FACTIONTEMPLATE),
        54,
        "Saean goes hostile"
    );
    assert!(fx.map.ai_in_combat(saean), "Saean focuses Miran");
    assert_eq!(count_entry(&fx.map, 1981), 2);
    assert!(count_packet_with(&mut fx.map, &273u32.to_le_bytes()) > 0);
    let _ = (huldar, miran);
}

// --- Sentry Point (`dustwallow_marsh.cpp:205-254`) ---

#[test]
fn sentry_point_flags_tervosh() {
    let mut fx = setup(27, 1);
    set_quest_incomplete(&mut fx.map, fx.player, 1265);
    // No Tervosh yet: the trigger summons and flags him.
    assert!(use_trigger(&mut fx.map, fx.player, 0, "at_sentry_point"));
    let tervosh = fx
        .map
        .creatures
        .iter()
        .find(|(_, c)| c.info.entry == 4967)
        .map(|(g, _)| *g)
        .expect("tervosh");
    let flags = fx.map.unit_value_u32(tervosh, offsets::UNIT_FIELD_FLAGS);
    assert_eq!(flags & 0x80, 0x80, "not-attackable set");
    assert_eq!(flags & 0x0200, 0x0200, "immune-to-NPC set");
    assert!(count_packet_with(&mut fx.map, &1265u32.to_le_bytes()) > 0);
}

// --- Scent of Larkorwi (`ungoro_crater.cpp:333-344`) ---

#[test]
fn larkorwi_throttles_and_uses_trigger_row() {
    let mut fx = setup(28, 1);
    set_quest_incomplete(&mut fx.map, fx.player, 4291);
    assert!(!use_trigger(
        &mut fx.map,
        fx.player,
        4299,
        "at_scent_larkorwi"
    ));
    assert_eq!(count_entry(&fx.map, 9683), 1);
    let mate = fx
        .map
        .creatures
        .iter()
        .find(|(_, c)| c.info.entry == 9683)
        .map(|(g, _)| *g)
        .expect("mate");
    let pos = fx.map.unit_position(mate).expect("mate pos");
    assert!(
        (pos.x - 10.0).abs() < 0.01,
        "summoned at trigger x, got {}",
        pos.x
    );
    assert!((pos.y - 20.0).abs() < 0.01);
    // Cooldown: a second entry while the mate lives summons nothing more.
    assert!(!use_trigger(
        &mut fx.map,
        fx.player,
        4299,
        "at_scent_larkorwi"
    ));
    assert_eq!(count_entry(&fx.map, 9683), 1);
}

// --- Shade of Eranikus (`sunken_temple.cpp:143-166`) ---

#[test]
fn eranikus_summons_at_trigger_row() {
    let mut fx = setup(29, 1);
    set_quest_rewarded(&mut fx.map, fx.player, 8555);
    assert!(use_trigger(
        &mut fx.map,
        fx.player,
        4016,
        "at_shade_of_eranikus"
    ));
    let malfurion = fx
        .map
        .creatures
        .iter()
        .find(|(_, c)| c.info.entry == 15_362)
        .map(|(g, _)| *g)
        .expect("malfurion");
    let pos = fx.map.unit_position(malfurion).expect("malfurion pos");
    assert!((pos.x - 100.0).abs() < 0.01, "trigger x, got {}", pos.x);
    assert!(
        (pos.y - 185.0).abs() < 0.01,
        "trigger y - 15, got {}",
        pos.y
    );
}

// --- Antusul ambush (`zulfarrak.cpp:591-630`) ---

#[test]
fn antusul_ambush_summons_broodlings() {
    let mut fx = setup(30, 1);
    fx.map.instance = InstanceState::for_script("instance_zulfarrak");
    let antusul = summon(&mut fx.map, 8127, near(home()), fx.player);
    assert!(use_trigger(&mut fx.map, fx.player, 0, "at_antusul"));
    assert_eq!(count_entry(&fx.map, 8138), 4);
    let _ = antusul;
}

// --- Twilight whisper (`duskwood.cpp:30-53`) ---

#[test]
fn twilight_whisper_names_player() {
    let mut fx = setup(31, 1);
    set_quest_incomplete(&mut fx.map, fx.player, 8735);
    assert!(!use_trigger(&mut fx.map, fx.player, 0, "at_twilight_grove"));
    assert_eq!(count_entry(&fx.map, 15_625), 1);
    assert!(
        count_packet_with(&mut fx.map, b"S19T7") > 0,
        "whisper carries the player name"
    );
}

// --- Irontree hunter gate (`felwood.cpp:558-577`) ---

#[test]
fn irontree_bars_non_hunters() {
    let mut fx = setup(32, 1);
    set_quest_done(&mut fx.map, fx.player, 7632);
    // Class 1 is not a hunter: nothing summons.
    assert!(!use_trigger(
        &mut fx.map,
        fx.player,
        3587,
        "at_irontree_wood"
    ));
    assert_eq!(count_entry(&fx.map, 14_524), 0);
    assert_eq!(count_entry(&fx.map, 14_525), 0);
    assert_eq!(count_entry(&fx.map, 14_526), 0);
}

#[test]
fn irontree_summons_for_hunters() {
    let mut fx = setup(33, 3);
    set_quest_done(&mut fx.map, fx.player, 7632);
    assert!(use_trigger(
        &mut fx.map,
        fx.player,
        3587,
        "at_irontree_wood"
    ));
    assert_eq!(count_entry(&fx.map, 14_524), 1);
    assert_eq!(count_entry(&fx.map, 14_525), 1);
    assert_eq!(count_entry(&fx.map, 14_526), 1);
}

// --- Orb of Command relocation (`instance_blackwing_lair.cpp:1042-1053`) ---

#[test]
fn orb_relocates_dead_rewarded_carrier() {
    use mangos_entities::unit::DeathState;
    let mut fx = setup(34, 1);
    set_quest_rewarded(&mut fx.map, fx.player, 7761);
    if let Some(entry) = fx.map.players.get_mut(&fx.player) {
        entry
            .player
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 0);
        entry.player.unit.death_state = DeathState::Dead;
    }
    assert!(!use_trigger(
        &mut fx.map,
        fx.player,
        3847,
        "at_orb_of_command"
    ));
    let pos = fx.map.unit_position(fx.player).expect("player pos");
    assert!((pos.x - -7672.32).abs() < 0.01, "orb x, got {}", pos.x);
    assert!((pos.y - -1107.05).abs() < 0.01);
}

// --- Ring of Law re-entry stays a no-op (S19e iii) ---

#[test]
fn ring_of_law_rentry_skips_arena_call() {
    let mut fx = setup(35, 1);
    fx.map.instance = InstanceState::for_script("instance_blackrock_depths");
    assert!(!use_trigger(&mut fx.map, fx.player, 0, "at_ring_of_law"));
    assert_eq!(count_entry(&fx.map, 10_096), 1);
    let grimstone = fx
        .map
        .creatures
        .iter()
        .find(|(_, c)| c.info.entry == 10_096)
        .map(|(g, _)| *g)
        .expect("grimstone");
    fx.map.instance_on_creature_create(grimstone);
    // Event now IN_PROGRESS: re-entry performs no wipe-recovery call.
    assert!(!use_trigger(&mut fx.map, fx.player, 0, "at_ring_of_law"));
    assert_eq!(count_entry(&fx.map, 10_096), 1);
}

// --- Stormwind gates lenient spawn (S19e iii: pre-1.12 path) ---

#[test]
fn stormwind_gates_spawn_windsor() {
    let mut fx = setup(36, 1);
    assert!(use_trigger(&mut fx.map, fx.player, 0, "at_stormwind_gates"));
    assert_eq!(count_entry(&fx.map, 12_580), 1);
}

// --- Childrens week is a silent no-op (S19e iii: no minipet model) ---

#[test]
fn childrens_week_spot_does_nothing() {
    let mut fx = setup(37, 1);
    assert!(!use_trigger(
        &mut fx.map,
        fx.player,
        3546,
        "at_childrens_week_spot"
    ));
    assert_eq!(count_packet_with(&mut fx.map, b"S19T"), 0);
}
