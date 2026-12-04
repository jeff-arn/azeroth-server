//! Facing family writer tests (S-41B): `set_orientation` writes `o`
//! (plus the movement-info mirror, the orientation dual write);
//! `set_facing_to_object` turns toward the target (angle math);
//! the moving guard keeps the not-stopped early-return;
//! unknown/empty guids are silent no-ops. No DB (fixture stores only).

use std::sync::Arc;

use mangos_guid::{HighGuid, ObjectGuid};
use mangos_movement::movement_info::Position;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

/// Stand-in facing source.
const FACE_A: u32 = 91_001;
/// Stand-in facing target.
const FACE_B: u32 = 91_002;

fn facing_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    for entry in [FACE_A, FACE_B] {
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(
            stores
                .creature_templates
                .iter()
                .map(|(_, info)| info.clone())
                .chain(std::iter::once(CreatureInfo {
                    entry,
                    display_id: [100, 0, 0, 0],
                    display_probability: [100, 0, 0, 0],
                    display_total_probability: 100,
                    ..Default::default()
                }))
                .collect(),
        );
    }
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores
}

fn setup() -> Map {
    let stores = Arc::new(facing_stores());
    Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(41),
    )
}

fn summon_at(map: &mut Map, entry: u32, pos: Position) -> ObjectGuid {
    map.summon_creature(entry, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("summon stand-in")
}

fn orientation_of(map: &Map, guid: ObjectGuid) -> f32 {
    map.unit_position(guid).expect("positioned").o
}

/// `set_orientation` writes `o`.
#[test]
fn set_orientation_writes_o() {
    let mut map = setup();
    let a = summon_at(&mut map, FACE_A, Position::new(0.0, 0.0, 0.0, 3.0));
    map.set_orientation(a, 1.5);
    assert!((orientation_of(&map, a) - 1.5).abs() < 1e-6);
    // The movement-info mirror follows.
    let mirrored = map.unit_base(a).expect("unit").world.movement_info.pos.o;
    assert!((mirrored - 1.5).abs() < 1e-6);
}

/// `set_facing_to_object` turns toward the target (angle math).
#[test]
fn set_facing_to_object_turns_toward_target() {
    let mut map = setup();
    let a = summon_at(&mut map, FACE_A, Position::new(0.0, 0.0, 0.0, 3.0));
    let b = summon_at(&mut map, FACE_B, Position::new(10.0, 0.0, 0.0, 0.0));
    map.set_facing_to_object(a, b);
    // `atan2(0, 10) == 0`: due east.
    assert!(orientation_of(&map, a).abs() < 1e-6);
}

/// Not-stopped early-return: no turn while a spline runs.
#[test]
fn set_facing_to_object_noop_while_moving() {
    let mut map = setup();
    let a = summon_at(&mut map, FACE_A, Position::new(0.0, 0.0, 0.0, 3.0));
    let b = summon_at(&mut map, FACE_B, Position::new(10.0, 0.0, 0.0, 0.0));
    map.creature_move_point(a, 0, Position::new(50.0, 0.0, 0.0, 0.0), 0, 0.0, 0.0);
    assert!(!map.unit_base(a).expect("unit").spline.finalized());
    map.set_facing_to_object(a, b);
    assert!((orientation_of(&map, a) - 3.0).abs() < 1e-6);
}

/// Unknown/empty endpoints are silent no-ops (a null would be
/// dereferenced).
#[test]
fn facing_unknown_guid_silent() {
    let mut map = setup();
    let missing = ObjectGuid::new(HighGuid::UNIT, 0x00FF_FFFF);
    assert!(map.unit_position(missing).is_none());
    map.set_orientation(missing, 1.0);
    map.set_facing_to_object(missing, missing);
    map.set_facing_to_object(ObjectGuid::EMPTY, ObjectGuid::EMPTY);
    let _ = map.drain_events();
}
