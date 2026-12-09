//! Raw-spline (`MonsterMove`) family tests (S5):
//! `monster_move` / `monster_move_with_speed` launch the
//! oracle's bare spline (`Unit.cpp:9949` / `:10719`) — no
//! motion-master generator, no `MovementInform` — with the
//! `MotionMaster.h` option mapping. All against fixture
//! stores, no DB or client data.

use std::sync::Arc;

use mangos_entities::unit::MOVE_RUN;
use mangos_guid::ObjectGuid;
use mangos_movement::MoveSplineFlag;
use mangos_movement::movement_info::{MovementFlags, Position};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::motion::{
    MOVE_CYCLIC, MOVE_EXCLUDE_STEEP_SLOPES, MOVE_FALLING, MOVE_FLY_MODE, MOVE_FORCE_DESTINATION,
    MOVE_PATHFINDING, MOVE_RUN_MODE, MOVE_WALK_MODE,
};
use crate::stores::WorldStores;

/// Test creature entry.
const ENTRY: u32 = 9101;
/// Summon display stand-in.
const DISPLAY_ID: u32 = 100;

fn stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: ENTRY,
        faction: 100,
        display_id: [DISPLAY_ID, 0, 0, 0],
        display_probability: [DISPLAY_ID, 0, 0, 0],
        display_total_probability: DISPLAY_ID,
        detection_range: 25.0,
        level_min: 60,
        level_max: 60,
        inhabit_type: 1,
        ..Default::default()
    }]);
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

/// `MonsterMove` launches a live run-speed spline to the
/// destination with no facing arm.
#[test]
fn monster_move_launches_run_spline_to_destination() {
    let (mut map, guid) = setup(1);
    map.monster_move(guid, 10.0, 0.0, 0.0);
    let unit = map.unit_base(guid).expect("unit");
    assert!(!unit.spline.finalized());
    assert!(unit.spline.duration() > 0);
    let dest = unit.spline.final_destination();
    assert!((dest.x - 10.0).abs() < 0.01);
    assert!(dest.y.abs() < 0.01);
    let flags = spline_flags(&map, guid);
    assert!(flags.has(MoveSplineFlag::RUNMODE));
    assert!(!flags.is_facing());
}

/// The raw push installs no generator: finalizing the
/// spline emits no `MovementInform` (a `MovePoint`
/// generator would). The point-move control proves the
/// drain sees informs when a generator runs.
#[test]
fn monster_move_installs_no_generator() {
    let (mut map, guid) = setup(2);
    map.monster_move(guid, 10.0, 0.0, 0.0);
    map.update_spline_movement(1_000_000);
    assert!(map.unit_base(guid).expect("unit").spline.finalized());
    let informs: Vec<MapEvent> = map
        .drain_events()
        .into_iter()
        .filter(|e| matches!(e, MapEvent::MovementInform { .. }))
        .collect();
    assert!(informs.is_empty());

    // Control: a real Point generator informs on arrival.
    let (mut map, guid) = setup(3);
    map.creature_move_point(guid, 7, Position::new(10.0, 0.0, 0.0, 0.0), 0, 0.0, 0.0);
    map.update_spline_movement(1_000_000);
    map.update_creature_motion(1_000_000);
    let informs: Vec<MapEvent> = map
        .drain_events()
        .into_iter()
        .filter(|e| matches!(e, MapEvent::MovementInform { point_id: 7, .. }))
        .collect();
    assert_eq!(informs.len(), 1);
}

/// `MonsterMove` is the run-speed, keep-heading,
/// no-options arm of `MonsterMoveWithSpeed`.
#[test]
fn monster_move_matches_oracle_default_arm() {
    let (mut map_a, guid_a) = setup(4);
    map_a.monster_move(guid_a, 70.0, 0.0, 0.0);
    let run = map_a.move_speed_of(guid_a, MOVE_RUN);
    let (mut map_b, guid_b) = setup(4);
    map_b.monster_move_with_speed(guid_b, Position::new(70.0, 0.0, 0.0, -10.0), run, 0);
    assert_eq!(
        map_a.unit_base(guid_a).expect("unit").spline.duration(),
        map_b.unit_base(guid_b).expect("unit").spline.duration()
    );
}

