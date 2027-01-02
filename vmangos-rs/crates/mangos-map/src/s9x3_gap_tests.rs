//! S9x3 gap-filling: threat auras, white-swing hit,
//! creature-rank melee Done, direct-melee Taken, tick
//! arms 2a-2e, white-swing hit auras.
//!
//! Oracle cites: `SpellAuras.cpp:3777/3810`
//! (`HandleModThreat` / `HandleAuraModTotalThreat`),
//! `ThreatManager.cpp:35/50` (`CalcThreat` /
//! `ApplyTotalThreatModifier`), `Unit.cpp:2613`
//! (`MeleeMissChanceCalc`), `Unit.cpp:5837`
//! (`MeleeDamageBonusTaken`), `SpellCaster.cpp:973/1017`
//! (direct-melee Taken / rank Done),
//! `SpellAuras.cpp:5785-6231` (periodic tick arms).
//!
//! Permanent deviations recorded here, not rework:
//! `PERIODIC_MANA_FUNNEL` (63, oracle `HandleUnused`,
//! `SpellAuras.cpp:127`, marked obsolete there);
//! creature class-restricted `MOD_HIT_CHANCE` sources
//! stay 0 (no virtual items, same record as the
//! off-hand seam); white swings always use the normal
//! school mask (no weapon-damage-school runtime, like
//! the Done school arm); tick arms skip the
//! persistent-area hit roll (same pre-existing seam as
//! the leech arm).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{
    CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow, SkillRow,
};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, dmg_class, effect, power, school};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemPrototypes};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::ai::MapThreatHost;
use crate::map::MapConfig;
use crate::stores::WorldStores;
use crate::{Map as RootMap, WorldRng};

/// Spell family shared by the stand-ins.
const FAMILY: u32 = 8;
const MASK: u64 = 0x1;
/// Creature template for summoned victims.
const VICTIM_ENTRY: u32 = 96_020;
/// Elite-rank creature template (rank 1).
const ELITE_ENTRY: u32 = 96_021;
/// Melee weapon-based direct stand-in.
const MELEE_SPELL: u32 = 93_101;
/// Ranged weapon-based direct stand-in.
const RANGED_SPELL: u32 = 93_102;
/// Non-weapon melee direct stand-in (rank arm).
const MELEE_MAGIC: u32 = 93_103;
/// Obs-mod health tick stand-in (10%).
const OBS_HEAL: u32 = 93_104;
/// Obs-mod mana tick stand-in (20%).
const OBS_MANA: u32 = 93_105;
/// Mana leech tick stand-in (300).
const MANA_LEECH: u32 = 93_106;
/// Power burn tick stand-in (300 x2).
const POWER_BURN: u32 = 93_107;
/// Health funnel tick stand-in.
const HEALTH_FUNNEL: u32 = 93_108;
/// Channeled-heal visual tail stand-in (163).
const CHANNELED_HEAL: u32 = 93_109;
/// Costly channeled heal (163, 200 per-second cost).
const COSTLY_HEAL: u32 = 93_111;
/// Total-threat aura stand-in (+500).
const TOTAL_THREAT: u32 = 93_110;
/// Mod-source family stand-in.
const MOD_SRC: u32 = 93_120;
/// Restricted hit-source stand-in (swords).
const HIT_SRC: u32 = 93_130;
/// Weapon-independent hit-source stand-in.
const HIT_FREE: u32 = 93_131;
/// Sword item (weapon class).
const SWORD_ID: u32 = 93_201;

fn test_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 1),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 14,
                position_x: -8948.0,
                position_y: -8900.0,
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

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32, class: u8, inventory: Vec<InventoryRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S9x3{guid}"),
            race: 1,
            class,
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
            position_y: -8900.0,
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
            health: 5000,
            power1: 5000,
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
        inventory,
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

fn materialize(
    guid: u32,
    class: u8,
    infos: &PlayerInfos,
    inventory: Vec<InventoryRow>,
    protos: &ItemPrototypes,
) -> Player {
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
        item_prototypes: Some(protos),
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(test_load(guid, class, inventory), &inputs).expect("materialize")
}

