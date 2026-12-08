//! S9c target-shape + projectile + corpse-decay tests.
//!
//! Oracle cites: `Spell.cpp:438-588` (A/B combo fill),
//! `:1140-1141` (reflect return flight), `:1158-1181`
//! (`CheckAtDelay` landing revalidation), `:2495`
//! (script `AoE` at dest), `:2625-2633` (party/raid
//! fills), `:2647` (enemy within caster range),
//! `:2710-2783` (cone 24/54 + script cone),
//! `:2932-2943` (single-select 38/40/46),
//! `:3013` (caster-target position),
//! `Creature.cpp:2120/SetDeathState` (corpse-decay
//! seed), `:3207-3245` (`AllLootRemovedFromCorpse`
//! acceleration).
//!
//! Covered here: the (18,16)/(17,16) dest-AoE B-combo
//! (Hellfire-Effect regression: the tick now hits
//! enemies around the dest instead of the caster),
//! cone-54 parity with cone-24, dest-center script
//! `AoE` with entry bounds, party/raid/self-range
//! fills (grouped + solo), the 38/53 explicit-target
//! fills, the oracle-empty shapes, landing
//! revalidation (mid-flight immunity, evade) and the
//! reflect return flight, plus corpse-decay seeding,
//! expiry, and looted acceleration.
//!
//! Not covered here (no fixture path): batching
//! (recorded deviation — synchronous tick), dealer
//! damage snapshot at launch (recorded deviation),
//! GO/item container shapes (no GO-target plumbing),
//! script-entry validation for 38 (deferred).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{
    aura as aura_type, cast_result, dmg_class, effect, school, target as tgt,
};
use mangos_spells::entry::{RangeEntry, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::RespawnTimes;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};
use mangos_world_data::spell_script_target::{SpellScriptTargetEntry, SpellScriptTargets};

use crate::loot::LootState;
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Always-hit test flag (`SPELL_ATTR_EX3_ALWAYS_HIT`).
const ALWAYS_HIT: u32 = 0x0004_0000;
/// Effect-radius table index / radius (yards).
const RADIUS_INDEX: u32 = 7;
const RADIUS: f32 = 10.0;
/// Stand-in spell ids.
const DEST_COMBO: u32 = 92_001;
const CONE_54: u32 = 92_002;
const SCRIPT_DEST: u32 = 92_003;
const PARTY_BUFF: u32 = 92_004;
const RAID_DMG: u32 = 92_005;
const SELF_RANGE: u32 = 92_006;
const EXPLICIT_53: u32 = 92_007;
const EXPLICIT_38: u32 = 92_008;
/// Rowless 38 shape (fail-closed probe).
const ROWLESS_38: u32 = 92_013;
/// Database-dest B-combo (Breath-like 17086 shape).
const BREATH_COMBO: u32 = 92_014;
/// 46 shape with one listed script row.
const EXPLICIT_46: u32 = 92_015;
/// Rowless 46 shape (fail-closed probe).
const ROWLESS_46: u32 = 92_016;
const NOFILL_63: u32 = 92_009;
const PROJECTILE: u32 = 92_010;
const REFLECT_NUKE: u32 = 92_011;
/// Script-AoE entries.
const LISTED: u32 = 7_001;
const UNLISTED: u32 = 7_002;
/// Beast entry / spawn guid low for the corpse tests.
const BEAST_ENTRY: u32 = 9_207;
const BEAST_SPAWN: u32 = 4_247;

