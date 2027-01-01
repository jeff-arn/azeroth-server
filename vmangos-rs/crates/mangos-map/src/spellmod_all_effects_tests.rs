//! `SPELLMOD_ALL_EFFECTS` central application and direct-heal crit
//! (spell crit check).
//!
//! Failing-first for JEF-38: dead Improved-X effect
//! deltas (Moonfire, Drain Life, Curse of Agony,
//! Bloodrage, Blessing of Wisdom, Seal of Righteousness)
//! plus dead Improved Regrowth heal crits.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, effect, spellmod};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{CastOptions, CastTarget};
use crate::stores::WorldStores;

/// Talent-stand-in aura source: `ADD_PCT_MODIFIER`.
const MOD_SPELL: u32 = 90001;
/// Matching-family direct damage.
const DMG_SPELL: u32 = 90002;
/// Other-family direct damage (must not match).
const OFF_SPELL: u32 = 90003;
/// Matching-family direct heal.
const HEAL_SPELL: u32 = 90004;
/// Crit-stand-in aura source: `ADD_FLAT_MODIFIER`.
const CRIT_MOD_SPELL: u32 = 90005;
/// Cant-crit direct heal (`EX2_CANT_CRIT`).
const NOCRIT_HEAL_SPELL: u32 = 90006;

const FAMILY: u32 = 8;
const MASK: u64 = 0x1;
const BASE_BP: i32 = 99;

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