fn inv_row(item_guid: u32, item_id: u32, count: u32, slot: u8, durability: u16) -> InventoryRow {
    InventoryRow {
        item: ItemInstanceRow {
            creator_guid: 0,
            gift_creator_guid: 0,
            count,
            duration: 0,
            charges: String::new(),
            flags: 0,
            enchantments: String::new(),
            random_property_id: 0,
            durability,
            text: 0,
            item_guid,
            item_id,
            generated_loot: 0,
        },
        bag: 0,
        slot,
    }
}

fn item_proto(id: u32, class: u32, subclass: u32, invtype: u32, stackable: u32) -> ItemPrototype {
    ItemPrototype {
        item_id: id,
        class,
        subclass,
        inventory_type: invtype,
        stackable,
        ..Default::default()
    }
}

/// Push a plain aura holder (no spellmod semantics) from
/// `aura_spell_id` (must exist in the spell store for
/// weapon-fit gating).
#[allow(clippy::cast_possible_wrap)]
fn push_aura(
    map: &mut RootMap,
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

fn health(map: &RootMap, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

fn mana(map: &RootMap, guid: ObjectGuid) -> u32 {
    map.unit_power(guid, power::MANA)
}

fn assert_f32_eq(got: f32, expected: f32, what: &str) {
    assert!(
        (got - expected).abs() < 0.001,
        "{what}: {got} != {expected}"
    );
}

/// Direct melee stand-in: weapon-based when the effect
/// is `WEAPON_DAMAGE`, non-weapon with `SCHOOL_DAMAGE`.
fn melee_spell(id: u32, ranged: bool, weapon_based: bool, school_id: u32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: if ranged {
            dmg_class::RANGED
        } else {
            dmg_class::MELEE
        },
        school: school_id,
        spell_family_name: FAMILY,
        spell_family_flags: MASK,
        effects: [
            SpellEffectData {
                effect: if weapon_based {
                    effect::WEAPON_DAMAGE
                } else {
                    effect::SCHOOL_DAMAGE
                },
                implicit_target_a: 6,
                base_points: 100,
                die_sides: 1,
                base_dice: 0,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

/// Periodic aura stand-in: `APPLY_AURA` with amplitude
/// and misc, base points as the tick amount.
fn periodic_spell(
    id: u32,
    aura: u32,
    misc: i32,
    amount: i32,
    amplitude: u32,
    multiple_value: f32,
) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        school: school::NORMAL,
        spell_family_name: FAMILY,
        spell_family_flags: MASK,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura,
                implicit_target_a: 6,
                base_points: amount,
                die_sides: 1,
                base_dice: 0,
                amplitude,
                misc_value: misc,
                multiple_value,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)]
fn s9x3_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    let template = |entry: u32, rank: u32| CreatureInfo {
        entry,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        rank,
        ..Default::default()
    };
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(VICTIM_ENTRY, 0),
        template(ELITE_ENTRY, 1),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores.item_prototypes = ItemPrototypes::from_entries_for_tests(HashMap::from([(
        SWORD_ID,
        item_proto(SWORD_ID, 2, 7, 13, 1),
    )]));
    // Mod-source family stand-in (weapon-independent).
    stores.spells.spells.insert(
        MOD_SRC,
        SpellEntry {
            id: MOD_SRC,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            ..Default::default()
        },
    );
    // Sword-restricted aura source.
    stores.spells.spells.insert(
        HIT_SRC,
        SpellEntry {
            id: HIT_SRC,
            equipped_item_class: 2,
            equipped_item_subclass_mask: 0,
            equipped_item_inventory_mask: 0,
            ..Default::default()
        },
    );
    // Weapon-independent hit source.
    stores.spells.spells.insert(
        HIT_FREE,
        SpellEntry {
            id: HIT_FREE,
            equipped_item_class: -1,
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        MELEE_SPELL,
        melee_spell(MELEE_SPELL, false, true, school::NORMAL),
    );
    stores.spells.spells.insert(
        RANGED_SPELL,
        melee_spell(RANGED_SPELL, true, true, school::NORMAL),
    );
    stores.spells.spells.insert(
        MELEE_MAGIC,
        melee_spell(MELEE_MAGIC, false, false, school::NORMAL),
    );
    stores.spells.spells.insert(
        OBS_HEAL,
        periodic_spell(OBS_HEAL, aura_type::OBS_MOD_HEALTH, 0, 10, 1000, 0.0),
    );
    stores.spells.spells.insert(
        OBS_MANA,
        periodic_spell(OBS_MANA, aura_type::OBS_MOD_MANA, 0, 20, 1000, 0.0),
    );
    stores.spells.spells.insert(
        MANA_LEECH,
        periodic_spell(
            MANA_LEECH,
            aura_type::PERIODIC_MANA_LEECH,
            0,
            300,
            1000,
            0.0,
        ),
    );
    stores.spells.spells.insert(
        POWER_BURN,
        periodic_spell(POWER_BURN, aura_type::POWER_BURN_MANA, 0, 300, 1000, 2.0),
    );
    stores.spells.spells.insert(
        HEALTH_FUNNEL,
        periodic_spell(
            HEALTH_FUNNEL,
            aura_type::PERIODIC_HEALTH_FUNNEL,
            0,
            100,
            1000,
            0.0,
        ),
    );
    // Channeled-heal visual with the caster-cost tail.
    let mut channeled = periodic_spell(CHANNELED_HEAL, aura_type::PERIODIC_HEAL, 0, 100, 1000, 0.0);
    channeled.spell_visual = 163;
    stores.spells.spells.insert(CHANNELED_HEAL, channeled);
    // Costly channeled heal: 200 per-second caster cost.
    let mut costly = periodic_spell(COSTLY_HEAL, aura_type::PERIODIC_HEAL, 0, 100, 1000, 0.0);
    costly.spell_visual = 163;
    costly.mana_per_second = 200;
    stores.spells.spells.insert(COSTLY_HEAL, costly);
    // Total-threat aura stand-in.
    stores.spells.spells.insert(
        TOTAL_THREAT,
        SpellEntry {
            id: TOTAL_THREAT,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_TOTAL_THREAT,
                    implicit_target_a: 6,
                    base_points: 500,
                    die_sides: 1,
                    base_dice: 0,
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
    map: RootMap,
    caster: ObjectGuid,
    victim: ObjectGuid,
}

fn setup(seed: u64, caster_class: u8, inventory: Vec<InventoryRow>) -> Fixture {
    setup_with(seed, caster_class, inventory, |_| {})
}

fn setup_with(
    seed: u64,
    caster_class: u8,
    inventory: Vec<InventoryRow>,
    tune: impl FnOnce(&mut WorldStores),
) -> Fixture {
    let infos = test_infos();
    let mut stores = s9x3_stores();
    tune(&mut stores);
    let stores = Arc::new(stores);
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = RootMap::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, caster_class, &infos, inventory, &stores.item_prototypes);
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    let pos = map
        .unit_position(map.players.keys().next().copied().expect("caster"))
        .expect("caster positioned");
    let victim = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("summon victim");
    if let Some(creature) = map.creatures.get_mut(&victim) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 5000);
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 5000);
        // Adult victim: the sub-10 low-level scale would
        // shrink melee bands and hide aura deltas.
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_LEVEL, 60);
        // Zero armor: the armor stage plus dither would
        // otherwise shave exact Taken/Done assertions.
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_RESISTANCES, 0);
    }
    let _ = map.drain_events();
    let caster = map.players.keys().next().copied().expect("caster");
    // JEF-519: maxed attacker weapon skills (unarmed 162 for the
    // bare main hand, swords 43 for equipped blades), preserving
    // the pre-skill collapse every fixture here was written under.
    if let Some(entry) = map.players.get_mut(&caster) {
        entry.player.deferred.skills.push(SkillRow {
            skill: 162,
            value: 300,
            max: 300,
        });
        entry.player.deferred.skills.push(SkillRow {
            skill: 43,
            value: 300,
            max: 300,
        });
    }
    Fixture {
        map,
        caster,
        victim,
    }
}