fn test_infos() -> PlayerInfos {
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

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S9c{guid}"),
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

fn damage_effect(a: u32, b: u32, points: i32) -> SpellEffectData {
    SpellEffectData {
        effect: effect::SCHOOL_DAMAGE,
        base_points: points,
        implicit_target_a: a,
        implicit_target_b: b,
        radius_index: RADIUS_INDEX,
        dmg_multiplier: 1.0,
        ..Default::default()
    }
}

fn damage_spell(id: u32, a: u32, b: u32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        school: school::NORMAL,
        attributes_ex3: ALWAYS_HIT,
        effects: [
            damage_effect(a, b, 100),
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)] // one store-building fixture
fn s9c_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.spells.tables.radii.insert(RADIUS_INDEX, RADIUS);
    stores.spells.tables.ranges.insert(
        0,
        RangeEntry {
            min: 0.0,
            max: 100.0,
        },
    );
    // (18,16) Hellfire-Effect shape, instant.
    stores.spells.spells.insert(
        DEST_COMBO,
        SpellEntry {
            speed: 0.0,
            ..damage_spell(
                DEST_COMBO,
                tgt::LOCATION_CASTER_DEST,
                tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC,
            )
        },
    );
    // Cone-54 stand-in.
    stores.spells.spells.insert(
        CONE_54,
        SpellEntry {
            speed: 0.0,
            ..damage_spell(CONE_54, tgt::ENUM_UNITS_ENEMY_IN_CONE_54, 0)
        },
    );
    // Dest-center script AoE with one listed entry.
    stores.spells.spells.insert(
        SCRIPT_DEST,
        SpellEntry {
            id: SCRIPT_DEST,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            attributes_ex3: ALWAYS_HIT,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    base_points: 100,
                    implicit_target_a: tgt::ENUM_UNITS_SCRIPT_AOE_AT_DEST_LOC,
                    radius_index: RADIUS_INDEX,
                    dmg_multiplier: 1.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Party-shape damage-done aura (Battle-Shout-like).
    stores.spells.spells.insert(
        PARTY_BUFF,
        SpellEntry {
            id: PARTY_BUFF,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            attributes_ex3: ALWAYS_HIT,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_DAMAGE_DONE,
                    base_points: 10,
                    implicit_target_a: tgt::ENUM_UNITS_PARTY_WITHIN_CASTER_RANGE,
                    radius_index: RADIUS_INDEX,
                    dmg_multiplier: 1.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Raid-shape damage (Plague-Effect-like, 56).
    stores.spells.spells.insert(
        RAID_DMG,
        damage_spell(RAID_DMG, tgt::ENUM_UNITS_RAID_WITHIN_CASTER_RANGE, 0),
    );
    // Self-range hostile fill (36).
    stores.spells.spells.insert(
        SELF_RANGE,
        damage_spell(SELF_RANGE, tgt::ENUM_UNITS_ENEMY_WITHIN_CASTER_RANGE, 0),
    );
    // Single-select shapes.
    stores.spells.spells.insert(
        EXPLICIT_53,
        damage_spell(EXPLICIT_53, tgt::LOCATION_CASTER_TARGET_POSITION, 0),
    );
    stores.spells.spells.insert(
        EXPLICIT_38,
        damage_spell(EXPLICIT_38, tgt::UNIT_SCRIPT_NEAR_CASTER, 0),
    );
    // Rowless 38 twin (no script rows on purpose).
    stores.spells.spells.insert(
        ROWLESS_38,
        damage_spell(ROWLESS_38, tgt::UNIT_SCRIPT_NEAR_CASTER, 0),
    );
    // 46 twin with one listed row; rowless 46 probe.
    stores.spells.spells.insert(
        EXPLICIT_46,
        damage_spell(EXPLICIT_46, tgt::LOCATION_SCRIPT_NEAR_CASTER, 0),
    );
    stores.spells.spells.insert(
        ROWLESS_46,
        damage_spell(ROWLESS_46, tgt::LOCATION_SCRIPT_NEAR_CASTER, 0),
    );
    // Database-dest B-combo (17,16), instant.
    stores.spells.spells.insert(
        BREATH_COMBO,
        SpellEntry {
            speed: 0.0,
            ..damage_spell(
                BREATH_COMBO,
                tgt::LOCATION_DATABASE,
                tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC,
            )
        },
    );
    // EXPLICIT_38 carries one listed script row
    // (entry-match validation itself stays deferred).
    stores.spell_script_targets = SpellScriptTargets::from_entries_for_tests(vec![
        (
            SCRIPT_DEST,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: LISTED,
                condition_id: 0,
                inverse_effect_mask: 0,
            },
        ),
        (
            EXPLICIT_38,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: LISTED,
                condition_id: 0,
                inverse_effect_mask: 0,
            },
        ),
        (
            EXPLICIT_46,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: LISTED,
                condition_id: 0,
                inverse_effect_mask: 0,
            },
        ),
    ]);
    // Oracle-empty shape (63).
    stores.spells.spells.insert(
        NOFILL_63,
        damage_spell(NOFILL_63, tgt::LOCATION_UNIT_POSITION, 0),
    );
    // Projectile nuke (speed 24 yd/s) + fire-school
    // reflectable nuke (matches the school mask on
    // the reflect holder below).
    stores.spells.spells.insert(
        PROJECTILE,
        SpellEntry {
            speed: 24.0,
            ..damage_spell(PROJECTILE, tgt::UNIT_ENEMY, 0)
        },
    );
    stores.spells.spells.insert(
        REFLECT_NUKE,
        SpellEntry {
            speed: 24.0,
            ..fire_spell(REFLECT_NUKE, tgt::UNIT_ENEMY, 0)
        },
    );
    // Creature templates for the shape dummies.
    for entry in [LISTED, UNLISTED] {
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
    // Beast spawn row for the corpse tests.
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(
        stores
            .creature_templates
            .iter()
            .map(|(_, info)| info.clone())
            .chain(std::iter::once(CreatureInfo {
                entry: BEAST_ENTRY,
                name: "S9cbeast".into(),
                display_id: [100, 0, 0, 0],
                display_probability: [100, 0, 0, 0],
                display_total_probability: 100,
                ..Default::default()
            }))
            .collect(),
    );
    let mut spawn = CreatureSpawn::default();
    spawn.creature_id[0] = BEAST_ENTRY;
    spawn.spawntimesecsmin = 3600;
    spawn.spawntimesecsmax = 3600;
    spawn.position = WorldLocation {
        map_id: 0,
        x: -8948.0,
        y: -130.0,
        z: 83.5,
        o: 0.0,
    };
    stores.spawns = SpawnData::from_creatures_for_tests(vec![(BEAST_SPAWN, spawn)]);
    stores
}

struct Fixture {
    map: Map,
    caster: ObjectGuid,
    ally: ObjectGuid,
    stranger: ObjectGuid,
}

fn setup(seed: u64) -> (Fixture, Arc<WorldStores>) {
    let infos = test_infos();
    let stores = Arc::new(s9c_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let caster = materialize(7, &infos).unit.guid();
    let ally = materialize(8, &infos).unit.guid();
    let stranger = materialize(9, &infos).unit.guid();
    for player in [
        materialize(7, &infos),
        materialize(8, &infos),
        materialize(9, &infos),
    ] {
        map.add_player(
            player,
            &mangos_world_data::spawn_support::RespawnTimes::default(),
            1_800_000_000,
            0,
        );
    }
    let _ = map.drain_events();
    (
        Fixture {
            map,
            caster,
            ally,
            stranger,
        },
        stores,
    )
}

fn summon_at(map: &mut Map, entry: u32, x: f32, y: f32) -> ObjectGuid {
    map.summon_creature(
        entry,
        Position::new(x, y, 83.5, 0.0),
        ObjectGuid::EMPTY,
        0,
        0,
    )
    .expect("summon stand-in")
}

fn health(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

fn cast_options() -> CastOptions {
    CastOptions {
        triggered: false,
        triggered_by_aura: false,
        skip_known: true,
        cast_item: None,
        custom_base_points: [None; 3],
        triggered_by_aura_spell: 0,
        triggered_by_spell: 0,
    }
}

fn triggered_options() -> CastOptions {
    CastOptions {
        triggered: true,
        ..cast_options()
    }
}

#[test]
fn dest_combo_unit_tick_hits_enemies_not_caster() {
    // (18,16) Hellfire-Effect regression (`Spell.cpp:479-498`):
    // a triggered tick at a unit victim fills enemies
    // around that victim; the caster takes nothing.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(11);
    let victim = summon_at(&mut map, LISTED, -8946.0, -130.0);
    let near = summon_at(&mut map, UNLISTED, -8944.0, -130.0);
    let far = summon_at(&mut map, UNLISTED, -8900.0, -130.0);
    let caster_hp = health(&map, caster);
    let (victim_hp, near_hp, far_hp) =
        (health(&map, victim), health(&map, near), health(&map, far));
    let outcome = map.cast_spell(
        caster,
        DEST_COMBO,
        CastTarget::Unit(victim),
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "combo tick starts");
    assert!(health(&map, victim) < victim_hp, "victim takes the tick");
    assert!(health(&map, near) < near_hp, "nearby enemy takes the tick");
    assert_eq!(health(&map, far), far_hp, "out-of-radius enemy untouched");
    assert_eq!(health(&map, caster), caster_hp, "caster takes nothing");
}

#[test]
fn dest_combo_dest_cast_hits_area() {
    // Player-style (18,16) cast at a ground dest: the
    // B fill centers on the dest point.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(12);
    let victim = summon_at(&mut map, LISTED, -8940.0, -130.0);
    let victim_hp = health(&map, victim);
    let dest = Position::new(-8940.0, -130.0, 83.5, 0.0);
    let outcome = map.cast_spell(caster, DEST_COMBO, CastTarget::Dest(dest), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "dest cast starts");
    assert!(
        health(&map, victim) < victim_hp,
        "enemy at dest takes the hit"
    );
}

#[test]
fn cone_54_matches_cone_24_shape() {
    // `Spell.cpp:2710`: cone-54 shares the cone fill.
    // Caster faces +X; the ahead dummy is inside the
    // 60-degree data cone, the behind dummy outside.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(13);
    let ahead = summon_at(&mut map, LISTED, -8943.0, -130.0);
    let behind = summon_at(&mut map, UNLISTED, -8953.0, -130.0);
    let (ahead_hp, behind_hp) = (health(&map, ahead), health(&map, behind));
    let outcome = map.cast_spell(caster, CONE_54, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started, "cone cast starts");
    assert!(health(&map, ahead) < ahead_hp, "ahead dummy takes the cone");
    assert_eq!(health(&map, behind), behind_hp, "behind dummy untouched");
}

#[test]
fn script_aoe_dest_filters_bounds_and_drops_caster() {
    // `Spell.cpp:2495`: dest-center script AoE keeps
    // listed entries, drops the caster, and passes
    // unlisted units only with rows (here: filtered).
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(14);
    let listed = summon_at(&mut map, LISTED, -8944.0, -128.0);
    let unlisted = summon_at(&mut map, UNLISTED, -8944.0, -132.0);
    let dest = Position::new(-8944.0, -130.0, 83.5, 0.0);
    let caster_hp = health(&map, caster);
    let (listed_hp, unlisted_hp) = (health(&map, listed), health(&map, unlisted));
    let outcome = map.cast_spell(caster, SCRIPT_DEST, CastTarget::Dest(dest), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "script AoE starts");
    assert!(
        health(&map, listed) < listed_hp,
        "listed entry takes the hit"
    );
    assert_eq!(
        health(&map, unlisted),
        unlisted_hp,
        "unlisted entry filtered out"
    );
    assert_eq!(
        health(&map, caster),
        caster_hp,
        "caster dropped from the fill"
    );
}

#[test]
fn party_fill_buffs_group_not_bystanders() {
    // `Spell.cpp:2625`: grouped members gain the aura;
    // solo casts keep the caster-only result and
    // bystanders gain nothing either way.
    let (
        Fixture {
            mut map,
            caster,
            ally,
            stranger,
        },
        _,
    ) = setup(15);
    let outcome = map.cast_spell(caster, PARTY_BUFF, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started, "solo buff starts");
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == PARTY_BUFF),
        "solo caster keeps the aura"
    );
    assert!(
        map.aura_holders(ally)
            .iter()
            .all(|h| h.spell_id != PARTY_BUFF),
        "ungrouped ally gains nothing"
    );
    map.player_mut(caster).expect("caster").group_id = Some(42);
    map.player_mut(ally).expect("ally").group_id = Some(42);
    let outcome = map.cast_spell(caster, PARTY_BUFF, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started, "grouped buff starts");
    assert!(
        map.aura_holders(ally)
            .iter()
            .any(|h| h.spell_id == PARTY_BUFF),
        "group member gains the aura"
    );
    assert!(
        map.aura_holders(stranger)
            .iter()
            .all(|h| h.spell_id != PARTY_BUFF),
        "bystander gains nothing"
    );
}

#[test]
fn raid_fill_excludes_caster() {
    // `Spell.cpp:2631` (`withcaster == false`): the
    // raid shape hits members in radius but never its
    // own caster (Plague-Effect parity).
    let (
        Fixture {
            mut map,
            caster,
            ally,
            ..
        },
        _,
    ) = setup(16);
    map.player_mut(caster).expect("caster").group_id = Some(43);
    map.player_mut(ally).expect("ally").group_id = Some(43);
    let caster_hp = health(&map, caster);
    let outcome = map.cast_spell(caster, RAID_DMG, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started, "raid cast starts");
    assert!(health(&map, ally) < 100, "group member takes the hit");
    assert_eq!(
        health(&map, caster),
        caster_hp,
        "caster excluded from the raid fill"
    );
}

#[test]
fn enemy_within_caster_range_hits_hostiles() {
    // `Spell.cpp:2647`: hostiles around the caster.
    let (
        Fixture {
            mut map,
            caster,
            ally,
            ..
        },
        _,
    ) = setup(17);
    let enemy = summon_at(&mut map, LISTED, -8946.0, -130.0);
    let ally_hp = health(&map, ally);
    let enemy_hp = health(&map, enemy);
    let outcome = map.cast_spell(caster, SELF_RANGE, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started, "self-range cast starts");
    assert!(
        health(&map, enemy) < enemy_hp,
        "hostile in range takes the hit"
    );
    assert_eq!(health(&map, ally), ally_hp, "fellow player untouched");
}

#[test]
fn single_select_53_takes_explicit_target() {
    // `Spell.cpp:3013`: the unit target rides, never
    // the caster (Onyxia-Fireball parity).
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(18);
    let victim = summon_at(&mut map, LISTED, -8946.0, -130.0);
    let caster_hp = health(&map, caster);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(
        caster,
        EXPLICIT_53,
        CastTarget::Unit(victim),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "53 cast starts");
    assert!(
        health(&map, victim) < victim_hp,
        "explicit target takes the hit"
    );
    assert_eq!(health(&map, caster), caster_hp, "caster untouched");
}

#[test]
fn single_select_38_fails_closed_without_rows() {
    // `CheckScriptTargeting` (`Spell.cpp:650-665`,
    // cast fails `:2936-2943`): a 38 cast with no
    // script rows fails instead of hitting the
    // caster fallback.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(19);
    let victim = summon_at(&mut map, LISTED, -8946.0, -130.0);
    let caster_hp = health(&map, caster);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(caster, ROWLESS_38, CastTarget::Unit(victim), cast_options());
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS),
        "rowless 38 fails closed"
    );
    assert_eq!(health(&map, victim), victim_hp, "victim untouched");
    assert_eq!(health(&map, caster), caster_hp, "caster untouched");
}

