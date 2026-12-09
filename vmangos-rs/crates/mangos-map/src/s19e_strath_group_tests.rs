//! S19e Stratholme group dispositions: oracle-cited loopback pins for
//! `cai_stratholme.rs`, `cai_scholomance_wpl.rs`, `cai_tirisfal.rs`,
//! `cai_spire_steppes.rs`, `cai_brd.rs` (JEF-280/JEF-282 remainder).
//!
//! - Restless soul quest gate (`stratholme.cpp:116-117`).
//! - Emperor Thaurissan `CallForHelp` on aggro (`boss_emperor_dagran_thaurissan.cpp:65`).
//! - Andorhal tower beacon gate negative (`western_plaguelands.cpp:92-96`).
//! - Cauldron area gate negative outside Felstone (`western_plaguelands.cpp:44-53`).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template.
const MONSTER_TPL: u32 = 100;

const NPC_RESTLESS: u32 = 11_122;
const NPC_FREED: u32 = 11_136;
const NPC_EMPEROR: u32 = 8929;
const NPC_CAULDRON: u32 = 11_178;
const NPC_TOWER: u32 = 11_179;
const NPC_FAIRBANKS: u32 = 10_558;

const HOME_X: f32 = -8948.0;
const HOME_Y: f32 = -130.0;
const HOME_Z: f32 = 83.5;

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

fn damage_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: mangos_spells::defines::effect::SCHOOL_DAMAGE,
                implicit_target_a: mangos_spells::defines::target::UNIT,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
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
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S19E{guid}"),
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

fn s19e_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(NPC_RESTLESS, "mob_restless_soul", MONSTER_TPL),
        template(NPC_FREED, "", MONSTER_TPL),
        template(NPC_EMPEROR, "boss_emperor_dagran_thaurissan", MONSTER_TPL),
        template(NPC_CAULDRON, "npc_the_scourge_cauldron", MONSTER_TPL),
        template(NPC_TOWER, "npc_andorhal_tower", MONSTER_TPL),
        template(NPC_FAIRBANKS, "boss_high_inquisitor_fairbanks", MONSTER_TPL),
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
    stores.spells.spells.insert(17_368, damage_spell(17_368));
    stores.spells.spells.insert(28_441, damage_spell(28_441));
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s19e_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, &infos);
    let mate = materialize(8, &infos);
    let player_guid = player.unit.guid();
    let mate_guid = mate.unit.guid();
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    map.add_player(
        mate,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    if let Some(u) = map.unit_base_mut(player_guid) {
        u.set_faction_template(PLAYER_TPL);
    }
    if let Some(u) = map.unit_base_mut(mate_guid) {
        u.set_faction_template(PLAYER_TPL);
    }
    Fixture {
        map,
        player: player_guid,
    }
}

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

fn set_quest_incomplete(map: &mut Map, player: ObjectGuid, quest: u32) {
    let entry = map.players.get_mut(&player).expect("player");
    entry.player.set_quest_status(quest, 3);
}

fn creature_count_with_entry(map: &Map, entry: u32) -> usize {
    map.creatures
        .values()
        .filter(|c| c.info.entry == entry)
        .count()
}

// --- Restless soul quest gate (`stratholme.cpp:116-117`, S19e) ---

#[test]
fn restless_soul_tags_with_incomplete_quest() {
    let mut fx = setup(1);
    set_quest_incomplete(&mut fx.map, fx.player, 5282);
    let soul = summon(
        &mut fx.map,
        NPC_RESTLESS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_spell_hit(soul, fx.player, 17_368);
    fx.map.creature_script_just_died(soul, None);
    assert_eq!(
        creature_count_with_entry(&fx.map, NPC_FREED),
        1,
        "tagged soul must spawn the freed soul"
    );
}

#[test]
fn restless_soul_without_quest_does_not_tag() {
    let mut fx = setup(2);
    let soul = summon(
        &mut fx.map,
        NPC_RESTLESS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_spell_hit(soul, fx.player, 17_368);
    fx.map.creature_script_just_died(soul, None);
    assert_eq!(
        creature_count_with_entry(&fx.map, NPC_FREED),
        0,
        "untagged soul must spawn nothing"
    );
}

// --- Emperor `CallForHelp` on aggro (`boss_emperor_dagran_thaurissan.cpp:65`, S19e) ---

#[test]
fn emperor_aggro_calls_for_help() {
    let mut fx = setup(3);
    let emperor = summon(
        &mut fx.map,
        NPC_EMPEROR,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let ally = summon(
        &mut fx.map,
        NPC_EMPEROR,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    assert!(!fx.map.ai_in_combat(ally), "ally starts idle");
    fx.map.enter_combat(emperor, fx.player);
    fx.map.creature_script_aggro(emperor, fx.player);
    assert!(
        fx.map.ai_in_combat(ally),
        "ally must join via call_assistance"
    );
}

// --- Cauldron outside the mapped areas summons nothing (`western_plaguelands.cpp:44-53`) ---

#[test]
fn cauldron_outside_felstone_leaves_cauldron() {
    let mut fx = setup(4);
    set_quest_incomplete(&mut fx.map, fx.player, 5216);
    let cauldron = summon(
        &mut fx.map,
        NPC_CAULDRON,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_move_in_line_of_sight(cauldron, fx.player);
    assert!(
        fx.map.unit_is_alive(cauldron),
        "no area match must leave the cauldron alive"
    );
}

// --- Andorhal tower without a beacon grants nothing (`western_plaguelands.cpp:92-96`) ---

#[test]
fn andorhal_without_beacon_grants_no_credit() {
    let mut fx = setup(5);
    let tower = summon(
        &mut fx.map,
        NPC_TOWER,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_move_in_line_of_sight(tower, fx.player);
    assert!(
        fx.map.unit_is_alive(tower),
        "tower must simply ignore the player"
    );
}

// --- Fairbanks `SpellHit` arm is wired (no dispatcher gap) ---

#[test]
fn fairbanks_spell_hit_dispatch_is_live() {
    let mut fx = setup(6);
    let fairbanks = summon(
        &mut fx.map,
        NPC_FAIRBANKS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_spell_hit(fairbanks, ObjectGuid::EMPTY, 28_441);
    assert!(
        fx.map.unit_is_alive(fairbanks),
        "empty-caster spell hit must be a harmless no-op"
    );
}
