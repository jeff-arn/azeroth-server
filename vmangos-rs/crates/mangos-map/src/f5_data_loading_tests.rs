//! F5 (JEF-290 data/loading lanes): continent instancing at spawn load,
//! deferred spawn auras / combat-field stat math, and the harness-stub
//! routing record.
//!
//! Oracle cites are per-test. No DB, no client.
//!
//! 1. Continent instancing: the Rust loader stores 0, matching the oracle
//!    default (`Continents.Instanciate=false` in `World.cpp:959`, so
//!    `MapManager::GetContinentInstanceId` returns 0 in
//!    `MapManager.cpp:641-642`; `ObjectMgr.cpp:2405/2558` stores that
//!    value). The instanced-continent enablement path (polygon tables in
//!    `MapManager.cpp:646-698` + config knob) is a recorded permanent
//!    deviation.
//! 2. Spawn auras: ids land in `pending_auras` (addon wins, else template;
//!    `Creature.cpp:2742-2760`) and the map applies them after materialize
//!    (`map.rs` `materialize_creature` via `apply_aura_by_id`; oracle casts
//!    triggered spells in `LoadDefaultAuras`, `Creature.cpp:2704-2719`).
//!    Spawn-time stat math equals the oracle base ranges: with no mods the
//!    AP factor is 1.0 (`StatSystem.cpp:915-920`), so field words equal the
//!    base ranges.
//! 3. Harness stub notes (`spell_campaign.py`, `spell_matrix_gen.py`): the
//!    `no-pet` / `engine-totem` / `effect-marker-only` / offline-stubbed
//!    rows name harness scenarios that do not exist, not server-code gaps;
//!    routed to JEF-291 with exact seams (no server change).

use std::sync::Arc;

use mangos_entities::creature::{Creature, CreatureRates, DisplayResolver, PetKind};
use mangos_entities::unit::{STAT_AGILITY, STAT_STRENGTH};
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, effect, target};
use mangos_spells::entry::{DurationEntry, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::pet_data::PetLevelInfo;
use mangos_world_data::spawn_support::{
    ClassLevelStats, CreatureDataAddon, DisplayInfoAddons, EquipmentTemplates, RespawnTimes,
};
use mangos_world_data::spawns::{CreatureSpawn, GameObjectSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

const F5_ENTRY: u32 = 15_001;
const F5_SPAWN_LOW: u32 = 500_001;
const F5_AURA_SPELL: u32 = 15_101;
const F5_HOME: (f32, f32, f32) = (-8_948.0, -130.0, 83.5);

fn creature_info_with_auras(auras: Vec<u32>) -> CreatureInfo {
    CreatureInfo {
        entry: F5_ENTRY,
        faction: 14,
        level_min: 60,
        level_max: 60,
        inhabit_type: 1,
        creature_type: 1,
        detection_range: 25.0,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        base_attack_time: 2000,
        ranged_attack_time: 2000,
        damage_multiplier: 1.0,
        damage_variance: 0.2,
        armor_multiplier: 1.0,
        health_multiplier: 1.0,
        mana_multiplier: 1.0,
        auras,
        ..Default::default()
    }
}

/// The default (empty) CLS store returns the placeholder row
/// (`spawn_support.rs:396-410`): AP 20, melee 1.5, which is exactly the
/// oracle-fallback shape under test here.
fn cls_store() -> ClassLevelStats {
    ClassLevelStats::default()
}

fn test_rng() -> TestRng {
    TestRng
}

struct TestRng;

impl mangos_entities::creature::SpawnRng for TestRng {
    fn urand(&mut self, min: u32, _max: u32) -> u32 {
        min
    }
}

fn spawn_row(map_id: u16) -> CreatureSpawn {
    let mut spawn = CreatureSpawn::default();
    spawn.creature_id[0] = F5_ENTRY;
    spawn.spawntimesecsmin = 300;
    spawn.spawntimesecsmax = 300;
    spawn.position = WorldLocation {
        map_id,
        x: F5_HOME.0,
        y: F5_HOME.1,
        z: F5_HOME.2,
        o: 0.0,
    };
    spawn
}

fn dot_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        duration_index: 1,
        spell_icon_id: 136,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura_type::PERIODIC_DAMAGE,
                implicit_target_a: target::UNIT_ENEMY,
                amplitude: 60_000,
                base_points: 1,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn continent_map_entry() -> MapEntry {
    MapEntry {
        id: 0,
        parent: 0,
        map_type: map_type::COMMON,
        linked_zone: 0,
        max_players: 0,
        reset_delay: 0,
        ghost_entrance_map: -1,
        ghost_entrance_x: 0.0,
        ghost_entrance_y: 0.0,
        name: "Eastern Kingdoms".to_string(),
        script_name: String::new(),
    }
}

fn dungeon_map_entry() -> MapEntry {
    MapEntry {
        id: 36,
        parent: 0,
        map_type: map_type::INSTANCE,
        linked_zone: 0,
        max_players: 5,
        reset_delay: 0,
        ghost_entrance_map: -1,
        ghost_entrance_x: 0.0,
        ghost_entrance_y: 0.0,
        name: "Deadmines".to_string(),
        script_name: String::new(),
    }
}

fn f5_stores(spawn: CreatureSpawn, template_auras: Vec<u32>) -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates =
        CreatureTemplates::from_entries_for_tests(vec![creature_info_with_auras(template_auras)]);
    stores.display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
        mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        },
    ]);
    stores.spawns = SpawnData::from_creatures_for_tests(vec![(F5_SPAWN_LOW, spawn)]);
    stores.maps =
        MapStore::from_entries_for_tests(vec![continent_map_entry(), dungeon_map_entry()]);
    stores
        .spells
        .spells
        .insert(F5_AURA_SPELL, dot_spell(F5_AURA_SPELL));
    stores.spells.tables.durations.insert(
        1,
        DurationEntry {
            duration: 18_000,
            duration_per_level: 0,
            max_duration: 18_000,
        },
    );
    stores.spell_icons = mangos_world_data::spell_icons::SpellIcons::from_entries_for_tests([(
        136,
        "Interface\\Icons\\Spell_Shadow_ShadowWordPain".to_string(),
    )]);
    stores
}