#[test]
fn database_combo_fills_around_victim() {
    // (17,16) Breath shape (`Spell.cpp:546-553`): like
    // the (18,16) combo, the B area fills around the
    // trigger victim.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(26);
    let victim = summon_at(&mut map, LISTED, -8946.0, -130.0);
    let near = summon_at(&mut map, UNLISTED, -8944.0, -130.0);
    let (victim_hp, near_hp) = (health(&map, victim), health(&map, near));
    let outcome = map.cast_spell(
        caster,
        BREATH_COMBO,
        CastTarget::Unit(victim),
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "breath tick starts");
    assert!(health(&map, victim) < victim_hp, "victim takes the tick");
    assert!(health(&map, near) < near_hp, "nearby enemy takes the tick");
}

#[test]
fn single_select_38_takes_explicit_target() {
    // `Spell.cpp:2932` with rows present: the
    // single-select shape resolves to the explicit
    // unit target instead of the caster fallback
    // (entry-match + radius validated, S9d).
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(27);
    let victim = summon_at(&mut map, LISTED, -8946.0, -130.0);
    let caster_hp = health(&map, caster);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(
        caster,
        EXPLICIT_38,
        CastTarget::Unit(victim),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "38 cast starts");
    assert!(
        health(&map, victim) < victim_hp,
        "explicit target takes the hit"
    );
    assert_eq!(health(&map, caster), caster_hp, "caster untouched");
}