// ---------------------------------------------------------------------------
// MOD_THREAT-family + crit/total threat (`SpellAuras.cpp:3777/3810`,
// `ThreatManager.cpp:35`, `Unit.cpp:7515`).
// ---------------------------------------------------------------------------

#[test]
fn mod_threat_per_school_product() {
    let Fixture {
        mut map, caster, ..
    } = setup(2, 1, Vec::new());
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_SRC,
        aura_type::MOD_THREAT,
        (1 << school::FIRE) | (1 << school::HOLY),
        -50,
    );
    let host = MapThreatHost { map: &map };
    let fire = mangos_threat::calc_threat(&host, caster, 100.0, false, 1 << school::FIRE, None);
    assert_f32_eq(fire, 50.0, "matching school scales");
    let holy = mangos_threat::calc_threat(&host, caster, 100.0, false, 1 << school::HOLY, None);
    assert_f32_eq(holy, 50.0, "second matching school scales");
    let frost = mangos_threat::calc_threat(&host, caster, 100.0, false, 1 << school::FROST, None);
    assert_f32_eq(frost, 100.0, "other schools untouched");
}

#[test]
fn mod_threat_ignores_creatures_and_empty_mask() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(3, 1, Vec::new());
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_THREAT,
        1 << school::FIRE,
        -50,
    );
    let host = MapThreatHost { map: &map };
    assert_f32_eq(
        mangos_threat::calc_threat(&host, victim, 100.0, false, 1 << school::FIRE, None),
        100.0,
        "creatures never scale (players only)",
    );
    assert_f32_eq(
        mangos_threat::calc_threat(&host, caster, 100.0, false, 0, None),
        100.0,
        "empty school mask untouched",
    );
    assert_f32_eq(
        mangos_threat::calc_threat(&host, caster, 0.0, false, 1 << school::FIRE, None),
        0.0,
        "zero threat stays zero",
    );
}