/// Option mapping: walk/run select the walk state,
/// fly/cyclic/falling set spline flags, `o > -7.0` sets
/// facing, explicit speed overrides the flag-resolved
/// velocity.
#[test]
fn monster_move_with_speed_maps_options() {
    // Walk bit: spline walk flag on the movement info.
    let (mut map, guid) = setup(5);
    map.monster_move_with_speed(
        guid,
        Position::new(10.0, 0.0, 0.0, -10.0),
        0.0,
        MOVE_WALK_MODE,
    );
    assert!(
        map.unit_base(guid)
            .expect("unit")
            .world
            .movement_info
            .flags
            .has(MovementFlags::WALK_MODE)
    );
    // Run bit: runmode spline flag, no walk movement flag.
    let (mut map, guid) = setup(6);
    map.monster_move_with_speed(
        guid,
        Position::new(10.0, 0.0, 0.0, -10.0),
        0.0,
        MOVE_RUN_MODE,
    );
    assert!(spline_flags(&map, guid).has(MoveSplineFlag::RUNMODE));
    assert!(
        !map.unit_base(guid)
            .expect("unit")
            .world
            .movement_info
            .flags
            .has(MovementFlags::WALK_MODE)
    );
    // Fly/cyclic/falling bits land on the spline flags.
    let (mut map, guid) = setup(7);
    map.monster_move_with_speed(
        guid,
        Position::new(10.0, 0.0, 0.0, -10.0),
        0.0,
        MOVE_FLY_MODE | MOVE_CYCLIC | MOVE_FALLING,
    );
    let flags = spline_flags(&map, guid);
    assert!(flags.has(MoveSplineFlag::FLYING));
    assert!(flags.cyclic());
    assert!(flags.falling());
    // Facing: set arm vs keep-heading arm.
    let (mut map, guid) = setup(8);
    map.monster_move_with_speed(guid, Position::new(10.0, 0.0, 0.0, 1.5), 0.0, 0);
    assert!(spline_flags(&map, guid).final_angle());
    let (mut map, guid) = setup(9);
    map.monster_move_with_speed(guid, Position::new(10.0, 0.0, 0.0, -10.0), 0.0, 0);
    assert!(!spline_flags(&map, guid).is_facing());
    // Explicit speed beats the run default over the same distance.
    let (mut map, guid) = setup(10);
    map.monster_move(guid, 170.0, 0.0, 0.0);
    let slow = map.unit_base(guid).expect("unit").spline.duration();
    let (mut map, guid) = setup(10);
    map.monster_move_with_speed(
        guid,
        Position::new(170.0, 0.0, 0.0, -10.0),
        17.0,
        MOVE_FORCE_DESTINATION,
    );
    let fast = map.unit_base(guid).expect("unit").spline.duration();
    assert!(fast > 0 && fast < slow);
    // Nefarian arm: 170 units at speed 17 ≈ 10 s.
    assert!((9000..=11_000).contains(&fast));
}

/// Pathfinding/steep bits route through the same
/// `build_path` arm as the Point generator (no navmesh
/// here, so the straight fallback still reaches the
/// destination).
#[test]
fn monster_move_pathfinding_bits_reach_destination() {
    let (mut map, guid) = setup(11);
    map.monster_move_with_speed(
        guid,
        Position::new(30.0, 4.0, 0.0, -10.0),
        0.0,
        MOVE_PATHFINDING | MOVE_EXCLUDE_STEEP_SLOPES,
    );
    let unit = map.unit_base(guid).expect("unit");
    assert!(!unit.spline.finalized());
    let dest = unit.spline.final_destination();
    assert!((dest.x - 30.0).abs() < 0.01);
    assert!((dest.y - 4.0).abs() < 0.01);
}