#[test]
fn no_fill_shapes_push_nothing() {
    // Oracle-empty shapes (`FillTargetMap` has no case
    // for 58/59/62/19/11; 63 sets only the dest):
    // nobody takes the hit.
    let (
        Fixture {
            mut map,
            caster,
            ally,
            ..
        },
        _,
    ) = setup(20);
    let victim = summon_at(&mut map, LISTED, -8946.0, -130.0);
    let caster_hp = health(&map, caster);
    let ally_hp = health(&map, ally);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(caster, NOFILL_63, CastTarget::Unit(victim), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "63 cast starts");
    assert_eq!(health(&map, victim), victim_hp, "unit target takes nothing");
    assert_eq!(health(&map, caster), caster_hp, "caster takes nothing");
    assert_eq!(health(&map, ally), ally_hp, "ally takes nothing");
}

#[test]
fn delayed_hit_revalidates_immunity_at_landing() {
    // `CheckAtDelay` (`Spell.cpp:1158`): school
    // immunity gained mid-flight converts the
    // projectile hit to a miss. Same seed without the
    // mid-flight aura lands, proving the launch hit.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(21);
    let victim = summon_at(&mut map, LISTED, -8924.0, -130.0);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(caster, PROJECTILE, CastTarget::Unit(victim), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "projectile starts");
    push_immunity(&mut map, victim, caster);
    map.update_casts(3_000);
    assert_eq!(
        health(&map, victim),
        victim_hp,
        "immune-at-landing victim takes nothing"
    );
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(21);
    let victim = summon_at(&mut map, LISTED, -8924.0, -130.0);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(caster, PROJECTILE, CastTarget::Unit(victim), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "control projectile starts");
    map.update_casts(3_000);
    assert!(
        health(&map, victim) < victim_hp,
        "control victim takes the hit"
    );
}