#[test]
fn mod_threat_shroud_level_bump() {
    let Fixture {
        mut map, caster, ..
    } = setup(4, 1, Vec::new());
    // Arcane Shroud (26400): +2 per level past 60.
    push_aura(
        &mut map,
        caster,
        caster,
        26400,
        aura_type::MOD_THREAT,
        1 << school::FIRE,
        -50,
    );
    if let Some(entry) = map.players.get_mut(&caster) {
        entry
            .player
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_LEVEL, 61);
    }
    let host = MapThreatHost { map: &map };
    assert_f32_eq(
        mangos_threat::calc_threat(&host, caster, 100.0, false, 1 << school::FIRE, None),
        52.0,
        "shroud bump: -50 + 2 at 61",
    );
}

#[test]
fn crit_threat_scales_crits_only() {
    let Fixture {
        mut map, caster, ..
    } = setup_with(5, 1, Vec::new(), |stores| {
        stores
            .spells
            .spells
            .insert(93_140, melee_spell(93_140, false, true, school::FIRE));
    });
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_SRC,
        aura_type::MOD_CRITICAL_THREAT,
        1 << school::FIRE,
        100,
    );
    let spell = map.stores.spells.spells[&93_140].clone();
    let facts = RootMap::threat_spell_for(&spell);
    let host = MapThreatHost { map: &map };
    assert_f32_eq(
        mangos_threat::calc_threat(&host, caster, 100.0, true, facts.school_mask, Some(&facts)),
        200.0,
        "crit doubles",
    );
    assert_f32_eq(
        mangos_threat::calc_threat(&host, caster, 100.0, false, facts.school_mask, Some(&facts)),
        100.0,
        "non-crit untouched",
    );
}

#[test]
fn total_threat_apply_remove_fanout() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(6, 1, Vec::new());
    map.add_threat(victim, caster, 10.0);
    assert_f32_eq(map.threat_on(victim, caster), 10.0, "seed ref");
    let spell = map.stores.spells.spells[&TOTAL_THREAT].clone();
    map.apply_spell_aura(
        caster, &spell, caster, None, [None; 3], false, false, [false; 3],
    );
    assert_f32_eq(
        map.threat_on(victim, caster),
        510.0,
        "temp threat lands on every hater",
    );
    map.remove_auras_due_to_spell(caster, TOTAL_THREAT);
    assert_f32_eq(map.threat_on(victim, caster), 10.0, "removal resets");
}