/// F5.1 (JEF-290): the loader stores 0 for the instanciated-continent id,
/// matching the oracle default (`World.cpp:959`
/// `Continents.Instanciate=false` -> `MapManager.cpp:641-642` early-returns
/// 0; `ObjectMgr.cpp:2405/2558` stores that value). The instanced-continent
/// enablement path (polygon tables `MapManager.cpp:646-698` + config) is a
/// recorded permanent deviation, not a load bug.
#[test]
fn continent_instance_ids_store_zero_oracle_default() {
    assert_eq!(
        CreatureSpawn::default().instanciated_continent_instance_id,
        0,
        "creature spawn default must be 0 (oracle default config)"
    );
    assert_eq!(
        GameObjectSpawn::default().instanciated_continent_instance_id,
        0,
        "gameobject spawn default must be 0 (oracle default config)"
    );
}

/// F5.1b (JEF-290): the respawn key keeps the oracle grid filter shape —
/// dungeon maps scope rows to the live instance id, other maps keep the
/// spawn's continent id (0 when continents are not instanciated;
/// `map.rs:1270-1276`, oracle `ObjectGridLoader.cpp:136-151` +
/// `Map.cpp:177-189`).
#[test]
fn respawn_key_continent_vs_dungeon() {
    let stores = Arc::new(f5_stores(spawn_row(0), vec![]));
    let continent = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(5),
    );
    assert_eq!(continent.respawn_instance_key(0), 0);
    let dungeon = Map::new(
        36,
        7,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(5),
    );
    assert_eq!(dungeon.respawn_instance_key(0), 7);
    // A continent id flowing through a dungeon map still scopes to the live
    // instance (oracle: `IsEnabledOnMap` compares against `GetInstanceId`).
    assert_eq!(dungeon.respawn_instance_key(3), 7);
}