/// School-immunity holder (no spellmod semantics):
/// `misc_value` carries the school mask the
/// `immune_entries` op-4 arm reads.
fn push_immunity(map: &mut Map, owner: ObjectGuid, caster: ObjectGuid) {
    use mangos_entities::aura::{AuraEffectState, AuraHolder};
    let mut holder = AuraHolder::new(92_099, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::SCHOOL_IMMUNITY,
        amount: 1,
        base_points: 1,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: 1,
        mod_charges: 0,
    });
    map.unit_base_mut(owner)
        .expect("owner base")
        .auras
        .push(holder);
}

#[test]
fn delayed_hit_revalidates_evade_at_landing() {
    // `CheckAtDelay` evade arm (`Spell.cpp:1180`): a
    // victim that enters evade mid-flight takes
    // nothing; the control lands.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(22);
    let victim = summon_at(&mut map, LISTED, -8924.0, -130.0);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(caster, PROJECTILE, CastTarget::Unit(victim), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "projectile starts");
    map.enter_evade_mode(victim);
    assert!(map.is_in_evade_mode(victim), "victim evades");
    map.update_casts(3_000);
    assert_eq!(
        health(&map, victim),
        victim_hp,
        "evading victim takes nothing"
    );
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(22);
    let victim = summon_at(&mut map, LISTED, -8924.0, -130.0);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(caster, PROJECTILE, CastTarget::Unit(victim), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "control projectile starts");
    map.update_casts(3_000);
    assert!(
        health(&map, victim) < victim_hp,
        "control victim takes the hit"
    );
}

