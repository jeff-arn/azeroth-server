//! S9b: remaining spell-mod ops + melee gates.
//!
//! Oracle cites: `SpellDefines.h:565` (op list),
//! `SpellCaster.cpp:321/375` (melee miss / hit
//! result), `SpellCaster.cpp:924/934/1017`
//! (effect value / speed / melee Done),
//! `Spell.cpp:911-929/971` (proc flags, wand),
//! `SpellEntry.cpp:431` (attack type),
//! `SpellAuras.cpp:6548/7913/5022` (charges /
//! activation time / attack power),
//! `SpellEffects.cpp:2477` (dispel resist).
//! Threat wiring and melee AP/weapon-fit live in
//! S9x2 (`s9x2_gap_tests`); the hit-aura weapon-fit
//! rename here (`melee_hit_auras_cut_miss`) follows
//! that wire-up.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, SkillRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, dmg_class, effect, proc_flag, school, spellmod};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};

use crate::procs::spell_proc_context;
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Mod-source family + affect mask shared by every
/// spell-mod stand-in.
const FAMILY: u32 = 8;
const MASK: u64 = 0x1;
/// Flat +10 `RESIST_MISS_CHANCE` source.
const MOD_MISS: u32 = 90_101;
/// Melee direct damage (family 8, holy).
const MELEE_SPELL: u32 = 90_102;
/// Magic direct damage (family 8, normal).
const MAGIC_SPELL: u32 = 90_103;
/// Ranged direct damage, always-hit (dodge gate).
const RANGED_SPELL: u32 = 90_104;
/// Always-hit melee (no-active-defense gate).
const MELEE_NO_DEFENSE: u32 = 90_105;
/// Charge-mod aura target (`proc_charges` 5).
const CHARGE_SPELL: u32 = 90_106;
/// Periodic aura target (amplitude 3000).
const PERIODIC_SPELL: u32 = 90_107;
/// Attack-power aura target (base 100).
const AP_SPELL: u32 = 90_108;
/// Slow aura target (base 100, for `SPEED` value).
const SLOW_SPELL: u32 = 90_109;
/// Dispellable magic aura.
const DISPELLABLE: u32 = 90_110;
/// Dispel effect (count 1, always-hit).
const DISPEL_SPELL: u32 = 90_111;
/// Flat +10 `DAMAGE` mod source (Done order check).
const MOD_DAMAGE: u32 = 90_112;
/// Life-tap check hook target (base cost 100).
const LIFE_TAP: u32 = 90_113;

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

fn test_load(guid: u32, level: u8) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S9b{guid}"),
            race: 1,
            class: 1,
            gender: 0,
            level,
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
        // Defense + unarmed at level-max, as creation seeds
        // with real data: the percentage cascade reads live
        // skill rows, and a skill-less 60 would floor every
        // avoidance/crit field at 0 via the (0 - max) deltas.
        skills: vec![
            SkillRow {
                skill: 95,
                value: u32::from(level) * 5,
                max: u32::from(level) * 5,
            },
            SkillRow {
                skill: 162,
                value: u32::from(level) * 5,
                max: u32::from(level) * 5,
            },
        ],
        mails: vec![],
        mailed_items: vec![],
        forgotten_skills: vec![],
        pets: Vec::new(),
    }
}

fn materialize(guid: u32, level: u8, infos: &PlayerInfos) -> Player {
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
    Player::materialize(test_load(guid, level), &inputs).expect("materialize")
}

/// Spell-mod stand-in source entry: family + mask
/// match the S9b target spells.
fn mod_entry(id: u32) -> SpellEntry {
    SpellEntry {
        id,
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
    }
}

/// Push a spell-mod stand-in holder: flat or pct mod
/// for `op`, unlimited charges.
#[allow(clippy::cast_possible_wrap)] // small spellmod consts fit i32.
fn push_mod(
    map: &mut Map,
    owner: ObjectGuid,
    caster: ObjectGuid,
    source_id: u32,
    op: u32,
    flat: bool,
    amount: i32,
) {
    let mut holder = AuraHolder::new(source_id, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: if flat {
            aura_type::ADD_FLAT_MODIFIER
        } else {
            aura_type::ADD_PCT_MODIFIER
        },
        amount,
        base_points: amount,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: op as i32,
        mod_charges: 0,
    });
    map.unit_base_mut(owner)
        .expect("owner base")
        .auras
        .push(holder);
}