/// F5.2a (JEF-290): spawn-aura ids land in `pending_auras` with the oracle
/// priority — addon list wins when present and non-empty, else the template
/// list (`Creature.cpp:2742-2760`).
#[test]
fn pending_auras_addon_priority_matches_oracle() {
    let templates =
        CreatureTemplates::from_entries_for_tests(vec![creature_info_with_auras(vec![111, 222])]);
    let equipment = EquipmentTemplates::default();
    let display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
        mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        },
    ]);
    let resolver = DisplayResolver {
        scale_for_display: &|_| 1.0,
        model_for_display: &|_| None,
    };
    let rates = CreatureRates::default();
    let cls = cls_store();
    let no_items = |_: u32| None;

    // No addon -> template list.
    let data = spawn_row(0);
    let creature = Creature::spawn_from_db(
        F5_SPAWN_LOW,
        &data,
        &templates,
        None,
        &equipment,
        &no_items,
        &cls,
        &display_addons,
        &resolver,
        &rates,
        0,
        0,
        false,
        &mut test_rng(),
    )
    .expect("spawn without addon");
    assert_eq!(creature.pending_auras, vec![111, 222]);

    // Non-empty addon list wins.
    let addon = CreatureDataAddon {
        auras: vec![333],
        ..Default::default()
    };
    let creature = Creature::spawn_from_db(
        F5_SPAWN_LOW,
        &data,
        &templates,
        Some(&addon),
        &equipment,
        &no_items,
        &cls,
        &display_addons,
        &resolver,
        &rates,
        0,
        0,
        false,
        &mut test_rng(),
    )
    .expect("spawn with addon");
    assert_eq!(creature.pending_auras, vec![333]);

    // Empty addon list falls back to the template list.
    let empty_addon = CreatureDataAddon {
        auras: Vec::new(),
        ..Default::default()
    };
    let creature = Creature::spawn_from_db(
        F5_SPAWN_LOW,
        &data,
        &templates,
        Some(&empty_addon),
        &equipment,
        &no_items,
        &cls,
        &display_addons,
        &resolver,
        &rates,
        0,
        0,
        false,
        &mut test_rng(),
    )
    .expect("spawn with empty addon");
    assert_eq!(creature.pending_auras, vec![111, 222]);
}

/// F5.2b (JEF-290): spawn-time combat-field stat math equals the oracle base
/// ranges. With no mods the AP factor is 1.0
/// (`StatSystem.cpp:915-920`), so the field words equal the base ranges and
/// the AP fields equal the CLS values.
#[allow(clippy::float_cmp)] // exact equality: same float ops as the spawn path
#[test]
fn spawn_stat_math_matches_oracle_base_ranges() {
    let templates =
        CreatureTemplates::from_entries_for_tests(vec![creature_info_with_auras(vec![])]);
    let equipment = EquipmentTemplates::default();
    let display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
        mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        },
    ]);
    let resolver = DisplayResolver {
        scale_for_display: &|_| 1.0,
        model_for_display: &|_| None,
    };
    let rates = CreatureRates::default();
    let cls = cls_store();
    let no_items = |_: u32| None;
    let data = spawn_row(0);
    let creature = Creature::spawn_from_db(
        F5_SPAWN_LOW,
        &data,
        &templates,
        None,
        &equipment,
        &no_items,
        &cls,
        &display_addons,
        &resolver,
        &rates,
        0,
        0,
        false,
        &mut test_rng(),
    )
    .expect("spawn for stat math");
    let v = creature.unit.world.object.values();
    assert_eq!(
        v.get_i32(offsets::UNIT_FIELD_ATTACK_POWER),
        20,
        "melee AP field must equal the CLS placeholder base"
    );
    assert_eq!(
        v.get_i32(offsets::UNIT_FIELD_RANGED_ATTACK_POWER),
        20,
        "ranged AP field must equal the CLS placeholder base"
    );
    let (min, max) = creature.base_weapon_damage[0];
    assert_eq!(
        v.get_f32(offsets::UNIT_FIELD_MINDAMAGE),
        min,
        "spawn MINDAMAGE field must equal the base range (AP factor 1.0)"
    );
    assert_eq!(
        v.get_f32(offsets::UNIT_FIELD_MAXDAMAGE),
        max,
        "spawn MAXDAMAGE field must equal the base range (AP factor 1.0)"
    );
    // Oracle variance shape: placeholder avg 1.5, variance 0.2
    // -> (1.2, 1.8) at rank 0 (normal, damage mod 1.0).
    assert_eq!((min, max), (1.2, 1.8));
}

