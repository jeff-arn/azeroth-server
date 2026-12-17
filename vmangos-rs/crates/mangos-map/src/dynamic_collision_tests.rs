//! Dynamic-collision, WMO area-override, and areatrigger
//! box-exit tests (S3): the `DynamicMapTree` half of
//! `Map::isInLineOfSight` / `GetLosHitPosition` / `GetHeight`
//! (`Map.cpp:3046/3056/3308`), the `TerrainInfo::GetAreaFlag`
//! WMO override (`GridMap.cpp:902`), and the tavern exit box
//! (`Player::CheckAreaExploreAndOutdoor`, `Player.cpp:6198`).
//!
//! Behavior pins, all against hand-built fixtures (no DB, no
//! extracted client data): a synthetic wall `.vmo` filed as a
//! dynamic gameobject blocks cross-wall rays and trims hit
//! positions while same-side rays stay clear; template-excluded
//! types (button/goober `losOK`, server-only), unknown display
//! ids, and zero-bound models file nothing; chest collision
//! follows loot `GO_READY` and door collision follows
//! `GO_STATE_READY` through the map tick; a synthetic WMO room
//! overrides the area flag and reports indoors while open
//! ground reports outdoors; a resting player keeps the tavern
//! rest inside the trigger box and under a WMO roof, and loses
//! it on foot outside (wire-visible `PLAYER_FLAGS` bit). The
//! spell-gate proof drives `cast_spell` across a summoned wall
//! and asserts the `SMSG_CAST_RESULT` failure bytes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{cast_result, effect, target as tgt};
use mangos_spells::entry::{RangeEntry, SpellEffectData, SpellEntry};
use mangos_world_data::area_trigger::AreaTriggerEntry;
use mangos_world_data::areas::{AreaEntry, AreaStore};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::wmo_area::{WmoAreaEntry, WmoAreaStore};

use crate::WorldRng;
use crate::gameobjects::{GO_LOOT_JUST_DEACTIVATED, GO_LOOT_READY};
use crate::map::{Map, MapConfig, MapEvent};
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;
use crate::vmaps::{INTERNAL_MID, VmapHost};
use mangos_entities::gameobject::GO_STATE_ACTIVE;

/// `PLAYER_FLAGS_RESTING` (`Player.h`, private in
/// `mangos-entities`): the wire-visible resting bit.
const PLAYER_FLAGS_RESTING: u32 = 0x0000_0020;

/// Wall gameobject display id (`go_wall`).
const WALL_DISPLAY: u32 = 1000;
/// Roof gameobject display id (`go_roof`).
const ROOF_DISPLAY: u32 = 1001;
/// Zero-bound display id (model-list row, skipped).
const ZERO_DISPLAY: u32 = 1002;
/// Display id with no model-list row (skipped).
const UNKNOWN_DISPLAY: u32 = 9999;
/// Door entry filing the wall model.
const WALL_ENTRY: u32 = 91_001;
/// Chest entry filing the wall model.
const CHEST_ENTRY: u32 = 91_002;
/// Button entry with `losOK` (excluded).
const BUTTON_ENTRY: u32 = 91_003;
/// Goober entry with `losOK` (excluded).
const GOOBER_ENTRY: u32 = 91_004;
/// Generic server-only entry (excluded).
const SERVER_ONLY_ENTRY: u32 = 91_005;
/// Unknown-display entry (excluded).
const UNKNOWN_DISPLAY_ENTRY: u32 = 91_006;
/// Zero-bound entry (excluded).
const ZERO_BOUND_ENTRY: u32 = 91_007;
/// Unit spell for the cast gate.
const WALL_SPELL: u32 = 91_010;
/// Creature entry for the cast pair.
const WALL_VICTIM_ENTRY: u32 = 91_020;
/// Tavern trigger id.
const TAVERN_TRIGGER: u32 = 500;
/// WMO area id behind the room triple.
const ROOM_AREA: u32 = 99;
/// Explore flag of the room area.
const ROOM_FLAG: u32 = 77;

fn w_u8(v: &mut Vec<u8>, x: u8) {
    v.push(x);
}

