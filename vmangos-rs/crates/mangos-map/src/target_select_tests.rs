//! Target/hostility/accessibility/LOS-selection family tests (S4):
//! faction-template hostility both directions, targetability,
//! accessibility, the initiate arm, both pull shapes, and the
//! map-scan selectors — all against fixture stores, no DB or
//! client data.
//!
//! Stand-ins use REAL shape values:
//! - player template 1 (`our_mask` 0x1, the Alliance slot)
//! - monster template 100 (hostile mask 0x1: hostile to the
//!   player template, not vice versa)
//! - guard template 200 (friendly mask 0x1: friendly to the
//!   player template)
//! - creature entries 9001/9002 (monster faction), 9003
//!   (civilian monster faction), 9004 (pure-water monster)
//! - display 100 with a test addon (summon requirement)

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::{MOVE_RUN, UNIT_STATE_FEIGN_DEATH};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::{MovementFlags, Position};
use mangos_protocol::update_field_table::offsets;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

/// Monster template id: hostile to the player template.
const MONSTER_TPL: u32 = 100;
/// Neutral template id: no masks at all.
const NEUTRAL_TPL: u32 = 150;
/// Guard template id: friendly to the player template.
const GUARD_TPL: u32 = 200;
/// Player template id under test.
const PLAYER_TPL: u32 = 1;
/// Hostile creature entry.
const MONSTER_ENTRY: u32 = 9001;
/// Second hostile creature entry.
const MONSTER_ENTRY_B: u32 = 9002;
/// Civilian hostile creature entry.
const CIVILIAN_ENTRY: u32 = 9003;
/// Pure-water hostile creature entry.
const WATER_ENTRY: u32 = 9004;
/// Neutral creature entry.
const NEUTRAL_ENTRY: u32 = 9005;
/// Summon display stand-in.
const DISPLAY_ID: u32 = 100;

fn tpl(id: u32, our: u32, friendly: u32, hostile: u32) -> FactionTemplateEntry {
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

fn info(entry: u32, template: u32) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction: template,
        display_id: [DISPLAY_ID, 0, 0, 0],
        display_probability: [DISPLAY_ID, 0, 0, 0],
        display_total_probability: DISPLAY_ID,
        detection_range: 25.0,
        level_min: 60,
        level_max: 60,
        inhabit_type: 1,
        ..Default::default()
    }
}

fn tsel_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    let mut civilian = info(CIVILIAN_ENTRY, MONSTER_TPL);
    civilian.civilian = true;
    let mut water = info(WATER_ENTRY, MONSTER_TPL);
    water.inhabit_type = 2;
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        info(MONSTER_ENTRY, MONSTER_TPL),
        info(MONSTER_ENTRY_B, MONSTER_TPL),
        civilian,
        water,
        info(NEUTRAL_ENTRY, NEUTRAL_TPL),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: DISPLAY_ID,
            ..Default::default()
        }]);
    stores.factions.set_templates(vec![
        tpl(PLAYER_TPL, 0x1, 0, 0),
        tpl(MONSTER_TPL, 0x2, 0, 0x1),
        tpl(GUARD_TPL, 0x4, 0x1, 0),
        tpl(NEUTRAL_TPL, 0x8, 0, 0),
    ]);
    stores
}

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
                position_x: -8948.0,
                position_y: -130.0,
                position_z: 83.5,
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

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Tsel{guid}"),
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
            position_x: -8948.0,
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
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: None,
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(test_load(guid), &inputs).expect("materialize")
}

struct Fixture {
    map: Map,
    monster: ObjectGuid,
    player: ObjectGuid,
}