/// Push a plain aura holder (no spellmod semantics).
#[allow(clippy::cast_possible_wrap)]
fn push_aura(
    map: &mut Map,
    owner: ObjectGuid,
    caster: ObjectGuid,
    aura_spell_id: u32,
    aura: u32,
    misc: i32,
    amount: i32,
) {
    let mut holder = AuraHolder::new(aura_spell_id, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura,
        amount,
        base_points: amount,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: misc,
        mod_charges: 0,
    });
    map.unit_base_mut(owner)
        .expect("owner base")
        .auras
        .push(holder);
}

#[allow(clippy::too_many_lines)] // one store-building fixture
fn s9b_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.spells.spells.insert(MOD_MISS, mod_entry(MOD_MISS));
    stores
        .spells
        .spells
        .insert(MOD_DAMAGE, mod_entry(MOD_DAMAGE));
    stores.spells.spells.insert(
        MELEE_SPELL,
        SpellEntry {
            id: MELEE_SPELL,
            dmg_class: dmg_class::MELEE,
            school: school::HOLY,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::WEAPON_DAMAGE,
                    base_points: 20,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    let mut no_defense = stores.spells.spells[&MELEE_SPELL].clone();
    no_defense.id = MELEE_NO_DEFENSE;
    // `SPELL_ATTR_NO_ACTIVE_DEFENSE`.
    no_defense.attributes = 0x0020_0000;
    stores.spells.spells.insert(MELEE_NO_DEFENSE, no_defense);
    let mut ranged = stores.spells.spells[&MELEE_SPELL].clone();
    ranged.id = RANGED_SPELL;
    ranged.dmg_class = dmg_class::RANGED;
    ranged.attributes_ex3 = 0x0004_0000;
    stores.spells.spells.insert(RANGED_SPELL, ranged);
    stores.spells.spells.insert(
        MAGIC_SPELL,
        SpellEntry {
            id: MAGIC_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    base_points: 100,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        CHARGE_SPELL,
        SpellEntry {
            id: CHARGE_SPELL,
            proc_charges: 5,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_DAMAGE_DONE,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        PERIODIC_SPELL,
        SpellEntry {
            id: PERIODIC_SPELL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::PERIODIC_DAMAGE,
                    amplitude: 3000,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        AP_SPELL,
        SpellEntry {
            id: AP_SPELL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_ATTACK_POWER,
                    base_points: 100,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        SLOW_SPELL,
        SpellEntry {
            id: SLOW_SPELL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_DECREASE_SPEED,
                    base_points: 100,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        DISPELLABLE,
        SpellEntry {
            id: DISPELLABLE,
            // Custom-negative: a debuff on the friendly
            // victim, so the dispel arm reaches it
            // (`SpellEffects.cpp:2477` arm skips positive
            // magic on friendlies). Family/mask match
            // the resist-dispel stand-in source.
            custom: 0x002,
            dispel: 1,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_DAMAGE_DONE,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        LIFE_TAP,
        SpellEntry {
            id: LIFE_TAP,
            script_name: "spell_warlock_life_tap".to_string(),
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::DUMMY,
                    implicit_target_a: 1,
                    base_points: 100,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        DISPEL_SPELL,
        SpellEntry {
            id: DISPEL_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::HOLY,
            attributes_ex3: 0x0004_0000,
            effects: [
                SpellEffectData {
                    effect: effect::DISPEL,
                    implicit_target_a: 25,
                    misc_value: 7,
                    base_points: 1,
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

struct Fixture {
    map: Map,
    stores: Arc<WorldStores>,
    caster: ObjectGuid,
    victim: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s9b_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let caster = materialize(7, 60, &infos).unit.guid();
    let victim = materialize(8, 60, &infos).unit.guid();
    map.add_player(
        materialize(7, 60, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    map.add_player(
        materialize(8, 60, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = map.drain_events();
    Fixture {
        map,
        stores,
        caster,
        victim,
    }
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

#[test]
fn melee_miss_spellmod_cuts_miss() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(1);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    let base = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert!((base - 95.0).abs() < 0.001, "base melee hit {base}");
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::RESIST_MISS_CHANCE,
        true,
        10,
    );
    let modded = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert!((modded - 100.0).abs() < 0.001, "modded melee hit {modded}");
}

#[test]
fn melee_hit_auras_cut_miss() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(2);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        aura_type::MOD_HIT_CHANCE,
        0,
        3,
    );
    let hit = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert!((hit - 98.0).abs() < 0.001, "weapon-hit aura {hit}");
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(3);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    push_aura(
        &mut map,
        victim,
        victim,
        MOD_MISS,
        aura_type::MOD_ATTACKER_MELEE_HIT_CHANCE,
        0,
        2,
    );
    let hit = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert!((hit - 97.0).abs() < 0.001, "victim hit aura {hit}");
}

#[test]
fn deep_red_ignores_first_hit_point() {
    let infos = test_infos();
    let stores = Arc::new(s9b_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(4),
    );
    let caster = materialize(7, 1, &infos).unit.guid();
    let victim = materialize(8, 60, &infos).unit.guid();
    map.add_player(
        materialize(7, 1, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    map.add_player(
        materialize(8, 60, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = map.drain_events();
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    let base = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert!((base - 83.2).abs() < 0.01, "base deep-red hit {base}");
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        aura_type::MOD_HIT_CHANCE,
        0,
        3,
    );
    let hit = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert!((hit - 85.2).abs() < 0.01, "deep-red hit {hit}");
    // Victim-side bonus lands after the rule: with no
    // caster-side bonus the rule stays shut.
    let infos = test_infos();
    let stores = Arc::new(s9b_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(26),
    );
    let caster = materialize(7, 1, &infos).unit.guid();
    let victim = materialize(8, 60, &infos).unit.guid();
    map.add_player(
        materialize(7, 1, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    map.add_player(
        materialize(8, 60, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = map.drain_events();
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    push_aura(
        &mut map,
        victim,
        victim,
        MOD_MISS,
        aura_type::MOD_ATTACKER_MELEE_HIT_CHANCE,
        0,
        2,
    );
    let hit = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert!(
        (hit - 85.2).abs() < 0.01,
        "victim-only bonus skips the rule {hit}"
    );
}

#[test]
fn magic_hit_spellmod_applies() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(5);
    let spell = stores.spells.spells[&MAGIC_SPELL].clone();
    let base = map.magic_hit_chance(caster, victim, &spell, None);
    assert!((base - 96.0).abs() < 0.001, "base magic hit {base}");
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::RESIST_MISS_CHANCE,
        true,
        2,
    );
    let modded = map.magic_hit_chance(caster, victim, &spell, None);
    assert!((modded - 98.0).abs() < 0.001, "modded magic hit {modded}");
}

#[test]
fn melee_spell_dodge_band_is_live() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(6);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    let mut seen_dodge = false;
    let mut seen_other = false;
    for _ in 0..200 {
        match map.melee_spell_hit_result(caster, victim, &spell, None) {
            3 => seen_dodge = true,
            _ => seen_other = true,
        }
    }
    assert!(seen_dodge, "dodge band never fired over 200 rolls");
    assert!(seen_other, "only dodge fired over 200 rolls");
}

#[test]
fn no_active_defense_skips_dodge_parry_block() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(7);
    let spell = stores.spells.spells[&MELEE_NO_DEFENSE].clone();
    push_aura(
        &mut map,
        victim,
        victim,
        MOD_MISS,
        aura_type::MOD_DODGE_PERCENT,
        0,
        50,
    );
    for _ in 0..50 {
        let result = map.melee_spell_hit_result(caster, victim, &spell, None);
        assert!(
            result == 0 || result == 1 || result == 2,
            "defense byte {result}"
        );
    }
}

#[test]
fn ranged_spells_skip_dodge_parry_block() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(8);
    let spell = stores.spells.spells[&RANGED_SPELL].clone();
    push_aura(
        &mut map,
        victim,
        victim,
        MOD_MISS,
        aura_type::MOD_DODGE_PERCENT,
        0,
        50,
    );
    for _ in 0..50 {
        let result = map.melee_spell_hit_result(caster, victim, &spell, None);
        assert_eq!(result, 0, "ranged spell must always hit through");
    }
}

#[test]
fn proc_flags_follow_cast_attack_type() {
    let Fixture { stores, .. } = setup(9);
    let melee = stores.spells.spells[&MELEE_SPELL].clone();
    let (attacker, _, _) = spell_proc_context(&melee, false, false, false, false);
    assert!(
        attacker & proc_flag::MAIN_HAND_WEAPON_SWING != 0,
        "melee cast is main-hand"
    );
    assert_eq!(
        attacker & proc_flag::OFF_HAND_WEAPON_SWING,
        0,
        "no off-hand on plain melee"
    );
    let mut offhand = melee.clone();
    offhand.attributes_ex3 |= 0x0100_0000;
    let (attacker, _, _) = spell_proc_context(&offhand, false, false, false, false);
    assert!(
        attacker & proc_flag::OFF_HAND_WEAPON_SWING != 0,
        "off-hand spell raises off hand"
    );
    assert_eq!(
        attacker & proc_flag::MAIN_HAND_WEAPON_SWING,
        0,
        "no main-hand on off-hand spell"
    );
}

#[test]
fn proc_flags_cover_wands_and_blind() {
    let Fixture { stores, .. } = setup(10);
    let mut wand = stores.spells.spells[&MAGIC_SPELL].clone();
    wand.custom |= 0x002;
    wand.attributes_ex2 |= 0x0000_0020;
    let (attacker, victim, _) = spell_proc_context(&wand, false, false, false, false);
    assert_eq!(
        attacker,
        proc_flag::DEAL_RANGED_ATTACK,
        "wand shoot deals ranged attack"
    );
    assert_eq!(
        victim,
        proc_flag::TAKE_RANGED_ATTACK,
        "wand shoot takes ranged attack"
    );
    let mut auto = stores.spells.spells[&RANGED_SPELL].clone();
    auto.attributes_ex2 |= 0x0000_0020;
    auto.attributes_ex3 = 0;
    let (attacker, _, _) = spell_proc_context(&auto, false, false, false, false);
    assert_eq!(
        attacker,
        proc_flag::DEAL_RANGED_ATTACK,
        "auto-shot deals ranged attack"
    );
    let mut blind = stores.spells.spells[&RANGED_SPELL].clone();
    blind.attributes_ex3 = 0;
    blind.id = 2094;
    let (attacker, victim, _) = spell_proc_context(&blind, false, false, false, false);
    assert_eq!(attacker, proc_flag::NONE, "blind deals nothing");
    assert_eq!(victim, proc_flag::NONE, "blind takes nothing");
}

#[test]
fn melee_done_flat_and_versus_apply() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(11);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    // Misc 3 = holy spell school + physical weapon
    // school: the melee Done flat loop requires both
    // (`SpellCaster.cpp:1039`).
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        aura_type::MOD_DAMAGE_DONE,
        3,
        10,
    );
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        aura_type::MOD_DAMAGE_DONE_CREATURE,
        64,
        5,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 20, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 35, "flat melee Done lands");
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(12);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        aura_type::MOD_DAMAGE_DONE_VERSUS,
        64,
        10,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 20, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 22, "versus melee Done lands");
}

#[test]
fn melee_done_order_matches_oracle() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(13);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    // Misc 3 = holy + physical: the flat survives
    // the weapon-school gate (`SpellCaster.cpp:1039`)
    // so this pins Done-before-spellmod order.
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        aura_type::MOD_DAMAGE_DONE,
        3,
        10,
    );
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_DAMAGE,
        spellmod::DAMAGE,
        false,
        50,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 20, 0, None, None, None);
    assert_eq!(
        before - health(&map, victim),
        45,
        "Done runs before the damage spellmod"
    );
}

#[test]
fn charges_spellmod_widens_holder() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(14);
    let spell = stores.spells.spells[&CHARGE_SPELL].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let charges = map.aura_holders(victim)[0].proc_charges;
    assert_eq!(charges, 5, "unmodded charges seed from the entry");
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(15);
    let spell = stores.spells.spells[&CHARGE_SPELL].clone();
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::CHARGES,
        true,
        3,
    );
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let charges = map.aura_holders(victim)[0].proc_charges;
    assert_eq!(charges, 8, "charges spellmod widens the holder");
}

#[test]
fn activation_time_spellmod_stretches_period() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(16);
    let spell = stores.spells.spells[&PERIODIC_SPELL].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let period = map.aura_holders(victim)[0].effects[0]
        .as_ref()
        .expect("effect")
        .period_ms;
    assert_eq!(period, 3000, "unmodded period is the amplitude");
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(17);
    let spell = stores.spells.spells[&PERIODIC_SPELL].clone();
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::ACTIVATION_TIME,
        true,
        1000,
    );
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let period = map.aura_holders(victim)[0].effects[0]
        .as_ref()
        .expect("effect")
        .period_ms;
    assert_eq!(
        period, 4000,
        "activation-time spellmod stretches the period"
    );
}

#[test]
fn attack_power_spellmod_scales_amount() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(18);
    let spell = stores.spells.spells[&AP_SPELL].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = map.aura_holders(victim)[0].effects[0]
        .as_ref()
        .expect("effect")
        .amount;
    assert_eq!(amount, 100, "unmodded AP amount is the base points");
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(19);
    let spell = stores.spells.spells[&AP_SPELL].clone();
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::ATTACK_POWER,
        true,
        50,
    );
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = map.aura_holders(victim)[0].effects[0]
        .as_ref()
        .expect("effect")
        .amount;
    assert_eq!(amount, 150, "attack-power spellmod scales the amount");
}

#[test]
fn speed_spellmod_scales_effect_value() {
    let Fixture {
        mut map,
        stores,
        caster,
        ..
    } = setup(20);
    let spell = stores.spells.spells[&SLOW_SPELL].clone();
    let mut applied = Vec::new();
    let base = map.effect_value_bp(&spell, 0, 60, None, Some(caster), Some(&mut applied));
    assert!((base - 100.0).abs() < 0.001, "unmodded slow value {base}");
    let Fixture {
        mut map,
        stores,
        caster,
        ..
    } = setup(21);
    let spell = stores.spells.spells[&SLOW_SPELL].clone();
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::SPEED,
        true,
        -20,
    );
    let mut applied = Vec::new();
    let modded = map.effect_value_bp(&spell, 0, 60, None, Some(caster), Some(&mut applied));
    assert!(
        (modded - 80.0).abs() < 0.001,
        "speed spellmod scales the slow {modded}"
    );
}

#[test]
fn dispel_resist_spellmod_keeps_aura() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(22);
    map.apply_spell_aura(
        caster,
        &stores.spells.spells[&DISPELLABLE].clone(),
        victim,
        None,
        [None; 3],
        false,
        false,
        [false; 3],
    );
    assert_eq!(map.aura_holders(victim).len(), 1, "aura applied");
    let outcome = map.cast_spell(
        caster,
        DISPEL_SPELL,
        CastTarget::Unit(victim),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "dispel cast starts");
    let _ = map.drain_events();
    assert!(
        map.aura_holders(victim).is_empty(),
        "dispel removes the aura"
    );
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(23);
    map.apply_spell_aura(
        caster,
        &stores.spells.spells[&DISPELLABLE].clone(),
        victim,
        None,
        [None; 3],
        false,
        false,
        [false; 3],
    );
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::RESIST_DISPEL_CHANCE,
        true,
        10_000,
    );
    let outcome = map.cast_spell(
        caster,
        DISPEL_SPELL,
        CastTarget::Unit(victim),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "modded dispel cast starts");
    let _ = map.drain_events();
    assert_eq!(map.aura_holders(victim).len(), 1, "resist keeps the aura");
}