fn w_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn w_u16(v: &mut Vec<u8>, x: u16) {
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

/// BIH chunk body: bounds, node words, object table (the S2
/// two-triangle leaf shape, reused for every test quad).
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

/// One `.vmo`: a single group holding one quad (two
/// triangles) with caller-chosen WMO ids and flags.
fn write_quad_vmo(
    dir: &Path,
    name: &str,
    bound: ((f32, f32, f32), (f32, f32, f32)),
    mogp_flags: u32,
    root_id: u32,
    group_id: u32,
    verts: [(f32, f32, f32); 4],
) {
    let mut vmo = Vec::new();
    vmo.extend_from_slice(b"VMAP_7.0");
    vmo.extend_from_slice(b"WMOD");
    w_u32(&mut vmo, 4);
    w_u32(&mut vmo, root_id);
    vmo.extend_from_slice(b"GMOD");
    w_u32(&mut vmo, 1);
    w_aabox(&mut vmo, bound.0, bound.1);
    w_u32(&mut vmo, mogp_flags);
    w_u32(&mut vmo, group_id);
    vmo.extend_from_slice(b"VERT");
    w_u32(&mut vmo, 16);
    w_u32(&mut vmo, 4);
    for (x, y, z) in verts {
        w_vec3(&mut vmo, x, y, z);
    }
    vmo.extend_from_slice(b"TRIM");
    w_u32(&mut vmo, 24);
    w_u32(&mut vmo, 2);
    for idx in [0u32, 1, 2, 0, 2, 3] {
        w_u32(&mut vmo, idx);
    }
    vmo.extend_from_slice(b"MBIH");
    w_bih(&mut vmo, bound.0, bound.1, &[3 << 30, 2, 0], &[0, 1]);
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
    std::fs::write(dir.join(format!("{name}.vmo")), &vmo).expect("vmo");
}

/// One `.vmtree` (tiled, single root primitive) plus one
/// `.vmtile` for tile 32/32 carrying a single spawn.
fn write_tree_and_tile(dir: &Path, spawn_pos: (f32, f32, f32), adt_id: u16, name: &str) {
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
    let mut tile = Vec::new();
    tile.extend_from_slice(b"VMAP_7.0");
    w_u32(&mut tile, 1);
    w_u32(&mut tile, 0); // flags: not M2, no bound
    w_u16(&mut tile, adt_id);
    w_u32(&mut tile, 0); // id
    w_vec3(&mut tile, spawn_pos.0, spawn_pos.1, spawn_pos.2);
    w_vec3(&mut tile, 0.0, 0.0, 0.0); // rot
    w_f32(&mut tile, 1.0); // scale
    w_u32(&mut tile, name.len() as u32);
    tile.extend_from_slice(name.as_bytes());
    w_u32(&mut tile, 0); // referenced slot
    std::fs::write(dir.join("000_32_32.vmtile"), &tile).expect("vmtile");
}

/// One `temp_gameobject_models` row: display id, model file,
/// model-space bound corners.
type ModelRow<'a> = (u32, &'a str, ((f32, f32, f32), (f32, f32, f32)));
/// One eligibility row: (entry, type, display, union words, files).
type EligibilityCase<'a> = (u32, u32, u32, &'a [(usize, i32)], bool);