fn setup(seed: u64, monster_at: (f32, f32, f32), player_at: (f32, f32, f32)) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let monster = map
        .summon_creature(
            MONSTER_ENTRY,
            Position::new(monster_at.0, monster_at.1, monster_at.2, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon monster");
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player added");
    map.relocate_unit(
        player,
        Position::new(player_at.0, player_at.1, player_at.2, 0.0),
    );
    set_tpl(&mut map, player, PLAYER_TPL);
    Fixture {
        map,
        monster,
        player,
    }
}

fn set_tpl(map: &mut Map, guid: ObjectGuid, template: u32) {
    if let Some(u) = map.unit_base_mut(guid) {
        u.set_faction_template(template);
    }
}

fn summon_at(map: &mut Map, entry: u32, pos: (f32, f32, f32)) -> ObjectGuid {
    map.summon_creature(
        entry,
        Position::new(pos.0, pos.1, pos.2, 0.0),
        ObjectGuid::EMPTY,
        0,
        0,
    )
    .expect("summon")
}

/// Hostility is one-directional through the masks: the
/// monster template is hostile to the player template, not
/// vice versa.
#[test]
fn hostile_direction_follows_masks() {
    let fx = setup(1, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert!(fx.map.unit_hostile_to(fx.monster, fx.player));
    assert!(!fx.map.unit_hostile_to(fx.player, fx.monster));
}

/// Same-template creatures are not hostile to each other.
#[test]
fn same_side_creatures_not_hostile() {
    let mut fx = setup(2, (0.0, 0.0, 0.0), (200.0, 0.0, 0.0));
    let other = summon_at(&mut fx.map, MONSTER_ENTRY_B, (5.0, 0.0, 0.0));
    assert!(!fx.map.unit_hostile_to(fx.monster, other));
    assert!(!fx.map.unit_hostile_to(other, fx.monster));
}

/// Neutral pairs: `CvC` needs hostility either way (false
/// here); `CvP` with no reputation state admits.
#[test]
fn neutral_pairs_follow_reaction_arms() {
    let mut fx = setup(23, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    let neutral = summon_at(&mut fx.map, NEUTRAL_ENTRY, (5.0, 0.0, 0.0));
    assert!(!fx.map.unit_hostile_to(fx.monster, neutral));
    assert!(!fx.map.unit_hostile_to(neutral, fx.monster));
    assert!(!fx.map.unit_valid_attack_target(fx.monster, neutral));
    assert!(!fx.map.unit_valid_attack_target(neutral, fx.monster));
    assert!(!fx.map.unit_valid_attack_target(neutral, neutral));
    assert!(fx.map.unit_valid_attack_target(neutral, fx.player));
}

/// Friendly-mask template reads friendly both ways and
/// never hostile.
#[test]
fn friendly_mask_reads_friendly() {
    let mut fx = setup(3, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    let guard = summon_at(&mut fx.map, MONSTER_ENTRY, (5.0, 0.0, 0.0));
    set_tpl(&mut fx.map, guard, GUARD_TPL);
    assert!(fx.map.unit_friendly_to(guard, fx.player));
    assert!(fx.map.unit_friendly_to(fx.player, guard));
    assert!(!fx.map.unit_hostile_to(guard, fx.player));
    assert!(!fx.map.unit_valid_attack_target(guard, fx.player));
}

/// Untargetable flags, GM status, and death fail the target screen.
#[test]
fn targetable_flags_gm_and_death() {
    let mut fx = setup(4, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert!(fx.map.unit_targetable_by(fx.player, fx.monster));
    assert!(fx.map.unit_valid_attack_target(fx.monster, fx.player));
    assert!(!fx.map.unit_valid_attack_target(fx.monster, fx.monster));
    // `UNIT_FLAG_NOT_SELECTABLE` (0x0200_0000).
    fx.map.object_set_field(
        fx.player,
        u32::from(mangos_protocol::update_field_table::offsets::UNIT_FIELD_FLAGS),
        0x0200_0000,
    );
    assert!(!fx.map.unit_targetable_by(fx.player, fx.monster));
    assert!(!fx.map.unit_valid_attack_target(fx.monster, fx.player));
    fx.map.object_set_field(
        fx.player,
        u32::from(mangos_protocol::update_field_table::offsets::UNIT_FIELD_FLAGS),
        0,
    );
    // GM querier reads neutral (`Player.h:804`,
    // `PLAYER_EXTRA_GM_ON` is 0x1): targetable fails.
    if let Some(entry) = fx.map.players.get_mut(&fx.player) {
        entry.player.extra_flags |= 0x1;
    }
    assert!(!fx.map.unit_targetable_by(fx.player, fx.monster));
    if let Some(entry) = fx.map.players.get_mut(&fx.player) {
        entry.player.extra_flags &= !0x1;
    }
    assert!(fx.map.unit_targetable_by(fx.player, fx.monster));
    // Death fails the alive gate.
    if let Some(u) = fx.map.unit_base_mut(fx.player) {
        u.death_state = mangos_entities::unit::DeathState::Corpse;
    }
    assert!(!fx.map.unit_is_alive(fx.player));
    assert!(!fx.map.unit_targetable_by(fx.player, fx.monster));
}

/// Feign death blocks creature attackers only.
#[test]
fn feign_death_blocks_creatures() {
    let mut fx = setup(5, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    fx.map
        .unit_base_mut(fx.player)
        .expect("player base")
        .add_unit_state(UNIT_STATE_FEIGN_DEATH);
    assert!(fx.map.unit_feigning_death(fx.player));
    assert!(!fx.map.unit_targetable_by(fx.player, fx.monster));
    assert!(!fx.map.unit_feigning_death(fx.monster));
    assert!(fx.map.unit_targetable_by(fx.monster, fx.player));
}

/// Ground walkers reach ground targets; pure swimmers do not.
#[test]
fn accessible_walker_vs_swimmer() {
    let mut fx = setup(6, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert!(fx.map.unit_in_accessible_place_for(fx.monster, fx.player));
    let swimmer = summon_at(&mut fx.map, WATER_ENTRY, (5.0, 0.0, 0.0));
    assert!(!fx.map.unit_in_accessible_place_for(swimmer, fx.player));
}

/// Fresh aggressive creature with a hostile template can
/// initiate; the not-selectable flag blocks it.
#[test]
fn initiate_arm_and_flag_gate() {
    let mut fx = setup(7, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert!(fx.map.creature_attack_ready(fx.monster));
    fx.map.object_set_field(
        fx.monster,
        u32::from(mangos_protocol::update_field_table::offsets::UNIT_FIELD_FLAGS),
        0x0200_0000,
    );
    assert!(!fx.map.creature_attack_ready(fx.monster));
}

/// Custom pull fires in range on a hostile player and
/// enters combat; out-of-range and feigning targets do not
/// pull.
#[test]
fn custom_pull_range_and_feign() {
    let mut fx = setup(8, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert!(fx.map.custom_aggro_pull(fx.monster, fx.player, 55.0, false));
    assert!(fx.map.ai_in_combat(fx.monster));

    let mut fx = setup(9, (0.0, 0.0, 0.0), (60.0, 0.0, 0.0));
    assert!(!fx.map.custom_aggro_pull(fx.monster, fx.player, 55.0, false));
    assert!(!fx.map.ai_in_combat(fx.monster));

    let mut fx = setup(10, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    fx.map
        .unit_base_mut(fx.player)
        .expect("player base")
        .add_unit_state(UNIT_STATE_FEIGN_DEATH);
    assert!(!fx.map.custom_aggro_pull(fx.monster, fx.player, 55.0, false));
}

/// Base MLOS pull fires inside attack distance and enters
/// combat; beyond it nothing happens.
#[test]
fn base_pull_inside_attack_distance() {
    let mut fx = setup(11, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert!(fx.map.base_mlos_pull(fx.monster, fx.player));
    assert!(fx.map.ai_in_combat(fx.monster));

    let mut fx = setup(12, (0.0, 0.0, 0.0), (100.0, 0.0, 0.0));
    assert!(!fx.map.base_mlos_pull(fx.monster, fx.player));
    assert!(!fx.map.ai_in_combat(fx.monster));
}

/// Nearest-target scan prefers the closer hostile and
/// honors the zero-clamp.
#[test]
fn nearest_target_picks_closer() {
    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(13),
    );
    let monster = summon_at(&mut map, MONSTER_ENTRY, (0.0, 0.0, 0.0));
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    map.add_player(materialize(8, &infos), &respawns, 1_800_000_000, 0);
    let mut players: Vec<ObjectGuid> = map.players.keys().copied().collect();
    players.sort_by_key(|g| g.raw());
    map.relocate_unit(players[0], Position::new(20.0, 0.0, 0.0, 0.0));
    map.relocate_unit(players[1], Position::new(10.0, 0.0, 0.0, 0.0));
    for p in &players {
        set_tpl(&mut map, *p, PLAYER_TPL);
    }
    assert_eq!(map.select_nearest_target(monster, 80.0), Some(players[1]));
    assert_eq!(map.select_nearest_target(monster, 0.0), Some(players[1]));
    assert_eq!(map.select_nearest_target(monster, 5.0), None);
}

/// Hostile-player search skips creatures.
#[test]
fn hostile_player_search_skips_creatures() {
    let mut fx = setup(14, (0.0, 0.0, 0.0), (15.0, 0.0, 0.0));
    let _near = summon_at(&mut fx.map, MONSTER_ENTRY_B, (5.0, 0.0, 0.0));
    assert_eq!(
        fx.map.find_nearest_hostile_player(fx.monster, 40.0),
        Some(fx.player)
    );
    assert_eq!(fx.map.find_nearest_hostile_player(fx.monster, 10.0), None);
}

/// Minimum-range search keeps players at or beyond the
/// floor (2D).
#[test]
fn minimum_range_keeps_distant() {
    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(15),
    );
    let monster = summon_at(&mut map, MONSTER_ENTRY, (0.0, 0.0, 0.0));
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player");
    map.relocate_unit(player, Position::new(50.0, 0.0, 0.0, 0.0));
    set_tpl(&mut map, player, PLAYER_TPL);
    assert_eq!(map.player_at_minimum_range(monster, 8.0), Some(player));
    assert_eq!(map.player_at_minimum_range(monster, 60.0), None);
}

/// Threat-list range trio: farthest, nearest, and first in
/// the `[8, 25]` band.
#[test]
fn victim_range_trio() {
    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(16),
    );
    let monster = summon_at(&mut map, MONSTER_ENTRY, (0.0, 0.0, 0.0));
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    map.add_player(materialize(8, &infos), &respawns, 1_800_000_000, 0);
    let mut players: Vec<ObjectGuid> = map.players.keys().copied().collect();
    players.sort_by_key(|g| g.raw());
    map.relocate_unit(players[0], Position::new(10.0, 0.0, 0.0, 0.0));
    map.relocate_unit(players[1], Position::new(20.0, 0.0, 0.0, 0.0));
    for p in &players {
        set_tpl(&mut map, *p, PLAYER_TPL);
    }
    map.add_threat(monster, players[0], 100.0);
    map.add_threat(monster, players[1], 50.0);
    assert_eq!(
        map.farthest_victim_in_range(monster, 8.0, 25.0),
        Some(players[1])
    );
    assert_eq!(
        map.nearest_victim_in_range(monster, 0.0, 30.0),
        Some(players[0])
    );
    assert_eq!(map.victim_in_range(monster, 8.0, 25.0), Some(players[0]));
    assert_eq!(map.victim_in_range(monster, 21.0, 25.0), None);
}

/// Screened random-unfriendly returns the only candidate,
/// honors `except`, and honors the front arc.
#[test]
fn screened_random_unfriendly_single() {
    let mut fx = setup(17, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert_eq!(
        fx.map
            .select_random_unfriendly_screened(fx.monster, None, 40.0, true, false),
        Some(fx.player)
    );
    assert_eq!(
        fx.map
            .select_random_unfriendly_screened(fx.monster, Some(fx.player), 40.0, true, false),
        None
    );
    assert_eq!(
        fx.map
            .select_random_unfriendly_screened(fx.monster, None, 40.0, true, true),
        Some(fx.player)
    );
    fx.map
        .relocate_unit(fx.player, Position::new(-10.0, 0.0, 0.0, 0.0));
    assert_eq!(
        fx.map
            .select_random_unfriendly_screened(fx.monster, None, 40.0, true, true),
        None
    );
    assert_eq!(
        fx.map
            .select_random_unfriendly_screened(fx.monster, None, 40.0, true, false),
        Some(fx.player)
    );
}

/// Full-gate pull fires without a victim; with a victim on
/// an instanced map it threat-adds instead of switching.
#[test]
fn gated_pull_victim_and_dungeon_arms() {
    let mut fx = setup(21, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert!(fx.map.custom_gated_pull(fx.monster, fx.player, Some(30.0)));
    assert!(fx.map.ai_in_combat(fx.monster));

    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        1,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(22),
    );
    let monster = summon_at(&mut map, MONSTER_ENTRY, (0.0, 0.0, 0.0));
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    map.add_player(materialize(8, &infos), &respawns, 1_800_000_000, 0);
    let mut players: Vec<ObjectGuid> = map.players.keys().copied().collect();
    players.sort_by_key(|g| g.raw());
    map.relocate_unit(players[0], Position::new(10.0, 0.0, 0.0, 0.0));
    map.relocate_unit(players[1], Position::new(12.0, 0.0, 0.0, 0.0));
    for p in &players {
        set_tpl(&mut map, *p, PLAYER_TPL);
    }
    map.attack_start(monster, players[0]);
    assert!(map.custom_gated_pull(monster, players[1], Some(30.0)));
    assert_eq!(map.unit_victim(monster), Some(players[0]));
    assert!(map.threat_targets_sorted(monster).contains(&players[1]));
}

/// Aura-type query is empty without auras; power and
/// faction-template getters read the unit rows.
#[test]
fn aura_type_power_and_template_getters() {
    let fx = setup(20, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert!(!fx.map.unit_has_aura_type(fx.player, 66));
    assert_eq!(fx.map.unit_power_type(fx.player), 1);
    assert_eq!(fx.map.unit_faction_template_id(fx.player), PLAYER_TPL);
    assert_eq!(fx.map.unit_faction_template_id(fx.monster), MONSTER_TPL);
}

/// Aggro-range scan finds the player inside attack
/// distance and drops what lies beyond it.
#[test]
fn aggro_range_scan_gated_by_distance() {
    let mut fx = setup(18, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    assert_eq!(
        fx.map
            .select_nearest_hostile_in_aggro_range(fx.monster, false, false),
        Some(fx.player)
    );
    let mut fx = setup(19, (0.0, 0.0, 0.0), (100.0, 0.0, 0.0));
    assert_eq!(
        fx.map
            .select_nearest_hostile_in_aggro_range(fx.monster, false, false),
        None
    );
}

/// Attack distance prefers the template detection range
/// (the didier/mule passive split input): 25.0 with no
/// combat-reach term (the oracle has none).
#[test]
fn attack_distance_uses_detection_range() {
    let fx = setup(24, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    let got = fx.map.attack_distance(fx.monster, fx.player);
    let want = 25.0;
    assert!((got - want).abs() <= f32::EPSILON, "got {got}, want {want}");
}

// PARITY-PROBE JEF-485 (revised two-reader shape): the
// oracle has TWO readers — raw 0-arg (`Unit.h:432`)
// and floored `GetCombatReach(true)`
// (`Unit.cpp:10418-10422`). `combat_reach_of` stays
// the raw reader; `reach_between` composes floored
// (`GetCombatReachToTarget` calls `GetCombatReach(true)`
// both endpoints, `:10426-10428`).
//
// (a) Raw-reader characterization: sub-1.5 mirror
// values read back raw, pre-fix and post-fix.
#[test]
fn probe_485_raw_reader_pins_mirror_value() {
    let mut fx = setup(26, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    fx.map
        .creatures
        .get_mut(&fx.monster)
        .expect("monster")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 0.5);
    let got = fx.map.combat_reach_of(fx.monster);
    assert!(
        (got - 0.5).abs() < f32::EPSILON,
        "raw reader must return the mirror value, got {got}"
    );
}

/// (b) Floored reader: sub-1.5 mirror values floor
/// at 1.5; at- and above-floor values pass through.
#[test]
fn probe_485_floored_reader_floors_at_1_5() {
    let mut fx = setup(27, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    for (raw, want) in [(0.5, 1.5), (1.5, 1.5), (3.0, 3.0)] {
        fx.map
            .creatures
            .get_mut(&fx.monster)
            .expect("monster")
            .unit
            .world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_COMBATREACH, raw);
        let got = fx.map.combat_reach_for_melee(fx.monster);
        assert!(
            (got - want).abs() < f32::EPSILON,
            "floored reader of {raw} must be {want}, got {got}"
        );
    }
}

/// (c) RED leg: bite pair (0.5/3.0) composes
/// floored, clearing the 5.0 floor (pre-fix reads
/// exactly 5.0; C++ reads 5.833).
#[test]
fn probe_485_reach_between_bite_pair() {
    let mut fx = setup(29, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    fx.map
        .creatures
        .get_mut(&fx.monster)
        .expect("monster")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 0.5);
    fx.map
        .players
        .get_mut(&fx.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 3.0);
    let got = fx.map.reach_between(fx.monster, fx.player);
    let want = 1.5f32 + 3.0 + 1.333_333_4;
    assert!(want > 5.0, "bite pair must clear the 5.0 floor");
    assert!(
        (got - want).abs() < f32::EPSILON,
        "bite pair must compose floored endpoints, got {got}, want {want}"
    );
}

/// (d) Masked pair (both over the floor):
/// composition is unchanged, pre-fix and post-fix.
#[test]
fn probe_485_reach_between_masked_pair() {
    let mut fx = setup(30, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    fx.map
        .creatures
        .get_mut(&fx.monster)
        .expect("monster")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 2.0);
    fx.map
        .players
        .get_mut(&fx.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 3.0);
    let got = fx.map.reach_between(fx.monster, fx.player);
    let want = 2.0f32 + 3.0 + 1.333_333_4;
    assert!(
        (got - want).abs() < f32::EPSILON,
        "masked pair must compose identically, got {got}, want {want}"
    );
}

/// (e) Anti-regression: Buru combat distance keeps
/// RAW reaches (`GetCombatDistance` reads 0-arg) —
/// identical pre-fix and post-fix.
#[test]
fn probe_485_buru_combat_distance_keeps_raw() {
    let mut fx = setup(32, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    fx.map
        .creatures
        .get_mut(&fx.monster)
        .expect("monster")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 0.5);
    fx.map
        .players
        .get_mut(&fx.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 3.0);
    let got = fx.map.combat_distance(fx.monster, fx.player);
    assert!(
        (got - 6.5).abs() < 1e-5,
        "combat distance must stay raw (10 - 0.5 - 3.0), got {got}"
    );
}

/// JEF-566 pin: the fly-hack arm ports the `:240`
/// formula exactly — allowed is raw + raw + 5.0
/// (`GetCombatReach(false)` both endpoints), with no
/// melee offset and no `ATTACK_DISTANCE` floor.
/// Bite-pair allowed is 0.5 + 3.0 + 5.0 = 8.5 over
/// dest z 0, so the fire threshold is z 13.5: z 16
/// and z 14 fire, z 12 stays quiet.
#[test]
fn probe_485_anticheat_allowed_keeps_raw() {
    let mut fire = setup(33, (0.0, 0.0, 0.0), (0.0, 0.0, 16.0));
    fire.map
        .creatures
        .get_mut(&fire.monster)
        .expect("monster")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 0.5);
    fire.map
        .players
        .get_mut(&fire.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 3.0);
    fire.map
        .push_unreachable_if_flying(fire.monster, fire.player);
    assert!(
        fire.map.events.iter().any(|e| matches!(
            e,
            MapEvent::AnticheatUnreachable { player } if *player == fire.player
        )),
        "z 16 must fire the unreachable event"
    );
    let mut edge = setup(34, (0.0, 0.0, 0.0), (0.0, 0.0, 14.0));
    edge.map
        .creatures
        .get_mut(&edge.monster)
        .expect("monster")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 0.5);
    edge.map
        .players
        .get_mut(&edge.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 3.0);
    edge.map
        .push_unreachable_if_flying(edge.monster, edge.player);
    assert!(
        edge.map.events.iter().any(|e| matches!(
            e,
            MapEvent::AnticheatUnreachable { player } if *player == edge.player
        )),
        "z 14 must fire: oracle :240 threshold is 13.5 (allowed 8.5 over dest z 0)"
    );
    let mut quiet = setup(36, (0.0, 0.0, 0.0), (0.0, 0.0, 12.0));
    quiet
        .map
        .creatures
        .get_mut(&quiet.monster)
        .expect("monster")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 0.5);
    quiet
        .map
        .players
        .get_mut(&quiet.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 3.0);
    quiet
        .map
        .push_unreachable_if_flying(quiet.monster, quiet.player);
    assert!(
        !quiet.map.events.iter().any(|e| matches!(
            e,
            MapEvent::AnticheatUnreachable { player } if *player == quiet.player
        )),
        "z 12 must stay quiet"
    );
}

// PARITY-PROBE JEF-488 (adopted): C++ IsWithinDist adds
// both bounding radii to the band (Object.cpp:1613); the
// Rust 74-band mirrors the widened bound.
#[test]
fn probe_488_reward_band_adds_radii() {
    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(27),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    map.add_player(materialize(8, &infos), &respawns, 1_800_000_000, 0);
    let mut players: Vec<ObjectGuid> = map.players.keys().copied().collect();
    players.sort_by_key(|g| g.raw());
    map.relocate_unit(players[0], Position::new(0.0, 0.0, 0.0, 0.0));
    map.relocate_unit(players[1], Position::new(74.3, 0.0, 0.0, 0.0));
    for p in &players {
        map.players
            .get_mut(p)
            .expect("player")
            .player
            .unit
            .world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, 0.389);
    }
    assert!(
        (map.bounding_radius_of(players[0]) - 0.389).abs() < f32::EPSILON,
        "fixture radii must be live"
    );
    assert!(
        map.within_loot_xp_dist_players(players[0], players[1]),
        "74.3 with 0.389 radii must be within the band (74 + 0.778)"
    );
}

/// JEF-488 site-2 pin: `at_group_reward_distance`
/// (member vs creature victim) widens the 74-band by both
/// bounding radii, same `Object.cpp:1613` root as the probe.
#[test]
fn group_reward_distance_adds_radii() {
    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(28),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(9, &infos), &respawns, 1_800_000_000, 0);
    let member: ObjectGuid = map.players.keys().copied().collect::<Vec<_>>()[0];
    let victim = summon_at(&mut map, MONSTER_ENTRY, (74.3, 0.0, 0.0));
    map.relocate_unit(member, Position::new(0.0, 0.0, 0.0, 0.0));
    map.players
        .get_mut(&member)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, 0.389);
    map.creatures
        .get_mut(&victim)
        .expect("victim")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, 0.389);
    let info = map.creatures.get(&victim).expect("victim").info.clone();
    assert!(
        map.at_group_reward_distance(member, victim, &info),
        "74.3 with 0.389 radii must be within the band (74 + 0.778)"
    );
    map.relocate_unit(victim, Position::new(75.5, 0.0, 0.0, 0.0));
    assert!(
        !map.at_group_reward_distance(member, victim, &info),
        "75.5 with 0.389 radii must be outside the band (74 + 0.778)"
    );
}

/// The Burning Adrenaline pool shape (S4b vaelastrasz arm):
/// alive players whose power type reads mana (0); rage (1)
/// players are screened out.
#[test]
fn mana_pool_admits_only_mana_power_type() {
    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(25),
    );
    let monster = summon_at(&mut map, MONSTER_ENTRY, (0.0, 0.0, 0.0));
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    map.add_player(materialize(8, &infos), &respawns, 1_800_000_000, 0);
    let mut players: Vec<ObjectGuid> = map.players.keys().copied().collect();
    players.sort_by_key(|g| g.raw());
    map.relocate_unit(players[0], Position::new(10.0, 0.0, 0.0, 0.0));
    map.relocate_unit(players[1], Position::new(11.0, 0.0, 0.0, 0.0));
    for p in &players {
        set_tpl(&mut map, *p, PLAYER_TPL);
        map.add_threat(monster, *p, 100.0);
    }
    // Second player reads mana (byte 3 of `UNIT_FIELD_BYTES_0`).
    map.unit_set_byte(
        players[1],
        mangos_protocol::update_field_table::offsets::UNIT_FIELD_BYTES_0,
        3,
        0,
    );
    let pool: Vec<ObjectGuid> = map
        .threat_targets_sorted(monster)
        .into_iter()
        .filter(|t| t.is_player() && map.unit_is_alive(*t) && map.unit_power_type(*t) == 0)
        .collect();
    assert_eq!(pool, vec![players[1]]);
}

/// Victim-band edges match the oracle bounds: farthest is
/// strict (`min < dist < max`), nearest inclusive
/// (`min <= dist <= max`).
#[test]
fn victim_band_edges_match_oracle() {
    let infos = test_infos();
    let stores = Arc::new(tsel_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(26),
    );
    let monster = summon_at(&mut map, MONSTER_ENTRY, (0.0, 0.0, 0.0));
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player");
    set_tpl(&mut map, player, PLAYER_TPL);
    map.relocate_unit(player, Position::new(8.0, 0.0, 0.0, 0.0));
    map.add_threat(monster, player, 100.0);
    assert_eq!(map.farthest_victim_in_range(monster, 8.0, 25.0), None);
    assert_eq!(
        map.nearest_victim_in_range(monster, 8.0, 25.0),
        Some(player)
    );
    assert_eq!(map.victim_in_range(monster, 8.0, 25.0), Some(player));
}

// JEF-565 (adopted): an absent victim contributes
// 0.0 where C++ zeroes the victim term
// (`Unit.cpp:10426`), instead of inflating to the 1.5
// floor. Defensive-dead in live code (every caller
// pre-gates membership) — this leg pins the oracle
// shape, not a behavioral repro.
#[test]
fn probe_565_absent_victim_zeroes() {
    let mut fx = setup(35, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0));
    fx.map
        .players
        .get_mut(&fx.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 3.0);
    let got = fx.map.reach_between(fx.player, ObjectGuid::EMPTY);
    assert!(
        (got - 5.0).abs() < 0.001,
        "absent victim must contribute 0.0 (3.0+0+1.333 floored 5.0), got {got}"
    );
}

/// JEF-565 companion pin: a PRESENT victim with 0.0
/// raw reach still floors to 1.5 — only an absent
/// guid zeroes. Pins that the hardening cannot
/// silently shift live (present-pair) behavior.
#[test]
fn probe_565_present_zero_victim_still_floors() {
    let mut fx = setup(37, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    fx.map
        .players
        .get_mut(&fx.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 3.0);
    fx.map
        .creatures
        .get_mut(&fx.monster)
        .expect("monster")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 0.0);
    let got = fx.map.reach_between(fx.player, fx.monster);
    let want = 3.0f32 + 1.5 + 1.333_333_4;
    assert!(want > 5.0, "pin pair must clear the 5.0 floor");
    assert!(
        (got - want).abs() < f32::EPSILON,
        "present zero-reach victim must still floor to 1.5, got {got}, want {want}"
    );
}

// ===== Batch-6 runtime RED legs (coordinator-written, #[ignore]d for fixer
// adoption). All assert FIXED behavior. =====

/// Melee leeway: two moving endpoints with a
/// player among them gain +2.66 reach
/// (`GetLeewayBonusRange`, auto-attack arm is
/// flags-only). Both players FORWARD at nominal
/// speed; stationary and creature-pair controls
/// stay out, with exact-boundary pins at
/// reach+2.65/+2.67.
#[test]
fn probe_569_leeway_extends_melee_reach() {
    let run = |moving_a: bool, moving_b: bool, extra: f32, creatures: bool| {
        let infos = test_infos();
        let stores = Arc::new(tsel_stores());
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::clone(&stores),
            WorldRng::from_seed(569),
        );
        let respawns = RespawnTimes::default();
        let mut endpoints = Vec::new();
        for (guid, entry) in [(7u32, MONSTER_ENTRY), (8u32, MONSTER_ENTRY_B)] {
            if creatures {
                endpoints.push(summon_at(&mut map, entry, (0.0, 0.0, 0.0)));
            } else {
                let player = materialize(guid, &infos);
                endpoints.push(player.unit.guid());
                map.add_player(player, &respawns, 1_800_000_000, 0);
            }
        }
        let (a, b) = (endpoints[0], endpoints[1]);
        let reach = map.reach_between(a, b);
        let size = map.bounding_radius_of(a) + map.bounding_radius_of(b);
        map.relocate_unit(a, Position::new(0.0, 0.0, 0.0, 0.0));
        map.relocate_unit(b, Position::new(size + reach + extra, 0.0, 0.0, 0.0));
        for (guid, moving) in [(a, moving_a), (b, moving_b)] {
            let unit = map.unit_base_mut(guid).expect("endpoint");
            assert!(
                unit.speed(MOVE_RUN) > 4.97,
                "precondition: nominal run speed"
            );
            if moving {
                unit.world.movement_info.flags.add(MovementFlags::FORWARD);
            } else {
                unit.world
                    .movement_info
                    .flags
                    .remove(MovementFlags::MASK_MOVING);
            }
        }
        map.can_reach_melee(a, b)
    };
    assert!(run(true, true, -0.1, false), "control: reach-0.1 connects");
    assert!(
        !run(true, false, 1.0, false),
        "control: stationary endpoint stays out"
    );
    assert!(
        !run(true, true, 1.0, true),
        "control: creature pair gets no leeway"
    );
    assert!(
        run(true, true, 1.0, false),
        "leeway must connect two moving players at reach+1.0"
    );
    assert!(
        run(true, true, 2.65, false),
        "leeway boundary: reach+2.65 connects"
    );
    assert!(
        !run(true, true, 2.67, false),
        "leeway boundary: reach+2.67 stays out"
    );
}

// PARITY-PROBE JEF-570 (adopted red leg):
// `GetAttackDistance` has no combat-reach term (`Creature.cpp:2063-2110`:
// detection range minus level diff, floored, times aggro rate). Rust
// added `+ 2R` plus a reach floor; both removed.
#[test]
fn probe_570_attack_distance_no_reach_term() {
    let fx = setup(570, (0.0, 0.0, 0.0), (10.0, 0.0, 0.0));
    let r = fx.map.combat_reach_of(fx.monster);
    assert!(r > 0.0, "precondition: known reach R={r}");
    assert_eq!(
        fx.map.unit_level(fx.monster),
        fx.map.unit_level(fx.player),
        "precondition: same level"
    );
    let got = fx.map.attack_distance(fx.monster, fx.player);
    assert!(
        (got - 25.0).abs() < 1e-6,
        "attack_distance must be 25.0 without reach term, got {got} (R={r})"
    );
}

// ===== Batch-7 runtime RED legs (coordinator-triaged, #[ignore]d for fixer
// adoption). Asserts FIXED behavior. =====

/// JEF-572 combat-range leeway speed gate (`GetLeewayBonusRangeForTargets`,
/// `Object.cpp:1752-1758`, ability arm): combat-range checks grant the
/// +2.66 leeway only while BOTH endpoints' flat XZ speeds exceed 4.97,
/// while white (auto-attack) checks read movement flags alone. Creature
/// selector C plus player P, both FORWARD: combat denies the snared
/// pairs and grants the fast pair, white grants all. Adopted GREEN:
/// the COMBAT arm routes to `can_reach_melee_spell` (strict 2D, speed
/// gate) instead of the flags-only white reach.
///
/// White reads at the white spot (size+reach+1.0, 3D minus radii);
/// combat re-parks to the spell spot (reach+1.0, strict 2D center,
/// no radii). The two discrimination bands are disjoint at fixture
/// radii, so one spot cannot discriminate both gates.
///
/// NOTE (E0624): triage names `spell_target_in_range` directly, but that
/// fn is module-private to `ai.rs` and uncallable from this crate-root
/// test module; the speed legs drive the same COMBAT arm through its public
/// caller `select_attacking_target_for_spell` (the arm's only in-crate
/// entry). The creature-pair control drives `can_reach_melee_spell`
/// directly (`pub(crate)`): the select path's always-applied friendly
/// gate rejects creature-creature pairs before the range arm runs.
#[test]
#[allow(clippy::too_many_lines)] // one adopted acceptance leg; legs share the `run` closure
fn probe_572_combat_range_speed_gated() {
    const COMBAT_SPELL: u32 = 57_201;
    const LEEWAY_EDGE: f32 = 4.97;
    // (white grants, combat grants, flat speeds) per rate pair. Fresh map
    // per case; the combat spell row (range_index 2) is planted in a store
    // copy since this file's stores carry no spells.
    let run = |rate_c: f32, rate_p: f32, moving: bool| {
        let infos = test_infos();
        let mut stores = tsel_stores();
        stores.spells.spells.insert(
            COMBAT_SPELL,
            mangos_spells::entry::SpellEntry {
                id: COMBAT_SPELL,
                range_index: 2,
                ..Default::default()
            },
        );
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::new(stores),
            WorldRng::from_seed(572),
        );
        let monster = summon_at(&mut map, MONSTER_ENTRY, (0.0, 0.0, 0.0));
        let respawns = RespawnTimes::default();
        let player = materialize(7, &infos);
        let player_guid = player.unit.guid();
        map.add_player(player, &respawns, 1_800_000_000, 0);
        let reach = map.reach_between(monster, player_guid);
        let size = map.bounding_radius_of(monster) + map.bounding_radius_of(player_guid);
        eprintln!("572 geometry: reach={reach} size={size}");
        map.relocate_unit(monster, Position::new(0.0, 0.0, 0.0, 0.0));
        map.relocate_unit(
            player_guid,
            Position::new(size + reach + 1.0, 0.0, 0.0, 0.0),
        );
        for (guid, rate) in [(monster, rate_c), (player_guid, rate_p)] {
            let unit = map.unit_base_mut(guid).expect("endpoint");
            unit.speed_rate[MOVE_RUN] = rate;
            if moving {
                unit.world.movement_info.flags.add(MovementFlags::FORWARD);
            } else {
                unit.world
                    .movement_info
                    .flags
                    .remove(MovementFlags::MASK_MOVING);
            }
        }
        let flat_c = map.unit_base(monster).expect("creature").speed(MOVE_RUN);
        let flat_p = map.unit_base(player_guid).expect("player").speed(MOVE_RUN);
        eprintln!("572 pair: flat_c={flat_c} flat_p={flat_p}");
        map.add_threat(monster, player_guid, 100.0);
        let white = map.can_reach_melee(monster, player_guid);
        // Re-park for the spell gate: strict 2D center distance, no
        // radii (`Object.cpp:1744-1749`).
        map.relocate_unit(player_guid, Position::new(reach + 1.0, 0.0, 0.0, 0.0));
        let combat = map.select_attacking_target_for_spell(monster, 1, 0, Some(COMBAT_SPELL), 0)
            == Some(player_guid);
        (white, combat, flat_c, flat_p)
    };
    // Snared pair (4.9, 6.3): combat denies, white grants.
    let (white, combat, flat_c, flat_p) = run(0.7, 0.9, true);
    assert!(
        flat_c < LEEWAY_EDGE && flat_p > LEEWAY_EDGE,
        "precondition: (below, above) speeds, got ({flat_c}, {flat_p})"
    );
    assert!(
        white,
        "white gate must grant the (4.9, 6.3) pair (flags-only leeway)"
    );
    assert!(!combat, "combat gate must deny the (4.9, 6.3) pair");
    // Mirrored snare (6.3, 4.9): the gate reads both endpoints.
    let (white, combat, flat_c, flat_p) = run(0.9, 0.7, true);
    assert!(
        flat_c > LEEWAY_EDGE && flat_p < LEEWAY_EDGE,
        "precondition: (above, below) speeds, got ({flat_c}, {flat_p})"
    );
    assert!(
        white,
        "white gate must grant the (6.3, 4.9) pair (flags-only leeway)"
    );
    assert!(!combat, "combat gate must deny the (6.3, 4.9) pair");
    // Doubly-snared pair (4.9, 4.9).
    let (white, combat, flat_c, flat_p) = run(0.7, 0.7, true);
    assert!(
        flat_c < LEEWAY_EDGE && flat_p < LEEWAY_EDGE,
        "precondition: (below, below) speeds, got ({flat_c}, {flat_p})"
    );
    assert!(
        white,
        "white gate must grant the (4.9, 4.9) pair (flags-only leeway)"
    );
    assert!(!combat, "combat gate must deny the (4.9, 4.9) pair");
    // Fast pair (6.3, 6.3): both gates grant.
    let (white, combat, flat_c, flat_p) = run(0.9, 0.9, true);
    assert!(
        flat_c > LEEWAY_EDGE && flat_p > LEEWAY_EDGE,
        "precondition: (above, above) speeds, got ({flat_c}, {flat_p})"
    );
    assert!(white, "white gate must grant the (6.3, 6.3) pair");
    assert!(combat, "combat gate must grant the (6.3, 6.3) pair");
    // Boundary pin, deny side: 4.96 flats deny.
    let (white, combat, flat_c, flat_p) = run(0.7086, 0.7086, true);
    assert!(
        flat_c < LEEWAY_EDGE && flat_c > 4.95 && flat_p < LEEWAY_EDGE && flat_p > 4.95,
        "precondition: 4.96-side flats, got ({flat_c}, {flat_p})"
    );
    assert!(white, "boundary: white still grants at 4.96");
    assert!(!combat, "boundary: combat must deny at 4.96");
    // Boundary pin, exact edge: 4.97 flats deny (strict `>`).
    let (white, combat, flat_c, flat_p) = run(0.71, 0.71, true);
    assert!(
        flat_c == LEEWAY_EDGE && flat_p == LEEWAY_EDGE,
        "precondition: exact-edge flats, got ({flat_c}, {flat_p})"
    );
    assert!(white, "boundary: white still grants at exactly 4.97");
    assert!(
        !combat,
        "boundary: combat must deny at exactly 4.97 (strict-gt)"
    );
    // Boundary pin, grant side: 4.98 flats grant.
    let (white, combat, flat_c, flat_p) = run(0.7115, 0.7115, true);
    assert!(
        flat_c > LEEWAY_EDGE && flat_c < 5.0 && flat_p > LEEWAY_EDGE && flat_p < 5.0,
        "precondition: 4.98-side flats, got ({flat_c}, {flat_p})"
    );
    assert!(white, "boundary: white still grants at 4.98");
    assert!(combat, "boundary: combat must grant at 4.98");
    // Stationary control: fast flats but no movement flags — XZ
    // speeds read 0, so both gates deny.
    let (white, combat, flat_c, flat_p) = run(0.9, 0.9, false);
    assert!(
        flat_c > LEEWAY_EDGE && flat_p > LEEWAY_EDGE,
        "precondition: fast but stationary, got ({flat_c}, {flat_p})"
    );
    assert!(!white, "stationary control: white must deny");
    assert!(!combat, "stationary control: combat must deny");
    // Creature-pair control, direct arm: no player involved, so no
    // ability leeway even when both endpoints are fast and moving.
    let mut pair = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(tsel_stores()),
        WorldRng::from_seed(572),
    );
    let c1 = summon_at(&mut pair, MONSTER_ENTRY, (0.0, 0.0, 0.0));
    let c2 = summon_at(&mut pair, MONSTER_ENTRY_B, (0.0, 0.0, 0.0));
    let pair_reach = pair.reach_between(c1, c2);
    pair.relocate_unit(c2, Position::new(pair_reach + 1.0, 0.0, 0.0, 0.0));
    for guid in [c1, c2] {
        let unit = pair.unit_base_mut(guid).expect("endpoint");
        unit.speed_rate[MOVE_RUN] = 0.9;
        unit.world.movement_info.flags.add(MovementFlags::FORWARD);
    }
    let flat_1 = pair.unit_base(c1).expect("c1").speed(MOVE_RUN);
    let flat_2 = pair.unit_base(c2).expect("c2").speed(MOVE_RUN);
    eprintln!("572 creature pair: flat_1={flat_1} flat_2={flat_2}");
    assert!(
        flat_1 > LEEWAY_EDGE && flat_2 > LEEWAY_EDGE,
        "precondition: fast creature pair, got ({flat_1}, {flat_2})"
    );
    assert!(
        !pair.can_reach_melee_spell(c1, c2),
        "creature-pair control: combat must deny without a player involved"
    );
}