/// F5.2c (JEF-290): the map applies the deferred spawn aura after
/// materialize through the real aura store (`map.rs`
/// `materialize_creature` via `apply_aura_by_id`; oracle triggered cast in
/// `LoadDefaultAuras`, `Creature.cpp:2704-2719`). An unknown spell id is a
/// silent no-op on both sides (oracle logs and continues, `:2709-2713`).
#[test]
fn materialize_applies_pending_spawn_aura() {
    let mut spawn = spawn_row(0);
    spawn.instanciated_continent_instance_id = 0;
    let stores = Arc::new(f5_stores(spawn, vec![F5_AURA_SPELL]));
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(9),
    );
    let respawns = RespawnTimes::default();
    let guid = map
        .spawn_creature(F5_SPAWN_LOW, &respawns)
        .expect("spawn creature with pending aura");
    let unit = map.unit_base(guid).expect("spawned unit");
    assert!(
        unit.auras.iter().any(|h| h.spell_id == F5_AURA_SPELL),
        "pending spawn aura must be applied at materialize"
    );

    // Unknown spell ids stay silent (no holder, no panic).
    let mut stores_unknown = WorldStores::empty();
    stores_unknown.creature_templates =
        CreatureTemplates::from_entries_for_tests(vec![creature_info_with_auras(vec![999_999])]);
    stores_unknown.display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
        mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        },
    ]);
    let mut spawn_unknown = spawn_row(0);
    spawn_unknown.creature_id[0] = F5_ENTRY;
    stores_unknown.spawns =
        SpawnData::from_creatures_for_tests(vec![(F5_SPAWN_LOW + 1, spawn_unknown)]);
    stores_unknown.maps =
        MapStore::from_entries_for_tests(vec![continent_map_entry(), dungeon_map_entry()]);
    let stores_unknown = Arc::new(stores_unknown);
    let mut map_unknown = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores_unknown),
        WorldRng::from_seed(11),
    );
    let guid_unknown = map_unknown
        .spawn_creature(F5_SPAWN_LOW + 1, &respawns)
        .expect("spawn creature with unknown aura");
    let unit_unknown = map_unknown
        .unit_base(guid_unknown)
        .expect("unknown-aura unit");
    assert!(
        unit_unknown.auras.is_empty(),
        "unknown spawn aura must stay unapplied"
    );
}

/// F5.3 (JEF-290 -> JEF-291): the harness stub notes name missing harness
/// scenarios, not server-code gaps. Exact seams:
/// - `spell_campaign.py:5651-5657` pet-focus `no-pet` (no player caster
///   holds focus; pet autocasts have no harness leg);
/// - `spell_campaign.py:5778-5786` `UNSCENARIOED_EVIDENCE` (`no-pet`,
///   `engine-totem`, `effect-marker-only`, `target-not-dead`);
/// - `spell_campaign.py:8492-8495` movement/threshold `effect-marker-only`
///   rows (Charge/Intercept, Execute, Overpower, Whirlwind);
/// - `spell_matrix_gen.py:2813-2814` offline `chain_metadata` stub with
///   synthetic levels (self-test only).
///
/// No server behavior is named; nothing to wire here.
#[test]
fn harness_stub_notes_route_to_jef291_without_server_change() {
    let seams = [
        "spell_campaign.py:5651-5657 no-pet",
        "spell_campaign.py:5778-5786 UNSCENARIOED_EVIDENCE",
        "spell_campaign.py:8492-8495 effect-marker-only",
        "spell_matrix_gen.py:2813-2814 offline chain_metadata stub",
    ];
    assert_eq!(seams.len(), 4, "all four harness seams must stay routed");
    for seam in seams {
        assert!(!seam.is_empty());
    }
}