#[test]
fn total_threat_dead_caster_noop() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(7, 1, Vec::new());
    map.add_threat(victim, caster, 10.0);
    // A dead second creature as the aura source
    // (`death_state`, not health, drives `is_alive`).
    let pos = map.unit_position(victim).expect("victim pos");
    let dead = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("summon source");
    if let Some(creature) = map.creatures.get_mut(&dead) {
        creature.unit.death_state = DeathState::Dead;
    }
    let spell = map.stores.spells.spells[&TOTAL_THREAT].clone();
    map.apply_spell_aura(
        dead, &spell, caster, None, [None; 3], false, false, [false; 3],
    );
    assert_f32_eq(
        map.threat_on(victim, caster),
        10.0,
        "dead caster applies nothing",
    );
}

// ---------------------------------------------------------------------------
// White-swing hit chance (`Unit.cpp:2613`, `Unit.cpp:2653`).
// ---------------------------------------------------------------------------

#[test]
fn white_swing_hit_chance_cut_with_fit() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(11, 1, vec![inv_row(705, SWORD_ID, 1, 15, 100)]);
    assert_f32_eq(
        map.melee_miss_chance(caster, victim, false),
        5.0,
        "bare white miss",
    );
    push_aura(
        &mut map,
        caster,
        caster,
        HIT_SRC,
        aura_type::MOD_HIT_CHANCE,
        0,
        5,
    );
    assert_f32_eq(
        map.melee_miss_chance(caster, victim, false),
        0.0,
        "fitted +5 zeroes the miss",
    );
}

#[test]
fn white_swing_hit_unfit_source_ignored() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(12, 1, Vec::new());
    push_aura(
        &mut map,
        caster,
        caster,
        HIT_SRC,
        aura_type::MOD_HIT_CHANCE,
        0,
        5,
    );
    assert_f32_eq(
        map.melee_miss_chance(caster, victim, false),
        5.0,
        "sword-restricted source without a sword: no cut",
    );
}

#[test]
fn white_swing_hit_deep_red_first_percent_ignored() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(13, 1, Vec::new());
    // Victim 3 levels up: skill diff -15, deep red.
    if let Some(creature) = map.creatures.get_mut(&victim) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_LEVEL, 63);
    }
    assert_f32_eq(
        map.melee_miss_chance(caster, victim, false),
        8.0,
        "bare deep-red miss",
    );
    push_aura(
        &mut map,
        caster,
        caster,
        HIT_FREE,
        aura_type::MOD_HIT_CHANCE,
        0,
        5,
    );
    assert_f32_eq(
        map.melee_miss_chance(caster, victim, false),
        4.0,
        "only 4 of 5 count deep in the red",
    );
}

#[test]
fn white_swing_hit_victim_aura_lands() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(14, 1, Vec::new());
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_ATTACKER_MELEE_HIT_CHANCE,
        0,
        3,
    );
    assert_f32_eq(
        map.melee_miss_chance(caster, victim, false),
        2.0,
        "victim attacker-hit aura cuts the miss",
    );
}

#[test]
fn white_swing_offhand_uses_offhand_fit() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(
        15,
        1,
        vec![
            inv_row(705, SWORD_ID, 1, 15, 100),
            inv_row(706, SWORD_ID, 1, 16, 100),
        ],
    );
    push_aura(
        &mut map,
        caster,
        caster,
        HIT_SRC,
        aura_type::MOD_HIT_CHANCE,
        0,
        5,
    );
    assert_f32_eq(
        map.melee_miss_chance(caster, victim, true),
        19.0,
        "off-hand swing: 5 base + 19 dual-wield - 5 fit",
    );
}