// ===== Batch-8a runtime RED legs: JEF-409 range/destination predicates
// (coordinator-triaged, #[ignore]d for fixer adoption). 572 pattern:
// planted spell/range rows in a store copy, fresh map per leg,
// live-read radii (triage :1300-1302), radii plants via direct value
// writes (488 precedent). Each asserts FIXED behavior; RED pre-fix
// matches the briefed buggy observation. Fully-qualified spell/cast
// paths: this file has no cast imports and stays header-untouched. =====

/// Batch-8a helper: `setup()` over caller-built stores (the 409 probes
/// plant spell + range rows; the shared `tsel_stores` stays untouched).
fn setup_with_stores(
    stores: WorldStores,
    seed: u64,
    monster_at: (f32, f32, f32),
    player_at: (f32, f32, f32),
) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(stores);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let monster = map
        .summon_creature(
            MONSTER_ENTRY,
            Position::new(monster_at.0, monster_at.1, monster_at.2, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon monster");
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player added");
    map.relocate_unit(
        player,
        Position::new(player_at.0, player_at.1, player_at.2, 0.0),
    );
    set_tpl(&mut map, player, PLAYER_TPL);
    Fixture {
        map,
        monster,
        player,
    }
}

/// Batch-8a helper: the 409 planted rows (spell ids 61xxx + the 8613
/// skinning row; range rows mirror the gate DRT: STD min0/max30, MIN5
/// min5/max30, COMBAT min0/max5, SKIN min0/max5 per the coordinator
/// DBC read of 8613/rangeIndex 12).
fn range409_stores() -> WorldStores {
    use mangos_spells::entry::{RangeEntry, SpellEffectData, SpellEntry};
    let mut stores = tsel_stores();
    stores.spells.tables.ranges.insert(
        77,
        RangeEntry {
            min: 0.0,
            max: 30.0,
        },
    );
    stores.spells.tables.ranges.insert(
        78,
        RangeEntry {
            min: 5.0,
            max: 30.0,
        },
    );
    stores
        .spells
        .tables
        .ranges
        .insert(2, RangeEntry { min: 0.0, max: 5.0 });
    stores
        .spells
        .tables
        .ranges
        .insert(12, RangeEntry { min: 0.0, max: 5.0 });
    let mut unit_std = SpellEntry {
        id: 61_001,
        range_index: 77,
        ..Default::default()
    };
    unit_std.effects[0] = SpellEffectData {
        effect: 2,             // SCHOOL_DAMAGE (non-aura: no downrank/rank gates)
        implicit_target_a: 25, // UNIT (generic: no hostile-pair gate)
        ..Default::default()
    };
    stores.spells.spells.insert(unit_std.id, unit_std);
    let mut melee = SpellEntry {
        id: 61_002,
        range_index: 2,
        ..Default::default()
    };
    melee.effects[0] = SpellEffectData {
        effect: 2,
        implicit_target_a: 25,
        ..Default::default()
    };
    stores.spells.spells.insert(melee.id, melee);
    let mut dest_min = SpellEntry {
        id: 61_003,
        range_index: 78,
        ..Default::default()
    };
    dest_min.effects[0] = SpellEffectData {
        effect: 2,
        implicit_target_a: 31, // FRIEND_AOE_AT_DEST (dest arm)
        ..Default::default()
    };
    stores.spells.spells.insert(dest_min.id, dest_min);
    let mut dest_std = SpellEntry {
        id: 61_004,
        range_index: 77,
        ..Default::default()
    };
    dest_std.effects[0] = SpellEffectData {
        effect: 2,
        implicit_target_a: 31,
        ..Default::default()
    };
    stores.spells.spells.insert(dest_std.id, dest_std);
    let mut resurrect = SpellEntry {
        id: 61_005,
        range_index: 77,
        ..Default::default()
    };
    resurrect.effects[0] = SpellEffectData {
        effect: 18, // RESURRECT (corpse arm)
        implicit_target_a: 25,
        ..Default::default()
    };
    stores.spells.spells.insert(resurrect.id, resurrect);
    let mut skin = SpellEntry {
        id: 8613,
        range_index: 12,
        ..Default::default()
    };
    skin.effects[0] = SpellEffectData {
        effect: 95, // SKINNING (skin arm, range-first)
        implicit_target_a: 25,
        ..Default::default()
    };
    stores.spells.spells.insert(skin.id, skin);
    stores
}

/// Batch-8a helper: add a second player (victim/corpse-owner) to a 409
/// map (572's materialize pattern).
fn add_second_player(map: &mut Map, guid: u32) -> ObjectGuid {
    let infos = test_infos();
    let guid_out = materialize(guid, &infos).unit.guid();
    let respawns = RespawnTimes::default();
    map.add_player(materialize(guid, &infos), &respawns, 1_800_000_000, 0);
    set_tpl(map, guid_out, PLAYER_TPL);
    guid_out
}

/// JEF-409 pin 22-Z: same-XY Dz=50 vs STD max30 fails `OUT_OF_RANGE`
/// (89). Oracle `CheckRange` uses 3D combat distance minus reaches
/// (`Spell.cpp:7005-7009`: 50 >> 30 + 1.25).
#[test]
fn probe_409_22z_vertical_std_fails() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4091,
        (200.0, 0.0, 10.0),
        (0.0, 0.0, 10.0),
    );
    let victim = add_second_player(&mut fix.map, 8);
    fix.map
        .relocate_unit(victim, Position::new(0.0, 0.0, 60.0, 0.0));
    let outcome = fix.map.cast_spell(
        fix.player,
        61_001,
        crate::spells::CastTarget::Unit(victim),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 22-Z: same-XY Dz=50 max30 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Failed(
            mangos_spells::defines::cast_result::FAILED_OUT_OF_RANGE
        ),
        "same-XY Dz=50 vs max30 must fail 89 (3D combat distance)"
    );
}