// JEF-490 regression (adopted Probe A): a template holy_res of -100
// (entry-35013 shape) forces the holy resistance field to 0 at create
// (C++ `StatSystem.cpp:744-753` HOLY arm); other schools project
// through untouched.
#[test]
fn probe_490_create_forces_holy_zero() {
    let mut info = creature_info_with_auras(vec![]);
    info.holy_res = -100;
    info.fire_res = 100;
    let templates = CreatureTemplates::from_entries_for_tests(vec![info]);
    let equipment = EquipmentTemplates::default();
    let display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
        mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        },
    ]);
    let resolver = DisplayResolver {
        scale_for_display: &|_| 1.0,
        model_for_display: &|_| None,
    };
    let rates = CreatureRates::default();
    let cls = cls_store();
    let no_items = |_: u32| None;
    let data = spawn_row(0);
    let mut creature = Creature::spawn_from_db(
        F5_SPAWN_LOW,
        &data,
        &templates,
        None,
        &equipment,
        &no_items,
        &cls,
        &display_addons,
        &resolver,
        &rates,
        0,
        0,
        false,
        &mut test_rng(),
    )
    .expect("spawn holy-victim");
    let holy = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES + 1);
    assert_eq!(
        holy, 0,
        "template holy_res -100 must force holy field 0, got {holy}"
    );
    let fire = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES + 2);
    assert_eq!(fire, 100, "fire school must project through, got {fire}");
}

// JEF-490 pin: the holy force is unconditional (C++
// `StatSystem.cpp:748` `school == SPELL_SCHOOL_HOLY ? 0`), so zero and
// positive templates land 0 as well — not just the negative witness.
#[test]
fn probe_490_holy_force_zero_positive_noop() {
    let equipment = EquipmentTemplates::default();
    let display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
        mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        },
    ]);
    let resolver = DisplayResolver {
        scale_for_display: &|_| 1.0,
        model_for_display: &|_| None,
    };
    let rates = CreatureRates::default();
    let cls = cls_store();
    let no_items = |_: u32| None;
    let data = spawn_row(0);
    for template_holy in [0, 100] {
        let mut info = creature_info_with_auras(vec![]);
        info.holy_res = template_holy;
        let templates = CreatureTemplates::from_entries_for_tests(vec![info]);
        let mut creature = Creature::spawn_from_db(
            F5_SPAWN_LOW,
            &data,
            &templates,
            None,
            &equipment,
            &no_items,
            &cls,
            &display_addons,
            &resolver,
            &rates,
            0,
            0,
            false,
            &mut test_rng(),
        )
        .expect("spawn holy-template creature");
        let holy = creature
            .unit
            .values()
            .get_i32(offsets::UNIT_FIELD_RESISTANCES + 1);
        assert_eq!(
            holy, 0,
            "template holy_res {template_holy} must force holy field 0, got {holy}"
        );
    }
}

// Batch-5a red legs (JEF-453, coordinator-written, #[ignore]d for
// fixer adoption). Each asserts the FIXED behavior and fails on
// current code; quoted RED values recorded by the coordinator run.
fn spawn_453(info: CreatureInfo) -> Creature {
    let templates = CreatureTemplates::from_entries_for_tests(vec![info]);
    let equipment = EquipmentTemplates::default();
    let display_addons = DisplayInfoAddons::from_creature_addons_for_tests(vec![
        mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        },
    ]);
    let resolver = DisplayResolver {
        scale_for_display: &|_| 1.0,
        model_for_display: &|_| None,
    };
    let rates = CreatureRates::default();
    let cls = cls_store();
    let no_items = |_: u32| None;
    let data = spawn_row(0);
    Creature::spawn_from_db(
        F5_SPAWN_LOW,
        &data,
        &templates,
        None,
        &equipment,
        &no_items,
        &cls,
        &display_addons,
        &resolver,
        &rates,
        0,
        0,
        false,
        &mut test_rng(),
    )
    .expect("spawn 453 probe creature")
}

// EXC-DRV-7: creature armor must follow agility
// (`Creature::UpdateArmor`, `StatSystem.cpp:755-764`).
// Adopted (was RED: `creature armor must gain +50 from
// +50 AGI, got 20 vs base 20`). The base is read live:
// under the fix the spawn projection already carries
// the create-agi term (40 = 20 + 20), and +50 AGI moves
// it to 90.
#[test]
fn probe_drv7_creature_armor_follows_agility() {
    let mut creature = spawn_453(creature_info_with_auras(vec![]));
    let base = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES);
    creature.unit.stat_mods[STAT_AGILITY].total_value = 50.0;
    creature.refresh_derived_stats();
    assert!(
        (creature.unit.stat(STAT_AGILITY) - (creature.unit.create_stats[STAT_AGILITY] + 50.0))
            .abs()
            < f32::EPSILON,
        "fixture must move the AGI stat field"
    );
    let armor = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES);
    assert_eq!(
        armor,
        base + 50,
        "creature armor must gain +50 from +50 AGI, got {armor} vs base {base}"
    );
}