#[test]
fn life_tap_cost_spellmod_moves_fizzle_line() {
    // Wound the caster to exactly 100 (whole-number
    // school damage dithers exact).
    let Fixture {
        mut map,
        stores,
        caster,
        ..
    } = setup(27);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    let wound = health(&map, caster) - 100;
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let wound = wound as i32;
    map.school_damage(caster, &spell, caster, wound, 0, None, None, None);
    assert_eq!(health(&map, caster), 100, "wound lands exact");
    // Base cost 100 vs 100 health: fizzle.
    let outcome = map.cast_spell(caster, LIFE_TAP, CastTarget::Unit(caster), cast_options());
    assert_eq!(
        outcome,
        CastOutcome::Failed(29),
        "base cost fizzles at the line"
    );
    // Flat -29 cost: 71 < 100, the cast starts.
    let Fixture {
        mut map,
        stores,
        caster,
        ..
    } = setup(28);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    let wound = health(&map, caster) - 100;
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let wound = wound as i32;
    map.school_damage(caster, &spell, caster, wound, 0, None, None, None);
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::COST,
        true,
        -29,
    );
    let outcome = map.cast_spell(caster, LIFE_TAP, CastTarget::Unit(caster), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "modded cost clears the line");
}

#[test]
fn range_spellmod_op_wires() {
    let Fixture {
        mut map,
        stores,
        caster,
        ..
    } = setup(24);
    let spell = stores.spells.spells[&MELEE_SPELL].clone();
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_MISS,
        spellmod::RANGE,
        true,
        10,
    );
    let modded = map.apply_spell_mod(caster, &spell, spellmod::RANGE, 30.0, false, None);
    assert!(
        (modded - 40.0).abs() < 0.001,
        "range spellmod adds flat {modded}"
    );
}