/// JEF-409 pin 22-bonus: d = max + bounds + 0.6 with a player caster
/// STARTS. Oracle adds the +1.25 player bonus over 3D combat
/// distance minus reaches (`Spell.cpp:6982`), which covers the 0.6
/// overhang (reaches exceed bounds).
#[test]
fn probe_409_22bonus_bounds_edge_starts() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4092,
        (200.0, 0.0, 10.0),
        (0.0, 0.0, 10.0),
    );
    let victim = add_second_player(&mut fix.map, 8);
    let bounds = fix.map.bounding_radius_of(fix.player) + fix.map.bounding_radius_of(victim);
    let d = 30.0 + bounds + 0.6;
    fix.map
        .relocate_unit(victim, Position::new(d, 0.0, 10.0, 0.0));
    eprintln!("409 22-bonus: bounds_sum={bounds} d={d}");
    let outcome = fix.map.cast_spell(
        fix.player,
        61_001,
        crate::spells::CastTarget::Unit(victim),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 22-bonus: d=max+bounds+0.6 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Started,
        "d=max+bounds+0.6 must start (+1.25 bonus covers it)"
    );
}

/// JEF-409 pin 23: combat-range (idx2) spell at d2D=7.0 vs a planted
/// victim reach 5 STARTS. Oracle routes idx2 to
/// `CanReachWithMeleeSpellAttack` (reach-based, `Spell.cpp:6951-6973`).
#[test]
fn probe_409_23_melee_reach_starts() {
    let mut fix = setup_with_stores(range409_stores(), 4093, (7.0, 0.0, 10.0), (0.0, 0.0, 10.0));
    // Planted victim reach 5 (488-style direct value write).
    fix.map
        .relocate_unit(fix.player, Position::new(0.0, 0.0, 10.0, 0.0));
    fix.map
        .creatures
        .get_mut(&fix.monster)
        .expect("victim")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_COMBATREACH, 5.0);
    // Planted 0.389 radii (488 value): fixture defaults sum to 3.0,
    // which would pass 7.0 pre-fix vacuously (5 + 3 > 7). The fix is
    // reach-based, so the radii plant cannot vacate the RED.
    for guid in [fix.player, fix.monster] {
        fix.map
            .unit_base_mut(guid)
            .expect("endpoint")
            .world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, 0.389);
    }
    let bounds = fix.map.bounding_radius_of(fix.player) + fix.map.bounding_radius_of(fix.monster);
    assert!(
        bounds < 2.0,
        "precondition: bounds_sum {bounds} < 2.0 (else 7.0 passes pre-fix vacuously)"
    );
    let reach = fix.map.reach_between(fix.player, fix.monster);
    eprintln!("409 23: bounds_sum={bounds} reach_between={reach}");
    let outcome = fix.map.cast_spell(
        fix.player,
        61_002,
        crate::spells::CastTarget::Unit(fix.monster),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 23: idx2 d2D=7.0 reach5 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Started,
        "idx2 at d2D=7.0 vs reach 5 must start (melee reach)"
    );
}