/// JEF-503 RED probe (staged, must fail before the boss fix):
/// player 60 vs world-boss victim (rank 3) misses per oracle math
/// (`SpellCaster.cpp:70-114` level-for-target + `Unit.cpp:2637-2646`
/// skill bands): attacker 300 vs defense (60+3)*5=315, diff -15,
/// creature victim deep-red 5-(-15)*0.2=8.0. Current code reads raw
/// levels (diff 0 => 5.0).
#[test]
fn probe_503_boss_victim_miss() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(503, 1, Vec::new());
    if let Some(creature) = map.creatures.get_mut(&victim) {
        creature.info.rank = 3;
    } else {
        panic!("boss victim creature missing");
    }
    assert_f32_eq(
        map.melee_miss_chance(caster, victim, false),
        8.0,
        "player 60 vs world-boss victim: oracle 8.0 miss",
    );
}

// ---------------------------------------------------------------------------
// Creature-rank melee Done (`SpellCaster.cpp:1081`).
// ---------------------------------------------------------------------------

#[test]
fn creature_rank_scales_nonweapon_melee_done() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup_with(21, 1, Vec::new(), |_| {});
    map.config.creature_rates.spell_damage = [1.0, 2.0, 1.0, 1.0, 1.0];
    let spell = map.stores.spells.spells[&MELEE_MAGIC].clone();
    // Player caster: no rank scaling.
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 100, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 100, "player: bare base");
    // Elite creature caster: rank rate doubles.
    let pos = map.unit_position(victim).expect("victim pos");
    let elite = map
        .summon_creature(ELITE_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("summon elite");
    if let Some(creature) = map.creatures.get_mut(&elite) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 5000);
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 5000);
    }
    let before = health(&map, victim);
    map.school_damage(elite, &spell, victim, 100, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 200, "elite rank doubles");
}

// ---------------------------------------------------------------------------
// Direct-melee Taken (`Unit.cpp:5837`).
// ---------------------------------------------------------------------------

#[test]
fn direct_melee_taken_flat_and_pct() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(31, 1, Vec::new());
    let spell = map.stores.spells.spells[&MELEE_SPELL].clone();
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_MELEE_DAMAGE_TAKEN,
        0,
        20,
    );
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_MELEE_DAMAGE_TAKEN_PCT,
        0,
        10,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 100, 0, None, None, None);
    assert_eq!(
        before - health(&map, victim),
        132,
        "(100 + 20) x 1.1 through the melee Taken arm"
    );
}

#[test]
fn direct_melee_taken_school_flat() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(32, 1, Vec::new());
    let spell = map.stores.spells.spells[&MELEE_SPELL].clone();
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_DAMAGE_TAKEN,
        1 << school::NORMAL,
        10,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 100, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 110, "school-mask flat lands");
}

#[test]
fn ranged_taken_uses_ranged_arms() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(33, 1, Vec::new());
    let spell = map.stores.spells.spells[&RANGED_SPELL].clone();
    // Melee arms must not fire for ranged attacks.
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_MELEE_DAMAGE_TAKEN,
        0,
        20,
    );
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_RANGED_DAMAGE_TAKEN,
        0,
        30,
    );
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_RANGED_DAMAGE_TAKEN_PCT,
        0,
        10,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 100, 0, None, None, None);
    assert_eq!(
        before - health(&map, victim),
        143,
        "(100 + 30) x 1.1; melee flat ignored"
    );
}

#[test]
fn white_swing_taken_helper_arms() {
    let Fixture { map, victim, .. } = setup(34, 1, Vec::new());
    assert_f32_eq(map.white_swing_damage_taken(victim, 100.0), 100.0, "bare");
    let Fixture {
        mut map, victim, ..
    } = setup(34, 1, Vec::new());
    push_aura(
        &mut map,
        victim,
        victim,
        MOD_SRC,
        aura_type::MOD_MELEE_DAMAGE_TAKEN,
        0,
        20,
    );
    push_aura(
        &mut map,
        victim,
        victim,
        MOD_SRC,
        aura_type::MOD_MELEE_DAMAGE_TAKEN_PCT,
        0,
        10,
    );
    assert_f32_eq(
        map.white_swing_damage_taken(victim, 100.0),
        132.0,
        "(100 + 20) x 1.1",
    );
    // Overwhelming negative flat hits the positivity gate.
    push_aura(
        &mut map,
        victim,
        victim,
        MOD_SRC,
        aura_type::MOD_DAMAGE_TAKEN,
        1,
        -200,
    );
    assert_f32_eq(map.white_swing_damage_taken(victim, 10.0), 0.0, "gate");
}

