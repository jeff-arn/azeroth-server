//! F4 (JEF-290 world-actor lanes) map-side arms: read-item and
//! wrap-item (`ItemHandler.cpp:441/1152`). Oracle cites are
//! per-test; packet assertions pin the exact wire bytes.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::{HighGuid, ObjectGuid};
use mangos_protocol::opcode_table::opcode_id;
use mangos_world_data::item_prototype::ItemPrototype;
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};

const HOME: (f32, f32, f32) = (-8_948.0, -130.0, 83.5);

/// Readable book (has a page-text id).
const BOOK_ITEM: u32 = 14_001;
/// Non-readable linen (no page text).
const LINEN_ITEM: u32 = 14_002;
/// Wrapping paper (`ITEM_FLAG_WRAPPER` + gift id).
const PAPER_ITEM: u32 = 14_003;
/// Gift-wrapped target id the paper maps to.
const GIFT_ENTRY: u32 = 14_004;

fn player_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 3),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 14,
                position_x: HOME.0,
                position_y: HOME.1,
                position_z: HOME.2,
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
        HashMap::from([((1, 3), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn player_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("F4{guid}"),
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
    Player::materialize(player_load(guid), &inputs).expect("materialize")
}

/// Usable-by-anyone misc proto (class 0 dodges the
/// proficiency-skill arm of `can_use_item`).
fn misc_proto(item_id: u32) -> ItemPrototype {
    ItemPrototype {
        item_id,
        allowable_class: 0xFFFF_FFFF,
        allowable_race: 0xFFFF_FFFF,
        stackable: 1,
        ..Default::default()
    }
}

fn f4_stores() -> crate::stores::WorldStores {
    let mut stores = crate::stores::WorldStores::empty();
    stores.player_infos = player_infos();
    let mut book = misc_proto(BOOK_ITEM);
    book.page_text = 99;
    stores.item_prototypes.insert_for_tests(book);
    stores
        .item_prototypes
        .insert_for_tests(misc_proto(LINEN_ITEM));
    let mut paper = misc_proto(PAPER_ITEM);
    paper.flags = 0x0000_0200; // ITEM_FLAG_WRAPPER
    paper.wrapped_gift = GIFT_ENTRY;
    stores.item_prototypes.insert_for_tests(paper);
    stores
        .item_prototypes
        .insert_for_tests(misc_proto(GIFT_ENTRY));
    // Kill quest for the raid-flag credit gate.
    stores.quest_templates = QuestTemplates::from_entries(vec![QuestTemplate {
        entry: 15_001,
        req_creature_or_go_ids: [5_001, 0, 0, 0],
        req_creature_or_go_counts: [1, 0, 0, 0],
        ..Default::default()
    }]);
    stores
}

fn item_row(item_guid: u32, item_id: u32, slot: u8) -> InventoryRow {
    InventoryRow {
        item: ItemInstanceRow {
            creator_guid: 0,
            gift_creator_guid: 0,
            count: 1,
            duration: 0,
            charges: String::new(),
            flags: 0,
            enchantments: String::new(),
            random_property_id: 0,
            durability: 0,
            text: 0,
            item_guid,
            item_id,
            generated_loot: 0,
        },
        bag: 0,
        slot,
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
        Arc::new(f4_stores()),
        WorldRng::from_seed(44),
    );
    let player = materialize(71, &infos).unit.guid();
    map.add_player(
        materialize(71, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = map.drain_events();
    Fixture { map, player }
}

fn packets_to(events: &[MapEvent], to: ObjectGuid, op: u16) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|e| match e {
            MapEvent::Packet { to: t, packet } if *t == to && packet.opcode() == op => {
                Some(packet.body().to_vec())
            }
            _ => None,
        })
        .collect()
}

fn give(fx: &mut Fixture, row: InventoryRow) {
    fx.map
        .player_mut(fx.player)
        .expect("player")
        .deferred
        .inventory
        .push(row);
}

/// Read-item on a readable book replies OK with the guid twice
/// (`ItemHandler.cpp:455-464`).
#[test]
fn read_item_ok_replies_guid_twice() {
    let mut fx = setup();
    give(&mut fx, item_row(9001, BOOK_ITEM, 23));
    fx.map.read_item(fx.player, 255, 23);
    let events = fx.map.drain_events();
    let bodies = packets_to(&events, fx.player, opcode_id::SMSG_READ_ITEM_OK);
    assert_eq!(bodies.len(), 1, "one OK reply");
    let raw = mangos_entities::item::item_guid(9001).raw();
    let mut expected = Vec::new();
    expected.extend_from_slice(&raw.to_le_bytes());
    expected.extend_from_slice(&raw.to_le_bytes());
    assert_eq!(bodies[0], expected);
}

/// Read-item on a page-less item errors `ITEM_NOT_FOUND`
/// (`ItemHandler.cpp:466-469`: no page means no read).
#[test]
fn read_item_without_page_errors_not_found() {
    let mut fx = setup();
    give(&mut fx, item_row(9002, LINEN_ITEM, 23));
    fx.map.read_item(fx.player, 255, 23);
    let events = fx.map.drain_events();
    assert!(
        packets_to(&events, fx.player, opcode_id::SMSG_READ_ITEM_OK).is_empty(),
        "no OK for a page-less item"
    );
    let failures = packets_to(&events, fx.player, opcode_id::SMSG_INVENTORY_CHANGE_FAILURE);
    assert_eq!(failures.len(), 1, "one equip error");
    assert_eq!(failures[0][0], 23, "EQUIP_ERR_ITEM_NOT_FOUND");
}

/// Read-item on an empty slot errors `ITEM_NOT_FOUND`.
#[test]
fn read_item_missing_slot_errors_not_found() {
    let mut fx = setup();
    fx.map.read_item(fx.player, 255, 23);
    let events = fx.map.drain_events();
    let failures = packets_to(&events, fx.player, opcode_id::SMSG_INVENTORY_CHANGE_FAILURE);
    assert_eq!(failures.len(), 1, "one equip error");
    assert_eq!(failures[0][0], 23, "EQUIP_ERR_ITEM_NOT_FOUND");
}

/// Wrap-item happy path: entry swaps to the gift id, the
/// gift-creator stamps the player, WRAPPED sets, and the paper
/// is destroyed (`ItemHandler.cpp:1152-1244`).
#[test]
fn wrap_item_swaps_entry_and_consumes_paper() {
    let mut fx = setup();
    give(&mut fx, item_row(9101, PAPER_ITEM, 20));
    give(&mut fx, item_row(9102, LINEN_ITEM, 21));
    fx.map.wrap_item(fx.player, 255, 20, 255, 21);
    let player = fx.map.player(fx.player).expect("player");
    let rows = &player.deferred.inventory;
    assert_eq!(rows.len(), 1, "paper destroyed, target kept");
    assert_eq!(rows[0].item.item_guid, 9102);
    assert_eq!(
        rows[0].item.item_id, GIFT_ENTRY,
        "entry swaps to wrapped gift"
    );
    assert_eq!(
        rows[0].item.gift_creator_guid, 71,
        "gift creator stamps the player"
    );
    assert_eq!(rows[0].item.flags & 0x8, 0x8, "ITEM_DYNFLAG_WRAPPED sets");
    let events = fx.map.drain_events();
    assert!(
        packets_to(&events, fx.player, opcode_id::SMSG_INVENTORY_CHANGE_FAILURE).is_empty(),
        "no equip error on success"
    );
}

/// Wrapping with non-paper fails `ITEM_NOT_FOUND` on the gift
/// (`ItemHandler.cpp:1159-1164`).
#[test]
fn wrap_item_with_non_paper_errors_not_found() {
    let mut fx = setup();
    give(&mut fx, item_row(9201, LINEN_ITEM, 20));
    give(&mut fx, item_row(9202, LINEN_ITEM, 21));
    fx.map.wrap_item(fx.player, 255, 20, 255, 21);
    let events = fx.map.drain_events();
    let failures = packets_to(&events, fx.player, opcode_id::SMSG_INVENTORY_CHANGE_FAILURE);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0][0], 23, "EQUIP_ERR_ITEM_NOT_FOUND");
    assert_eq!(
        fx.map
            .player(fx.player)
            .expect("player")
            .deferred
            .inventory
            .len(),
        2,
        "nothing consumed on failure"
    );
}