/// JEF-409 leg 24-min: destination at 3D-dist²=5 (√5≈2.24) vs min 5
/// must fail `TOO_CLOSE` (118). Oracle dest arm enforces min in 3D
/// (`Spell.cpp:7021-7022`). CORRECTION (434-class, supersedes the staged
/// runtime-leg text): the staged `Dest(2.0, 0.0, 10.0)` is oracle-UNSET
/// (`Spell.cpp:7017` requires ALL THREE coords nonzero; y=0 skips the
/// arm), so it can never yield 118 — restaged to nonzero `(2.0, 1.0,
/// 10.0)` keeping the inside-min shape. RED pre-fix: Started (no dest
/// min gate). GREEN post-fix.
#[test]
fn probe_409_24min_dest_too_close() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4094,
        (200.0, 0.0, 10.0),
        (0.0, 0.0, 10.0),
    );
    let outcome = fix.map.cast_spell(
        fix.player,
        61_003,
        crate::spells::CastTarget::Dest(Position::new(2.0, 1.0, 10.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-min: dest(2,1,10) 3D-dist²=5 min5 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_TOO_CLOSE),
        "dest(2,1,10) at 3D-dist²=5 vs min5 must fail 118"
    );
}

/// JEF-409 leg 24-unset: unset Dest(0,0,0) must START (the range/LOS
/// arms are skipped). Oracle skips dest checks unless all three coords
/// are nonzero (`Spell.cpp:7017`). RED pre-fix: Failed-89 (2D far).
/// Staging note: the brief's LOS-blocked half is unstaged (replicating
/// the gate wall mesh is ~150 lines); it is outcome-irrelevant on both
/// sides — current code returns at range before LOS, fixed code skips
/// the arm — so the leg stages far + clear.
#[test]
fn probe_409_24unset_dest_skips() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4095,
        (200.0, 0.0, 10.0),
        (100.0, 0.0, 10.0),
    );
    let outcome = fix.map.cast_spell(
        fix.player,
        61_004,
        crate::spells::CastTarget::Dest(Position::new(0.0, 0.0, 0.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-unset: Dest(0,0,0) far => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Started,
        "unset Dest(0,0,0) must start (arm skipped); RED pre-fix: Failed-89"
    );
}

/// JEF-409 pin 24-partial: the SUPERSEDED 24-min coords `Dest(2.0, 0.0,
/// 10.0)` (y=0 only) must START — a zero in ANY slot is oracle-unset
/// (`Spell.cpp:7017` all-nonzero), even inside min 5. Pins the 434-class
/// restage correction above.
#[test]
fn probe_409_24partial_y0_only_skips() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4099,
        (200.0, 0.0, 10.0),
        (0.0, 0.0, 10.0),
    );
    let outcome = fix.map.cast_spell(
        fix.player,
        61_003,
        crate::spells::CastTarget::Dest(Position::new(2.0, 0.0, 10.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-partial: Dest(2,0,10) y=0-only min5 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Started,
        "y=0-only dest is unset per :7017 and must start (arm skipped)"
    );
}

/// JEF-409 pin 24-pointblank: nonzero point-blank `Dest(1.0, 1.0, 10.0)`
/// (3D-dist²=2) vs min 5 must fail `TOO_CLOSE` (118) — the min gate on a
/// SET dest.
#[test]
fn probe_409_24pointblank_nonzero_min_fails() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4100,
        (200.0, 0.0, 10.0),
        (0.0, 0.0, 10.0),
    );
    let outcome = fix.map.cast_spell(
        fix.player,
        61_003,
        crate::spells::CastTarget::Dest(Position::new(1.0, 1.0, 10.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-pointblank: Dest(1,1,10) dist²=2 min5 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_TOO_CLOSE),
        "nonzero point-blank dest inside min5 must fail 118"
    );
}