#[test]
fn white_swing_end_to_end_taken() {
    // Player attacker, creature victim, +100 hit (miss
    // shuts), no parry/block flags on the victim.
    // Seed 41 rolls a Normal outcome here.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(41, 1, Vec::new());
    if let Some(creature) = map.creatures.get_mut(&victim) {
        creature.info.flags_extra = 0x0000_0004 | 0x0000_0010;
    }
    // Attacker weapon fields: the swing reads the
    // attacker's min/max.
    if let Some(entry) = map.players.get_mut(&caster) {
        entry
            .player
            .unit
            .world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 100.0);
        entry
            .player
            .unit
            .world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 100.0);
    }
    push_aura(
        &mut map,
        caster,
        caster,
        HIT_FREE,
        aura_type::MOD_HIT_CHANCE,
        0,
        100,
    );
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MOD_MELEE_DAMAGE_TAKEN,
        0,
        30,
    );
    map.unit_base_mut(caster).expect("base").attack_timers = [0, 0];
    map.unit_base_mut(caster).expect("base").melee_victim = Some(victim);
    let before = health(&map, victim);
    map.update_melee_attacking(caster);
    assert_eq!(
        before - health(&map, victim),
        130,
        "white swing carries the Taken flat end to end"
    );
}

// ---------------------------------------------------------------------------
// Tick arms 2a-2e (`SpellAuras.cpp:5873-6231`).
// ---------------------------------------------------------------------------

fn holder_amount(map: &RootMap, target: ObjectGuid, spell_id: u32) -> i32 {
    map.aura_holders(target)
        .into_iter()
        .find(|h| h.spell_id == spell_id)
        .expect("holder")
        .effects[0]
        .expect("effect")
        .amount
}

/// Wound any unit to `hp`.
fn wound(map: &mut RootMap, guid: ObjectGuid, hp: u32) {
    if guid.is_player() {
        if let Some(entry) = map.players.get_mut(&guid) {
            entry
                .player
                .unit
                .world
                .object
                .values_mut()
                .set_u32(offsets::UNIT_FIELD_HEALTH, hp);
        }
    } else if let Some(creature) = map.creatures.get_mut(&guid) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, hp);
    }
}

/// Set the victim's mana current/max.
fn set_mana(map: &mut RootMap, victim: ObjectGuid, current: u32, max: u32) {
    map.unit_set_power(victim, power::MANA, current);
    if victim.is_player() {
        if let Some(entry) = map.players.get_mut(&victim) {
            entry
                .player
                .unit
                .world
                .object
                .values_mut()
                .set_u32(offsets::UNIT_FIELD_MAXPOWER1, max);
        }
    } else if let Some(creature) = map.creatures.get_mut(&victim) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXPOWER1, max);
    }
}

#[test]
fn tick_obs_mod_health_heals_percent_of_max() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(51, 1, Vec::new());
    wound(&mut map, victim, 1000);
    let spell = map.stores.spells.spells[&OBS_HEAL].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = holder_amount(&map, victim, OBS_HEAL);
    map.update_auras(1000);
    // 10% of 5000 max.
    assert_eq!(health(&map, victim), 1000 + (500 * amount / 10) as u32);
}

#[test]
fn tick_obs_mod_mana_restores_percent_of_max() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(52, 1, Vec::new());
    set_mana(&mut map, victim, 1000, 5000);
    let spell = map.stores.spells.spells[&OBS_MANA].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = holder_amount(&map, victim, OBS_MANA);
    map.update_auras(1000);
    // 20% of 5000 max.
    assert_eq!(mana(&map, victim), 1000 + (1000 * amount / 20) as u32);
}

