//! S15 battleground / outdoor-PvP gap close (JEF-286):
//! oracle-cited converts with deterministic unit proof.
//!
//! Oracle cites: `BattleGroundMgr::IsBgWeekend` /
//! `BgTypeToWeekendHolidayId` (`BattleGroundMgr.cpp:1554-1583`,
//! `SharedDefines.h:858-860`), `GameEventMgr::IsActiveHoliday`
//! (`GameEventMgr.cpp:1094-1102`); `IsGameMaster` skips
//! (`BattleGround.cpp:1442`, `BattleGroundAB.cpp:511`,
//! `BattleGroundAV.cpp:1417`); end-battle threat purge
//! (`GetHostileRefManager().deleteReferences`, `BattleGround.cpp`
//! `EndBattleGround` per-player tail); Silithus max-resources seed
//! (`OutdoorPvPSI::SetupZoneScript`, `OutdoorPvPSI.cpp:69`).
//! No DB, no client: map-level helper/state/event cycles.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::Team;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_world_data::battlegrounds::SafeLocStore;
use mangos_world_data::game_events::{GameEventData, GameEvents};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};

use crate::WorldRng;
use crate::ai::{AiKind, CreatureAi};
use crate::battlegrounds::{BgInit, BgPlayerInfo, BgState};
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

/// Valid game-event row carrying `holiday` (length > 0,
/// otherwise `GameEvents::get` filters it out like a
/// disabled-absent row).
fn holiday_event(holiday: u32) -> GameEventData {
    GameEventData {
        start: 1,
        end: u64::MAX,
        occurence_min: 60,
        length_min: 60,
        holiday,
        description: String::new(),
        disabled: false,
        hardcoded: false,
        leap_days: 0,
    }
}

/// Map whose stores carry `events` and whose active set is
/// `active` (the world actor pushes this set per map).
fn weekend_map(events: Vec<(u16, GameEventData)>, active: &[u16]) -> Map {
    let mut stores = WorldStores::empty();
    stores.game_events = GameEvents::from_fixtures_for_tests(events, Vec::new(), Vec::new());
    let mut map = Map::new(
        529,
        0,
        MapConfig::default(),
        Arc::new(stores),
        WorldRng::from_seed(7),
    );
    map.active_game_events.extend(active.iter().copied());
    map
}

#[test]
fn weekend_true_for_matching_call_to_arms_holiday() {
    // AV 283 / WS 284 / AB 285 (`SharedDefines.h:858-860`).
    let map = weekend_map(
        vec![
            (3, holiday_event(283)),
            (4, holiday_event(284)),
            (5, holiday_event(285)),
        ],
        &[3, 4, 5],
    );
    assert!(map.bg_is_weekend(1));
    assert!(map.bg_is_weekend(2));
    assert!(map.bg_is_weekend(3));
}

#[test]
fn weekend_scoped_to_active_holiday_per_type() {
    let map = weekend_map(vec![(4, holiday_event(284))], &[4]);
    assert!(!map.bg_is_weekend(1));
    assert!(map.bg_is_weekend(2));
    assert!(!map.bg_is_weekend(3));
}

#[test]
fn weekend_false_without_events_or_unknown_type() {
    let map = weekend_map(Vec::new(), &[]);
    assert!(!map.bg_is_weekend(0));
    assert!(!map.bg_is_weekend(1));
    assert!(!map.bg_is_weekend(2));
    assert!(!map.bg_is_weekend(3));
    assert!(!map.bg_is_weekend(99));
    // Invalid (zero-length) row with the AV holiday reads
    // absent, so no weekend even when active.
    let map = weekend_map(vec![(3, GameEventData::default())], &[3]);
    assert!(!map.bg_is_weekend(1));
}

#[test]
fn si_seed_max_from_boot_rows_with_default_fallback() {
    // `OutdoorPvPSI::SetupZoneScript` (`OutdoorPvPSI.cpp:69`):
    // max from 2317, default 200, gathered reset to 0.
    let mut map = weekend_map(Vec::new(), &[]);
    assert_eq!(map.outdoor_si.max_resources, 200);
    map.seed_saved_variables(&HashMap::from([(2317, 500)]));
    assert_eq!(map.outdoor_si.max_resources, 500);
    assert_eq!(map.outdoor_si.gathered_a, 0);
    assert_eq!(map.outdoor_si.gathered_h, 0);
    // Absent row keeps the default.
    let mut map = weekend_map(Vec::new(), &[]);
    map.seed_saved_variables(&HashMap::from([(9999, 7)]));
    assert_eq!(map.outdoor_si.max_resources, 200);
}