/// JEF-409 pin 24-rangemod: dest at 2D/3D ≈30.52 vs max 30 must START —
/// the shared `:6995` strict +1.25 player bonus widens dest-max (radius
/// planted 0.389: 931.25 < 31.639²). Without the bonus this fails 89.
#[test]
fn probe_409_24max_range_mod_started() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4101,
        (200.0, 0.0, 10.0),
        (0.0, 0.0, 10.0),
    );
    fix.map
        .players
        .get_mut(&fix.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, 0.389);
    let outcome = fix.map.cast_spell(
        fix.player,
        61_004,
        crate::spells::CastTarget::Dest(Position::new(30.5, 1.0, 10.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-rangemod: dest(30.5,1,10) max30+bonus => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Started,
        "dest at 30.52 vs max30 must start via the +1.25 strict bonus"
    );
}

/// JEF-409 pin 24-maxeq: dest at EXACTLY max+bonus+radius must fail 89 —
/// oracle strict-`<` fails equality (`IsWithinDist3d`,
/// `Object.cpp:1586`). Bitwise-exact: the test rebuilds the arm's own
/// sum, so both squares are identical floats.
#[test]
fn probe_409_24max_boundary_equality_fails() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4102,
        (200.0, 0.0, 10.0),
        (0.0, 1.0, 10.0),
    );
    let radius = fix.map.bounding_radius_of(fix.player);
    let edge = 30.0 + 1.25 + radius;
    let outcome = fix.map.cast_spell(
        fix.player,
        61_004,
        crate::spells::CastTarget::Dest(Position::new(edge, 1.0, 10.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-maxeq: dest at max+bonus+r={edge} => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Failed(
            mangos_spells::defines::cast_result::FAILED_OUT_OF_RANGE
        ),
        "dest at exactly max+bonus+radius must fail 89 (strict-< boundary)"
    );
}

/// JEF-409 pin 24-mineq: dest at EXACTLY min+radius must START — the min
/// side passes equality (strict-`<`: `distsq < mindist²` is false).
#[test]
fn probe_409_24min_boundary_equality_passes() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4103,
        (200.0, 0.0, 10.0),
        (0.0, 1.0, 10.0),
    );
    let radius = fix.map.bounding_radius_of(fix.player);
    let edge = 5.0 + radius;
    let outcome = fix.map.cast_spell(
        fix.player,
        61_003,
        crate::spells::CastTarget::Dest(Position::new(edge, 1.0, 10.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-mineq: dest at min+r={edge} => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Started,
        "dest at exactly min+radius must start (min-side equality passes)"
    );
}

/// JEF-409 pin 24-3d: same-column dest with Dz=35 (2D dist 1.0) must fail
/// 89 — the dest arm measures 3D (`IsWithinDist3d`, `Spell.cpp:7019`),
/// not 2D. All coords nonzero so the arm runs.
#[test]
fn probe_409_24vertical_3d_exceeds() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4104,
        (200.0, 0.0, 10.0),
        (0.0, 1.0, 10.0),
    );
    let outcome = fix.map.cast_spell(
        fix.player,
        61_004,
        crate::spells::CastTarget::Dest(Position::new(1.0, 1.0, 45.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-3d: dest(1,1,45) Dz=35 max30 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Failed(
            mangos_spells::defines::cast_result::FAILED_OUT_OF_RANGE
        ),
        "same-column Dz=35 dest must fail 89 (3D, not 2D)"
    );
}

/// JEF-409 pin 24-minradius: dest strictly between min and min+radius
/// (5 < 5.25 < 5.5, radius planted 0.5) must fail 118 — the dest-min
/// gate is the literal `IsWithinDist3d` (caster radius included,
/// `Spell.cpp:7021` + `Object.cpp:1585`; the `:7016` TODO is kept as
/// behavior per ruling).
#[test]
fn probe_409_24min_radius_window_fails() {
    let mut fix = setup_with_stores(
        range409_stores(),
        4105,
        (200.0, 0.0, 10.0),
        (0.0, 1.0, 10.0),
    );
    fix.map
        .players
        .get_mut(&fix.player)
        .expect("player")
        .player
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, 0.5);
    let outcome = fix.map.cast_spell(
        fix.player,
        61_003,
        crate::spells::CastTarget::Dest(Position::new(5.25, 1.0, 10.0, 0.0)),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 24-minradius: dest 5.25 in (5, 5.5) => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Failed(mangos_spells::defines::cast_result::FAILED_TOO_CLOSE),
        "dest in the (min, min+radius) window must fail 118 (literal IsWithinDist3d)"
    );
}