#[test]
fn tick_chaneled_heal_costs_caster() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(53, 1, Vec::new());
    wound(&mut map, victim, 1000);
    let spell = map.stores.spells.spells[&CHANNELED_HEAL].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = holder_amount(&map, victim, CHANNELED_HEAL);
    let caster_before = health(&map, caster);
    map.update_auras(1000);
    // Victim gains the tick; the caster pays the gain.
    assert_eq!(health(&map, victim), 1000 + amount as u32);
    assert_eq!(caster_before - health(&map, caster), amount as u32);
}

#[test]
fn tick_chaneled_heal_dead_caster_heals_nothing() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(58, 1, Vec::new());
    wound(&mut map, victim, 1000);
    let spell = map.stores.spells.spells[&CHANNELED_HEAL].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    if let Some(entry) = map.players.get_mut(&caster) {
        entry.player.unit.death_state = DeathState::Dead;
    }
    map.update_auras(1000);
    assert_eq!(
        health(&map, victim),
        1000,
        "dead caster ends the 163 stream before healing"
    );
}

#[test]
fn tick_chaneled_heal_unpayable_cost_removes_aura() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(59, 1, Vec::new());
    wound(&mut map, victim, 1000);
    // Caster cannot pay the 200 per-second cost.
    wound(&mut map, caster, 150);
    let spell = map.stores.spells.spells[&COSTLY_HEAL].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = holder_amount(&map, victim, COSTLY_HEAL) as u32;
    map.update_auras(1000);
    // The tick still heals first; then the aura fades.
    assert_eq!(health(&map, victim), 1000 + amount);
    assert!(
        map.aura_holders(victim)
            .iter()
            .all(|h| h.spell_id != COSTLY_HEAL),
        "unpayable cost removes the aura"
    );
}

#[test]
#[allow(clippy::cast_precision_loss)]
fn tick_mana_leech_drains_gains_and_threats() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(54, 1, Vec::new());
    set_mana(&mut map, victim, 1000, 5000);
    set_mana(&mut map, caster, 0, 5000);
    map.add_threat(victim, caster, 10.0);
    let spell = map.stores.spells.spells[&MANA_LEECH].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = holder_amount(&map, victim, MANA_LEECH) as u32;
    map.update_auras(1000);
    assert_eq!(mana(&map, victim), 1000 - amount);
    assert_eq!(mana(&map, caster), amount, "caster gains the drain");
    assert_f32_eq(
        map.threat_on(victim, caster),
        10.0 + amount as f32 * 0.5,
        "half-threat on the victim's list",
    );
}

#[test]
fn tick_mana_leech_caps_at_current_power() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(55, 1, Vec::new());
    set_mana(&mut map, victim, 200, 5000);
    set_mana(&mut map, caster, 0, 5000);
    let spell = map.stores.spells.spells[&MANA_LEECH].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    map.update_auras(1000);
    assert_eq!(mana(&map, victim), 0, "drain caps at current");
    assert_eq!(mana(&map, caster), 200, "gain caps at the drain");
}

#[test]
fn tick_power_burn_converts_drain_to_damage() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(56, 1, Vec::new());
    set_mana(&mut map, victim, 1000, 5000);
    let spell = map.stores.spells.spells[&POWER_BURN].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = holder_amount(&map, victim, POWER_BURN) as u32;
    let before = health(&map, victim);
    map.update_auras(1000);
    // x2 multiple value through the bonus pipeline.
    assert_eq!(mana(&map, victim), 1000 - amount);
    assert_eq!(before - health(&map, victim), amount * 2);
}

#[test]
fn tick_health_funnel_shares_leech_arm() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(57, 1, Vec::new());
    let spell = map.stores.spells.spells[&HEALTH_FUNNEL].clone();
    map.apply_spell_aura(
        caster, &spell, victim, None, [None; 3], false, false, [false; 3],
    );
    let amount = holder_amount(&map, victim, HEALTH_FUNNEL) as u32;
    let before = health(&map, victim);
    map.update_auras(1000);
    assert_eq!(
        before - health(&map, victim),
        amount,
        "funnel damages through the leech arm"
    );
}