/// `temp_gameobject_models` rows: display id, name length,
/// name bytes, min/max corners.
fn write_model_list(dir: &Path, rows: &[ModelRow<'_>]) {
    let mut list = Vec::new();
    for (display_id, name, (lo, hi)) in rows {
        w_u32(&mut list, *display_id);
        w_u32(&mut list, name.len() as u32);
        list.extend_from_slice(name.as_bytes());
        w_vec3(&mut list, lo.0, lo.1, lo.2);
        w_vec3(&mut list, hi.0, hi.1, hi.2);
    }
    std::fs::write(dir.join("temp_gameobject_models"), &list).expect("model list");
}

/// Wall-only vmaps dir: the `go_wall` plane (local x = 0,
/// y ± 5, z -25..=25) plus the model list.
fn wall_dir(tag: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("dyn_go_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("wall dir");
    write_quad_vmo(
        &dir,
        "go_wall",
        ((0.0, -5.0, -25.0), (0.0, 5.0, 25.0)),
        0,
        7,
        0,
        [
            (0.0, -5.0, -25.0),
            (0.0, 5.0, -25.0),
            (0.0, 5.0, 25.0),
            (0.0, -5.0, 25.0),
        ],
    );
    write_quad_vmo(
        &dir,
        "go_roof",
        ((-2.0, -2.0, 5.0), (2.0, 2.0, 5.0)),
        0,
        7,
        1,
        [
            (-2.0, -2.0, 5.0),
            (2.0, -2.0, 5.0),
            (2.0, 2.0, 5.0),
            (-2.0, 2.0, 5.0),
        ],
    );
    write_model_list(
        &dir,
        &[
            (
                WALL_DISPLAY,
                "go_wall",
                ((0.0, -5.0, -25.0), (0.0, 5.0, 25.0)),
            ),
            (
                ROOF_DISPLAY,
                "go_roof",
                ((-2.0, -2.0, 5.0), (2.0, 2.0, 5.0)),
            ),
            (ZERO_DISPLAY, "go_zero", ((1.0, 1.0, 1.0), (1.0, 1.0, 1.0))),
        ],
    );
    dir
}

/// WMO room vmaps dir: the static room (floor quad at local
/// z = 0 spanning ± 5, triple root 11 / adt 3 / group 5)
/// placed at world origin, indoor flags.
fn room_dir(tag: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("wmo_room_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("room dir");
    write_quad_vmo(
        &dir,
        "wmo_room",
        ((-6.0, -6.0, -6.0), (6.0, 6.0, 6.0)),
        0,
        11,
        5,
        [
            (-5.0, -5.0, 0.0),
            (5.0, -5.0, 0.0),
            (5.0, 5.0, 0.0),
            (-5.0, 5.0, 0.0),
        ],
    );
    write_tree_and_tile(&dir, (INTERNAL_MID, INTERNAL_MID, 0.0), 3, "wmo_room");
    dir
}

/// One gameobject template row with caller-chosen union words.
fn go_info(entry: u32, go_type: u32, display_id: u32, words: &[(usize, i32)]) -> GameObjectInfo {
    let mut data = [0i32; 24];
    for (index, value) in words {
        data[*index] = *value;
    }
    GameObjectInfo {
        id: entry,
        go_type,
        display_id,
        name: format!("go{entry}"),
        icon: String::new(),
        faction: 0,
        flags: 0,
        size: 1.0,
        data,
        min_money_loot: 0,
        max_money_loot: 0,
        script_name: String::new(),
        script_id: 0,
    }
}

fn go_templates() -> GameObjectTemplates {
    GameObjectTemplates::from_entries_for_tests(vec![
        go_info(WALL_ENTRY, 0, WALL_DISPLAY, &[]),
        go_info(CHEST_ENTRY, 3, WALL_DISPLAY, &[]),
        go_info(BUTTON_ENTRY, 1, WALL_DISPLAY, &[(8, 1)]),
        go_info(GOOBER_ENTRY, 10, WALL_DISPLAY, &[(16, 1)]),
        go_info(SERVER_ONLY_ENTRY, 5, WALL_DISPLAY, &[(2, 1)]),
        go_info(UNKNOWN_DISPLAY_ENTRY, 0, UNKNOWN_DISPLAY, &[]),
        go_info(ZERO_BOUND_ENTRY, 0, ZERO_DISPLAY, &[]),
    ])
}

fn unit_effect(effect_id: u32, target: u32) -> SpellEffectData {
    SpellEffectData {
        effect: effect_id,
        implicit_target_a: target,
        ..Default::default()
    }
}

fn dyn_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.gameobject_templates = go_templates();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: WALL_VICTIM_ENTRY,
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
    stores.spells.spells.insert(
        WALL_SPELL,
        SpellEntry {
            id: WALL_SPELL,
            range_index: 1,
            effects: [
                unit_effect(effect::SCHOOL_DAMAGE, tgt::UNIT),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.tables.ranges.insert(
        1,
        RangeEntry {
            min: 0.0,
            max: 30.0,
        },
    );
    stores.areas = AreaStore::from_entries_for_tests(vec![AreaEntry {
        id: ROOM_AREA,
        map_id: 0,
        zone_id: 7,
        explore_flag: ROOM_FLAG,
        flags: 0,
        area_level: 10,
        team: 0,
        liquid_type: 0,
    }]);
    stores.wmo_areas = WmoAreaStore::from_entries_for_tests(vec![WmoAreaEntry {
        root_id: 11,
        adt_id: 3,
        group_id: 5,
        area_id: ROOM_AREA,
    }]);
    stores
        .area_triggers
        .insert_trigger_for_tests(AreaTriggerEntry {
            id: TAVERN_TRIGGER,
            name: "tavern".to_owned(),
            map_id: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            radius: 0.0,
            box_x: 4.0,
            box_y: 4.0,
            box_z: 4.0,
            box_orientation: 0.0,
            cooldown: 0,
            condition_id: 0,
            script_id: 0,
            script_name: String::new(),
        });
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

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Dyn{guid}"),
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

/// Map over the fixture stores plus a creature pair across
/// world x = 10 at z = 10.
fn setup_pair(seed: u64) -> (Map, Arc<WorldStores>, ObjectGuid, ObjectGuid) {
    let stores = Arc::new(dyn_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let caster = map
        .summon_creature(
            WALL_VICTIM_ENTRY,
            Position::new(0.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon caster");
    let victim = map
        .summon_creature(
            WALL_VICTIM_ENTRY,
            Position::new(20.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon victim");
    (map, stores, caster, victim)
}

/// Map over the fixture stores plus a player caster facing +x
/// at (0, 0, 10) and a creature victim at (20, 0, 10).
fn setup_player_pair(seed: u64) -> (Map, Arc<WorldStores>, ObjectGuid, ObjectGuid) {
    let infos = test_infos();
    let stores = Arc::new(dyn_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(11, &infos), &respawns, 1_800_000_000, 0);
    let caster = map.players.keys().next().copied().expect("player added");
    map.player_mut(caster)
        .expect("caster")
        .learn_spell(WALL_SPELL);
    map.relocate_unit(caster, Position::new(0.0, 0.0, 10.0, 0.0));
    let victim = map
        .summon_creature(
            WALL_VICTIM_ENTRY,
            Position::new(20.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon victim");
    (map, stores, caster, victim)
}

/// Host-level wall: a filed door GO blocks the cross-wall
/// ray, passes the same-side ray, and trims the hit position
/// to the wall plane.
#[test]
fn dynamic_wall_blocks_cross_ray_and_trims_hit() {
    let dir = wall_dir("host");
    let mut host = VmapHost::new(0);
    host.set_dir(Some(dir), true, true);
    let guid = ObjectGuid::from_raw(0xF001);
    let info = go_info(WALL_ENTRY, 0, WALL_DISPLAY, &[]);
    assert!(
        host.insert_dynamic_go(guid, &info, 10.0, 0.0, 10.0, 0.0, 1.0, true),
        "door files"
    );
    assert!(
        !host.is_in_line_of_sight(0.0, 0.0, 10.0, 20.0, 0.0, 10.0, false),
        "cross-wall ray blocked"
    );
    assert!(
        host.is_in_line_of_sight(0.0, 0.0, 10.0, 5.0, 0.0, 10.0, false),
        "same-side ray clear"
    );
    let hit = host
        .get_object_hit_pos(0.0, 0.0, 10.0, 20.0, 0.0, 10.0, 0.0)
        .expect("dynamic hit");
    assert!(
        (hit.0 - 10.0).abs() < 0.01,
        "hit trims to the wall plane, got {hit:?}"
    );
    assert!(
        host.is_in_line_of_sight_loaded(0.0, 0.0, 10.0, 20.0, 0.0, 10.0, false) == Some(false),
        "read-only probe sees the resident dynamic entry"
    );
}

/// Host-level eligibility: the oracle's `construct` exclusions
/// (button/goober `losOK`, server-only) plus unknown display
/// ids and zero-bound models file nothing.
#[test]
fn dynamic_eligibility_matches_oracle_exclusions() {
    let dir = wall_dir("elig");
    let mut host = VmapHost::new(0);
    host.set_dir(Some(dir), true, true);
    let cases: [EligibilityCase<'_>; 6] = [
        (BUTTON_ENTRY, 1, WALL_DISPLAY, &[(8, 1)], false),
        (GOOBER_ENTRY, 10, WALL_DISPLAY, &[(16, 1)], false),
        (SERVER_ONLY_ENTRY, 5, WALL_DISPLAY, &[(2, 1)], false),
        (UNKNOWN_DISPLAY_ENTRY, 0, UNKNOWN_DISPLAY, &[], false),
        (ZERO_BOUND_ENTRY, 0, ZERO_DISPLAY, &[], false),
        (WALL_ENTRY, 0, WALL_DISPLAY, &[], true),
    ];
    for (entry, go_type, display, words, expected) in cases {
        let guid = ObjectGuid::from_raw(0xF100 + u64::from(entry));
        let info = go_info(entry, go_type, display, words);
        assert_eq!(
            host.insert_dynamic_go(guid, &info, 10.0, 0.0, 10.0, 0.0, 1.0, true),
            expected,
            "entry {entry} files as expected"
        );
    }
}

/// Host-level lifecycle (the no-stale-model pin): relocate
/// moves the blocker, disable reopens the ray, and removal
/// drops the entry.
#[test]
fn dynamic_lifecycle_relocate_disable_remove() {
    let dir = wall_dir("life");
    let mut host = VmapHost::new(0);
    host.set_dir(Some(dir), true, true);
    let guid = ObjectGuid::from_raw(0xF002);
    let info = go_info(WALL_ENTRY, 0, WALL_DISPLAY, &[]);
    assert!(host.insert_dynamic_go(guid, &info, 10.0, 0.0, 10.0, 0.0, 1.0, true));
    assert!(!host.is_in_line_of_sight(0.0, 0.0, 10.0, 20.0, 0.0, 10.0, false));
    // Relocate off the ray: the old spot clears and the new
    // spot blocks (build-before-replace keeps collision live
    // on a failed rebuild, which cannot happen here).
    assert!(host.relocate_dynamic_go(guid, &info, 10.0, 50.0, 10.0, 0.0, 1.0));
    assert!(host.is_in_line_of_sight(0.0, 0.0, 10.0, 20.0, 0.0, 10.0, false));
    assert!(!host.is_in_line_of_sight(0.0, 50.0, 10.0, 20.0, 50.0, 10.0, false));
    // Disable (`UpdateCollisionState` off): the ray reopens
    // while the entry stays filed.
    assert!(host.refresh_dynamic_go(guid, false));
    assert!(host.is_in_line_of_sight(0.0, 50.0, 10.0, 20.0, 50.0, 10.0, false));
    // Removal drops the entry; double removal is a no-op.
    assert!(host.remove_dynamic_go(guid));
    assert!(!host.remove_dynamic_go(guid));
    assert!(host.dynamic_guids().is_empty());
    assert!(
        host.is_in_line_of_sight(0.0, 0.0, 10.0, 20.0, 0.0, 10.0, false),
        "vacated spot clears"
    );
    assert!(
        host.is_in_line_of_sight(0.0, 50.0, 10.0, 20.0, 50.0, 10.0, false),
        "relocated spot clears too: no stale entry at the new position"
    );
}

/// Host-level height: the roof GO raises the down-ray above
/// its footprint and misses elsewhere.
#[test]
fn dynamic_height_reports_roof_top() {
    let dir = wall_dir("height");
    let mut host = VmapHost::new(0);
    host.set_dir(Some(dir), true, true);
    let guid = ObjectGuid::from_raw(0xF003);
    let info = go_info(WALL_ENTRY, 0, ROOF_DISPLAY, &[]);
    assert!(host.insert_dynamic_go(guid, &info, 50.0, 50.0, 0.0, 0.0, 1.0, true));
    let hit = host.dynamic_tree_height(50.0, 50.0, 12.0, 10.0);
    assert!(
        (hit - 5.0).abs() < 0.01,
        "roof top at local z = 5, got {hit}"
    );
    // Bit-exact sentinel compare: the miss path returns the
    // constant itself.
    assert_eq!(
        host.dynamic_tree_height(0.0, 0.0, 12.0, 10.0).to_bits(),
        mangos_assets::gridmap::INVALID_HEIGHT_VALUE.to_bits()
    );
}

/// Map-level cast gate (wire proof): one cast per fresh map
/// (a started cast would occupy the caster slot). The open
/// ray starts; a summoned wall between the pair fails the
/// cast with `LINE_OF_SIGHT` and emits the `SMSG_CAST_RESULT`
/// failure bytes; despawning the wall starts the cast again
/// (no stale model).
#[test]
fn dynamic_wall_blocks_cast_at_wire_gate() {
    // Open ray starts.
    let (mut map, _stores, caster, victim) = setup_player_pair(501);
    map.set_vmaps_dir(Some(wall_dir("cast-open")), true, true);
    let outcome = map.cast_spell(
        caster,
        WALL_SPELL,
        CastTarget::Unit(victim),
        CastOptions::default(),
    );
    assert_eq!(outcome, CastOutcome::Started);
    // Summoned wall between the pair: the same cast fails at
    // the LOS gate with the failure bytes on the wire.
    let (mut map, _stores, caster, victim) = setup_player_pair(502);
    map.set_vmaps_dir(Some(wall_dir("cast")), true, true);
    let wall = map
        .summon_gameobject(
            caster,
            WALL_ENTRY,
            Position::new(10.0, 0.0, 10.0, 0.0),
            [0.0; 4],
            3600,
            false,
        )
        .expect("summon wall");
    let outcome = map.cast_spell(
        caster,
        WALL_SPELL,
        CastTarget::Unit(victim),
        CastOptions::default(),
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT)
    );
    let events = map.drain_events();
    let results = packets_to(&events, caster, opcode_id::SMSG_CAST_RESULT);
    assert_eq!(results.len(), 1, "one cast result");
    let mut expected = WALL_SPELL.to_le_bytes().to_vec();
    expected.push(2);
    expected.push(cast_result::FAILED_LINE_OF_SIGHT);
    assert_eq!(results[0], expected, "LINE_OF_SIGHT failure bytes");
    // Despawn reopens the ray (no stale model).
    map.despawn_gameobject_now(wall);
    let outcome = map.cast_spell(
        caster,
        WALL_SPELL,
        CastTarget::Unit(victim),
        CastOptions::default(),
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Map-level enable arms: a fresh chest does not collide
/// (`GO_NOT_READY`), arming loot `GO_READY` through the tick
/// closes the ray, and a door follows `GO_STATE_READY`.
#[test]
fn dynamic_enable_follows_loot_and_go_state() {
    let (mut map, _stores, caster, _victim) = setup_pair(503);
    let dir = wall_dir("enable");
    map.set_vmaps_dir(Some(dir), true, false);
    let check = |map: &mut Map| map.is_in_line_of_sight(0.0, 0.0, 10.0, 20.0, 0.0, 10.0, false);
    // Fresh chest: no runtime yet, reads NOT_READY, clear.
    let chest = map
        .summon_gameobject(
            caster,
            CHEST_ENTRY,
            Position::new(10.0, 0.0, 10.0, 0.0),
            [0.0; 4],
            3600,
            false,
        )
        .expect("summon chest");
    assert!(check(&mut map), "fresh chest is NOT_READY, clear");
    // Arm loot READY + tick: the ray closes.
    map.go_runtime
        .get_mut(&chest)
        .expect("chest runtime")
        .loot_state = GO_LOOT_READY;
    map.reconcile_dynamic_tree();
    assert!(!check(&mut map), "READY chest blocks");
    // Looted chest reopens.
    map.go_runtime
        .get_mut(&chest)
        .expect("chest runtime")
        .loot_state = GO_LOOT_JUST_DEACTIVATED;
    map.reconcile_dynamic_tree();
    assert!(check(&mut map), "looted chest clears");
    map.despawn_gameobject_now(chest);
    // Door: GO_STATE_READY blocks, ACTIVE clears.
    let door = map
        .summon_gameobject(
            caster,
            WALL_ENTRY,
            Position::new(10.0, 0.0, 10.0, 0.0),
            [0.0; 4],
            3600,
            false,
        )
        .expect("summon door");
    assert!(!check(&mut map), "READY door blocks");
    assert!(map.object_set_field(door, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE));
    map.reconcile_dynamic_tree();
    assert!(check(&mut map), "ACTIVE door clears");
    map.despawn_gameobject_now(door);
    assert!(map.heights.vmaps().dynamic_guids().is_empty());
}

/// WMO area override: under the room the vmap triple resolves
/// to the room area flag; outside it the grid/linked fallback
/// stands. `is_outdoors` is false under the room (indoor
/// flags) and true outside (no vmap info reads outside).
#[test]
fn wmo_area_override_and_outdoor_bit() {
    let (mut map, _stores, _caster, _victim) = setup_pair(504);
    map.set_vmaps_dir(Some(room_dir("area")), true, true);
    assert_eq!(
        map.area_flag_at(Position::new(0.0, 0.0, 2.0, 0.0)),
        ROOM_FLAG as u16,
        "room triple overrides the grid flag"
    );
    assert!(
        !map.heights.is_outdoors(0.0, 0.0, 2.0),
        "indoor WMO flags read indoors"
    );
    assert!(
        map.heights.is_outdoors(600.0, 600.0, 2.0),
        "no vmap info reads outside"
    );
    // Unknown triple: the WMO hit resolves to area 0, so the
    // grid/linked fallback stands.
    let mut bare = dyn_stores();
    bare.wmo_areas = WmoAreaStore::default();
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(bare),
        WorldRng::from_seed(508),
    );
    map.set_vmaps_dir(Some(room_dir("area-fallback")), true, true);
    let fallback = map.area_flag_at(Position::new(0.0, 0.0, 2.0, 0.0));
    assert_ne!(fallback, ROOM_FLAG as u16);
}

/// Rest exit (wire-visible flag): a player resting in the
/// tavern keeps `PLAYER_FLAGS_RESTING` inside the trigger box
/// and loses it on foot outside it.
#[test]
fn tavern_exit_clears_rest_outside_box() {
    use mangos_entities::player::RestType;
    let infos = test_infos();
    let stores = Arc::new(dyn_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(505),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(21, &infos), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player added");
    let resting = |map: &Map| {
        map.player(player).is_some_and(|p| {
            p.rest_type == RestType::InTavern
                && p.unit.world.object.values().get_u32(offsets::PLAYER_FLAGS)
                    & PLAYER_FLAGS_RESTING
                    != 0
        })
    };
    map.relocate_unit(player, Position::new(0.0, 0.0, 0.0, 0.0));
    map.set_player_rest_tavern(player, TAVERN_TRIGGER);
    assert!(resting(&map), "tavern rest set with the flag bit");
    // Inside the box: rest stands.
    map.relocate_unit(player, Position::new(1.0, 0.0, 0.0, 0.0));
    assert!(resting(&map), "rest stands inside the box");
    // Outside the box (outdoors by default): rest clears,
    // with the wire-visible flag bit.
    map.relocate_unit(player, Position::new(10.0, 0.0, 0.0, 0.0));
    assert!(!resting(&map), "rest clears outside the box");
    assert_eq!(
        map.player(player)
            .expect("player")
            .unit
            .world
            .object
            .values()
            .get_u32(offsets::PLAYER_FLAGS)
            & PLAYER_FLAGS_RESTING,
        0
    );
}

/// Rest exit under a roof: outside the trigger box but still
/// inside the WMO room (indoors), the rest stands; past the
/// room it clears.
#[test]
fn tavern_exit_keeps_rest_indoors() {
    use mangos_entities::player::RestType;
    let infos = test_infos();
    let stores = Arc::new(dyn_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(506),
    );
    map.set_vmaps_dir(Some(room_dir("tavern")), true, true);
    let respawns = RespawnTimes::default();
    map.add_player(materialize(22, &infos), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player added");
    map.relocate_unit(player, Position::new(0.0, 0.0, 0.0, 0.0));
    map.set_player_rest_tavern(player, TAVERN_TRIGGER);
    // Outside the box but under the room: indoors, rest stands.
    map.relocate_unit(player, Position::new(4.0, 0.0, 0.0, 0.0));
    assert!(
        map.player(player).expect("player").rest_type == RestType::InTavern,
        "rest stands under the roof"
    );
    // Past the room: outdoors, rest clears.
    map.relocate_unit(player, Position::new(20.0, 0.0, 0.0, 0.0));
    assert!(
        map.player(player).expect("player").rest_type == RestType::No,
        "rest clears outside the room"
    );
}

/// Rest exit with no trigger entry: the oracle's null
/// `AreaTriggerEntry` arm clears the rest outdoors.
#[test]
fn tavern_exit_missing_trigger_clears() {
    use mangos_entities::player::RestType;
    let infos = test_infos();
    let stores = Arc::new(dyn_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(507),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(23, &infos), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player added");
    map.relocate_unit(player, Position::new(0.0, 0.0, 0.0, 0.0));
    map.set_player_rest_tavern(player, TAVERN_TRIGGER + 1);
    map.relocate_unit(player, Position::new(1.0, 0.0, 0.0, 0.0));
    assert!(
        map.player(player).expect("player").rest_type == RestType::No,
        "missing trigger clears outdoors"
    );
}