/// S9d magic-hit aura terms (`MagicSpellHitChance`,
/// `SpellCaster.cpp:516`): attacker spell-hit aura adds.
#[test]
fn magic_hit_attacker_spell_hit_aura() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(25);
    let spell = stores.spells.spells[&MAGIC_SPELL].clone();
    push_aura(
        &mut map,
        caster,
        caster,
        90_201,
        aura_type::MOD_SPELL_HIT_CHANCE,
        0,
        2,
    );
    let hit = map.magic_hit_chance(caster, victim, &spell, None);
    assert!((hit - 98.0).abs() < 0.001, "attacker aura adds {hit}");
}

/// Victim attacker-spell-hit aura applies by school mask.
#[test]
fn magic_hit_victim_attacker_hit_aura() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(26);
    let spell = stores.spells.spells[&MAGIC_SPELL].clone();
    // NORMAL school -> mask 1; matching row adds.
    push_aura(
        &mut map,
        victim,
        victim,
        90_202,
        aura_type::MOD_ATTACKER_SPELL_HIT_CHANCE,
        1,
        3,
    );
    let hit = map.magic_hit_chance(caster, victim, &spell, None);
    assert!((hit - 99.0).abs() < 0.001, "school-masked aura adds {hit}");
    // Fire-only row does not apply to a Normal spell.
    push_aura(
        &mut map,
        victim,
        victim,
        90_203,
        aura_type::MOD_ATTACKER_SPELL_HIT_CHANCE,
        2,
        10,
    );
    let hit = map.magic_hit_chance(caster, victim, &spell, None);
    assert!((hit - 99.0).abs() < 0.001, "wrong-school row ignored {hit}");
}