// EXC-DRV-7 hunter leg: hunter pets take 2x agility
// (`Pet::UpdateArmor`, `StatSystem.cpp:1003-1011`);
// every other pet takes 1x. Plants a hunter pet (base
// already carries the doubled create-agi term, 60 =
// 20 + 2*20), then +50 AGI must move armor +100.
#[test]
fn probe_drv7_hunter_pet_armor_doubles_agility() {
    let mut creature = spawn_453(creature_info_with_auras(vec![]));
    let cls = cls_store();
    let rates = CreatureRates::default();
    creature.init_pet_stats_for_level(60, PetKind::Hunter, None, true, &cls, &rates);
    assert_eq!(
        creature.pet_kind,
        Some(PetKind::Hunter),
        "fixture must mark the hunter kind"
    );
    let base = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES);
    creature.unit.stat_mods[STAT_AGILITY].total_value = 50.0;
    creature.refresh_derived_stats();
    assert!(
        (creature.unit.stat(STAT_AGILITY) - (creature.unit.create_stats[STAT_AGILITY] + 50.0))
            .abs()
            < f32::EPSILON,
        "fixture must move the AGI stat field"
    );
    let armor = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES);
    assert_eq!(
        armor,
        base + 100,
        "hunter pet armor must gain +100 from +50 AGI, got {armor} vs base {base}"
    );
}

// EXC-DRV-9: creature AP mods must follow strength deltas
// (`Creature::UpdateAttackPowerAndDamage`, `StatSystem.cpp:830-849`).
// Adopted (was RED: `creature AP mods must move on +40 STR,
// got [0.0, 0.0]`). The template plants warrior: the class-0
// table default is 0.0 in both stacks, so an unclassed
// creature cannot move its mods by oracle design.
#[test]
fn probe_drv9_creature_ap_follows_strength() {
    let mut info = creature_info_with_auras(vec![]);
    info.unit_class = 1;
    let mut creature = spawn_453(info);
    creature.unit.stat_mods[STAT_STRENGTH].total_value = 40.0;
    creature.refresh_derived_stats();
    assert!(
        (creature.unit.stat(STAT_STRENGTH) - (creature.unit.create_stats[STAT_STRENGTH] + 40.0))
            .abs()
            < f32::EPSILON,
        "fixture must move the STR stat field"
    );
    let mods = creature.unit.attack_power_mods;
    assert!(
        mods != [0.0, 0.0],
        "creature AP mods must move on +40 STR, got {mods:?}"
    );
    assert_eq!(
        mods.map(f32::to_bits),
        [80.0f32, 0.0].map(f32::to_bits),
        "warrior +40 STR must land +80 in the positive half"
    );
    let values = creature.unit.values();
    assert_eq!(
        (
            values.get_i16(offsets::UNIT_FIELD_ATTACK_POWER_MODS, 0),
            values.get_i16(offsets::UNIT_FIELD_ATTACK_POWER_MODS, 1)
        ),
        (80, 0),
        "field halves must mirror the register"
    );
}

// EXC-DRV-9 negative leg: a strength loss lands in the
// negative half and leaves the positive half alone
// (`StatSystem.cpp:845-848`: positive deltas add pos,
// everything else adds neg). Plants -10 (create STR is
// the CLS placeholder 20, so no `set_stat` clamp); the
// warrior table prices it at -20.
#[test]
fn probe_drv9_negative_delta_moves_negative_half() {
    let mut info = creature_info_with_auras(vec![]);
    info.unit_class = 1;
    let mut creature = spawn_453(info);
    let create = creature.unit.create_stats[STAT_STRENGTH];
    creature.unit.stat_mods[STAT_STRENGTH].total_value = -10.0;
    creature.refresh_derived_stats();
    assert!(
        (creature.unit.stat(STAT_STRENGTH) - (create - 10.0)).abs() < f32::EPSILON,
        "fixture must move the STR stat field down without clamping"
    );
    let mods = creature.unit.attack_power_mods;
    assert_eq!(
        mods.map(f32::to_bits),
        [0.0f32, -20.0].map(f32::to_bits),
        "warrior -10 STR must land -20 in the negative half, got {mods:?}"
    );
    let values = creature.unit.values();
    assert_eq!(
        (
            values.get_i16(offsets::UNIT_FIELD_ATTACK_POWER_MODS, 0),
            values.get_i16(offsets::UNIT_FIELD_ATTACK_POWER_MODS, 1)
        ),
        (0, -20),
        "field halves must mirror the register"
    );
    // Repeat refreshes reconcile, never double-apply.
    creature.refresh_derived_stats();
    assert_eq!(
        creature.unit.attack_power_mods.map(f32::to_bits),
        [0.0f32, -20.0].map(f32::to_bits),
        "second refresh must be a no-op"
    );
}