#[test]
fn reflected_projectile_takes_return_flight() {
    // `Spell.cpp:1140-1141`: a reflected projectile
    // adds half the outbound flight again. At 24 yd
    // and speed 24 the outbound leg is 1000 ms and the
    // return lands at 1500 ms — still airborne at
    // 1000 ms, landed at 2000 ms.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(23);
    let victim = summon_at(&mut map, LISTED, -8924.0, -130.0);
    let victim_hp = health(&map, victim);
    push_reflect(&mut map, victim, caster);
    let caster_hp = health(&map, caster);
    let outcome = map.cast_spell(
        caster,
        REFLECT_NUKE,
        CastTarget::Unit(victim),
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "reflectable nuke starts");
    map.update_casts(1_000);
    assert_eq!(
        health(&map, caster),
        caster_hp,
        "return leg still airborne at 1000 ms"
    );
    assert_eq!(
        health(&map, victim),
        victim_hp,
        "reflected victim takes nothing"
    );
    map.update_casts(1_000);
    assert!(
        health(&map, caster) < caster_hp,
        "reflected hit lands on the return leg"
    );
}

/// Full-chance fire-school reflect holder.
fn push_reflect(map: &mut Map, owner: ObjectGuid, caster: ObjectGuid) {
    use mangos_entities::aura::{AuraEffectState, AuraHolder};
    let mut holder = AuraHolder::new(92_098, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: 74, // SPELL_AURA_REFLECT_SPELLS_SCHOOL
        amount: 100,
        base_points: 100,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: 1 << school::FIRE,
        mod_charges: 0,
    });
    map.unit_base_mut(owner)
        .expect("owner base")
        .auras
        .push(holder);
}

