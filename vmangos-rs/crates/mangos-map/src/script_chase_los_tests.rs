//! Script-condition and chase-LOS wire tests (S2): the
//! `Conditions.cpp:426` arm and the chase in-reach arm
//! (`TargetedMovementGenerator.cpp:126`) through the
//! static vmap tree — source collision height to the
//! target check position (+1.0), `ignoreM2Model` true,
//! fail-open when `vmap.enableLOS` is off or tiles are
//! absent, fail-closed when an object is missing.
//!
//! Behavior pins: a synthetic wall (one triangle pair in
//! a hand-built `.vmtree`/`.vmtile`/`.vmo` set, internal
//! coords via the same `INTERNAL_MID` formula) blocks
//! cross-wall rays and passes same-side rays; the
//! read-only probe reports `None` before any mutating
//! query loads tiles (the condition fails open there),
//! and `Some(hit)` with the mutating helper's answer
//! once resident. No DB, no extracted client data
//! (fixture stores only).

use std::path::{Path, PathBuf};

use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_scripts_engine::{Condition, condition_type};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;
use crate::vmaps::INTERNAL_MID;

/// Creature template entry for the pair.
const S2_ENTRY: u32 = 92_020;
/// Condition id under test.
const S2_LOS_COND: u32 = 7_001;

fn w_u8(v: &mut Vec<u8>, x: u8) {
    v.push(x);
}

fn w_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn w_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn w_f32(v: &mut Vec<u8>, x: f32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn w_vec3(v: &mut Vec<u8>, x: f32, y: f32, z: f32) {
    w_f32(v, x);
    w_f32(v, y);
    w_f32(v, z);
}

fn w_aabox(v: &mut Vec<u8>, lo: (f32, f32, f32), hi: (f32, f32, f32)) {
    w_vec3(v, lo.0, lo.1, lo.2);
    w_vec3(v, hi.0, hi.1, hi.2);
}

/// BIH chunk body: bounds, node words, object table.
fn w_bih(v: &mut Vec<u8>, lo: (f32, f32, f32), hi: (f32, f32, f32), tree: &[u32], objects: &[u32]) {
    w_aabox(v, lo, hi);
    w_u32(v, tree.len() as u32);
    for w in tree {
        w_u32(v, *w);
    }
    w_u32(v, objects.len() as u32);
    for o in objects {
        w_u32(v, *o);
    }
}

/// Wall: a two-triangle plane at internal `x = MID - 10`
/// (`world x = 10`), spanning `y = MID +/- 5` and
/// `z = -15..=35`, written as `.vmtree` (tiled, one root
/// primitive), one `.vmtile` (tile 32/32, the tile under
/// both test endpoints), and one `.vmo`. Same shape as
/// the S1 cast-LOS wall.
fn write_wall_vmaps(dir: &Path) {
    std::fs::create_dir_all(dir).expect("wall dir");
    let wall_x = INTERNAL_MID - 10.0;
    let wall_y = INTERNAL_MID;
    // `.vmtree`: tiled root with a single leaf primitive.
    let mut tree = Vec::new();
    tree.extend_from_slice(b"VMAP_7.0");
    w_u8(&mut tree, 1);
    tree.extend_from_slice(b"NODE");
    w_bih(
        &mut tree,
        (0.0, 0.0, -1000.0),
        (40000.0, 40000.0, 1000.0),
        &[3 << 30, 1, 0],
        &[0],
    );
    tree.extend_from_slice(b"GOBJ");
    std::fs::write(dir.join("000.vmtree"), &tree).expect("vmtree");
    // `.vmtile`: one spawn (slot 0) carrying the wall model.
    let mut tile = Vec::new();
    tile.extend_from_slice(b"VMAP_7.0");
    w_u32(&mut tile, 1);
    w_u32(&mut tile, 0); // flags: not M2, no bound
    w_u16(&mut tile, 0); // adt_id
    w_u32(&mut tile, 0); // id
    w_vec3(&mut tile, wall_x, wall_y, 10.0); // pos
    w_vec3(&mut tile, 0.0, 0.0, 0.0); // rot
    w_f32(&mut tile, 1.0); // scale
    let name = b"wall";
    w_u32(&mut tile, name.len() as u32);
    tile.extend_from_slice(name);
    w_u32(&mut tile, 0); // referenced slot
    std::fs::write(dir.join("000_32_32.vmtile"), &tile).expect("vmtile");
    // `.vmo`: one group, one quad (two triangles) in
    // spawn-local space (wall plane at local x = 0).
    let mut vmo = Vec::new();
    vmo.extend_from_slice(b"VMAP_7.0");
    vmo.extend_from_slice(b"WMOD");
    w_u32(&mut vmo, 4);
    w_u32(&mut vmo, 7); // root_wmo_id
    vmo.extend_from_slice(b"GMOD");
    w_u32(&mut vmo, 1);
    w_aabox(&mut vmo, (0.0, -5.0, -25.0), (0.0, 5.0, 25.0));
    w_u32(&mut vmo, 0); // mogp_flags
    w_u32(&mut vmo, 0); // group_wmo_id
    vmo.extend_from_slice(b"VERT");
    w_u32(&mut vmo, 16);
    w_u32(&mut vmo, 4);
    w_vec3(&mut vmo, 0.0, -5.0, -25.0);
    w_vec3(&mut vmo, 0.0, 5.0, -25.0);
    w_vec3(&mut vmo, 0.0, 5.0, 25.0);
    w_vec3(&mut vmo, 0.0, -5.0, 25.0);
    vmo.extend_from_slice(b"TRIM");
    w_u32(&mut vmo, 24);
    w_u32(&mut vmo, 2);
    for idx in [0u32, 1, 2, 0, 2, 3] {
        w_u32(&mut vmo, idx);
    }
    vmo.extend_from_slice(b"MBIH");
    w_bih(
        &mut vmo,
        (0.0, -5.0, -25.0),
        (0.0, 5.0, 25.0),
        &[3 << 30, 2, 0],
        &[0, 1],
    );
    vmo.extend_from_slice(b"LIQU");
    w_u32(&mut vmo, 0);
    vmo.extend_from_slice(b"GBIH");
    w_bih(
        &mut vmo,
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        &[3 << 30, 0, 0],
        &[],
    );
    std::fs::write(dir.join("wall.vmo"), &vmo).expect("vmo");
}

fn s2_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: S2_ENTRY,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores.scripts.conditions.insert(
        S2_LOS_COND,
        Condition {
            entry: S2_LOS_COND,
            cond_type: condition_type::LINE_OF_SIGHT,
            values: [0; 4],
            flags: 0,
        },
    );
    stores
}