/// Raid-mirrored group flag gates kill credit
/// (`Player.cpp:13921`, F4 `sync_entity_group`): a flagged
/// player earns nothing from a non-raid kill quest, while the
/// same credit lands with the flag clear.
#[test]
fn raid_group_flag_blocks_kill_credit() {
    use mangos_db::character_load::QuestStatusRow;

    const KILL_QUEST: u32 = 15_001;
    const VICTIM_ENTRY: u32 = 5_001;
    let mut fx = setup();
    fx.map
        .player_mut(fx.player)
        .expect("player")
        .deferred
        .quest_status
        .push(QuestStatusRow {
            quest: KILL_QUEST,
            status: 3,
            rewarded: 0,
            explored: 0,
            timer: 0,
            mob_count: [0; 4],
            item_count: [0; 4],
            reward_choice: 0,
        });
    let victim = ObjectGuid::with_entry(HighGuid::UNIT, 0, VICTIM_ENTRY);
    fx.map.player_mut(fx.player).expect("player").group_is_raid = true;
    fx.map
        .credit_creature_or_go(fx.player, victim, VICTIM_ENTRY, false);
    let blocked = fx
        .map
        .player(fx.player)
        .expect("player")
        .quest_row(KILL_QUEST)
        .expect("row")
        .mob_count[0];
    assert_eq!(blocked, 0, "raid members earn no non-raid kill credit");
    fx.map.player_mut(fx.player).expect("player").group_is_raid = false;
    fx.map
        .credit_creature_or_go(fx.player, victim, VICTIM_ENTRY, false);
    let credited = fx
        .map
        .player(fx.player)
        .expect("player")
        .quest_row(KILL_QUEST)
        .expect("row")
        .mob_count[0];
    assert_eq!(credited, 1, "clear flag restores kill credit");
}

/// Wrapping an already-wrapped item fails 45
/// (`ItemHandler.cpp:1188-1195`, `EQUIP_ERR_WRAPPED_CANT_BE_WRAPPED`).
#[test]
fn wrap_item_already_wrapped_errors() {
    let mut fx = setup();
    give(&mut fx, item_row(9301, PAPER_ITEM, 20));
    let mut row = item_row(9302, LINEN_ITEM, 21);
    row.item.gift_creator_guid = 71;
    give(&mut fx, row);
    fx.map.wrap_item(fx.player, 255, 20, 255, 21);
    let events = fx.map.drain_events();
    let failures = packets_to(&events, fx.player, opcode_id::SMSG_INVENTORY_CHANGE_FAILURE);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0][0], 45, "EQUIP_ERR_WRAPPED_CANT_BE_WRAPPED");
}