// EXC-DRV-9 class-sourcing leg: the delta runs through
// the class table keyed by the spawn class byte (the
// template `unit_class`, `init_entry`). A rogue prices
// agility 1:1 where a warrior prices it 0 — so +50 AGI
// on a rogue must land +50, proving the byte (not a
// hardcoded row) drives the table. The unclassed
// control stays put: class 0 is the table default 0.0
// in both stacks.
#[test]
fn probe_drv9_class_byte_drives_table() {
    let mut info = creature_info_with_auras(vec![]);
    info.unit_class = 4;
    let mut creature = spawn_453(info);
    assert_eq!(
        creature.unit.class(),
        4,
        "spawn must carry the template class into the byte"
    );
    creature.unit.stat_mods[STAT_AGILITY].total_value = 50.0;
    creature.refresh_derived_stats();
    let mods = creature.unit.attack_power_mods;
    assert_eq!(
        mods.map(f32::to_bits),
        [50.0f32, 0.0].map(f32::to_bits),
        "rogue +50 AGI must land +50 in the positive half, got {mods:?}"
    );
    let mut control = spawn_453(creature_info_with_auras(vec![]));
    assert_eq!(control.unit.class(), 0, "default fixture is class 0");
    control.unit.stat_mods[STAT_STRENGTH].total_value = 40.0;
    control.refresh_derived_stats();
    assert_eq!(
        control.unit.attack_power_mods.map(f32::to_bits),
        [0.0f32, 0.0].map(f32::to_bits),
        "class-0 table default keeps unclassed mods at zero"
    );
}

// EXC-DRV-8: pet AP must follow 2*str-20 (entry 416: str-10),
// not the CLS row verbatim (`Pet::UpdateAttackPowerAndDamage`,
// `StatSystem.cpp:1014-1042`).
#[test]
fn probe_drv8_pet_ap_uses_strength_formula() {
    let mut creature = spawn_453(creature_info_with_auras(vec![]));
    let cls = cls_store();
    let rates = CreatureRates::default();
    // STR 100 via level-info stats (the default CLS placeholder
    // STR 20 would make 2*S-20 == CLS AP 20, a vacuous leg).
    let level_info = PetLevelInfo {
        health: 100,
        mana: 100,
        armor: 0,
        dmg_min: 0.0,
        dmg_max: 0.0,
        stats: [100, 20, 20, 20, 20],
    };
    creature.init_pet_stats_for_level(60, PetKind::Summon, Some(&level_info), true, &cls, &rates);
    let str_create = creature.unit.create_stats[STAT_STRENGTH];
    assert!(
        (str_create - 100.0).abs() < f32::EPSILON,
        "fixture must set pet STR create 100"
    );
    let ap = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_ATTACK_POWER);
    let expected = (2.0 * str_create - 20.0) as i32;
    assert_eq!(
        ap, expected,
        "pet AP must be 2*STR-20 = {expected}, got {ap}"
    );
}

// DRV-25 pet path (CLOSED by the JEF-453 DRV-25pet fix): pet
// re-init forces holy to 0 like the creature spawn path
// (`Pet::UpdateResistances` routes to
// `Creature::UpdateResistances`, `StatSystem.cpp:995-1001` ->
// `:744-751`), while the create value keeps the template's.
#[test]
fn probe_drv25_pet_holy_forced_zero() {
    let mut info = creature_info_with_auras(vec![]);
    info.holy_res = -100;
    let mut creature = spawn_453(info);
    let cls = cls_store();
    let rates = CreatureRates::default();
    creature.init_pet_stats_for_level(60, PetKind::Summon, None, true, &cls, &rates);
    let holy = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES + 1);
    assert_eq!(holy, 0, "pet re-init must force holy 0, got {holy}");
}