/// JEF-409 pin 25-res: resurrect to a corpse 35yd away (clear LOS)
/// STARTS. C++ `CheckCast` has no resurrect range gate
/// (`Spell.cpp:5907-5920` is LOS-only; corpse casts carry no
/// unit target, so `CheckRange` cannot fire). GREEN post-fix
/// (RED pre-fix: Failed-89).
#[test]
fn probe_409_25res_corpse_no_gate() {
    use mangos_entities::corpse::{Corpse, CorpseAppearance, CorpseType};
    let mut fix = setup_with_stores(
        range409_stores(),
        4096,
        (200.0, 0.0, 10.0),
        (0.0, 0.0, 10.0),
    );
    let owner = add_second_player(&mut fix.map, 8);
    fix.map.seed_corpse_counter(1000);
    let body = Corpse::create(
        1001,
        0,
        0,
        owner,
        CorpseType::ResurrectablePvE,
        Position::new(35.0, 0.0, 10.0, 0.0),
        &CorpseAppearance::default(),
        1_800_000_000,
    );
    let corpse = body.guid();
    fix.map.add_corpse(body);
    let outcome = fix.map.cast_spell(
        fix.player,
        61_005,
        crate::spells::CastTarget::Corpse(corpse),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 25-res: corpse 35yd clear LOS => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Started,
        "resurrect to a 35yd corpse must start (no gate); RED pre-fix: Failed-89"
    );
}

