//! Skill seeding at the map layer (JEF-269 claim A): a fresh human
//! mage materialized with the creation-seeded rows passes the cloth
//! proficiency gate (`can_use_item` returns `ERR_OK`, not
//! `ERR_NO_PROFICIENCY` = 8), and the learn/remove paths grant and
//! revoke trained skills.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mangos_db::character_load::{
    CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow, SkillRow,
};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_spells::defines::cast_result;
use mangos_spells::entry::{SkillLineAbilityEntry, SpellEntry};
use mangos_world_data::item_prototype::{ItemPrototype, ItemSpell};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::skill_info::{
    RaceClassSkill, SKILL_CATEGORY_ARMOR, SKILL_CATEGORY_LANGUAGES, SkillDbc,
};

use crate::WorldRng;
use crate::inventory::{
    BAG_MAIN, EQUIPMENT_SLOT_END, INVENTORY_SLOT_ITEM_START, InvPos, SLOT_MAIN_HAND,
};
use crate::map::{Map, MapConfig};
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

/// Sword-teach spell: no effects of its own, trains Swords (43)
/// through the ability table like a first-rank proficiency.
const SWORD_TEACH: u32 = 701;
const SWORDS: u32 = 43;
/// Cloth armor skill.
const CLOTH: u32 = 415;

fn ability(skill_id: u32, spell_id: u32) -> SkillLineAbilityEntry {
    SkillLineAbilityEntry {
        skill_id,
        spell_id,
        learn_on_get_skill: 2,
        ..Default::default()
    }
}

fn skill_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    // Mage defaults under test: Fireball trains Fire, 9078 trains
    // Cloth, the sword-teach trains Swords.
    for id in [133u32, 9078, SWORD_TEACH] {
        stores.spells.spells.insert(
            id,
            SpellEntry {
                id,
                ..Default::default()
            },
        );
    }
    stores.spells.skill_line_abilities.push(ability(8, 133));
    stores
        .spells
        .skill_line_abilities
        .push(ability(CLOTH, 9078));
    stores
        .spells
        .skill_line_abilities
        .push(ability(SWORDS, SWORD_TEACH));
    stores.item_prototypes.insert_for_tests(sword_proto());
    stores.skills = SkillDbc {
        categories: HashMap::from([
            (CLOTH, SKILL_CATEGORY_ARMOR),
            (98, SKILL_CATEGORY_LANGUAGES),
            (8, 7),
            (SWORDS, 6),
        ]),
        race_class: vec![
            RaceClassSkill {
                skill_id: CLOTH,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 8,
                class_mask: 128,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: SWORDS,
                ..Default::default()
            },
        ],
        tiers: HashSet::new(),
    };
    stores
}