/// Area avoidance cuts area spells only.
#[test]
fn magic_hit_aoe_avoidance() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(27);
    let mut area = stores.spells.spells[&MAGIC_SPELL].clone();
    area.effects[0].implicit_target_a = 15;
    let single = stores.spells.spells[&MAGIC_SPELL].clone();
    push_aura(
        &mut map,
        victim,
        victim,
        90_204,
        aura_type::MOD_AOE_AVOIDANCE,
        0,
        4,
    );
    let area_hit = map.magic_hit_chance(caster, victim, &area, None);
    assert!(
        (area_hit - 92.0).abs() < 0.001,
        "aoe cut applies {area_hit}"
    );
    let single_hit = map.magic_hit_chance(caster, victim, &single, None);
    assert!(
        (single_hit - 96.0).abs() < 0.001,
        "single-target ignores aoe cut {single_hit}"
    );
}

/// Mechanic resist applies on exact misc match.
#[test]
fn magic_hit_mechanic_resist() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(28);
    let mut spell = stores.spells.spells[&MAGIC_SPELL].clone();
    spell.mechanic = 5; // MECHANIC_FEAR
    push_aura(
        &mut map,
        victim,
        victim,
        90_205,
        aura_type::MOD_MECHANIC_RESISTANCE,
        5,
        6,
    );
    let hit = map.magic_hit_chance(caster, victim, &spell, None);
    assert!((hit - 90.0).abs() < 0.001, "mechanic resist cuts {hit}");
    push_aura(
        &mut map,
        victim,
        victim,
        90_206,
        aura_type::MOD_MECHANIC_RESISTANCE,
        7,
        20,
    );
    let hit = map.magic_hit_chance(caster, victim, &spell, None);
    assert!(
        (hit - 90.0).abs() < 0.001,
        "wrong-mechanic row ignored {hit}"
    );
}

/// Debuff resist applies by dispel type.
#[test]
fn magic_hit_debuff_resist() {
    let Fixture {
        mut map,
        stores,
        caster,
        victim,
    } = setup(29);
    let mut spell = stores.spells.spells[&MAGIC_SPELL].clone();
    spell.dispel = 4; // DISPEL_POISON
    push_aura(
        &mut map,
        victim,
        victim,
        90_207,
        aura_type::MOD_DEBUFF_RESISTANCE,
        4,
        2,
    );
    let hit = map.magic_hit_chance(caster, victim, &spell, None);
    assert!((hit - 94.0).abs() < 0.001, "debuff resist cuts {hit}");
}