fn mod_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    // Talent stand-in: `ADD_PCT_MODIFIER` source whose
    // family mask matches `DMG_SPELL`/`HEAL_SPELL`.
    stores.spells.spells.insert(
        MOD_SPELL,
        SpellEntry {
            id: MOD_SPELL,
            spell_family_name: FAMILY,
            effects: [
                SpellEffectData {
                    item_type: MASK,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Matching-family direct damage, flat base.
    stores.spells.spells.insert(
        DMG_SPELL,
        SpellEntry {
            id: DMG_SPELL,
            dmg_class: 1,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    base_points: BASE_BP,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Other-family direct damage: must not match.
    stores.spells.spells.insert(
        OFF_SPELL,
        SpellEntry {
            id: OFF_SPELL,
            dmg_class: 1,
            spell_family_name: FAMILY + 1,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    base_points: BASE_BP,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    insert_heal_spells(&mut stores);
    // Crit stand-in aura source.
    stores.spells.spells.insert(
        CRIT_MOD_SPELL,
        SpellEntry {
            id: CRIT_MOD_SPELL,
            spell_family_name: FAMILY,
            effects: [
                SpellEffectData {
                    item_type: MASK,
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

/// Matching-family direct heals (plain + `CANT_CRIT`
/// gate variant), split out to keep `mod_stores` short.
fn insert_heal_spells(stores: &mut WorldStores) {
    // Matching-family direct heal, flat base.
    stores.spells.spells.insert(
        HEAL_SPELL,
        SpellEntry {
            id: HEAL_SPELL,
            dmg_class: 1,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::HEAL,
                    base_points: BASE_BP,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Cant-crit variant of the direct heal (cant-crit attribute
    // gate).
    stores.spells.spells.insert(
        NOCRIT_HEAL_SPELL,
        SpellEntry {
            id: NOCRIT_HEAL_SPELL,
            dmg_class: 1,
            attributes_ex2: 0x2000_0000,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::HEAL,
                    base_points: BASE_BP,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
}

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Mod{guid}"),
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

fn test_map(seed: u64) -> (Map, Arc<WorldStores>, ObjectGuid, ObjectGuid) {
    let infos = test_infos();
    let stores = Arc::new(mod_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let player = materialize(7, &infos);
    let caster = player.unit.guid();
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(player, &respawns, 1_800_000_000, 0);
    let second = materialize(8, &infos);
    let victim = second.unit.guid();
    map.add_player(second, &respawns, 1_800_000_000, 0);
    let _ = map.drain_events();
    (map, stores, caster, victim)
}

/// Directly-applied talent-stand-in holder: permanent
/// `+15%` `ALL_EFFECTS` pct mod.
#[allow(clippy::cast_possible_wrap)] // small spellmod consts fit i32.
fn push_all_mod(map: &mut Map, caster: ObjectGuid, charges: i32) {
    let mut holder = AuraHolder::new(MOD_SPELL, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::ADD_PCT_MODIFIER,
        amount: 15,
        base_points: 14,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spellmod::ALL_EFFECTS as i32,
        mod_charges: charges,
    });
    map.unit_base_mut(caster)
        .expect("caster base")
        .auras
        .push(holder);
}

#[allow(clippy::cast_possible_wrap)] // small spellmod consts fit i32.
fn push_crit_mod(map: &mut Map, caster: ObjectGuid, amount: i32) {
    // Flat crit mods (add-flat-modifier aura, e.g. Improved
    // Flamestrike/Regrowth) add percentage points, unlike pct mods
    // which scale the base relatively.
    let mut holder = AuraHolder::new(CRIT_MOD_SPELL, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::ADD_FLAT_MODIFIER,
        amount,
        base_points: amount - 1,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: spellmod::CRITICAL_CHANCE as i32,
        mod_charges: 0,
    });
    map.unit_base_mut(caster)
        .expect("caster base")
        .auras
        .push(holder);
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

fn health_of(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

/// Plant a production-shape int-word intellect and refresh the
/// maintained spell-crit store (the production refresh
/// equivalent): without a positive base, pct mods skip
/// (`base == 0.0` guard) and the roll can never crit.
fn set_intellect(map: &mut Map, guid: ObjectGuid, value: u32) {
    let base = map.unit_base_mut(guid).expect("caster base");
    base.world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_FIELD_STAT0 + 3, value);
    map.unit_base_mut(guid)
        .expect("caster base")
        .update_all_spell_crit_chances();
}

#[test]
fn all_effects_scales_effect_value_with_caster() {
    let (mut map, stores, caster, _) = test_map(11);
    let spell = stores.spells.get(DMG_SPELL).expect("dmg spell").clone();
    let plain = map.effect_value_bp(&spell, 0, 60, None, None, None);
    push_all_mod(&mut map, caster, 0);
    let mut applied = Vec::new();
    let modded = map.effect_value_bp(&spell, 0, 60, None, Some(caster), Some(&mut applied));
    assert!(
        (modded - plain * 1.15).abs() < 0.01,
        "ALL_EFFECTS +15% must scale the effect value: plain={plain} modded={modded}"
    );
    // Permanent (chargeless) mods apply without tracking: the
    // applied list only records charge-dropping mods for the
    // exhausted-holder cleanup.
    assert!(applied.is_empty(), "permanent mods are not tracked");
}

#[test]
fn all_effects_skipped_without_caster() {
    let (mut map, stores, _, _) = test_map(12);
    let spell = stores.spells.get(DMG_SPELL).expect("dmg spell").clone();
    let plain = map.effect_value_bp(&spell, 0, 60, None, None, None);
    // `effect_value` is the target-only path (null unit).
    let via_target_path = map.effect_value(&spell, 0, 60);
    assert!(
        (via_target_path - plain).abs() < 0.0001,
        "target-only paths must agree: {via_target_path} vs {plain}"
    );
}

#[test]
fn all_effects_ignores_family_mismatch() {
    let (mut map, stores, caster, _) = test_map(13);
    push_all_mod(&mut map, caster, 0);
    let spell = stores.spells.get(OFF_SPELL).expect("off spell").clone();
    let plain = map.effect_value_bp(&spell, 0, 60, None, None, None);
    let mut applied = Vec::new();
    let modded = map.effect_value_bp(&spell, 0, 60, None, Some(caster), Some(&mut applied));
    assert!(
        (modded - plain).abs() < 0.0001,
        "family mismatch must not scale: {modded} vs {plain}"
    );
    assert!(applied.is_empty(), "no mod may record");
}

#[test]
fn all_effects_ignores_non_player_caster() {
    let (mut map, stores, caster, _) = test_map(14);
    push_all_mod(&mut map, caster, 0);
    // Pet/creature casters have no spell-mod owner (the owner lookup
    // returns null for non-players, and pets are not modeled here).
    let outsider = ObjectGuid::from_raw(0x00F0_0000_0000_1234);
    let spell = stores.spells.get(DMG_SPELL).expect("dmg spell").clone();
    let plain = map.effect_value_bp(&spell, 0, 60, None, None, None);
    let mut applied = Vec::new();
    let modded = map.effect_value_bp(&spell, 0, 60, None, Some(outsider), Some(&mut applied));
    assert!(
        (modded - plain).abs() < 0.0001,
        "non-player caster must not scale: {modded} vs {plain}"
    );
    assert!(applied.is_empty(), "no mod may record");
}

#[test]
fn all_effects_charge_consumes_once() {
    let (mut map, stores, caster, _) = test_map(15);
    // Amplify-Curse-shaped single charge.
    push_all_mod(&mut map, caster, 1);
    let spell = stores.spells.get(DMG_SPELL).expect("dmg spell").clone();
    let plain = map.effect_value_bp(&spell, 0, 60, None, None, None);
    let mut first = Vec::new();
    let modded = map.effect_value_bp(&spell, 0, 60, None, Some(caster), Some(&mut first));
    assert!(
        (modded - plain * 1.15).abs() < 0.01,
        "charged mod must apply on its cast"
    );
    assert_eq!(first, vec![(MOD_SPELL, 0)], "charge drop must record");
    let mut second = Vec::new();
    let spent = map.effect_value_bp(&spell, 0, 60, None, Some(caster), Some(&mut second));
    assert!(
        (spent - plain).abs() < 0.0001,
        "consumed charge must not apply again: {spent} vs {plain}"
    );
    assert!(second.is_empty(), "no mod may record twice");
}

#[test]
fn heal_crit_scales_with_overwhelming_chance() {
    let (mut map, _, caster, _) = test_map(16);
    set_intellect(&mut map, caster, 300);
    // Overwhelming crit chance: every roll crits regardless
    // of the seeded RNG stream.
    push_crit_mod(&mut map, caster, 10_000);
    let base = map.unit_base_mut(caster).expect("caster base");
    base.set_max_health(1000);
    base.set_health(10);
    map.cast_spell(caster, HEAL_SPELL, CastTarget::SelfCast, cast_options());
    let _ = map.drain_events();
    let gain = health_of(&map, caster) - 10;
    // Base 99 x1.5 = 148.5, dithered to 148|149.
    assert!(
        (148..=149).contains(&gain),
        "crit heal must land x1.5: gain={gain}"
    );
}

#[test]
fn crit_chance_carries_matching_pct_mod() {
    let (mut map, stores, caster, victim) = test_map(18);
    set_intellect(&mut map, caster, 300);
    let spell = stores.spells.get(DMG_SPELL).expect("dmg spell").clone();
    let mut no_mods = Vec::new();
    let base = map.spell_crit_percent(caster, victim, &spell, Some(&mut no_mods));
    push_crit_mod(&mut map, caster, 14);
    let mut applied = Vec::new();
    let modded = map.spell_crit_percent(caster, victim, &spell, Some(&mut applied));
    assert!(
        (modded - base - 14.0).abs() < 0.01,
        "CRITICAL_CHANCE +14 flat must add 14pp: base={base} modded={modded}"
    );
    assert!(applied.is_empty(), "permanent mods are not tracked");
}

#[test]
fn heal_cant_crit_blocks_bonus() {
    let (mut map, _, caster, _) = test_map(17);
    push_crit_mod(&mut map, caster, 10_000);
    let base = map.unit_base_mut(caster).expect("caster base");
    base.set_max_health(1000);
    base.set_health(10);
    // Same heal flagged `CANT_CRIT`: the bonus gate must hold
    // even with overwhelming crit chance.
    map.cast_spell(
        caster,
        NOCRIT_HEAL_SPELL,
        CastTarget::SelfCast,
        cast_options(),
    );
    let _ = map.drain_events();
    let gain = health_of(&map, caster) - 10;
    assert_eq!(gain, 99, "cant-crit heal must land the flat base");
}