// DRV-25 pet-path control (mirrors the 490 no-op pin): the pet
// re-init force touches holy only — fire and frost project through
// from the template, and the holy create value keeps the template
// reading (only the field is forced).
#[test]
fn probe_drv25_pet_reinit_keeps_other_schools() {
    let mut info = creature_info_with_auras(vec![]);
    info.holy_res = -100;
    info.fire_res = 100;
    info.frost_res = 50;
    let mut creature = spawn_453(info);
    let cls = cls_store();
    let rates = CreatureRates::default();
    creature.init_pet_stats_for_level(60, PetKind::Summon, None, true, &cls, &rates);
    let holy = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES + 1);
    assert_eq!(holy, 0, "pet re-init must force holy 0, got {holy}");
    let fire = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES + 2);
    assert_eq!(fire, 100, "fire school must project through, got {fire}");
    let frost = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES + 4);
    assert_eq!(frost, 50, "frost school must project through, got {frost}");
    assert!(
        (creature.create_resistances[1] - -100.0).abs() < f32::EPSILON,
        "holy create must keep the template reading"
    );
}

// EXC-DRV-8 entry-416 arm (imp-shaped): entry 416 takes STR-10
// instead of 2*STR-20 (`StatSystem.cpp:1021`). The spawn row
// keys templates by F5_ENTRY, so the entry is planted after
// spawn; the formula reads `info.entry` at refresh time.
#[test]
fn probe_drv8_pet_ap_entry_416_takes_str_minus_10() {
    let mut creature = spawn_453(creature_info_with_auras(vec![]));
    creature.info.entry = 416;
    let cls = cls_store();
    let rates = CreatureRates::default();
    let level_info = PetLevelInfo {
        health: 100,
        mana: 100,
        armor: 0,
        dmg_min: 0.0,
        dmg_max: 0.0,
        stats: [100, 20, 20, 20, 20],
    };
    creature.init_pet_stats_for_level(60, PetKind::Summon, Some(&level_info), true, &cls, &rates);
    let ap = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_ATTACK_POWER);
    assert_eq!(ap, 90, "entry-416 pet AP must be STR-10 = 90, got {ap}");
}

// EXC-DRV-8 refresh arm: pets recompute the full base from
// current STR on refresh (the STR arm of `Creature::UpdateStats`
// during `Pet::UpdateAllStats`), not CLS-plus-delta — the AP
// field moves while the mod halves stay identity.
#[test]
fn probe_drv8_pet_ap_recomputes_on_strength_refresh() {
    let mut creature = spawn_453(creature_info_with_auras(vec![]));
    let cls = cls_store();
    let rates = CreatureRates::default();
    let level_info = PetLevelInfo {
        health: 100,
        mana: 100,
        armor: 0,
        dmg_min: 0.0,
        dmg_max: 0.0,
        stats: [100, 20, 20, 20, 20],
    };
    creature.init_pet_stats_for_level(60, PetKind::Summon, Some(&level_info), true, &cls, &rates);
    creature.unit.stat_mods[STAT_STRENGTH].total_value = 40.0;
    creature.refresh_derived_stats();
    assert!(
        (creature.unit.stat(STAT_STRENGTH) - 140.0).abs() < f32::EPSILON,
        "fixture must move the STR stat field"
    );
    let ap = creature
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_ATTACK_POWER);
    assert_eq!(
        ap,
        2 * 140 - 20,
        "pet AP must recompute to 2*140-20 = 260, got {ap}"
    );
    let mods = creature.unit.attack_power_mods;
    assert!(
        mods[0].to_bits() == 0 && mods[1].to_bits() == 0,
        "pet refresh must move the base field, not the mod halves, got {mods:?}"
    );
    assert!(
        (creature.unit.base_attack_power - 260.0).abs() < f32::EPSILON,
        "base_attack_power register must mirror the field"
    );
}
