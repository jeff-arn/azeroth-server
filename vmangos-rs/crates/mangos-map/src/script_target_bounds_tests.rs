//! `spell_script_target` bounds in target collection (JEF-25,
//! fork `Spell.cpp:2447-2494`
//! `TARGET_ENUM_UNITS_SCRIPT_AOE_AT_SRC_LOC`): when the spell
//! has bounds rows, the script-AoE fill keeps only candidates
//! whose entry matches an unmasked row (first match wins,
//! `CanNotHitWithSpellEffect` skips masked rows, GO-type rows
//! never validate a unit); with no rows the area list passes
//! through untouched.
//!
//! Fork pins: `SpellMgr.cpp:1926` (`LoadSpellScriptTarget`)
//! plus the rows below, verbatim from the shipped DB.
//! Regression: the victim list ignored bounds entirely, so
//! unlisted entries were hit and masked effects still landed.
//!
//! Stand-ins use REAL row values:
//! - spell 32061 rows (`20230104112356_world.sql`): type
//!   `CREATURE` (1), entries 17690/17689/17696/17698, mask 0.
//! - spell 26373 rows (`20210727201033_world.sql`): type
//!   `CREATURE` (1), entries 15892/15891, mask 1 (bit 0 set,
//!   so effect 0 must skip them).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{dmg_class, effect, target};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use mangos_world_data::spell_script_target::{SpellScriptTargetEntry, SpellScriptTargets};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

/// 32061 stand-in: script-AoE damage, bounds mask 0.
const BOUNDS_SPELL: u32 = 32061;
/// 26373 stand-in: script-AoE damage, bounds mask 1.
const MASKED_SPELL: u32 = 26373;
/// Shipped 32061 entries (kept).
const LISTED_A: u32 = 17_690;
/// Shipped 32061 entries (kept).
const LISTED_B: u32 = 17_689;
/// Not in any bounds row (dropped).
const UNLISTED: u32 = 44_551;
/// Shipped 26373 entries (masked out for effect 0).
const MASKED_A: u32 = 15_892;
/// Shipped 26373 entries (masked out for effect 0).
const MASKED_B: u32 = 15_891;
/// `SPELL_ATTR_EX3_ALWAYS_HIT` (`spells.rs:93`): private
/// there, so the value rides inline to keep the hit roll
/// deterministic.
const ALWAYS_HIT: u32 = 0x0004_0000;
/// Radius table index used by both stand-in spells.
const RADIUS_INDEX: u32 = 9;
/// Generous radius: every summoned dummy is in range.
const RADIUS: f32 = 30.0;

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

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Bounds{guid}"),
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

fn script_aoe_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        attributes_ex3: ALWAYS_HIT,
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: target::ENEMY_AOE_AT_SRC_LOC_SCRIPT,
                radius_index: RADIUS_INDEX,
                base_points: 9,
                dmg_multiplier: 1.0,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn bounds_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    for entry in [LISTED_A, LISTED_B, UNLISTED, MASKED_A, MASKED_B] {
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
        .spells
        .spells
        .insert(BOUNDS_SPELL, script_aoe_spell(BOUNDS_SPELL));
    stores
        .spells
        .spells
        .insert(MASKED_SPELL, script_aoe_spell(MASKED_SPELL));
    stores.spells.tables.radii.insert(RADIUS_INDEX, RADIUS);
    // Real shipped rows, verbatim values.
    stores.spell_script_targets = SpellScriptTargets::from_entries_for_tests(vec![
        (
            BOUNDS_SPELL,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: LISTED_A,
                condition_id: 0,
                inverse_effect_mask: 0,
            },
        ),
        (
            BOUNDS_SPELL,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: LISTED_B,
                condition_id: 0,
                inverse_effect_mask: 0,
            },
        ),
        (
            BOUNDS_SPELL,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: 17_696,
                condition_id: 0,
                inverse_effect_mask: 0,
            },
        ),
        (
            BOUNDS_SPELL,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: 17_698,
                condition_id: 0,
                inverse_effect_mask: 0,
            },
        ),
        (
            MASKED_SPELL,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: MASKED_A,
                condition_id: 0,
                inverse_effect_mask: 1,
            },
        ),
        (
            MASKED_SPELL,
            SpellScriptTargetEntry {
                target_type: 1,
                target_entry: MASKED_B,
                condition_id: 0,
                inverse_effect_mask: 1,
            },
        ),
    ]);
    stores
}

struct Fixture {
    map: Map,
    caster: ObjectGuid,
}

fn setup() -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(bounds_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(11),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    let caster = materialize(7, &infos).unit.guid();
    assert!(caster.is_player());
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    let _ = map.drain_events();
    Fixture { map, caster }
}

fn summon_at_caster(map: &mut Map, caster: ObjectGuid, entry: u32) -> ObjectGuid {
    let pos = map.unit_position(caster).expect("caster positioned");
    map.summon_creature(entry, pos, caster, 0, 0)
        .expect("summon dummy")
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

fn victim_health(map: &Map, victim: ObjectGuid) -> u32 {
    map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH)
}

#[test]
fn script_aoe_bounds_keep_listed_entries_only() {
    let Fixture { mut map, caster } = setup();
    let listed_a = summon_at_caster(&mut map, caster, LISTED_A);
    let listed_b = summon_at_caster(&mut map, caster, LISTED_B);
    let unlisted = summon_at_caster(&mut map, caster, UNLISTED);
    let before = (
        victim_health(&map, listed_a),
        victim_health(&map, listed_b),
        victim_health(&map, unlisted),
    );
    let outcome = map.cast_spell(caster, BOUNDS_SPELL, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started);
    // Listed entries survive the bounds filter and take damage.
    assert!(
        victim_health(&map, listed_a) < before.0,
        "listed entry {LISTED_A} must be hit through the bounds"
    );
    assert!(
        victim_health(&map, listed_b) < before.1,
        "listed entry {LISTED_B} must be hit through the bounds"
    );
    // No bounds row matches: the fork drops the candidate.
    assert_eq!(
        victim_health(&map, unlisted),
        before.2,
        "unlisted entry {UNLISTED} must survive the bounds filter"
    );
}

#[test]
fn script_aoe_bounds_effect_mask_skips_effect() {
    let Fixture { mut map, caster } = setup();
    let masked_a = summon_at_caster(&mut map, caster, MASKED_A);
    let masked_b = summon_at_caster(&mut map, caster, MASKED_B);
    let before = (victim_health(&map, masked_a), victim_health(&map, masked_b));
    let outcome = map.cast_spell(caster, MASKED_SPELL, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started);
    // Both rows carry bit 0 (`inverseEffectMask = 1`), so effect
    // 0 (`CanNotHitWithSpellEffect`) matches nothing.
    assert_eq!(
        victim_health(&map, masked_a),
        before.0,
        "masked entry {MASKED_A} must be skipped for effect 0"
    );
    assert_eq!(
        victim_health(&map, masked_b),
        before.1,
        "masked entry {MASKED_B} must be skipped for effect 0"
    );
}