fn mage_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 8),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 12,
                position_x: -8949.95,
                position_y: -132.493,
                position_z: 83.5312,
                orientation: 1.5,
                display_id_m: 49,
                display_id_f: 50,
            },
        )]),
        HashMap::from([(
            8,
            vec![
                PlayerClassLevelInfo {
                    basehealth: 20,
                    basemana: 100,
                };
                60
            ],
        )]),
        HashMap::from([((1, 8), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

fn mage_load(guid: u32, skills: Vec<SkillRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Jaina{guid}"),
            race: 1,
            class: 8,
            gender: 1,
            level: 1,
            xp: 0,
            money: 0,
            skin: 1,
            face: 2,
            hair_style: 3,
            hair_color: 4,
            facial_hair: 5,
            bank_bag_slots: 0,
            character_flags: 0,
            position_x: -8949.95,
            position_y: -132.493,
            position_z: 83.5312,
            map: 0,
            orientation: 1.5,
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
            instance: 0,
            zone: 0,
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
            power3: 100,
            power4: 0,
            power5: 0,
            explored_zones: String::new(),
            ammo_id: 0,
            action_bars: 0,
            world_phase_mask: 1,
            create_time: 0,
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
        skills,
        mails: vec![],
        mailed_items: vec![],
        forgotten_skills: vec![],
        pets: Vec::new(),
    }
}

fn materialize(
    guid: u32,
    infos: &PlayerInfos,
    stores: &WorldStores,
    skills: Vec<SkillRow>,
) -> Player {
    let inputs = MaterializeInputs {
        infos,
        race: None,
        power_type: 0,
        display_scale: 1.0,
        model: None,
        saved_map_known: true,
        saved_map_is_instance: false,
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: Some(&stores.skills),
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(mage_load(guid, skills), &inputs).expect("materialize")
}

/// Cloth chest a mage may wear: class 4 / subclass 1, mage + human
/// allowed, no extra requirements.
fn cloth_proto() -> ItemPrototype {
    ItemPrototype {
        item_id: 6096,
        class: 4,
        subclass: 1,
        inventory_type: 5,
        allowable_class: 128,
        allowable_race: 1,
        ..Default::default()
    }
}

/// One-handed sword a mage may wear once trained.
fn sword_proto() -> ItemPrototype {
    ItemPrototype {
        item_id: 3531,
        class: 2,
        subclass: 7,
        inventory_type: 13,
        allowable_class: 128,
        allowable_race: 1,
        stackable: 1,
        ..Default::default()
    }
}

fn setup(guid: u32, skills: Vec<SkillRow>) -> (Map, ObjectGuid) {
    let infos = mage_infos();
    let stores = Arc::new(skill_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let player = materialize(guid, &infos, &stores, skills);
    let guid = player.unit.guid();
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(player, &respawns, 1_800_000_000, 0);
    (map, guid)
}

/// The reported symptom: a fresh mage with seeded skills passes the
/// cloth gate (`ERR_OK`), where the zero-skill character failed
/// with `ERR_NO_PROFICIENCY` (8).
#[test]
fn seeded_mage_passes_cloth_gate() {
    let stores = skill_stores();
    let rows =
        Player::starting_skill_rows(&[133, 9078], 1, 8, 1, &stores.spells, Some(&stores.skills));
    assert!(rows.iter().any(|row| row.skill == CLOTH));
    let (map, guid) = setup(11, rows);
    let entry = map.players.get(&guid).expect("player");
    assert_eq!(map.can_use_item(&entry.player, &cloth_proto()), 0);
}

/// Without seeded rows the same cloth check fails with
/// `ERR_NO_PROFICIENCY` (8): the pre-fix shape.
#[test]
fn unseeded_mage_fails_cloth_gate() {
    let (map, guid) = setup(12, Vec::new());
    let entry = map.players.get(&guid).expect("player");
    assert_eq!(map.can_use_item(&entry.player, &cloth_proto()), 8);
}

/// Unlearning a weapon skill auto-unequips the orphaned weapon
/// (`AutoUnequipWeaponsIfNeed`): learned sword equips and passes
/// the gate, unlearning drops it back to the bags and the gate
/// fails with `ERR_NO_PROFICIENCY` (8) again.
#[test]
fn unlearn_unequips_weapon_and_gate_fails() {
    let (mut map, guid) = setup(14, Vec::new());
    assert!(map.learn_spell_full(guid, SWORD_TEACH));
    let item_guid = map.stores.generate_item_guid();
    let sword = InventoryRow {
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
            item_id: sword_proto().item_id,
            generated_loot: 0,
        },
        bag: 0,
        slot: INVENTORY_SLOT_ITEM_START,
    };
    map.players
        .get_mut(&guid)
        .expect("player")
        .player
        .deferred
        .inventory
        .push(sword);
    map.auto_equip_item(guid, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    let entry = map.players.get(&guid).expect("player");
    assert!(
        entry
            .player
            .deferred
            .inventory
            .iter()
            .any(|row| row.bag == 0
                && row.slot == SLOT_MAIN_HAND
                && row.item.item_guid == item_guid)
    );
    assert_eq!(map.can_use_item(&entry.player, &sword_proto()), 0);
    assert!(map.remove_spell_full(guid, SWORD_TEACH));
    let entry = map.players.get(&guid).expect("player");
    assert!(
        !entry
            .player
            .deferred
            .inventory
            .iter()
            .any(|row| row.bag == 0 && row.slot == SLOT_MAIN_HAND)
    );
    assert!(
        entry
            .player
            .deferred
            .inventory
            .iter()
            .any(|row| row.item.item_guid == item_guid)
    );
    assert_eq!(map.can_use_item(&entry.player, &sword_proto()), 8);
}

/// The learn path grants the trained skill: after
/// `learn_spell_full` the sword gate passes; the remove path
/// revokes it again.
#[test]
fn learn_grants_and_remove_revokes_weapon_skill() {
    let (mut map, guid) = setup(13, Vec::new());
    let entry = map.players.get(&guid).expect("player");
    assert_eq!(map.can_use_item(&entry.player, &sword_proto()), 8);
    assert!(map.learn_spell_full(guid, SWORD_TEACH));
    let entry = map.players.get(&guid).expect("player");
    assert!(
        entry
            .player
            .deferred
            .skills
            .iter()
            .any(|row| row.skill == SWORDS)
    );
    assert_eq!(map.can_use_item(&entry.player, &sword_proto()), 0);
    assert!(map.remove_spell_full(guid, SWORD_TEACH));
    let entry = map.players.get(&guid).expect("player");
    assert!(
        !entry
            .player
            .deferred
            .skills
            .iter()
            .any(|row| row.skill == SWORDS)
    );
    assert_eq!(map.can_use_item(&entry.player, &sword_proto()), 8);
}

// PARITY-PROBE JEF-475 (coordinator pre-fix red leg; fixer adopts):
// equipping a trinket with an on-use spell must seed a 30s cooldown
// (C++ `Player.cpp:19024-19050` ApplyEquipCooldown) and the spell cast
// must then block with FAILED_NOT_READY. The probe cast uses
// skip_known to stand in for the item-use path's known-skip.
// Pre-fix RED: no cooldown entry, cast unimpeded.
const ON_USE_TRINKET: u32 = 8001;
const ON_USE_SPELL: u32 = 8002;

fn on_use_trinket_proto_with(flags: u32, trigger: u32) -> ItemPrototype {
    let mut spells = [ItemSpell::default(); 5];
    spells[0] = ItemSpell {
        spell_id: ON_USE_SPELL,
        trigger, // 0 = ITEM_SPELLTRIGGER_ON_USE
        ..Default::default()
    };
    ItemPrototype {
        item_id: ON_USE_TRINKET,
        class: 4,
        subclass: 0,
        inventory_type: 12, // trinket
        allowable_class: 128,
        allowable_race: 1,
        flags,
        stackable: 1,
        spells,
        ..Default::default()
    }
}

fn on_use_stores() -> WorldStores {
    on_use_stores_with(0, 0)
}

fn on_use_stores_with(flags: u32, trigger: u32) -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.spells.spells.insert(
        ON_USE_SPELL,
        SpellEntry {
            id: ON_USE_SPELL,
            ..Default::default()
        },
    );
    stores
        .item_prototypes
        .insert_for_tests(on_use_trinket_proto_with(flags, trigger));
    stores
}

#[test]
fn probe_475_equip_seeds_on_use_lockout() {
    let infos = mage_infos();
    let stores = Arc::new(on_use_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let player = materialize(21, &infos, &stores, Vec::new());
    let guid = player.unit.guid();
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(player, &respawns, 1_800_000_000, 0);
    let item_guid = map.stores.generate_item_guid();
    let trinket = InventoryRow {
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
            item_id: ON_USE_TRINKET,
            generated_loot: 0,
        },
        bag: 0,
        slot: INVENTORY_SLOT_ITEM_START,
    };
    map.players
        .get_mut(&guid)
        .expect("player")
        .player
        .deferred
        .inventory
        .push(trinket);
    map.auto_equip_item(guid, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    // The equip itself must land, or the lockout assertions are vacuous.
    let equipped = map
        .players
        .get(&guid)
        .expect("player")
        .player
        .deferred
        .inventory
        .iter()
        .any(|r| r.item.item_guid == item_guid && r.bag == 0 && r.slot < EQUIPMENT_SLOT_END);
    assert!(equipped, "trinket must equip before lockout is asserted");
    // (i) the store must hold a 30s entry for the on-use spell.
    let entry = map.cooldowns.get(&(guid, ON_USE_SPELL));
    assert!(
        entry.is_some(),
        "equip must seed a cooldown entry for the on-use spell"
    );
    assert_eq!(
        entry.expect("entry").expiry_ms,
        map.now_ms + 30_000,
        "on-use lockout must expire 30s after equip"
    );
    // (ii) the spell cast must block with FAILED_NOT_READY.
    let outcome = map.cast_spell(
        guid,
        ON_USE_SPELL,
        CastTarget::SelfCast,
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    assert!(
        matches!(outcome, CastOutcome::Failed(cast_result::FAILED_NOT_READY)),
        "on-use cast during lockout must fail NOT_READY, got {outcome:?}"
    );
}

fn trinket_row(item_guid: u32, bag: u32, slot: u8) -> InventoryRow {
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
            item_id: ON_USE_TRINKET,
            generated_loot: 0,
        },
        bag,
        slot,
    }
}

/// Fresh map with a mage holding the `(flags, trigger)` trinket
/// variant in the first bag slot, auto-equipped. Returns the map,
/// the player guid, and the item guid.
fn equipped_trinket_map(flags: u32, trigger: u32, seed_guid: u32) -> (Map, ObjectGuid, u32) {
    let infos = mage_infos();
    let stores = Arc::new(on_use_stores_with(flags, trigger));
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let player = materialize(seed_guid, &infos, &stores, Vec::new());
    let guid = player.unit.guid();
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(player, &respawns, 1_800_000_000, 0);
    let item_guid = map.stores.generate_item_guid();
    map.players
        .get_mut(&guid)
        .expect("player")
        .player
        .deferred
        .inventory
        .push(trinket_row(item_guid, 0, INVENTORY_SLOT_ITEM_START));
    map.auto_equip_item(guid, InvPos::new(BAG_MAIN, INVENTORY_SLOT_ITEM_START));
    (map, guid, item_guid)
}

fn assert_equipped(map: &Map, guid: ObjectGuid, item_guid: u32) {
    let equipped = map
        .players
        .get(&guid)
        .expect("player")
        .player
        .deferred
        .inventory
        .iter()
        .any(|r| r.item.item_guid == item_guid && r.bag == 0 && r.slot < EQUIPMENT_SLOT_END);
    assert!(equipped, "trinket must equip before lockout is asserted");
}

fn assert_no_lockout(map: &Map, guid: ObjectGuid) {
    assert!(
        !map.cooldowns.contains_key(&(guid, ON_USE_SPELL)),
        "exempt equip must seed no cooldown entry for the on-use spell"
    );
}

/// The login-equip path seeds nothing (C++ `QuickEquipItem` has no
/// cooldown call): a trinket already equipped in the loaded
/// inventory enters the world with no lockout, and its on-use cast
/// is not `FAILED_NOT_READY`.
#[test]
fn login_equipped_trinket_seeds_no_lockout() {
    let infos = mage_infos();
    let stores = Arc::new(on_use_stores());
    let item_guid = stores.generate_item_guid();
    // 1.12 equipment slot 12: first trinket, as loaded from the DB.
    let row = trinket_row(item_guid, 0, 12);
    let mut load = mage_load(22, Vec::new());
    load.inventory = vec![row];
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let inputs = MaterializeInputs {
        infos: &infos,
        race: None,
        power_type: 0,
        display_scale: 1.0,
        model: None,
        saved_map_known: true,
        saved_map_is_instance: false,
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: Some(&stores.skills),
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    let player = Player::materialize(load, &inputs).expect("materialize");
    let guid = player.unit.guid();
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(player, &respawns, 1_800_000_000, 0);
    assert_equipped(&map, guid, item_guid);
    assert_no_lockout(&map, guid);
    let outcome = map.cast_spell(
        guid,
        ON_USE_SPELL,
        CastTarget::SelfCast,
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    assert!(
        !matches!(outcome, CastOutcome::Failed(cast_result::FAILED_NOT_READY)),
        "login-equipped on-use cast must not fail NOT_READY, got {outcome:?}"
    );
}

/// A `0x80`-flagged (`ITEM_FLAG_NO_EQUIP_COOLDOWN`) item seeds
/// nothing on equip, and its on-use cast is not `FAILED_NOT_READY`.
#[test]
fn flagged_no_equip_cooldown_seeds_nothing() {
    let (mut map, guid, item_guid) = equipped_trinket_map(0x80, 0, 23);
    assert_equipped(&map, guid, item_guid);
    assert_no_lockout(&map, guid);
    let outcome = map.cast_spell(
        guid,
        ON_USE_SPELL,
        CastTarget::SelfCast,
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    assert!(
        !matches!(outcome, CastOutcome::Failed(cast_result::FAILED_NOT_READY)),
        "flagged on-use cast must not fail NOT_READY, got {outcome:?}"
    );
}

/// Non-`ON_USE` triggers (1 = on-equip, 2 = chance-on-hit) seed
/// nothing on equip.
#[test]
fn non_on_use_trigger_seeds_nothing() {
    for (i, trigger) in [1u32, 2u32].iter().enumerate() {
        let (mut map, guid, item_guid) = equipped_trinket_map(0, *trigger, 24 + i as u32);
        assert_equipped(&map, guid, item_guid);
        assert_no_lockout(&map, guid);
        let outcome = map.cast_spell(
            guid,
            ON_USE_SPELL,
            CastTarget::SelfCast,
            CastOptions {
                skip_known: true,
                ..Default::default()
            },
        );
        assert!(
            !matches!(outcome, CastOutcome::Failed(cast_result::FAILED_NOT_READY)),
            "trigger-{trigger} on-use cast must not fail NOT_READY, got {outcome:?}"
        );
    }
}