#[test]
fn purge_drops_only_the_target_player() {
    // `deleteReferences` (`BattleGround.cpp` end-battle tail):
    // the purged player leaves every threat table, other
    // players' entries survive.
    let mut map = weekend_map(Vec::new(), &[]);
    let creature = ObjectGuid::from_raw(0xF130_0000_0001);
    // Live victims: the threat gates only admit alive,
    // positioned units.
    let purged = add_player(&mut map, 41, Team::Alliance, false, 100.0, 200.0);
    let kept = add_player(&mut map, 42, Team::Horde, false, 100.0, 200.0);
    map.ai.insert(
        creature,
        CreatureAi {
            kind: AiKind::Basic,
            threat: mangos_threat::ThreatManager::new(creature),
            in_combat: false,
            combat_start: Position::default(),
            combat_start_ms: 0,
            spells: Vec::new(),
            casting_delay_ms: 0,
            evading: false,
            regen_timer_ms: 0,
            phase: 0,
            eventai: None,
            melee_enabled: true,
            combat_movement: true,
            flee_until_ms: 0,
            flee_from: ObjectGuid::EMPTY,
            flee_next_ms: 0,
            pacified_until_ms: 0,
            leash_extended_until_ms: 0,
            invincibility_hp: 0,
            evade_check_cooldown_ms: 0,
            react_override: None,
            script: None,
        },
    );
    map.add_threat(creature, purged, 100.0);
    map.add_threat(creature, kept, 50.0);
    assert!(
        map.ai
            .get(&creature)
            .and_then(|ai| ai.threat.reference_by_target(purged))
            .is_some()
    );
    map.bg_purge_player_threat(purged);
    let ai = map.ai.get(&creature).expect("ai entry");
    assert!(ai.threat.reference_by_target(purged).is_none());
    assert!(ai.threat.reference_by_target(kept).is_some());
}

/// `PLAYER_EXTRA_GM_ON` (`Player.h:804`): the in-tree GM read
/// (`player_is_game_master`, `area_triggers.rs:33`).
const GM_ON: u32 = 0x0001;

fn test_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 1),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 14,
                position_x: 100.0,
                position_y: 200.0,
                position_z: 10.0,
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

fn test_load(guid: u32, gm: bool, x: f32, y: f32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S15{guid}"),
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
            position_x: x,
            position_y: y,
            position_z: 10.0,
            map: 529,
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
            extra_flags: if gm { GM_ON } else { 0 },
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

/// Materialized player on `map` at (x, y) with a team and GM bit.
fn add_player(map: &mut Map, guid_low: u32, team: Team, gm: bool, x: f32, y: f32) -> ObjectGuid {
    let infos = test_infos();
    let inputs = MaterializeInputs {
        infos: &infos,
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
    let mut player = Player::materialize(test_load(guid_low, gm, x, y), &inputs).expect("player");
    player.team = team;
    let guid = player.unit.guid();
    let position = player.unit.world.position();
    map.players.insert(
        guid,
        crate::map::PlayerEntry {
            player,
            visible: HashSet::new(),
            last_notified: position,
            scan_due: false,
            zone_id: 0,
            area_id: 0,
        },
    );
    guid
}

fn safe_loc(id: u32, map_id: u32) -> (u32, u32, f32, f32, f32) {
    (id, map_id, 1.0, 2.0, 3.0)
}

/// AB map (529) with a pre-start BG: entrance 890/889 plus the
/// node/starting rows the GM arms fall through to.
fn ab_prestart_map() -> Map {
    let mut stores = WorldStores::empty();
    stores.safe_locs = SafeLocStore::from_rows(
        &[
            safe_loc(890, 0),
            safe_loc(889, 0),
            safe_loc(895, 0),
            safe_loc(894, 0),
            safe_loc(893, 0),
            safe_loc(897, 0),
            safe_loc(896, 0),
            safe_loc(898, 0),
            safe_loc(899, 0),
        ],
        &HashMap::new(),
    );
    let mut map = Map::new(
        529,
        0,
        MapConfig::default(),
        Arc::new(stores),
        WorldRng::from_seed(7),
    );
    let start = mangos_world_data::battlegrounds::WorldSafeLoc {
        id: 0,
        map_id: 529,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        orientation: 0.0,
    };
    map.bg = Some(Box::new(BgState::new(
        BgInit {
            bg_type_id: 3,
            bracket_id: 0,
            client_instance_id: 1,
            name: "ab-test".to_string(),
            min_players_per_team: 5,
            max_players_per_team: 15,
            alliance_win_spell: 0,
            alliance_lose_spell: 0,
            horde_win_spell: 0,
            horde_lose_spell: 0,
            alliance_start: start,
            horde_start: start,
            player_skin_ref_loot_id: 0,
            level_min: 10,
            level_max: 19,
        },
        0,
    )));
    map
}

fn bg_join(map: &mut Map, guid: ObjectGuid, team: Team) {
    if let Some(bg) = map.bg.as_mut() {
        bg.players.insert(guid, BgPlayerInfo { team });
        bg.players_count[crate::battlegrounds::team_index(team)] += 1;
    }
}

#[test]
fn gm_skipped_in_return_home_roundup() {
    // `BattleGround.cpp:1442`: GMs are never rounded up; far
    // non-GMs repop at the entrance GY (cross-map row here, so
    // the teleport emits an event).
    let mut map = ab_prestart_map();
    let gm = add_player(&mut map, 11, Team::Alliance, true, 1000.0, 1000.0);
    let regular = add_player(&mut map, 12, Team::Alliance, false, 1000.0, 1000.0);
    bg_join(&mut map, gm, Team::Alliance);
    bg_join(&mut map, regular, Team::Alliance);
    map.bg_return_players_to_home_gy();
    let teleports: Vec<ObjectGuid> = map
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            MapEvent::TeleportPlayer { player, .. } => Some(player),
            _ => None,
        })
        .collect();
    assert!(!teleports.contains(&gm));
    assert!(teleports.contains(&regular));
}