/// JEF-409 leg 25-skin-A: skinning at flat 35yd (max 5) fails 89 on
/// BOTH sides — CHARACTERIZATION pin, not a discriminator (ruling:
/// under fix shape (b) the effect-level check still denies). The skin
/// arm is range-first (`cast.rs:468-471`), so the victim needs no
/// skinnable staging. GREEN pre-fix by design; guards the fix.
#[test]
fn probe_409_25skina_flat35_fails() {
    let mut fix = setup_with_stores(range409_stores(), 4097, (35.0, 0.0, 10.0), (0.0, 0.0, 10.0));
    let outcome = fix.map.cast_spell(
        fix.player,
        8613,
        crate::spells::CastTarget::Unit(fix.monster),
        crate::spells::CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    eprintln!("409 25-skin-A: flat 35yd max5 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Failed(
            mangos_spells::defines::cast_result::FAILED_OUT_OF_RANGE
        ),
        "characterization: flat-35yd skin fails 89 pre-fix AND post-fix (shape b)"
    );
}

/// JEF-409 pin 25-skin-B: skinning same-XY Dz=50 fails `OUT_OF_RANGE`
/// (89). Shape (b): the 3D combat distance (50 >> 5) denies.
/// GREEN post-fix (RED pre-fix: Started — 2D dist reads 0, then a
/// fully-staged victim passes `skinning_cast_error`). Triggered=true
/// skips only the orange RNG roll (`loot.rs:1237`); the range arm is
/// identical for triggered casts. Victim vitality is
/// outcome-irrelevant (no alive gate on this path); level 5 keeps
/// the skill req non-positive with default skill 0.
#[test]
fn probe_409_25skinb_vertical_fails() {
    const UNIT_FLAG_SKINNABLE: u32 = 0x0400_0000; // loot.rs:92
    let mut fix = setup_with_stores(range409_stores(), 4098, (0.0, 0.0, 60.0), (0.0, 0.0, 10.0));
    {
        let values = fix
            .map
            .creatures
            .get_mut(&fix.monster)
            .expect("victim")
            .unit
            .world
            .object
            .values_mut();
        let flags = values.get_u32(offsets::UNIT_FIELD_FLAGS);
        values.set_u32(offsets::UNIT_FIELD_FLAGS, flags | UNIT_FLAG_SKINNABLE);
        values.set_u32(offsets::UNIT_FIELD_LEVEL, 5);
    }
    let outcome = fix.map.cast_spell(
        fix.player,
        8613,
        crate::spells::CastTarget::Unit(fix.monster),
        crate::spells::CastOptions {
            skip_known: true,
            triggered: true,
            ..Default::default()
        },
    );
    eprintln!("409 25-skin-B: same-XY Dz=50 max5 => {outcome:?}");
    assert_eq!(
        outcome,
        crate::spells::CastOutcome::Failed(
            mangos_spells::defines::cast_result::FAILED_OUT_OF_RANGE
        ),
        "same-XY Dz=50 skin must fail 89 (3D); RED pre-fix: Started (2D)"
    );
}
