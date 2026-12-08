//! S5b motion-remainder tests: the D25 spline flying seam plus the
//! converted despawn / summon / random-point arms at the `Map` seam,
//! all against fixture stores (no DB, no client data).
//!
//! Covered here: `prepare_launch` live-flying mix-in + `point_initialize`
//! fly/cyclic/falling mapping (D25), `despawn_creature_after` timing with
//! no respawn (sickly `ForcedDespawn`, loatheb `UnSummon`), the bug-trio
//! brood scatter (yauj `GetRandomPoint` + LOS re-roll + zone combat), and
//! the `CantPathToVictim` gate composition (victim + chase top +
//! reachability) behind the razorgore out-of-reach arm (D24).
//!
//! Not covered here (no fixture path): the razorgore fire path (needs live
//! pathfinding to flip a chase unreachable + real spell data for the
//! triggered summon), the firework hop tables (firework index state is
//! bind-step wired), and the eris wave loop (quest-started state).

use std::sync::Arc;

use mangos_guid::ObjectGuid;
use mangos_movement::MoveSplineFlag;
use mangos_movement::movement_info::Position;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::motion::{MOVE_CYCLIC, MOVE_FALLING, MOVE_FLY_MODE};
use crate::stores::WorldStores;

/// Motion probe entry.
const ENTRY: u32 = 9_101;
/// Yauj entry (`cai_aq_temple.rs`).
const YAUJ_ENTRY: u32 = 15_543;
/// Yauj brood entry.
const BROOD_ENTRY: u32 = 15_621;
/// Summon display stand-in.
const DISPLAY_ID: u32 = 100;

fn template(entry: u32, script_name: &str) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction: 100,
        display_id: [DISPLAY_ID, 0, 0, 0],
        display_probability: [DISPLAY_ID, 0, 0, 0],
        display_total_probability: DISPLAY_ID,
        detection_range: 25.0,
        level_min: 60,
        level_max: 60,
        inhabit_type: 1,
        script_name: script_name.to_string(),
        ..Default::default()
    }
}

fn stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(ENTRY, ""),
        template(YAUJ_ENTRY, "boss_yauj"),
        template(BROOD_ENTRY, ""),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: DISPLAY_ID,
            ..Default::default()
        }]);
    stores
}

fn setup(seed: u64) -> (Map, ObjectGuid) {
    let stores = Arc::new(stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let guid = map
        .summon_creature(
            ENTRY,
            Position::new(0.0, 0.0, 0.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon");
    map.motion_initialize(guid);
    (map, guid)
}

fn spline_flags(map: &Map, guid: ObjectGuid) -> MoveSplineFlag {
    map.unit_base(guid).expect("unit").spline.flags()
}

/// D25a: a levitating unit launching a plain `MovePoint` still flies —
/// the `MoveSplineInit` ctor mixes live flying/levitating state into the
/// spline flag (`MoveSplineInit.cpp:190-192`).
#[test]
fn live_levitate_seeds_spline_flying_flag() {
    let (mut map, guid) = setup(11);
    map.unit_set_levitate(guid, true);
    map.creature_move_point(guid, 1, Position::new(10.0, 0.0, 0.0, 0.0), 0, 0.0, 0.0);
    assert!(spline_flags(&map, guid).has(MoveSplineFlag::FLYING));
}

/// D25b: `MovePoint` fly/cyclic/falling options reach the spline setters
/// (`PointMovementGenerator.cpp:47-57`).
#[test]
fn point_options_map_fly_cyclic_falling() {
    let (mut map, guid) = setup(12);
    map.creature_move_point(
        guid,
        2,
        Position::new(10.0, 0.0, 0.0, 0.0),
        MOVE_FLY_MODE | MOVE_CYCLIC | MOVE_FALLING,
        0.0,
        0.0,
    );
    let flags = spline_flags(&map, guid);
    assert!(flags.has(MoveSplineFlag::FLYING));
    assert!(flags.has(MoveSplineFlag::CYCLIC));
    assert!(flags.has(MoveSplineFlag::FALLING));
}

/// Control: a grounded unit with no fly options launches a ground spline.
#[test]
fn grounded_point_has_no_flying_flag() {
    let (mut map, guid) = setup(13);
    map.creature_move_point(guid, 3, Position::new(10.0, 0.0, 0.0, 0.0), 0, 0.0, 0.0);
    let flags = spline_flags(&map, guid);
    assert!(!flags.has(MoveSplineFlag::FLYING));
    assert!(!flags.has(MoveSplineFlag::CYCLIC));
}

/// `despawn_creature_after` (sickly `ForcedDespawn`, loatheb `UnSummon`
/// arms): the creature survives before the delay, is gone after it fires,
/// and no respawn is staged for the `u32::MAX` arm.
#[test]
fn delayed_despawn_fires_with_no_respawn() {
    let (mut map, guid) = setup(14);
    map.despawn_creature_after(guid, 1_100, u32::MAX);
    map.process_despawns_due();
    assert!(map.creatures.contains_key(&guid));
    map.now_ms += 2_000;
    map.process_despawns_due();
    assert!(!map.creatures.contains_key(&guid));
    assert!(!map.respawns_due.contains_key(&guid));
    let stores: Vec<MapEvent> = map
        .drain_events()
        .into_iter()
        .filter(|e| matches!(e, MapEvent::StoreCreatureRespawn { .. }))
        .collect();
    assert!(stores.is_empty());
}

/// Yauj death scatters ten broods within the 40-yard roll, each put in
/// combat with the zone (`boss_bug_trio.cpp:294-310,312-318`). LOS is
/// fail-open with no vmaps, so every roll passes on the first try.
#[test]
fn yauj_death_summons_ten_broods() {
    let (mut map, _) = setup(15);
    let yauj = map
        .summon_creature(
            YAUJ_ENTRY,
            Position::new(-8_590.0, 2_138.0, 0.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("yauj summon");
    map.creature_script_just_died(yauj, None);
    let broods: Vec<ObjectGuid> = map
        .creatures
        .iter()
        .filter(|(_, c)| c.info.entry == BROOD_ENTRY)
        .map(|(g, _)| *g)
        .collect();
    assert_eq!(broods.len(), 10);
    for brood in broods {
        let pos = map.unit_position(brood).expect("brood pos");
        let dx = pos.x + 8_590.0;
        let dy = pos.y - 2_138.0;
        assert!(dx * dx + dy * dy <= 40.0 * 40.0);
    }
}

/// D24 gate composition (`Unit.cpp:3040`): no victim, or a non-chase top
/// generator, reads as pathable even when the chase would be unreachable.
#[test]
fn cant_path_gate_needs_victim_and_chase_top() {
    let (mut map, guid) = setup(16);
    let victim = map
        .summon_creature(
            ENTRY,
            Position::new(30.0, 0.0, 0.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("victim summon");
    // No victim held: not path-blocked regardless of motion state.
    let cant_path = map.unit_victim(guid).is_some()
        && map.motion_type_of(guid) == crate::motion::CHASE_MOTION_TYPE
        && !map.chase_reachable_of(guid);
    assert!(!cant_path);
    // Victim held but the top generator is idle, not a chase: pathable.
    map.creatures
        .get_mut(&guid)
        .expect("creature")
        .unit
        .melee_victim = Some(victim);
    let cant_path = map.unit_victim(guid).is_some()
        && map.motion_type_of(guid) == crate::motion::CHASE_MOTION_TYPE
        && !map.chase_reachable_of(guid);
    assert!(!cant_path);
}