#[test]
fn ab_gm_falls_through_to_starting_gy() {
    // `BattleGroundAB.cpp:511`: pre-start entrance gate for
    // non-GMs (890), node/start logic for GMs (898).
    let mut map = ab_prestart_map();
    let gm = add_player(&mut map, 21, Team::Alliance, true, 100.0, 200.0);
    let regular = add_player(&mut map, 22, Team::Alliance, false, 100.0, 200.0);
    // `BgState::new` leaves pre-start status (`WAIT_JOIN`), so the
    // entrance gate is live without further setup.
    let gm_gy = map.ab_closest_graveyard(gm).expect("gm gy");
    let regular_gy = map.ab_closest_graveyard(regular).expect("gy");
    assert_eq!(regular_gy.id, 890);
    assert_eq!(gm_gy.id, 898);
}

#[test]
fn av_gm_arm_matches_starting_cave_rows() {
    // `BattleGroundAV.cpp:1417`: GMs skip the pre-start entrance
    // gate — under live data the starting-cave rows (611/610)
    // coincide with the entrance rows, so both arms agree.
    // The test pins that the GM fall-through lands on the
    // starting cave, guarding against data drift.
    let mut stores = WorldStores::empty();
    stores.safe_locs =
        SafeLocStore::from_rows(&[safe_loc(611, 0), safe_loc(610, 0)], &HashMap::new());
    let mut map = Map::new(
        30,
        0,
        MapConfig::default(),
        Arc::new(stores),
        WorldRng::from_seed(7),
    );
    let start = mangos_world_data::battlegrounds::WorldSafeLoc {
        id: 0,
        map_id: 30,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        orientation: 0.0,
    };
    map.bg = Some(Box::new(BgState::new(
        BgInit {
            bg_type_id: 1,
            bracket_id: 0,
            client_instance_id: 1,
            name: "av-test".to_string(),
            min_players_per_team: 5,
            max_players_per_team: 40,
            alliance_win_spell: 0,
            alliance_lose_spell: 0,
            horde_win_spell: 0,
            horde_lose_spell: 0,
            alliance_start: start,
            horde_start: start,
            player_skin_ref_loot_id: 0,
            level_min: 51,
            level_max: 60,
        },
        0,
    )));
    let gm = add_player(&mut map, 31, Team::Horde, true, 100.0, 200.0);
    let regular = add_player(&mut map, 32, Team::Horde, false, 100.0, 200.0);
    let gm_gy = map.av_closest_graveyard(gm).expect("gm gy");
    let regular_gy = map.av_closest_graveyard(regular).expect("gy");
    assert_eq!(regular_gy.id, 610);
    assert_eq!(gm_gy.id, 610);
}