fn fire_spell(id: u32, a: u32, b: u32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        school: school::FIRE,
        attributes_ex3: ALWAYS_HIT,
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                base_points: 100,
                implicit_target_a: a,
                implicit_target_b: b,
                radius_index: RADIUS_INDEX,
                dmg_multiplier: 1.0,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[test]
fn corpse_decay_timer_seeded_and_expires() {
    // `SetDeathState` (`Creature.cpp:2113-2120`):
    // the kill seeds the rank-based decay timer and
    // promotes the corpse; expiry clears the corpse
    // (state `DEAD` + loot gone) ahead of respawn.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(24);
    let beast = map
        .spawn_creature(BEAST_SPAWN, &RespawnTimes::default())
        .expect("spawn beast");
    map.kill_unit(beast, Some(caster));
    let creature = map.creatures.get(&beast).expect("creature");
    assert_eq!(
        creature.unit.death_state,
        DeathState::Corpse,
        "corpse state set"
    );
    assert_eq!(
        creature.corpse_decay_timer, 300_000,
        "normal-rank 300 s decay seeded"
    );
    map.update_corpse_decay(300_001);
    assert_eq!(
        map.creatures
            .get(&beast)
            .expect("creature")
            .unit
            .death_state,
        DeathState::Dead,
        "expiry clears the corpse"
    );
    assert!(
        !map.loots.contains_key(&beast),
        "expiry clears unlooted loot"
    );
}

#[test]
fn looted_corpse_decay_accelerates() {
    // `AllLootRemovedFromCorpse`
    // (`Creature.cpp:3207-3245`): releasing a fully
    // looted window cuts the timer to a third of the
    // spawn's respawn delay (default rate 0.0 arm).
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(25);
    let beast = map
        .spawn_creature(BEAST_SPAWN, &RespawnTimes::default())
        .expect("spawn beast");
    map.kill_unit(beast, Some(caster));
    assert_eq!(
        map.creatures
            .get(&beast)
            .expect("creature")
            .corpse_decay_timer,
        300_000,
        "decay seeded"
    );
    map.loots.insert(beast, LootState::default());
    assert!(
        map.loots.get(&beast).expect("loot").is_looted(),
        "window fully looted"
    );
    map.player_loot_guid.insert(caster, beast);
    map.handle_loot_release(caster);
    assert_eq!(
        map.creatures
            .get(&beast)
            .expect("creature")
            .corpse_decay_timer,
        1_200_000,
        "looted release cuts the timer to respawn/3"
    );
}

#[test]
fn single_select_38_rejects_wrong_entry() {
    // `Spell.cpp:715`: the explicit target's entry must
    // match a row — an unlisted unit in radius takes no
    // hit (check still starts: rows exist).
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(28);
    let victim = summon_at(&mut map, UNLISTED, -8945.0, -130.0);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(
        caster,
        EXPLICIT_38,
        CastTarget::Unit(victim),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "38 cast starts");
    assert_eq!(health(&map, victim), victim_hp, "wrong entry untouched");
}

#[test]
fn single_select_38_out_of_radius_dropped() {
    // `Spell.cpp:729`: an explicit target outside the
    // effect radius takes no hit even with a matching
    // entry (check range still passes at 48 < 100).
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(29);
    let victim = summon_at(&mut map, LISTED, -8900.0, -130.0);
    let victim_hp = health(&map, victim);
    let outcome = map.cast_spell(
        caster,
        EXPLICIT_38,
        CastTarget::Unit(victim),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "38 cast starts");
    assert_eq!(health(&map, victim), victim_hp, "out-of-radius untouched");
}

#[test]
fn location_46_rowless_fails_closed() {
    // `CheckScriptTargeting` (`Spell.cpp:650-665`): a 46
    // cast with no script rows fails instead of hitting
    // the caster fallback.
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(30);
    let outcome = map.cast_spell(caster, ROWLESS_46, CastTarget::SelfCast, cast_options());
    assert_eq!(
        outcome,
        CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS),
        "rowless 46 fails closed"
    );
}

#[test]
fn location_46_hits_nearest_listed() {
    // `Spell.cpp:2932-2943`: with rows, a targetless 46
    // cast resolves the nearest row creature (listed at
    // 2yd wins over unlisted at 3yd).
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
    ) = setup(31);
    let listed = summon_at(&mut map, LISTED, -8946.0, -130.0);
    let unlisted = summon_at(&mut map, UNLISTED, -8945.0, -130.0);
    let (listed_hp, unlisted_hp) = (health(&map, listed), health(&map, unlisted));
    let outcome = map.cast_spell(caster, EXPLICIT_46, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started, "46 cast starts");
    assert!(
        health(&map, listed) < listed_hp,
        "nearest listed takes the hit"
    );
    assert_eq!(
        health(&map, unlisted),
        unlisted_hp,
        "farther unlisted untouched"
    );
}