fn wall_dir(tag: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("s2_los_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write_wall_vmaps(&dir);
    dir
}

struct Fixture {
    map: Map,
    source: ObjectGuid,
    target: ObjectGuid,
}

/// Creature source/target pair at the given world
/// positions (wall plane at world x = 10).
fn setup_pair(seed: u64, a: (f32, f32, f32), b: (f32, f32, f32)) -> Fixture {
    use std::sync::Arc;

    let stores = Arc::new(s2_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let source = map
        .summon_creature(
            S2_ENTRY,
            Position::new(a.0, a.1, a.2, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon source");
    let target = map
        .summon_creature(
            S2_ENTRY,
            Position::new(b.0, b.1, b.2, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon target");
    Fixture {
        map,
        source,
        target,
    }
}

fn condition(map: &Map, source: ObjectGuid, target: ObjectGuid) -> bool {
    map.condition_satisfied(S2_LOS_COND, Some(target), Some(source))
}

/// Cross-wall rays fail: the mutating helper loads
/// tiles and reports blocked, the read-only probe
/// agrees once resident, and the condition is false.
#[test]
fn condition_los_blocked_across_wall() {
    let dir = wall_dir("blocked");
    let mut fx = setup_pair(11, (0.0, 0.0, 10.0), (20.0, 0.0, 10.0));
    fx.map.set_vmaps_dir(Some(dir), true, false);
    assert!(!fx.map.object_los_clear(fx.source, fx.target));
    assert_eq!(
        fx.map.object_los_clear_loaded(fx.source, fx.target),
        Some(false)
    );
    assert!(!condition(&fx.map, fx.source, fx.target));
}

/// Same-side rays pass through all three paths.
#[test]
fn condition_los_clear_same_side() {
    let dir = wall_dir("clear");
    let mut fx = setup_pair(12, (0.0, 0.0, 10.0), (3.0, 0.0, 10.0));
    fx.map.set_vmaps_dir(Some(dir), true, false);
    assert!(fx.map.object_los_clear(fx.source, fx.target));
    assert_eq!(
        fx.map.object_los_clear_loaded(fx.source, fx.target),
        Some(true)
    );
    assert!(condition(&fx.map, fx.source, fx.target));
}

/// Disabled LOS calc fails open everywhere, even
/// across the wall (`World.cpp:925` default false).
#[test]
fn condition_los_disabled_fails_open() {
    let dir = wall_dir("disabled");
    let mut fx = setup_pair(13, (0.0, 0.0, 10.0), (20.0, 0.0, 10.0));
    fx.map.set_vmaps_dir(Some(dir), false, false);
    assert!(fx.map.object_los_clear(fx.source, fx.target));
    assert_eq!(
        fx.map.object_los_clear_loaded(fx.source, fx.target),
        Some(true)
    );
    assert!(condition(&fx.map, fx.source, fx.target));
}

/// No vmap data fails open on every path (the oracle
/// answers `true` with no covering tree,
/// `VMapManager2.cpp:138`).
#[test]
fn condition_los_no_tiles_fails_open() {
    let mut fx = setup_pair(14, (0.0, 0.0, 10.0), (20.0, 0.0, 10.0));
    assert!(fx.map.object_los_clear(fx.source, fx.target));
    assert_eq!(
        fx.map.object_los_clear_loaded(fx.source, fx.target),
        Some(true)
    );
    assert!(condition(&fx.map, fx.source, fx.target));
}

/// Before any mutating query loads tiles the
/// read-only probe reports `None` and the condition
/// fails open; the first mutating query resolves it.
#[test]
fn condition_los_unloaded_tiles_fails_open() {
    let dir = wall_dir("unloaded");
    let mut fx = setup_pair(15, (0.0, 0.0, 10.0), (20.0, 0.0, 10.0));
    fx.map.set_vmaps_dir(Some(dir), true, false);
    // Load the tree (plus unrelated tiles) with a far-away
    // mutating query; the pair's own tiles stay unloaded.
    assert!(
        fx.map
            .is_in_line_of_sight(5000.0, 5000.0, 10.0, 5003.0, 5000.0, 10.0, true)
    );
    assert_eq!(fx.map.object_los_clear_loaded(fx.source, fx.target), None);
    assert!(condition(&fx.map, fx.source, fx.target));
    assert!(!fx.map.object_los_clear(fx.source, fx.target));
    assert_eq!(
        fx.map.object_los_clear_loaded(fx.source, fx.target),
        Some(false)
    );
    assert!(!condition(&fx.map, fx.source, fx.target));
}

/// Missing objects fail closed (the oracle's
/// `!IsInMap` arm), on every path.
#[test]
fn condition_los_missing_object_fails_closed() {
    let dir = wall_dir("missing");
    let mut fx = setup_pair(16, (0.0, 0.0, 10.0), (3.0, 0.0, 10.0));
    fx.map.set_vmaps_dir(Some(dir), true, false);
    let gone = ObjectGuid::from_raw(0x00F0_0000);
    assert!(!fx.map.object_los_clear(fx.source, gone));
    assert_eq!(fx.map.object_los_clear_loaded(fx.source, gone), Some(false));
    assert!(
        !fx.map
            .condition_satisfied(S2_LOS_COND, Some(gone), Some(fx.source))
    );
    assert!(
        !fx.map
            .condition_satisfied(S2_LOS_COND, None, Some(fx.source))
    );
    assert!(
        !fx.map
            .condition_satisfied(S2_LOS_COND, Some(fx.target), None)
    );
}
