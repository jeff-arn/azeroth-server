//! Cast-time LOS/facing wire tests (S1): the `Spell.cpp` check-cast
//! arms through the static vmap tree — unit-target LOS
//! (`:5621`, non-triggered, non-self, `IGNORE_LINE_OF_SIGHT`
//! opt-out), ground-destination LOS (`:5797`, player casters),
//! resurrect-corpse LOS (`:5916`), the `CheckRange` facing gate
//! (combat range any caster, face-target custom player-only,
//! `UNIT_NOT_INFRONT`), the `Attributes == 0x150010`
//! target-faces-caster shape (`NOT_INFRONT`), the `CheckRange`
//! minimum-range gate (`TOO_CLOSE`), and the `FillAreaTargets`
//! LOS skip (`:8152`) with its `IGNORE_LINE_OF_SIGHT` opt-out.
//!
//! Behavior pins: open rays start; a synthetic wall (one
//! triangle pair in a hand-built `.vmtree`/`.vmtile`/`.vmo`
//! set, internal coords via the same `INTERNAL_MID` formula)
//! blocks unit, dest, and corpse rays with
//! `FAILED_LINE_OF_SIGHT`; a summoned dynamic-GO wall with no
//! static tree blocks the unit ray the same way (S3 half);
//! missing tiles and disabled calc fail open;
//! triggered/self/ignore-attribute casts skip the unit gate;
//! creature dest casts skip the player-only gate; inside-min
//! victims fail `TOO_CLOSE` (max, then min, then face; self
//! casts exempt; raw min over the 3D combat distance);
//! `AoE` fills drop LOS-blocked candidates unless the spell
//! ignores LOS.
//! No DB, no extracted client data (fixture stores only).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::corpse::{Corpse, CorpseAppearance, CorpseType};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{cast_result, effect, target as tgt};
use mangos_spells::entry::{RangeEntry, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{CastOutcome, CastTarget};
use crate::stores::WorldStores;
use crate::vmaps::INTERNAL_MID;

/// Stand-in melee/direct unit spell.
const LOS_SPELL: u32 = 92_001;
/// Stand-in ground-destination spell.
const LOS_DEST_SPELL: u32 = 92_002;
/// Stand-in resurrect spell.
const LOS_RES_SPELL: u32 = 92_003;
/// Stand-in `IGNORE_LINE_OF_SIGHT` unit spell.
const LOS_IGNORE_SPELL: u32 = 92_004;
/// Stand-in face-target-custom spell (non-combat range).
const LOS_FACE_SPELL: u32 = 92_005;
/// Stand-in `Attributes == 0x150010` spell.
const LOS_ATTR_SPELL: u32 = 92_006;
/// Creature template entry for victims/casters.
const LOS_VICTIM_ENTRY: u32 = 92_010;
/// Stand-in min-range unit spell (face-target-custom,
/// so the min-before-face order pins).
const LOS_MIN_SPELL: u32 = 92_011;
/// Stand-in dest-AoE spell (effect radius row
/// `LOS_AOE_RADIUS`).
const LOS_AOE_SPELL: u32 = 92_012;
/// `IGNORE_LINE_OF_SIGHT` twin of the dest-AoE spell.
const LOS_AOE_IGNORE_SPELL: u32 = 92_013;
/// Stand-in dead-target unit spell (EX2
/// `ALLOW_DEAD_TARGET` twin of the unit spell).
const LOS_DEAD_SPELL: u32 = 92_014;
/// Stand-in pet-target spell (first-effect A = PET).
const LOS_PET_SPELL: u32 = 92_007;
/// Stand-in next-swing combat spell.
const LOS_SWING_SPELL: u32 = 92_008;
/// Spell range row shared by the fixtures.
const LOS_RANGE: u32 = 77;
/// Min-range row (5-yard min, 30-yard max).
const LOS_MIN_RANGE: u32 = 78;
/// Effect radius row for the dest-AoE fixtures.
const LOS_AOE_RADIUS: u32 = 9;
/// Wall gameobject entry/display for the dynamic half.
const LOS_WALL_GO_ENTRY: u32 = 92_020;
const LOS_WALL_DISPLAY: u32 = 2000;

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
/// both test endpoints), and one `.vmo`.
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

/// Dynamic-only vmaps dir: the same wall quad under the
/// `go_wall` dynamic name plus its model-list row, with
/// no static tree — so a blocked ray proves the
/// dynamic half alone (S3).
fn dyn_wall_dir(tag: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("cast_los_dyn_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dyn wall dir");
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
    std::fs::write(dir.join("go_wall.vmo"), &vmo).expect("vmo");
    let mut list = Vec::new();
    w_u32(&mut list, LOS_WALL_DISPLAY);
    let name = b"go_wall";
    w_u32(&mut list, name.len() as u32);
    list.extend_from_slice(name);
    w_vec3(&mut list, 0.0, -5.0, -25.0);
    w_vec3(&mut list, 0.0, 5.0, 25.0);
    std::fs::write(dir.join("temp_gameobject_models"), &list).expect("model list");
    dir
}

fn unit_effect(effect_id: u32, target: u32) -> SpellEffectData {
    SpellEffectData {
        effect: effect_id,
        implicit_target_a: target,
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)] // one fixture-store builder
fn los_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: LOS_VICTIM_ENTRY,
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
    stores.spells.tables.ranges.insert(
        LOS_RANGE,
        RangeEntry {
            min: 0.0,
            max: 30.0,
        },
    );
    stores.spells.tables.ranges.insert(
        2,
        RangeEntry {
            min: 0.0,
            max: 30.0,
        },
    );
    stores.spells.tables.ranges.insert(
        LOS_MIN_RANGE,
        RangeEntry {
            min: 5.0,
            max: 30.0,
        },
    );
    stores.spells.tables.radii.insert(LOS_AOE_RADIUS, 25.0);
    stores.gameobject_templates =
        GameObjectTemplates::from_entries_for_tests(vec![GameObjectInfo {
            id: LOS_WALL_GO_ENTRY,
            go_type: 0,
            display_id: LOS_WALL_DISPLAY,
            name: format!("loswall{LOS_WALL_GO_ENTRY}"),
            icon: String::new(),
            faction: 0,
            flags: 0,
            size: 1.0,
            data: [0i32; 24],
            min_money_loot: 0,
            max_money_loot: 0,
            script_name: String::new(),
            script_id: 0,
        }]);
    let mut unit_spell = SpellEntry {
        id: LOS_SPELL,
        range_index: LOS_RANGE,
        effects: [
            unit_effect(effect::SCHOOL_DAMAGE, tgt::UNIT),
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    };
    stores.spells.spells.insert(LOS_SPELL, unit_spell.clone());
    // Combat-range twin: identical except the melee range
    // index (drives the facing gate, same rays).
    unit_spell.id = LOS_SPELL + 100;
    unit_spell.range_index = 2;
    stores
        .spells
        .spells
        .insert(LOS_SPELL + 100, unit_spell.clone());
    unit_spell.id = LOS_IGNORE_SPELL;
    unit_spell.range_index = LOS_RANGE;
    unit_spell.attributes_ex2 = 0x0000_0004;
    stores
        .spells
        .spells
        .insert(LOS_IGNORE_SPELL, unit_spell.clone());
    // Face-target-custom twin (non-combat range).
    unit_spell.id = LOS_FACE_SPELL;
    unit_spell.attributes_ex2 = 0;
    unit_spell.custom = 0x080;
    stores
        .spells
        .spells
        .insert(LOS_FACE_SPELL, unit_spell.clone());
    // Exact-attribute target-faces-caster twin.
    unit_spell.id = LOS_ATTR_SPELL;
    unit_spell.custom = 0;
    unit_spell.attributes = 0x0015_0010;
    stores.spells.spells.insert(LOS_ATTR_SPELL, unit_spell);
    // Min-range face-target-custom twin (non-combat
    // range with a 5-yard min).
    stores.spells.spells.insert(
        LOS_MIN_SPELL,
        SpellEntry {
            id: LOS_MIN_SPELL,
            range_index: LOS_MIN_RANGE,
            custom: 0x080,
            effects: [
                unit_effect(effect::SCHOOL_DAMAGE, tgt::UNIT),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Dead-target twin of the unit spell (EX2
    // `ALLOW_DEAD_TARGET`): casts through the
    // explicit-unit dead rejection (`Spell.cpp:5706`).
    stores.spells.spells.insert(
        LOS_DEAD_SPELL,
        SpellEntry {
            id: LOS_DEAD_SPELL,
            range_index: LOS_RANGE,
            attributes_ex2: 0x0000_0001,
            effects: [
                unit_effect(effect::SCHOOL_DAMAGE, tgt::UNIT),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Dest-AoE twin plus its `IGNORE_LINE_OF_SIGHT`
    // opt-out (effect radius row `LOS_AOE_RADIUS`).
    let mut aoe_spell = SpellEntry {
        id: LOS_AOE_SPELL,
        range_index: LOS_RANGE,
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC,
                radius_index: LOS_AOE_RADIUS,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    };
    stores
        .spells
        .spells
        .insert(LOS_AOE_SPELL, aoe_spell.clone());
    aoe_spell.id = LOS_AOE_IGNORE_SPELL;
    aoe_spell.attributes_ex2 = 0x0000_0004;
    stores.spells.spells.insert(LOS_AOE_IGNORE_SPELL, aoe_spell);
    // Pet-target twin (first-effect A = PET).
    stores.spells.spells.insert(
        LOS_PET_SPELL,
        SpellEntry {
            id: LOS_PET_SPELL,
            range_index: LOS_RANGE,
            effects: [
                unit_effect(effect::SCHOOL_DAMAGE, tgt::UNIT_CASTER_PET),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Next-swing combat twin: skips the range/facing tail.
    stores.spells.spells.insert(
        LOS_SWING_SPELL,
        SpellEntry {
            id: LOS_SWING_SPELL,
            range_index: 2,
            attributes: 0x0000_0400,
            effects: [
                unit_effect(effect::SCHOOL_DAMAGE, tgt::UNIT),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        LOS_DEST_SPELL,
        SpellEntry {
            id: LOS_DEST_SPELL,
            range_index: LOS_RANGE,
            effects: [
                unit_effect(effect::SCHOOL_DAMAGE, tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        LOS_RES_SPELL,
        SpellEntry {
            id: LOS_RES_SPELL,
            range_index: LOS_RANGE,
            effects: [
                SpellEffectData {
                    effect: effect::RESURRECT,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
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
            name: format!("Los{guid}"),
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
    stores: Arc<WorldStores>,
    caster: ObjectGuid,
    victim: ObjectGuid,
}

fn wall_dir(tag: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("cast_los_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write_wall_vmaps(&dir);
    dir
}

/// Creature caster/victim pair at world (0,0,10) facing +x
/// and (20,0,10); the wall plane sits at world x = 10.
fn setup_pair(seed: u64) -> Fixture {
    let stores = Arc::new(los_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let caster = map
        .summon_creature(
            LOS_VICTIM_ENTRY,
            Position::new(0.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon caster");
    let victim = map
        .summon_creature(
            LOS_VICTIM_ENTRY,
            Position::new(20.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon victim");
    Fixture {
        map,
        stores,
        caster,
        victim,
    }
}

/// Player caster at (0,0,10) plus creature victim at
/// (20,0,10); orientation set by the caller.
fn setup_player_caster(
    seed: u64,
    guid: u32,
    orientation: f32,
) -> (Map, Arc<WorldStores>, ObjectGuid, ObjectGuid) {
    let infos = test_infos();
    let stores = Arc::new(los_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(guid, &infos), &respawns, 1_800_000_000, 0);
    let caster = map.players.keys().next().copied().expect("player added");
    map.relocate_unit(caster, Position::new(0.0, 0.0, 10.0, orientation));
    let victim = map
        .summon_creature(
            LOS_VICTIM_ENTRY,
            Position::new(20.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon victim");
    (map, stores, caster, victim)
}

fn check(
    map: &mut Map,
    stores: &WorldStores,
    spell_id: u32,
    caster: ObjectGuid,
    target: CastTarget,
    triggered: bool,
) -> CastOutcome {
    let spell = stores.spells.get(spell_id).cloned().expect("spell");
    let mut applied_mods = Vec::new();
    map.check_target(
        caster,
        &spell,
        target,
        &mut applied_mods,
        triggered,
        false,
        0,
        false,
        None,
    )
}

/// Open ray (calc disabled, fail-open) starts.
#[test]
fn unit_los_open_ray_starts() {
    let mut fx = setup_pair(11);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// A normal explicit-unit cast on a dead victim fails
/// with `FAILED_BAD_TARGETS` (`Spell.cpp:5706`; the code
/// moved 101->10 under 408-GAT-17 — 101 is the pet arm's
/// code. JEF-478 keeps the rejection for non-dead-target
/// spells).
#[test]
fn explicit_unit_dead_victim_normal_spell_fails_bad_targets() {
    let mut fx = setup_pair(31);
    if let Some(u) = fx.map.unit_base_mut(fx.victim) {
        u.death_state = DeathState::JustDied;
    }
    assert!(!fx.map.unit_is_alive(fx.victim), "victim must be dead");
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS)
    );
}

/// A dead-target explicit-unit cast on a dead victim
/// starts (JEF-478 `Spell.cpp:5706` exception,
/// `CanTargetDeadTarget`).
#[test]
fn explicit_unit_dead_victim_dead_target_spell_starts() {
    let mut fx = setup_pair(32);
    if let Some(u) = fx.map.unit_base_mut(fx.victim) {
        u.death_state = DeathState::JustDied;
    }
    assert!(!fx.map.unit_is_alive(fx.victim), "victim must be dead");
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_DEAD_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Wall between caster and victim fails the unit cast
/// with `FAILED_LINE_OF_SIGHT`.
#[test]
fn unit_los_wall_blocks() {
    let mut fx = setup_pair(12);
    let dir = wall_dir("unit");
    fx.map.set_vmaps_dir(Some(dir), true, false);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT)
    );
}

/// Enabled calc with no tiles fails open (oracle
/// `VMapManager2`: missing instance tree → clear).
#[test]
fn unit_los_missing_tiles_fail_open() {
    let mut fx = setup_pair(13);
    let mut dir = std::env::temp_dir();
    dir.push(format!("cast_los_empty_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("empty dir");
    fx.map.set_vmaps_dir(Some(dir), true, false);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// `IGNORE_LINE_OF_SIGHT` skips the unit gate even
/// through the wall.
#[test]
fn unit_los_ignore_attribute_skips() {
    let mut fx = setup_pair(14);
    let dir = wall_dir("ignore");
    fx.map.set_vmaps_dir(Some(dir), true, false);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_IGNORE_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Triggered casts skip the unit gate (oracle
/// `!m_IsTriggeredSpell`).
#[test]
fn unit_los_triggered_skips() {
    let mut fx = setup_pair(15);
    let dir = wall_dir("triggered");
    fx.map.set_vmaps_dir(Some(dir), true, false);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        true,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Self casts skip the unit gate (`non_caster_target`).
#[test]
fn unit_los_self_cast_skips() {
    let mut fx = setup_pair(16);
    let dir = wall_dir("self");
    fx.map.set_vmaps_dir(Some(dir), true, false);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL,
        fx.caster,
        CastTarget::Unit(fx.caster),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Ground destination through the wall fails for a
/// player caster. Nonzero dest (409-24 restage: y=0-only is
/// oracle-unset per `Spell.cpp:7017` and skips); the x=10 wall
/// spans y ±5 so (20,1,10) stays blocked.
#[test]
fn dest_los_wall_blocks_player() {
    let (mut map, stores, caster, _) = setup_player_caster(17, 71, 0.0);
    let dir = wall_dir("dest");
    map.set_vmaps_dir(Some(dir), true, false);
    let spell = stores.spells.get(LOS_DEST_SPELL).cloned().expect("spell");
    let mut applied_mods = Vec::new();
    let outcome = map.check_target(
        caster,
        &spell,
        CastTarget::Dest(Position::new(20.0, 1.0, 10.0, 0.0)),
        &mut applied_mods,
        false,
        false,
        0,
        false,
        None,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT)
    );
}

/// Ground destination skips the gate for creature
/// casters (oracle `m_caster->IsPlayer()`). Nonzero dest
/// (409-24 restage: keeps the creature-skip — not the
/// unset-skip — as the exercised path).
#[test]
fn dest_los_creature_caster_skips() {
    let mut fx = setup_pair(18);
    let dir = wall_dir("destnpc");
    fx.map.set_vmaps_dir(Some(dir), true, false);
    let spell = fx
        .stores
        .spells
        .get(LOS_DEST_SPELL)
        .cloned()
        .expect("spell");
    let mut applied_mods = Vec::new();
    let outcome = fx.map.check_target(
        fx.caster,
        &spell,
        CastTarget::Dest(Position::new(20.0, 1.0, 10.0, 0.0)),
        &mut applied_mods,
        false,
        false,
        0,
        false,
        None,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

fn seed_corpse(map: &mut Map, owner: ObjectGuid, x: f32) -> ObjectGuid {
    map.seed_corpse_counter(1000);
    let corpse = Corpse::create(
        1001,
        0,
        0,
        owner,
        CorpseType::ResurrectablePvE,
        Position::new(x, 0.0, 10.0, 0.0),
        &CorpseAppearance::default(),
        1_800_000_000,
    );
    let guid = corpse.guid();
    map.add_corpse(corpse);
    guid
}

/// Resurrect through the wall fails with
/// `FAILED_LINE_OF_SIGHT`.
#[test]
fn corpse_los_wall_blocks() {
    let mut fx = setup_pair(19);
    let dir = wall_dir("corpse");
    fx.map.set_vmaps_dir(Some(dir), true, false);
    let corpse = seed_corpse(&mut fx.map, fx.victim, 15.0);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_RES_SPELL,
        fx.caster,
        CastTarget::Corpse(corpse),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT)
    );
}

/// Open resurrect ray starts.
#[test]
fn corpse_los_open_ray_starts() {
    let mut fx = setup_pair(20);
    let corpse = seed_corpse(&mut fx.map, fx.victim, 15.0);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_RES_SPELL,
        fx.caster,
        CastTarget::Corpse(corpse),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Unknown corpse guid stays `FAILED_BAD_TARGETS`.
#[test]
fn corpse_missing_is_bad_targets() {
    let mut fx = setup_pair(21);
    let missing = ObjectGuid::new(mangos_guid::HighGuid::CORPSE, 0x00FF_FFFF);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_RES_SPELL,
        fx.caster,
        CastTarget::Corpse(missing),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS)
    );
}

/// Combat-range spell with the caster facing away fails
/// with `FAILED_UNIT_NOT_INFRONT` (orientation, not
/// vmaps).
#[test]
fn facing_combat_range_behind_fails() {
    let mut fx = setup_pair(22);
    fx.map.relocate_unit(
        fx.caster,
        Position::new(0.0, 0.0, 10.0, std::f32::consts::PI),
    );
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL + 100,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_UNIT_NOT_INFRONT)
    );
}

/// Combat-range spell facing the victim starts (victim
/// inside melee reach, so facing decides).
#[test]
fn facing_combat_range_front_starts() {
    let mut fx = setup_pair(23);
    fx.map
        .relocate_unit(fx.victim, Position::new(4.0, 0.0, 10.0, 0.0));
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL + 100,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Triggered combat-range casts skip the facing gate
/// (`CheckRange` runs only when `!m_IsTriggeredSpell`,
/// `Spell.cpp:5833`; victim inside melee reach, so the
/// facing skip decides).
#[test]
fn facing_triggered_skips() {
    let mut fx = setup_pair(27);
    fx.map.relocate_unit(
        fx.caster,
        Position::new(0.0, 0.0, 10.0, std::f32::consts::PI),
    );
    fx.map
        .relocate_unit(fx.victim, Position::new(4.0, 0.0, 10.0, 0.0));
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL + 100,
        fx.caster,
        CastTarget::Unit(fx.victim),
        true,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Face-target-custom spell: player caster facing away
/// fails; the same geometry on a creature caster starts
/// (oracle `IsPlayer` half of the custom arm).
#[test]
fn facing_custom_bit_is_player_only() {
    let (mut map, stores, caster, victim) = setup_player_caster(24, 72, std::f32::consts::PI);
    let spell = stores.spells.get(LOS_FACE_SPELL).cloned().expect("spell");
    let mut applied_mods = Vec::new();
    let outcome = map.check_target(
        caster,
        &spell,
        CastTarget::Unit(victim),
        &mut applied_mods,
        false,
        false,
        0,
        false,
        None,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_UNIT_NOT_INFRONT)
    );

    let mut fx = setup_pair(25);
    fx.map.relocate_unit(
        fx.caster,
        Position::new(0.0, 0.0, 10.0, std::f32::consts::PI),
    );
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_FACE_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// `Attributes == 0x150010`: victim facing away from the
/// caster fails with `FAILED_NOT_INFRONT`; facing the
/// caster starts.
#[test]
fn target_faces_caster_shape() {
    let mut fx = setup_pair(26);
    // Victim faces +x (away): caster is behind it.
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_ATTR_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_NOT_INFRONT)
    );
    // Victim turns to face the caster (-x).
    fx.map.relocate_unit(
        fx.victim,
        Position::new(20.0, 0.0, 10.0, std::f32::consts::PI),
    );
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_ATTR_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// D1: pet-target cast with no pet fails `NO_PET`.
#[test]
fn pet_target_missing_fails_no_pet() {
    let mut fx = setup_pair(31);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_PET_SPELL,
        fx.caster,
        CastTarget::Unit(fx.caster),
        false,
    );
    assert_eq!(outcome, CastOutcome::Failed(cast_result::FAILED_NO_PET));
}

/// D1: aura-triggered pet-target cast with no pet fails silently.
#[test]
fn pet_target_aura_triggered_silent() {
    let mut fx = setup_pair(32);
    let spell = fx.stores.spells.spells[&LOS_PET_SPELL].clone();
    let mut applied_mods = Vec::new();
    let outcome = fx.map.check_target(
        fx.caster,
        &spell,
        CastTarget::Unit(fx.caster),
        &mut applied_mods,
        true,
        true,
        0,
        false,
        None,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_DONT_REPORT)
    );
}

/// D1: living pet across the wall fails `LINE_OF_SIGHT`.
#[test]
fn pet_target_blocked_los() {
    let mut fx = setup_pair(33);
    fx.map.set_vmaps_dir(Some(wall_dir("pet")), true, false);
    let pet = fx
        .map
        .summon_creature(
            LOS_VICTIM_ENTRY,
            Position::new(15.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon pet");
    fx.map.pets.insert(
        pet,
        crate::pets::PetState {
            owner: fx.caster,
            pet_number: 1,
            pet_type: mangos_entities::PET_TYPE_SUMMON,
            created_by_spell: 0,
            react_state: 0,
            command_state: 0,
            commanded_victim: None,
            action_bar: [(0, 0); 10],
            spells: Vec::new(),
            teach_spells: Vec::new(),
            loyalty_points: 0,
            training_points: 0,
            reset_talents_cost: 0,
            reset_talents_time: 0,
            enabled: true,
        },
    );
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_PET_SPELL,
        fx.caster,
        CastTarget::Unit(fx.caster),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT)
    );
}

/// D1: living pet on the clear side starts.
#[test]
fn pet_target_clear_los_starts() {
    let mut fx = setup_pair(34);
    fx.map
        .set_vmaps_dir(Some(wall_dir("petclear")), true, false);
    let pet = fx
        .map
        .summon_creature(
            LOS_VICTIM_ENTRY,
            Position::new(5.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon pet");
    fx.map.pets.insert(
        pet,
        crate::pets::PetState {
            owner: fx.caster,
            pet_number: 1,
            pet_type: mangos_entities::PET_TYPE_SUMMON,
            created_by_spell: 0,
            react_state: 0,
            command_state: 0,
            commanded_victim: None,
            action_bar: [(0, 0); 10],
            spells: Vec::new(),
            teach_spells: Vec::new(),
            loyalty_points: 0,
            training_points: 0,
            reset_talents_cost: 0,
            reset_talents_time: 0,
            enabled: true,
        },
    );
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_PET_SPELL,
        fx.caster,
        CastTarget::Unit(fx.caster),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// D4: combat-range facing fails before range (oracle
/// `:6961` precedes `:7017`) — behind and out of range
/// reports `NOT_INFRONT`, not `OUT_OF_RANGE`.
#[test]
fn combat_range_facing_fails_before_range() {
    let mut fx = setup_pair(35);
    // Caster faces -x: the victim at +x is behind it.
    fx.map.relocate_unit(
        fx.caster,
        Position::new(0.0, 0.0, 10.0, std::f32::consts::PI),
    );
    // Victim at 200: beyond the 30-yard max range.
    fx.map
        .relocate_unit(fx.victim, Position::new(200.0, 0.0, 10.0, 0.0));
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL + 100,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_UNIT_NOT_INFRONT)
    );
}

/// D4: non-combat face-target keeps the oracle's
/// range-then-face order — far and behind reports
/// `OUT_OF_RANGE`.
#[test]
fn noncombat_face_keeps_range_first() {
    let (mut map, stores, caster, victim) = setup_player_caster(36, 71, std::f32::consts::PI);
    map.relocate_unit(victim, Position::new(200.0, 0.0, 10.0, 0.0));
    let outcome = check(
        &mut map,
        &stores,
        LOS_FACE_SPELL,
        caster,
        CastTarget::Unit(victim),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_OUT_OF_RANGE)
    );
}

/// D5: next-swing combat spells skip the range/facing
/// tail — far victim still starts.
#[test]
fn next_swing_skips_range() {
    let mut fx = setup_pair(37);
    fx.map
        .relocate_unit(fx.victim, Position::new(200.0, 0.0, 10.0, 0.0));
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SWING_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// S3: a summoned dynamic-GO wall between caster and
/// victim fails the unit cast with
/// `FAILED_LINE_OF_SIGHT` — the dynamic half rides the
/// cast-time gate (the dir holds no static tree, so
/// only the dynamic tree can block).
#[test]
fn unit_los_dynamic_go_wall_blocks() {
    let mut fx = setup_pair(41);
    fx.map
        .set_vmaps_dir(Some(dyn_wall_dir("unit")), true, false);
    fx.map
        .summon_gameobject(
            fx.caster,
            LOS_WALL_GO_ENTRY,
            Position::new(10.0, 0.0, 10.0, 0.0),
            [0.0; 4],
            3600,
            false,
        )
        .expect("summon wall");
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_LINE_OF_SIGHT)
    );
}

/// Minimum range (`CheckRange`, `Spell.cpp:7010`): a
/// victim inside the 5-yard DBC min fails `TOO_CLOSE`.
#[test]
fn min_range_too_close_fails() {
    let mut fx = setup_pair(42);
    fx.map
        .relocate_unit(fx.victim, Position::new(2.0, 0.0, 10.0, 0.0));
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_MIN_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Failed(cast_result::FAILED_TOO_CLOSE));
}

/// A victim past the min but inside the max starts.
#[test]
fn min_range_open_band_starts() {
    let mut fx = setup_pair(43);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_MIN_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Self casts skip the min gate (`target != m_caster`).
#[test]
fn min_range_self_cast_exempt() {
    let mut fx = setup_pair(44);
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_MIN_SPELL,
        fx.caster,
        CastTarget::Unit(fx.caster),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// Oracle order (max, then min, then face): a close
/// victim behind a player caster reports `TOO_CLOSE`,
/// not `NOT_INFRONT`.
#[test]
fn min_range_fails_before_face() {
    let (mut map, stores, caster, victim) = setup_player_caster(45, 73, std::f32::consts::PI);
    map.relocate_unit(victim, Position::new(2.0, 0.0, 10.0, 0.0));
    let outcome = check(
        &mut map,
        &stores,
        LOS_MIN_SPELL,
        caster,
        CastTarget::Unit(victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Failed(cast_result::FAILED_TOO_CLOSE));
}

/// The min gate compares the RAW DBC min against the
/// 3D combat distance (`Spell.cpp:7010`): bounding radii
/// don't move it. Inside-min fails 118 at any radii;
/// outside-min starts.
#[test]
fn min_range_is_raw_combat_distance() {
    let mut fx = setup_pair(46);
    let reaches = fx.map.combat_reach_of(fx.caster) + fx.map.combat_reach_of(fx.victim);
    fx.map.relocate_unit(
        fx.victim,
        Position::new(reaches + 5.0 - 1.0, 0.0, 10.0, 0.0),
    );
    for radius in [2.0, 0.0] {
        for guid in [fx.caster, fx.victim] {
            fx.map
                .creatures
                .get_mut(&guid)
                .expect("creature")
                .unit
                .world
                .object
                .values_mut()
                .set_f32(offsets::UNIT_FIELD_BOUNDINGRADIUS, radius);
        }
        let outcome = check(
            &mut fx.map,
            &fx.stores,
            LOS_MIN_SPELL,
            fx.caster,
            CastTarget::Unit(fx.victim),
            false,
        );
        assert_eq!(outcome, CastOutcome::Failed(cast_result::FAILED_TOO_CLOSE));
    }
    fx.map.relocate_unit(
        fx.victim,
        Position::new(reaches + 5.0 + 1.0, 0.0, 10.0, 0.0),
    );
    let outcome = check(
        &mut fx.map,
        &fx.stores,
        LOS_MIN_SPELL,
        fx.caster,
        CastTarget::Unit(fx.victim),
        false,
    );
    assert_eq!(outcome, CastOutcome::Started);
}

/// `AoE` fill skips LOS-blocked candidates
/// (`Spell.cpp:8152`): the dest past the wall keeps the
/// clear-side victim and drops the blocked one.
#[test]
fn aoe_fill_skips_los_blocked() {
    let (mut map, stores, caster, _victim) = setup_player_caster(47, 74, 0.0);
    map.set_vmaps_dir(Some(wall_dir("aoefill")), true, false);
    let clear = map
        .summon_creature(
            LOS_VICTIM_ENTRY,
            Position::new(5.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon clear-side victim");
    let spell = stores.spells.get(LOS_AOE_SPELL).cloned().expect("spell");
    let found = map.collect_targets(
        caster,
        &spell,
        CastTarget::Dest(Position::new(15.0, 0.0, 10.0, 0.0)),
    );
    assert_eq!(found, vec![clear]);
}

/// `IGNORE_LINE_OF_SIGHT` opts the `AoE` fill out: the
/// blocked victim rides along with the clear one.
#[test]
fn aoe_fill_ignore_los_keeps_blocked() {
    let (mut map, stores, caster, victim) = setup_player_caster(48, 75, 0.0);
    map.set_vmaps_dir(Some(wall_dir("aoeignore")), true, false);
    let clear = map
        .summon_creature(
            LOS_VICTIM_ENTRY,
            Position::new(5.0, 0.0, 10.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon clear-side victim");
    let spell = stores
        .spells
        .get(LOS_AOE_IGNORE_SPELL)
        .cloned()
        .expect("spell");
    let found = map.collect_targets(
        caster,
        &spell,
        CastTarget::Dest(Position::new(15.0, 0.0, 10.0, 0.0)),
    );
    assert_eq!(found.len(), 2);
    assert!(found.contains(&victim) && found.contains(&clear));
}
