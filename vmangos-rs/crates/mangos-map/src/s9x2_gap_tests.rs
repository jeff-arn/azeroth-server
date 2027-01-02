//! S9x2 gap-filling: threat table, chain mods, drain/burn,
//! melee AP/weapon-fit, totem delegation, off-hand swings,
//! thrown durability.
//!
//! Oracle cites: `ThreatManager.cpp:35/372`
//! (`CalcThreat`/`addThreat`), `Unit.cpp:839`
//! (damage threat), `Spell.cpp:1515/4044/5347`
//! (heal assist / bonus threat), `SpellMgr.h:94/425`
//! (threat entry / multiplier),
//! `HostileRefManager.cpp:56` (assist),
//! `Spell.cpp:2015/2153/2149` (falloff / jump count /
//! radius), `SpellEntry.cpp:687` (chain coeff),
//! `SpellEffects.cpp:1634/1727/1796` (drain / burn /
//! leech), `SpellEntry.h:516` (bonus-effect spells),
//! `Item.cpp:939` (weapon fit),
//! `SpellCaster.cpp:1017/1549` (melee Done / AP
//! multiplier), `SpellDefines.h:101` (item-target
//! flag), `Unit.cpp:472/2613/419-427/2160`
//! (off-hand presence / dual-wield miss / swings),
//! `UnitDefines.h:256` (left-swing flag),
//! `SpellCaster.cpp:1189/1304` (totem delegation),
//! `Spell.cpp:5304` + `Player.cpp:4933` (thrown
//! durability).
//!
//! Permanent deviations recorded here, not rework:
//! mode-6/45 explicit-target chain jumps (owner S16,
//! same item as the D38 AI dest-centering chain work),
//! `HEALTH_FUNNEL` effect 65 (`EffectUnused` in the
//! oracle — proven by the no-arm match), pet melee
//! bonus flat (`Pet::GetBonusDamage` has no writers),
//! MOD_THREAT-family per-school arrays + crit-threat
//! auras + total-threat fan-out (wired by S9x3;
//! entry-table gap closed there),
//! creature off-hand swings (no virtual-item runtime),
//! zero-durability mod-stripping (no item-mod runtime).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{
    CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow, SkillRow,
};
use mangos_entities::PET_TYPE_SUMMON;
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::{STAT_AGILITY, STAT_STAMINA, STAT_STRENGTH, UnitBase};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, dmg_class, effect, power, school, spellmod};
use mangos_spells::entry::{DurationEntry, SpellEffectData, SpellEntry, SpellThreatEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemPrototypes, ItemSpell};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::map::MapEvent;
use crate::map::TotemState;
use crate::pets::PetState;
use crate::spells::CastTarget;
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Spell family shared by the stand-ins.
const FAMILY: u32 = 8;
const MASK: u64 = 0x1;
/// Creature template for summoned victims.
const VICTIM_ENTRY: u32 = 96_020;
/// Magic direct damage, always-hit (dodge gate).
const MAGIC_SPELL: u32 = 91_101;
/// Melee weapon-based damage (holy).
const MELEE_SPELL: u32 = 91_102;
/// Ranged weapon-based damage (normal).
const RANGED_SPELL: u32 = 91_103;
/// Chain enemy near-caster (S9x1 shape + multiplier).
const CHAIN_SPELL: u32 = 91_104;
/// Enemy `AoE` at src loc (radius fill).
const AOE_SPELL: u32 = 91_105;
/// Mana drain (power drain, misc = mana).
const DRAIN_SPELL: u32 = 91_106;
/// Mana burn (power burn, misc = mana).
const BURN_SPELL: u32 = 91_107;
/// Drain-life style leech.
const LEECH_SPELL: u32 = 91_108;
/// Heal stand-in (school holy).
const HEAL_SPELL: u32 = 91_109;
/// Bonus-threat negative spell (school-damage effect).
const THREAT_NEG_SPELL: u32 = 91_110;
/// Bonus-threat positive spell (heal effect).
const THREAT_POS_SPELL: u32 = 91_111;
/// Mana energize stand-in (dead-gate probe).
const ENERGIZE_SPELL: u32 = 91_112;
/// Flat-threat stand-in (dead-gate probe).
const THREAT_SPELL: u32 = 91_113;
/// Mod-source family stand-in.
const MOD_SRC: u32 = 91_120;
/// Thrown weapon item.
const THROWN_ID: u32 = 91_201;
/// Ranged auto-shot stand-in.
const RANGED_SHOT: u32 = 91_202;
/// Sword item (weapon class).
const SWORD_ID: u32 = 91_203;
/// Cloth item (armor class, wrong for weapon gates).
const CLOTH_ID: u32 = 91_204;

fn test_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([
            (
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
            ),
            (
                (1, 2),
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
            ),
            // Human priest (DRV-10 wand-gate
            // control).
            (
                (1, 5),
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
            ),
        ]),
        HashMap::from([
            (
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            ),
            (
                2,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            ),
            // Priest (DRV-10 wand-gate control).
            (
                5,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            ),
        ]),
        HashMap::from([
            ((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            ((1, 2), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            // Human priest (DRV-10 wand-gate
            // control).
            ((1, 5), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
        ]),
        vec![400; 61],
    )
}

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32, class: u8, inventory: Vec<InventoryRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S9x2{guid}"),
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

/// Mod-source family stand-in entry.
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

/// Push a spell-mod stand-in holder for `op`.
#[allow(clippy::cast_possible_wrap)]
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

/// Push a plain aura holder (no spellmod semantics) from
/// `aura_spell_id` (must exist in the spell store for
/// weapon-fit gating).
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

fn health(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

fn mana(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_power(guid, power::MANA)
}

fn assert_f32_eq(got: f32, expected: f32, what: &str) {
    assert!(
        (got - expected).abs() < 0.001,
        "{what}: {got} != {expected}"
    );
}

fn assert_threat(map: &Map, creature: ObjectGuid, victim: ObjectGuid, expected: f32) {
    assert_f32_eq(map.threat_on(creature, victim), expected, "threat");
}

#[allow(clippy::too_many_lines)]
fn s9x2_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: VICTIM_ENTRY,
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
    stores.item_prototypes = ItemPrototypes::from_entries_for_tests(HashMap::from([
        (THROWN_ID, item_proto(THROWN_ID, 2, 16, 25, 1)),
        (SWORD_ID, item_proto(SWORD_ID, 2, 7, 13, 1)),
        (CLOTH_ID, item_proto(CLOTH_ID, 4, 1, 13, 1)),
    ]));
    stores.spells.spells.insert(MOD_SRC, mod_entry(MOD_SRC));
    // A weapon-restricted flat-Done aura source (swords).
    stores.spells.spells.insert(
        91_130,
        SpellEntry {
            id: 91_130,
            equipped_item_class: 2,
            equipped_item_subclass_mask: 0,
            equipped_item_inventory_mask: 0,
            ..Default::default()
        },
    );
    let eff = SpellEffectData {
        effect: effect::SCHOOL_DAMAGE,
        implicit_target_a: 6,
        base_points: 100,
        die_sides: 1,
        base_dice: 1,
        ..Default::default()
    };
    stores.spells.spells.insert(
        91_131,
        SpellEntry {
            id: 91_131,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            max_affected_targets: 1,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: 6,
                    base_points: 100,
                    die_sides: 1,
                    base_dice: 0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            equipped_item_class: 2,
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        91_132,
        SpellEntry {
            id: 91_132,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            spell_family_name: 10,
            spell_family_flags: 0x0800_0000,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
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
        },
    );
    stores.spells.spells.insert(
        MAGIC_SPELL,
        SpellEntry {
            id: MAGIC_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [eff, SpellEffectData::default(), SpellEffectData::default()],
            ..Default::default()
        },
    );
    let weapon_eff = SpellEffectData {
        effect: effect::WEAPON_DAMAGE,
        implicit_target_a: 6,
        base_points: 10,
        die_sides: 1,
        base_dice: 0,
        ..Default::default()
    };
    stores.spells.spells.insert(
        MELEE_SPELL,
        SpellEntry {
            id: MELEE_SPELL,
            dmg_class: dmg_class::MELEE,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                weapon_eff,
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        RANGED_SPELL,
        SpellEntry {
            id: RANGED_SPELL,
            dmg_class: dmg_class::RANGED,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                weapon_eff,
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        CHAIN_SPELL,
        SpellEntry {
            id: CHAIN_SPELL,
            dmg_class: dmg_class::MELEE,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: 2,
                    base_points: 100,
                    die_sides: 1,
                    base_dice: 0,
                    radius_index: 1,
                    chain_target: 3,
                    dmg_multiplier: 1.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        AOE_SPELL,
        SpellEntry {
            id: AOE_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: 36,
                    radius_index: 2,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        DRAIN_SPELL,
        SpellEntry {
            id: DRAIN_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::SHADOW,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::POWER_DRAIN,
                    implicit_target_a: 6,
                    base_points: 100,
                    die_sides: 1,
                    base_dice: 0,
                    misc_value: 0,
                    multiple_value: 1.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        BURN_SPELL,
        SpellEntry {
            id: BURN_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::FIRE,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::POWER_BURN,
                    implicit_target_a: 6,
                    base_points: 100,
                    die_sides: 1,
                    base_dice: 0,
                    misc_value: 0,
                    multiple_value: 2.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        LEECH_SPELL,
        SpellEntry {
            id: LEECH_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::SHADOW,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::HEALTH_LEECH,
                    implicit_target_a: 6,
                    base_points: 100,
                    die_sides: 1,
                    base_dice: 0,
                    multiple_value: 1.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    let heal_eff = SpellEffectData {
        effect: effect::HEAL,
        implicit_target_a: 21,
        base_points: 100,
        die_sides: 1,
        base_dice: 0,
        ..Default::default()
    };
    stores.spells.spells.insert(
        HEAL_SPELL,
        SpellEntry {
            id: HEAL_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::HOLY,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            max_affected_targets: 1,
            effects: [
                heal_eff,
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        THREAT_NEG_SPELL,
        SpellEntry {
            id: THREAT_NEG_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: 6,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        THREAT_POS_SPELL,
        SpellEntry {
            id: THREAT_POS_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::HOLY,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                heal_eff,
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        ENERGIZE_SPELL,
        SpellEntry {
            id: ENERGIZE_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::ARCANE,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::ENERGIZE,
                    implicit_target_a: 6,
                    base_points: 100,
                    die_sides: 1,
                    base_dice: 0,
                    misc_value: 0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        THREAT_SPELL,
        SpellEntry {
            id: THREAT_SPELL,
            dmg_class: dmg_class::MAGIC,
            school: school::NORMAL,
            spell_family_name: FAMILY,
            spell_family_flags: MASK,
            effects: [
                SpellEffectData {
                    effect: effect::THREAT,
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
        },
    );
    stores.spells.spells.insert(
        RANGED_SHOT,
        SpellEntry {
            id: RANGED_SHOT,
            dmg_class: dmg_class::RANGED,
            attributes: 0x2,
            effects: [
                SpellEffectData {
                    effect: effect::DUMMY,
                    implicit_target_a: 25,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.tables.radii.insert(1, 30.0);
    stores.spells.tables.radii.insert(2, 5.0);
    stores
}

struct Fixture {
    map: Map,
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
    setup_with_infos(seed, caster_class, inventory, &test_infos(), tune)
}

fn setup_with_infos(
    seed: u64,
    caster_class: u8,
    inventory: Vec<InventoryRow>,
    infos: &PlayerInfos,
    tune: impl FnOnce(&mut WorldStores),
) -> Fixture {
    let mut stores = s9x2_stores();
    tune(&mut stores);
    let stores = Arc::new(stores);
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, caster_class, infos, inventory, &stores.item_prototypes);
    let caster_guid = player.unit.guid();
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    let _ = caster_guid;
    let pos = map
        .unit_position(map.players.keys().next().copied().expect("caster"))
        .expect("caster positioned");
    let victim = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("summon victim");
    // Roomy health pool: direct-damage threat asserts
    // need the victim to survive the hit.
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
// Threat entry table (`SpellMgr.h:94`, `ThreatManager.cpp:35`).
// ---------------------------------------------------------------------------

#[test]
fn threat_multiplier_scales_spell_damage_threat() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(40, 1, Vec::new());
    map.add_threat(victim, caster, 0.0);
    assert_threat(&map, victim, caster, 0.0);
    let spell = map.stores.spells.spells[&MAGIC_SPELL].clone();
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 100, 0, None, None, None);
    let dealt = before - health(&map, victim);
    assert!(dealt > 0, "spell lands");
    #[allow(clippy::cast_precision_loss)]
    let expected = dealt as f32;
    assert_f32_eq(
        map.threat_on(victim, caster),
        expected,
        "no entry: 1:1 damage threat",
    );
}

#[test]
fn threat_multiplier_entry_doubles_damage_threat() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup_with(140, 1, Vec::new(), |stores| {
        stores.spells.threats.insert(
            MAGIC_SPELL,
            SpellThreatEntry {
                threat: 0.0,
                multiplier: 2.0,
                ap_bonus: 0.0,
            },
        );
    });
    map.add_threat(victim, caster, 0.0);
    let spell = map.stores.spells.spells[&MAGIC_SPELL].clone();
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 100, 0, None, None, None);
    let dealt = before - health(&map, victim);
    assert!(dealt > 0, "spell lands");
    #[allow(clippy::cast_precision_loss)]
    let expected = dealt as f32 * 2.0;
    assert_f32_eq(
        map.threat_on(victim, caster),
        expected,
        "multiplier scales damage threat",
    );
}

#[test]
fn heal_threat_assist_splits_over_haters_with_class_mod() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(41, 1, Vec::new());
    // Two haters hold the victim: assist divides by two.
    let pos = map.unit_position(caster).expect("caster pos");
    let hater2 = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("second hater");
    map.add_threat(victim, caster, 10.0);
    map.add_threat(hater2, victim, 50.0);
    let hater3 = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("third hater");
    map.add_threat(hater3, victim, 50.0);
    let spell = map.stores.spells.spells[&HEAL_SPELL].clone();
    // Warrior (class 1): 100 gain * 0.5 / 2 haters = 25 each.
    map.heal_threat_assist(caster, victim, 100.0, &spell);
    assert_threat(&map, hater2, caster, 25.0);
    assert_threat(&map, hater3, caster, 25.0);
    assert_threat(&map, victim, caster, 10.0);
}

#[test]
fn heal_threat_paladin_quarter_mod_and_no_helpful_gate() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(42, 2, Vec::new());
    let pos = map.unit_position(caster).expect("caster pos");
    let hater = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("hater");
    map.add_threat(hater, victim, 50.0);
    let spell = map.stores.spells.spells[&HEAL_SPELL].clone();
    map.heal_threat_assist(caster, victim, 100.0, &spell);
    assert_threat(&map, hater, caster, 25.0);
    // No-helpful-threat attribute blocks the assist.
    let mut gated = spell.clone();
    gated.attributes_ex4 = 0x8;
    map.heal_threat_assist(caster, victim, 100.0, &gated);
    assert_threat(&map, hater, caster, 25.0);
}

#[test]
fn periodic_tick_assist_skips_class_mod() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(61, 2, Vec::new());
    let pos = map.unit_position(caster).expect("caster pos");
    let hater = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("hater");
    map.add_threat(hater, victim, 50.0);
    let spell = map.stores.spells.spells[&HEAL_SPELL].clone();
    // Paladin direct heals use 0.25; ticks always 0.5.
    map.periodic_tick_threat_assist(caster, victim, 100.0, &spell);
    assert_f32_eq(
        map.threat_on(hater, caster),
        50.0,
        "tick assist ignores the paladin mod",
    );
}

#[test]
fn leech_tick_assist_runs_on_caster_haters() {
    let Fixture {
        mut map, caster, ..
    } = setup(63, 1, Vec::new());
    let pos = map.unit_position(caster).expect("caster pos");
    let hater = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("hater");
    // The hater holds the caster (leech damage draws
    // aggro); the healed victim's own list is empty.
    map.add_threat(hater, caster, 50.0);
    let spell = map.stores.spells.spells[&LEECH_SPELL].clone();
    map.periodic_tick_threat_assist(caster, caster, 100.0, &spell);
    assert_f32_eq(
        map.threat_on(hater, caster),
        100.0,
        "leech tick assists the caster's hater",
    );
}

#[test]
fn bonus_threat_spell_negative_direct_positive_assist() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup_with(43, 1, Vec::new(), |stores| {
        stores.spells.threats.insert(
            THREAT_NEG_SPELL,
            SpellThreatEntry {
                threat: 50.0,
                multiplier: 1.0,
                ap_bonus: 0.0,
            },
        );
        stores.spells.threats.insert(
            THREAT_POS_SPELL,
            SpellThreatEntry {
                threat: 40.0,
                multiplier: 1.0,
                ap_bonus: 0.0,
            },
        );
    });
    map.add_threat(victim, caster, 10.0);
    let pos0 = map.unit_position(caster).expect("caster pos");
    let hater = map
        .summon_creature(VICTIM_ENTRY, pos0, ObjectGuid::EMPTY, 0, 0)
        .expect("hater");
    map.add_threat(hater, victim, 5.0);
    let neg = map.stores.spells.spells[&THREAT_NEG_SPELL].clone();
    map.handle_threat_spells(caster, &neg, &[victim]);
    assert_threat(&map, victim, caster, 60.0);
    // Positive entry assists over the victim's haters.
    let pos = map.stores.spells.spells[&THREAT_POS_SPELL].clone();
    map.handle_threat_spells(caster, &pos, &[victim]);
    assert_threat(&map, hater, caster, 40.0);
    assert_threat(&map, victim, caster, 60.0);
    // Empty entries are no-ops.
    let plain = map.stores.spells.spells[&MAGIC_SPELL].clone();
    map.handle_threat_spells(caster, &plain, &[victim]);
    assert_threat(&map, victim, caster, 60.0);
    assert_threat(&map, hater, caster, 40.0);
}

// ---------------------------------------------------------------------------
// Chain mods (`Spell.cpp:2015/2153/2149`).
// ---------------------------------------------------------------------------

/// Summon a victim at `dx` yards east of the caster.
fn summon_at(map: &mut Map, x: f32) -> ObjectGuid {
    map.summon_creature(
        VICTIM_ENTRY,
        Position::new(x, -130.0, 83.5, 0.0),
        ObjectGuid::EMPTY,
        0,
        0,
    )
    .expect("summon stand-in")
}

#[test]
fn jump_targets_spellmod_caps_chain_count() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(44, 1, Vec::new());
    let near = summon_at(&mut map, -8946.0);
    let mid = summon_at(&mut map, -8940.0);
    let far = summon_at(&mut map, -8900.0);
    let spell = map.stores.spells.spells[&CHAIN_SPELL].clone();
    // Radius 30 covers the setup victim plus near/mid
    // (far sits outside jump range); chain target 3
    // takes all three.
    let victims = map.collect_targets(caster, &spell, CastTarget::SelfCast);
    assert_eq!(victims.len(), 3, "uncapped chain takes three");
    assert!(
        victims.contains(&victim)
            && victims.contains(&near)
            && victims.contains(&mid)
            && !victims.contains(&far),
        "jumps stay within ten yards"
    );
    // Flat -2 jump-targets mod caps the count at one.
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_SRC,
        spellmod::JUMP_TARGETS,
        true,
        -2,
    );
    let victims = map.collect_targets(caster, &spell, CastTarget::SelfCast);
    assert_eq!(victims.len(), 1, "modded chain takes one");
}

#[test]
fn chain_falloff_scales_later_jumps() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(45, 1, Vec::new());
    // Zero armor so the falloff ratio reads exact.
    if let Some(creature) = map.creatures.get_mut(&victim) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_RESISTANCES, 0);
    }
    let spell = map.stores.spells.spells[&CHAIN_SPELL].clone();
    let before = health(&map, victim);
    map.apply_effects(
        caster,
        caster,
        60,
        &spell,
        victim,
        None,
        None,
        None,
        None,
        [None, None, None],
        None,
        false,
        0,
        0,
        None,
        1.0,
    );
    let first = before - health(&map, victim);
    assert!(first > 0, "first jump lands");
    let before = health(&map, victim);
    map.apply_effects(
        caster,
        caster,
        60,
        &spell,
        victim,
        None,
        None,
        None,
        None,
        [None, None, None],
        None,
        false,
        0,
        0,
        None,
        0.5,
    );
    let second = before - health(&map, victim);
    assert_eq!(second * 2, first, "halved multiplier halves damage");
}

#[test]
fn radius_spellmod_widens_fill() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(46, 1, Vec::new());
    // The setup victim sits on the caster (distance 0);
    // the far summon at 48 yards is outside radius 5.
    let _far = summon_at(&mut map, -8900.0);
    let spell = map.stores.spells.spells[&AOE_SPELL].clone();
    let victims = map.collect_targets(caster, &spell, CastTarget::SelfCast);
    assert_eq!(victims, vec![victim], "base radius takes the close one");
    // Flat +100 radius mod reaches the far victim.
    push_mod(
        &mut map,
        caster,
        caster,
        MOD_SRC,
        spellmod::RADIUS,
        true,
        100,
    );
    let victims = map.collect_targets(caster, &spell, CastTarget::SelfCast);
    assert_eq!(victims.len(), 2, "modded radius takes both");
}

// ---------------------------------------------------------------------------
// Drain/burn/leech (`SpellEffects.cpp:1634/1727/1796`).
// ---------------------------------------------------------------------------

fn apply_one(map: &mut Map, caster: ObjectGuid, spell_id: u32, victim: ObjectGuid) {
    let spell = map.stores.spells.spells[&spell_id].clone();
    map.apply_effects(
        caster,
        caster,
        60,
        &spell,
        victim,
        None,
        None,
        None,
        None,
        [None, None, None],
        None,
        false,
        0,
        0,
        None,
        1.0,
    );
}

/// Force a mana power type on a summoned creature
/// (power type rides the update bytes).
fn force_mana(map: &mut Map, guid: ObjectGuid) {
    if let Some(creature) = map.creatures.get_mut(&guid) {
        creature.unit.world.object.values_mut().set_byte(
            offsets::UNIT_FIELD_BYTES_0,
            3,
            power::MANA as u8,
        );
    }
}

#[test]
fn power_drain_moves_mana_to_caster() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(47, 1, Vec::new());
    force_mana(&mut map, victim);
    map.unit_set_power(victim, power::MANA, 5000);
    if let Some(u) = map.unit_base_mut(caster) {
        u.world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXPOWER1, 5000);
    }
    map.unit_set_power(caster, power::MANA, 4000);
    apply_one(&mut map, caster, DRAIN_SPELL, victim);
    assert_eq!(mana(&map, victim), 4900, "100 drained from victim");
    // 100 drained x 1.0 multiple restores the caster.
    assert_eq!(mana(&map, caster), 4100, "caster gains the drained mana");
}

#[test]
fn power_burn_deals_burned_times_multiplier() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(48, 1, Vec::new());
    force_mana(&mut map, victim);
    map.unit_set_power(victim, power::MANA, 5000);
    let before = health(&map, victim);
    apply_one(&mut map, caster, BURN_SPELL, victim);
    assert_eq!(mana(&map, victim), 4900, "100 mana burned");
    // 100 burned x 2.0 multiple, fire school skips armor.
    assert_eq!(before - health(&map, victim), 200, "burn damage exact");
}

#[test]
fn health_leech_heals_caster_and_hurts_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(49, 1, Vec::new());
    if let Some(u) = map.unit_base_mut(caster) {
        u.world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 5000);
        u.set_health(4000);
    }
    let before = health(&map, victim);
    apply_one(&mut map, caster, LEECH_SPELL, victim);
    assert_eq!(before - health(&map, victim), 100, "leech deals base");
    assert_eq!(health(&map, caster), 4100, "leech heals capped base");
}

// ---------------------------------------------------------------------------
// Dead-victim execute gates (JEF-564).
// ---------------------------------------------------------------------------

/// `UNIT_FLAG_IN_COMBAT` (private in `spells.rs`):
/// the deal-damage side effect the school-damage
/// leg pins absent on corpses.
const UNIT_FLAG_IN_COMBAT: u32 = 0x0008_0000;

/// Kill a unit the probe way: death state plus
/// zero health.
fn kill(map: &mut Map, guid: ObjectGuid) {
    use mangos_entities::unit::DeathState;

    if let Some(u) = map.unit_base_mut(guid) {
        u.death_state = DeathState::JustDied;
        u.set_health(0);
    }
    assert!(!map.unit_is_alive(guid), "fixture must be dead");
}

fn in_combat(map: &Map, guid: ObjectGuid) -> bool {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_FLAGS) & UNIT_FLAG_IN_COMBAT != 0
}

// PARITY-PROBE JEF-564: C++ `EffectSchoolDMG`
// skips dead victims (`SpellEffects.cpp:297`);
// Rust deals combat flags + threat to corpses.
#[test]
fn probe_564_school_damage_skips_dead_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(50, 1, Vec::new());
    zero_armor(&mut map, victim);
    kill(&mut map, victim);
    apply_one(&mut map, caster, MAGIC_SPELL, victim);
    assert_eq!(health(&map, victim), 0, "corpse takes no damage");
    assert!(
        !in_combat(&map, victim),
        "corpse takes no combat flag (C++ :297 backstop)"
    );
    assert!(
        !in_combat(&map, caster),
        "caster takes no combat flag from a corpse hit"
    );
    assert_threat(&map, victim, caster, 0.0);
}

// PARITY-PROBE JEF-564: C++ `EffectHeal` skips
// dead victims (`SpellEffects.cpp:1748`); Rust
// writes corpse HP via `heal_unit`.
#[test]
fn probe_564_heal_skips_dead_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(51, 1, Vec::new());
    kill(&mut map, victim);
    apply_one(&mut map, caster, HEAL_SPELL, victim);
    assert_eq!(
        health(&map, victim),
        0,
        "corpse takes no heal (C++ :1748 backstop)"
    );
}

// PARITY-PROBE JEF-564: C++ `EffectEnergize`
// returns on dead victims
// (`SpellEffects.cpp:1958`); Rust writes corpse
// power.
#[test]
fn probe_564_energize_skips_dead_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(52, 1, Vec::new());
    force_mana(&mut map, victim);
    if let Some(u) = map.unit_base_mut(victim) {
        u.world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXPOWER1, 5000);
    }
    map.unit_set_power(victim, power::MANA, 0);
    kill(&mut map, victim);
    apply_one(&mut map, caster, ENERGIZE_SPELL, victim);
    assert_eq!(
        mana(&map, victim),
        0,
        "corpse takes no power (C++ :1958 backstop)"
    );
}

// PARITY-PROBE JEF-564: C++ `EffectThreat`
// returns on a dead victim
// (`SpellEffects.cpp:3403`); Rust adds threat to
// the corpse's table (the downstream add gate
// only checks the threat source).
#[test]
fn probe_564_threat_skips_dead_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(53, 1, Vec::new());
    kill(&mut map, victim);
    apply_one(&mut map, caster, THREAT_SPELL, victim);
    assert_threat(&map, victim, caster, 0.0);
}

// JEF-564 allow-controls: the four gates must
// not over-fire — live victims still take the
// full arm (value + side effects).
#[test]
fn allow_564_school_damage_lands_on_live_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(55, 1, Vec::new());
    zero_armor(&mut map, victim);
    let before = health(&map, victim);
    apply_one(&mut map, caster, MAGIC_SPELL, victim);
    assert!(
        health(&map, victim) < before,
        "live victim takes school damage"
    );
    assert!(in_combat(&map, victim), "live hit flags combat");
}

#[test]
fn allow_564_heal_lands_on_live_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(56, 1, Vec::new());
    if let Some(u) = map.unit_base_mut(victim) {
        u.set_health(4000);
    }
    apply_one(&mut map, caster, HEAL_SPELL, victim);
    assert!(health(&map, victim) > 4000, "live victim takes the heal");
}

#[test]
fn allow_564_energize_lands_on_live_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(57, 1, Vec::new());
    force_mana(&mut map, victim);
    if let Some(u) = map.unit_base_mut(victim) {
        u.world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXPOWER1, 5000);
    }
    map.unit_set_power(victim, power::MANA, 0);
    apply_one(&mut map, caster, ENERGIZE_SPELL, victim);
    assert_eq!(mana(&map, victim), 100, "live victim takes the power");
}

#[test]
fn allow_564_threat_lands_on_live_victim() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(58, 1, Vec::new());
    apply_one(&mut map, caster, THREAT_SPELL, victim);
    assert_threat(&map, victim, caster, 100.0);
}

// PARITY-PROBE JEF-564: C++ `EffectThreat`
// returns on a dead caster unit
// (`SpellEffects.cpp:3403`); Rust runs the arm
// (the downstream add gate rejects the write,
// but the arm still ensures threat state).
#[test]
fn probe_564_threat_skips_dead_caster() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(54, 1, Vec::new());
    map.ai.remove(&victim);
    assert!(
        !map.ai.contains_key(&victim),
        "victim starts without threat state"
    );
    kill(&mut map, caster);
    apply_one(&mut map, caster, THREAT_SPELL, victim);
    assert_threat(&map, victim, caster, 0.0);
    assert!(
        !map.ai.contains_key(&victim),
        "dead caster creates no threat state (C++ :3403 caster arm)"
    );
}

// ---------------------------------------------------------------------------
// Fill+execute anti-regression (JEF-478).
// ---------------------------------------------------------------------------

/// Grouped trio for the 478 fill+execute legs: three
/// materialized players in group 7, the third dead.
/// Positions ride the create point (in radius); the
/// spell_level-0 stand-ins keep the level gate open.
fn group_trio(seed: u64) -> (Map, ObjectGuid, ObjectGuid, ObjectGuid) {
    let infos = test_infos();
    let stores = Arc::new(s9x2_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let mut guids = Vec::new();
    for guid in [7u32, 8, 9] {
        let player = materialize(guid, 1, &infos, Vec::new(), &stores.item_prototypes);
        guids.push(player.unit.guid());
        map.add_player(
            player,
            &mangos_world_data::spawn_support::RespawnTimes::default(),
            1_800_000_000,
            60_000,
        );
    }
    let [caster, ally, dead] = guids[..] else {
        panic!("trio needs three players");
    };
    for member in [caster, ally, dead] {
        map.players
            .get_mut(&member)
            .expect("group member")
            .player
            .group_id = Some(7);
    }
    kill(&mut map, dead);
    let _ = map.drain_events();
    (map, caster, ally, dead)
}

/// Party fill for one stand-in spell (the
/// `probe_478` shape: radius 30, pets + caster
/// riding).
fn trio_fill(map: &Map, caster: ObjectGuid, spell_id: u32) -> Vec<ObjectGuid> {
    let spell = map.stores.spells.spells[&spell_id].clone();
    map.group_fill_targets(caster, &spell, 30.0, false, true, true)
}

// JEF-478 anti-regression (damage leg): the dead
// member fills end-to-end and still takes no damage
// (the 564 `:297` backstop holds past the
// dead-inclusive fill); the live member takes it.
#[test]
fn antireg_478_dead_member_fills_but_takes_no_damage() {
    let (mut map, caster, ally, dead) = group_trio(60);
    for member in [caster, ally, dead] {
        if let Some(u) = map.unit_base_mut(member) {
            u.world
                .object
                .values_mut()
                .set_u32(offsets::UNIT_FIELD_RESISTANCES, 0);
        }
    }
    let filled = trio_fill(&map, caster, MAGIC_SPELL);
    assert!(
        filled.contains(&dead),
        "dead group member must fill (C++ lists dead)"
    );
    let before = health(&map, ally);
    for filled_victim in filled {
        apply_one(&mut map, caster, MAGIC_SPELL, filled_victim);
    }
    assert_eq!(
        health(&map, dead),
        0,
        "dead filled member takes no damage (C++ :297 backstop)"
    );
    assert!(
        health(&map, ally) < before,
        "live filled member takes damage"
    );
    assert!(
        !in_combat(&map, dead),
        "dead filled member takes no combat flag"
    );
    assert!(in_combat(&map, ally), "live hit flags combat");
}

// JEF-478 anti-regression (heal leg): the dead
// member fills end-to-end and still takes no heal
// (the 564 `:1748` backstop); the live member takes
// it.
#[test]
fn antireg_478_dead_member_fills_but_takes_no_heal() {
    let (mut map, caster, ally, dead) = group_trio(61);
    if let Some(u) = map.unit_base_mut(ally) {
        u.world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 5000);
        u.set_health(4000);
    }
    let filled = trio_fill(&map, caster, HEAL_SPELL);
    assert!(
        filled.contains(&dead),
        "dead group member must fill (C++ lists dead)"
    );
    for filled_victim in filled {
        apply_one(&mut map, caster, HEAL_SPELL, filled_victim);
    }
    assert_eq!(
        health(&map, dead),
        0,
        "dead filled member takes no heal (C++ :1748 backstop)"
    );
    assert!(
        health(&map, ally) > 4000,
        "live filled member takes the heal"
    );
}

// JEF-478 anti-regression (energize leg): the dead
// member fills end-to-end and still takes no power
// (the 564 `:1958` backstop); live members take it.
#[test]
fn antireg_478_dead_member_fills_but_takes_no_energize() {
    let (mut map, caster, ally, dead) = group_trio(62);
    for member in [caster, ally, dead] {
        if let Some(u) = map.unit_base_mut(member) {
            u.world
                .object
                .values_mut()
                .set_u32(offsets::UNIT_FIELD_MAXPOWER1, 5000);
        }
        map.unit_set_power(member, power::MANA, 0);
    }
    let filled = trio_fill(&map, caster, ENERGIZE_SPELL);
    assert!(
        filled.contains(&dead),
        "dead group member must fill (C++ lists dead)"
    );
    for filled_victim in filled {
        apply_one(&mut map, caster, ENERGIZE_SPELL, filled_victim);
    }
    assert_eq!(
        mana(&map, dead),
        0,
        "dead filled member takes no power (C++ :1958 backstop)"
    );
    assert_eq!(mana(&map, ally), 100, "live filled member takes the power");
    assert_eq!(mana(&map, caster), 100, "live caster takes the power");
}

// JEF-478 anti-regression (threat leg): the dead
// member fills end-to-end and the threat arm writes
// nothing for it (the 564 `:3403` backstop: player
// victims take no flat threat and gain no table).
#[test]
fn antireg_478_dead_member_fills_but_takes_no_threat() {
    let (mut map, caster, ally, dead) = group_trio(63);
    let filled = trio_fill(&map, caster, THREAT_SPELL);
    assert!(
        filled.contains(&dead),
        "dead group member must fill (C++ lists dead)"
    );
    for filled_victim in filled {
        apply_one(&mut map, caster, THREAT_SPELL, filled_victim);
    }
    assert_threat(&map, dead, caster, 0.0);
    assert_threat(&map, ally, caster, 0.0);
    for member in [caster, ally, dead] {
        assert!(
            !map.ai.contains_key(&member),
            "fill+execute creates no threat state for group members"
        );
    }
}

// ---------------------------------------------------------------------------
// Melee AP + weapon-fit + ranged-AP (`SpellCaster.cpp:1017`).
// ---------------------------------------------------------------------------

/// Zero the victim's physical resistance so melee
/// school-damage pins read exact.
fn zero_armor(map: &mut Map, guid: ObjectGuid) {
    if let Some(creature) = map.creatures.get_mut(&guid) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_RESISTANCES, 0);
    }
}

/// Set caster attack power + base attack time fields.
fn set_melee_ap(map: &mut Map, caster: ObjectGuid, ap: u32, attack_ms: f32) {
    if let Some(u) = map.unit_base_mut(caster) {
        u.world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_ATTACK_POWER, ap);
        u.world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_BASEATTACKTIME, attack_ms);
    }
}

#[test]
fn melee_ap_bonus_converts_through_attack_time() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(50, 1, Vec::new());
    zero_armor(&mut map, victim);
    // JEF-507: melee spells now roll the `GetUnitCriticalChance`
    // path, and this materialized warrior carries nonzero crit —
    // zero both fields so the AP-conversion pin reads exact
    // (a crit would double the delta).
    if let Some(u) = map.unit_base_mut(caster) {
        u.world
            .object
            .values_mut()
            .set_f32(offsets::PLAYER_CRIT_PERCENTAGE, 0.0);
        u.world
            .object
            .values_mut()
            .set_f32(offsets::PLAYER_RANGED_CRIT_PERCENTAGE, 0.0);
    }
    set_melee_ap(&mut map, caster, 140, 2000.0);
    let mut spell = map.stores.spells.spells[&MELEE_SPELL].clone();
    // CANT_CRIT (`AttributesEx2` bit 29): this 60-vs-1 fixture
    // carries live melee crit chance (materialized field plus the
    // uphill skill adjustment), and JEF-507 rolls it — pin the bit
    // on the clone (store untouched) so the AP pin reads exact.
    spell.attributes_ex2 |= 0x2000_0000;
    // No AP-bonus auras: weapon-based melee lands the
    // bare base.
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 10, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 10, "bare weapon base");
    // Victim-side melee AP attacker bonus 14:
    // 14 / 14 * 2.0s = 2.
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::MELEE_ATTACK_POWER_ATTACKER_BONUS,
        0,
        14,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 10, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 12, "AP converts to damage");
}

#[test]
fn melee_ap_ranged_subset_uses_ranged_fields() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(51, 1, Vec::new());
    zero_armor(&mut map, victim);
    if let Some(u) = map.unit_base_mut(caster) {
        u.world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_RANGED_ATTACK_POWER, 140);
        u.world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_RANGEDATTACKTIME, 2000.0);
    }
    let spell = map.stores.spells.spells[&RANGED_SPELL].clone();
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 10, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 10, "bare ranged base");
    push_aura(
        &mut map,
        victim,
        caster,
        MOD_SRC,
        aura_type::RANGED_ATTACK_POWER_ATTACKER_BONUS,
        0,
        14,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 10, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 12, "ranged AP converts");
}

#[test]
fn weapon_fit_gates_melee_done() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(52, 1, Vec::new());
    zero_armor(&mut map, victim);
    let spell = map.stores.spells.spells[&MELEE_SPELL].clone();
    // Restricted source (swords), no weapon equipped:
    // the flat is dropped.
    push_aura(
        &mut map,
        caster,
        caster,
        91_130,
        aura_type::MOD_DAMAGE_DONE,
        3,
        10,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 10, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 10, "unfit flat dropped");
}

#[test]
fn weapon_fit_passes_with_matching_weapon() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup_with(53, 1, Vec::new(), |_| {});
    zero_armor(&mut map, victim);
    // Equip a sword in the main hand.
    if let Some(entry) = map.players.get_mut(&caster) {
        entry
            .player
            .deferred
            .inventory
            .push(inv_row(701, SWORD_ID, 1, 15, 100));
    }
    let spell = map.stores.spells.spells[&MELEE_SPELL].clone();
    push_aura(
        &mut map,
        caster,
        caster,
        91_130,
        aura_type::MOD_DAMAGE_DONE,
        3,
        10,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 10, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 20, "fitted flat applies");
    // A cloth item is not a weapon: still dropped.
    if let Some(entry) = map.players.get_mut(&caster) {
        entry.player.deferred.inventory.clear();
        entry
            .player
            .deferred
            .inventory
            .push(inv_row(702, CLOTH_ID, 1, 15, 100));
    }
    let before = health(&map, victim);
    map.school_damage(caster, &spell, victim, 10, 0, None, None, None);
    assert_eq!(before - health(&map, victim), 10, "wrong class dropped");
}

// ---------------------------------------------------------------------------
// Totem delegation (`SpellCaster.cpp:1189/1304`).
// ---------------------------------------------------------------------------

#[test]
fn totem_heal_and_damage_use_owner_bonus() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(54, 1, Vec::new());
    // The totem "casts" with the owner beside it.
    let totem = summon_at(&mut map, -8946.0);
    map.totems.insert(
        totem,
        TotemState {
            owner: caster,
            slot: None,
            totem_spell_id: 0,
            active: true,
            duration_ms: None,
            victim: ObjectGuid::EMPTY,
        },
    );
    let heal = map.stores.spells.spells[&HEAL_SPELL].clone();
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_SRC,
        aura_type::MOD_HEALING_DONE_PERCENT,
        0,
        50,
    );
    // Owner percent aura: totem-cast equals owner-cast.
    let via_totem = map.spell_healing_bonus_done(totem, &heal, 0, 100.0, false, 1, None);
    let via_owner = map.spell_healing_bonus_done(caster, &heal, 0, 100.0, false, 1, None);
    assert_f32_eq(via_totem, via_owner, "heal delegates to owner");
    assert!(via_owner > 100.0, "owner bonus visible");
    let magic = map.stores.spells.spells[&MAGIC_SPELL].clone();
    let via_totem = map.spell_damage_bonus_done(totem, victim, &magic, 0, 100.0, false, 1, None);
    let via_owner = map.spell_damage_bonus_done(caster, victim, &magic, 0, 100.0, false, 1, None);
    assert_f32_eq(via_totem, via_owner, "damage delegates to owner");
}

// ---------------------------------------------------------------------------
// Off-hand swings + pet melee-Done (`Unit.cpp:419-427`).
// ---------------------------------------------------------------------------

#[test]
fn offhand_swing_uses_offhand_fields() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup_with(55, 1, vec![inv_row(703, SWORD_ID, 1, 16, 100)], |_| {});
    assert!(map.have_offhand_weapon(caster), "slot-16 sword counts");
    zero_armor(&mut map, victim);
    // Pin exact damage ranges per hand on the attacker.
    for (min_field, max_field, lo, hi) in [
        (
            offsets::UNIT_FIELD_MINDAMAGE,
            offsets::UNIT_FIELD_MAXDAMAGE,
            50.0,
            50.0,
        ),
        (
            offsets::UNIT_FIELD_MINOFFHANDDAMAGE,
            offsets::UNIT_FIELD_MAXOFFHANDDAMAGE,
            30.0,
            30.0,
        ),
    ] {
        if let Some(u) = map.unit_base_mut(caster) {
            u.world.object.values_mut().set_f32(min_field, lo);
            u.world.object.values_mut().set_f32(max_field, hi);
        }
    }
    assert_eq!(map.melee_base_damage(caster, victim, false), 50);
    assert_eq!(map.melee_base_damage(caster, victim, true), 30);
    // The swing path schedules the off-hand timer.
    map.unit_base_mut(caster).expect("base").attack_timers = [0, 0];
    map.unit_base_mut(caster).expect("base").melee_victim = Some(victim);
    map.update_melee_attacking(caster);
    assert!(
        map.unit_base(caster).expect("base").attack_timers[1] > 0
            || map.unit_base(caster).expect("base").attack_timers[0] > 0,
        "a swing timer fired"
    );
}

/// JEF-268: post-armor stochastic rounding in
/// `melee_base_damage` (`Unit.cpp:1344`). The old
/// dither-before-armor plus truncating `as u32`
/// collapsed every sub-2.0 roll to exactly 1; a
/// pinned 1.9 roll against L1-scale armor must show
/// 2s again.
#[test]
fn melee_base_damage_dithers_after_armor() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(268, 1, Vec::new());
    if let Some(u) = map.unit_base_mut(caster) {
        u.world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 1.9);
        u.world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 1.9);
        u.world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_LEVEL, 1);
    }
    if let Some(creature) = map.creatures.get_mut(&victim) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_RESISTANCES, 100);
    }
    // 1.9 against armor 100 at attacker level 1
    // reduces to ~1.58, so post-armor dither lands 2
    // ~58% of the time (old code: always 1).
    let mut twos = 0u32;
    for _ in 0..500 {
        if map.melee_base_damage(caster, victim, false) == 2 {
            twos += 1;
        }
    }
    assert!(
        twos >= 75,
        "post-armor dither must show 2s (got {twos}/500)"
    );
}

#[test]
fn dual_wield_adds_white_miss_penalty() {
    // Identical pairs; only the off-hand differs, so the
    // delta is exactly the dual-wield penalty.
    // Adult victims: the sub-10 low-level scale would
    // shrink both sides and hide the delta.
    fn adult(map: &mut Map, guid: ObjectGuid) {
        if let Some(creature) = map.creatures.get_mut(&guid) {
            creature
                .unit
                .world
                .object
                .values_mut()
                .set_u32(offsets::UNIT_FIELD_LEVEL, 60);
        }
    }
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(57, 1, Vec::new());
    adult(&mut map, victim);
    let bare = map.melee_miss_chance(caster, victim, false);
    let Fixture {
        map: mut dual_map,
        caster: dual_caster,
        victim: dual_victim,
    } = setup_with(58, 1, vec![inv_row(705, SWORD_ID, 1, 16, 100)], |_| {});
    adult(&mut dual_map, dual_victim);
    let dual = dual_map.melee_miss_chance(dual_caster, dual_victim, false);
    assert!(
        (dual - bare - 19.0).abs() < 0.001,
        "dual-wield adds exactly 19% white miss"
    );
}

#[test]
fn weapon_fit_gates_melee_hit_chance() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(62, 1, Vec::new());
    // Adult victim: keeps the base miss off the clamps.
    if let Some(creature) = map.creatures.get_mut(&victim) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_LEVEL, 60);
    }
    let spell = map.stores.spells.spells[&MELEE_SPELL].clone();
    let bare = map.melee_spell_hit_chance(caster, victim, &spell, None);
    // Restricted hit source (swords), no weapon
    // equipped: no cut.
    push_aura(
        &mut map,
        caster,
        caster,
        91_130,
        aura_type::MOD_HIT_CHANCE,
        0,
        5,
    );
    let unfit = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert_f32_eq(unfit, bare, "unfit hit aura ignored");
    // Equip a sword: the cut lands.
    if let Some(entry) = map.players.get_mut(&caster) {
        entry
            .player
            .deferred
            .inventory
            .push(inv_row(707, SWORD_ID, 1, 15, 100));
    }
    let fitted = map.melee_spell_hit_chance(caster, victim, &spell, None);
    assert!(
        (fitted - bare - 5.0).abs() < 0.001,
        "fitted hit aura cuts 5"
    );
}

#[test]
fn magic_done_percent_gates_cover_wands_and_seals() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(64, 1, Vec::new());
    zero_armor(&mut map, victim);
    let plain = map.stores.spells.spells[&MAGIC_SPELL].clone();
    let before = health(&map, victim);
    map.school_damage(caster, &plain, victim, 100, 0, None, None, None);
    let base = before - health(&map, victim);
    assert!(base > 0, "baseline lands");
    // Restricted aura source on an independent cast:
    // general arm needs both sides unrestricted.
    push_aura(
        &mut map,
        caster,
        caster,
        91_130,
        aura_type::MOD_DAMAGE_PERCENT_DONE,
        1,
        50,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &plain, victim, 100, 0, None, None, None);
    assert_eq!(
        before - health(&map, victim),
        base,
        "restricted source drops"
    );
    // Wand-like cast (weapon class) with an independent
    // aura: the cast-side gate drops it too.
    let wandlike = map.stores.spells.spells[&91_131].clone();
    push_aura(
        &mut map,
        caster,
        caster,
        MOD_SRC,
        aura_type::MOD_DAMAGE_PERCENT_DONE,
        1,
        50,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &wandlike, victim, 100, 0, None, None, None);
    assert_eq!(
        before - health(&map, victim),
        base,
        "weapon-class cast drops the general arm"
    );
}

#[test]
fn magic_done_seal_arm_applies_fitted_percent() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(65, 1, Vec::new());
    zero_armor(&mut map, victim);
    let seal = map.stores.spells.spells[&91_132].clone();
    let before = health(&map, victim);
    map.school_damage(caster, &seal, victim, 100, 0, None, None, None);
    let base = before - health(&map, victim);
    assert!(base > 0, "seal baseline lands");
    // Restricted (sword) percent aura, no weapon: both
    // arms skip.
    push_aura(
        &mut map,
        caster,
        caster,
        91_130,
        aura_type::MOD_DAMAGE_PERCENT_DONE,
        1,
        50,
    );
    let before = health(&map, victim);
    map.school_damage(caster, &seal, victim, 100, 0, None, None, None);
    assert_eq!(before - health(&map, victim), base, "unfit seal drops");
    // Equip a sword: the seal arm applies +50%.
    if let Some(entry) = map.players.get_mut(&caster) {
        entry
            .player
            .deferred
            .inventory
            .push(inv_row(708, SWORD_ID, 1, 15, 100));
    }
    let before = health(&map, victim);
    map.school_damage(caster, &seal, victim, 100, 0, None, None, None);
    let sealed = before - health(&map, victim);
    #[allow(clippy::cast_precision_loss)]
    let (sealed, want) = (sealed as f32, base as f32 * 1.5);
    assert_f32_eq(sealed, want, "seal arm applies fitted +50%");
}

#[test]
fn thrown_nonstackable_loses_durability() {
    let Fixture {
        mut map, caster, ..
    } = setup_with(56, 1, vec![inv_row(704, THROWN_ID, 1, 17, 10)], |_| {});
    let shot = map.stores.spells.spells[&RANGED_SHOT].clone();
    map.take_ammo(caster, &shot);
    let durability = map
        .players
        .get(&caster)
        .expect("player")
        .player
        .deferred
        .inventory
        .iter()
        .find(|r| r.slot == 17)
        .map(|r| r.item.durability)
        .expect("thrown row");
    assert_eq!(durability, 9, "one durability point lost");
}

// Batch-5a red legs (JEF-453, coordinator-written, #[ignore]d for
// fixer adoption). Each asserts the FIXED behavior and fails on
// current code; quoted RED values recorded by the coordinator run.
const DISARM_SPELL: u32 = 91_114;

fn disarm_entry() -> SpellEntry {
    SpellEntry {
        id: DISARM_SPELL,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura_type::MOD_DISARM,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn mindamage_of(map: &mut Map, guid: ObjectGuid) -> f32 {
    map.creatures
        .get_mut(&guid)
        .expect("victim creature")
        .unit
        .world
        .object
        .values()
        .get_f32(offsets::UNIT_FIELD_MINDAMAGE)
}

/// `UNIT_FLAG_DISARMED` (`UnitDefines.h:562`); the production
/// const lives in `spells.rs` (module-private), so the DRV-20
/// legs pin the bit value here.
const UNIT_FLAG_DISARMED: u32 = 0x0020_0000;

/// Plant a BASE virtual weapon on a creature: the INFO word's
/// class byte = weapon, the `HasWeapon` shape
/// (`Creature.cpp:4081`). Direct field plant (the DRV-21 leg's
/// precedent): the lite item store has no test ctor.
fn plant_virtual_weapon(map: &mut Map, guid: ObjectGuid) {
    map.creatures
        .get_mut(&guid)
        .expect("victim creature")
        .unit
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_VIRTUAL_ITEM_INFO, 2);
}

fn damage_field_of(map: &mut Map, guid: ObjectGuid, field: u16) -> f32 {
    map.creatures
        .get_mut(&guid)
        .expect("victim creature")
        .unit
        .world
        .object
        .values()
        .get_f32(field)
}

fn has_disarm_flag(map: &mut Map, guid: ObjectGuid) -> bool {
    map.creatures
        .get_mut(&guid)
        .expect("victim creature")
        .unit
        .world
        .object
        .values()
        .get_u32(offsets::UNIT_FIELD_FLAGS)
        & UNIT_FLAG_DISARMED
        != 0
}

// EXC-DRV-20 CLOSED by JEF-453: a disarmed weaponed creature
// deals x0.4 BASE damage (`Creature::UpdateDamagePhysical`,
// `StatSystem.cpp:904-909`); offhand/ranged keep the uncut
// factor (`CanUseEquippedWeapon` bites BASE only,
// `Unit.h:976-990`), and the victim carries the disarm flag.
#[test]
fn probe_drv20_disarm_cuts_creature_damage() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(45, 1, Vec::new());
    plant_virtual_weapon(&mut map, victim);
    map.refresh_weapon_damage_fields(victim);
    let base = mindamage_of(&mut map, victim);
    assert!(base > 0.0, "fixture must give the victim nonzero damage");
    let off_base = damage_field_of(&mut map, victim, offsets::UNIT_FIELD_MINOFFHANDDAMAGE);
    let rng_base = damage_field_of(&mut map, victim, offsets::UNIT_FIELD_MINRANGEDDAMAGE);
    assert!(
        !has_disarm_flag(&mut map, victim),
        "victim starts without the disarm flag"
    );
    let spell = disarm_entry();
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(victim)
            .iter()
            .any(|h| h.spell_id == DISARM_SPELL),
        "fixture must land the disarm aura on the victim"
    );
    assert!(
        has_disarm_flag(&mut map, victim),
        "disarm aura must set the disarm flag"
    );
    map.refresh_weapon_damage_fields(victim);
    let disarmed = mindamage_of(&mut map, victim);
    assert!(
        (disarmed - base * 0.4).abs() < 0.001,
        "disarmed damage must be x0.4 of {base}, got {disarmed}"
    );
    let off = damage_field_of(&mut map, victim, offsets::UNIT_FIELD_MINOFFHANDDAMAGE);
    let rng = damage_field_of(&mut map, victim, offsets::UNIT_FIELD_MINRANGEDDAMAGE);
    assert!(
        (off - off_base).abs() < 0.001,
        "offhand keeps the uncut factor: {off_base} vs {off}"
    );
    assert!(
        (rng - rng_base).abs() < 0.001,
        "ranged keeps the uncut factor: {rng_base} vs {rng}"
    );
}

// EXC-DRV-20 control (CLOSED by JEF-453): a disarmed creature
// with NO virtual weapon keeps its damage (`HasWeapon` false,
// `Creature.cpp:4081`), flag set or not.
#[test]
fn drv20_unarmed_disarm_changes_nothing() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(145, 1, Vec::new());
    map.refresh_weapon_damage_fields(victim);
    let base = mindamage_of(&mut map, victim);
    assert!(base > 0.0, "fixture must give the victim nonzero damage");
    let spell = disarm_entry();
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(victim)
            .iter()
            .any(|h| h.spell_id == DISARM_SPELL),
        "fixture must land the disarm aura on the victim"
    );
    assert!(
        has_disarm_flag(&mut map, victim),
        "flag still lands on the unarmed victim"
    );
    map.refresh_weapon_damage_fields(victim);
    let disarmed = mindamage_of(&mut map, victim);
    assert!(
        (disarmed - base).abs() < 0.001,
        "unarmed damage must stay {base}, got {disarmed}"
    );
}

// EXC-DRV-20 removal (CLOSED by JEF-453): when the disarm aura
// leaves, the flag clears and BASE damage restores without a
// manual refresh (the remove funnel triggers it,
// `SpellAuras.cpp:3436`).
#[test]
fn drv20_disarm_removal_restores_damage() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(245, 1, Vec::new());
    plant_virtual_weapon(&mut map, victim);
    map.refresh_weapon_damage_fields(victim);
    let base = mindamage_of(&mut map, victim);
    assert!(base > 0.0, "fixture must give the victim nonzero damage");
    let spell = disarm_entry();
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [None, None, None],
        false,
        false,
        [false; 3],
    );
    map.refresh_weapon_damage_fields(victim);
    let disarmed = mindamage_of(&mut map, victim);
    assert!(
        (disarmed - base * 0.4).abs() < 0.001,
        "setup must cut damage to x0.4 of {base}, got {disarmed}"
    );
    map.remove_spells_causing_aura(victim, aura_type::MOD_DISARM);
    assert!(
        !has_disarm_flag(&mut map, victim),
        "removal must clear the disarm flag"
    );
    let restored = mindamage_of(&mut map, victim);
    assert!(
        (restored - base).abs() < 0.001,
        "removal must restore damage to {base}, got {restored}"
    );
}

// EXC-DRV-21 CLOSED by JEF-453: the creature 30pct factor feeds
// the field-read AP total incl the multiplier
// (`GetTotalAttackPowerValue`, `Unit.cpp:8137-8161`). The rig
// cannot plant the mult field (zero writers until EXC-DRV-10),
// so the planted-field unit leg is primary. The 30pct rule
// damps the x1.5 AP total to a x1.15 factor (0.7 + 0.3*1.5),
// not x1.5 damage: pre-fix the mult is ignored and scaled ==
// base, post-fix scaled lands in the 1%-band around base*1.15.
#[test]
fn probe_drv21_creature_ap_uses_mult() {
    let Fixture {
        mut map, victim, ..
    } = setup(46, 1, Vec::new());
    let mods = map
        .creatures
        .get(&victim)
        .expect("victim creature")
        .unit
        .attack_power_mods;
    assert_eq!(
        mods.map(f32::to_bits),
        [0.0f32, 0.0].map(f32::to_bits),
        "fixture must start with zero AP mods, got {mods:?}"
    );
    map.refresh_weapon_damage_fields(victim);
    let base = mindamage_of(&mut map, victim);
    assert!(base > 0.0, "fixture must give the victim nonzero damage");
    map.creatures
        .get_mut(&victim)
        .expect("victim creature")
        .unit
        .world
        .object
        .values_mut()
        .set_f32(offsets::UNIT_FIELD_ATTACK_POWER_MULTIPLIER, 0.5);
    map.refresh_weapon_damage_fields(victim);
    let scaled = mindamage_of(&mut map, victim);
    assert!(
        (scaled - base * 1.15).abs() < base * 0.01,
        "x1.5 AP mult must scale damage to ~x1.15 of {base}, got {scaled}"
    );
}

// EXC-DRV-21 floor leg (CLOSED by JEF-453): a negative AP sum
// floors at 0 before the mult (`Unit.cpp:8152-8154`), so the
// factor bottoms at x0.7. Plants both representations
// (register halves + int field words); pre-fix the raw
// negative sum drives the factor below 0.7.
#[test]
fn drv21_negative_ap_sum_floors_factor() {
    let Fixture {
        mut map, victim, ..
    } = setup(47, 1, Vec::new());
    map.refresh_weapon_damage_fields(victim);
    let base = mindamage_of(&mut map, victim);
    assert!(base > 0.0, "fixture must give the victim nonzero damage");
    let base_ap = map
        .creatures
        .get(&victim)
        .expect("victim creature")
        .unit
        .base_attack_power;
    assert!(
        base_ap > 0.0,
        "fixture must give the victim positive base AP, got {base_ap}"
    );
    let neg = -(base_ap + 50.0);
    #[allow(clippy::cast_possible_truncation)]
    let neg_i16 = neg as i16;
    let creature = map.creatures.get_mut(&victim).expect("victim creature");
    creature.unit.attack_power_mods = [0.0, neg];
    let values = creature.unit.world.object.values_mut();
    values.set_i16(offsets::UNIT_FIELD_ATTACK_POWER_MODS, 0, 0);
    values.set_i16(offsets::UNIT_FIELD_ATTACK_POWER_MODS, 1, neg_i16);
    map.refresh_weapon_damage_fields(victim);
    let floored = mindamage_of(&mut map, victim);
    assert!(
        (floored - base * 0.7).abs() < base * 0.01,
        "floored AP must scale damage to ~x0.7 of {base}, got {floored}"
    );
}

// Batch-5b red legs (JEF-454, coordinator-written, #[ignore]d for
// fixer adoption). 16b/16c/17 assert FIXED behavior and fail on
// current code; 16a/16d are GREEN characterization pins of the gap
// (their fix needs new stores) for the fixer to flip.
const B5B_EQUIP_SPELL_PROTO: u32 = 91_201;
const B5B_EQUIP_SPELL: u32 = 91_202;
const B5B_BOW_PROTO: u32 = 91_203;
const B5B_ARROW_PROTO: u32 = 91_204;
const B5B_TWOROW_PROTO: u32 = 91_205;
const B5B_ENCHANT_PROTO: u32 = 91_206;
const B5B_SET_PROTO_A: u32 = 91_207;
const B5B_SET_PROTO_B: u32 = 91_208;
const SMSG_ATTACKERSTATEUPDATE: u16 = 330;

fn b5b_row(item_id: u32, item_guid: u32, bag: u32, slot: u8) -> InventoryRow {
    InventoryRow {
        item: ItemInstanceRow {
            creator_guid: 0,
            gift_creator_guid: 0,
            count: 1,
            duration: 0,
            charges: String::new(),
            flags: 0,
            enchantments: String::new(),
            random_property_id: 0,
            durability: 100,
            text: 0,
            item_guid,
            item_id,
            generated_loot: 0,
        },
        bag,
        slot,
    }
}

fn b5b_equip_aura_entry() -> SpellEntry {
    SpellEntry {
        id: B5B_EQUIP_SPELL,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura_type::MOD_STAT,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[test]
fn probe_454_equip_spell_dispatches() {
    let mut proto = item_proto(B5B_EQUIP_SPELL_PROTO, 4, 1, 5, 1);
    proto.spells[0] = ItemSpell {
        spell_id: B5B_EQUIP_SPELL,
        trigger: 1,
        ..Default::default()
    };
    let Fixture {
        mut map, caster, ..
    } = setup_with(
        101,
        1,
        vec![b5b_row(B5B_EQUIP_SPELL_PROTO, 501, 0, 4)],
        |stores| {
            stores.item_prototypes.insert_for_tests(proto.clone());
            stores
                .spells
                .spells
                .insert(B5B_EQUIP_SPELL, b5b_equip_aura_entry());
        },
    );
    {
        let stores = Arc::clone(&map.stores);
        map.players
            .get_mut(&caster)
            .expect("caster")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
    }
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == B5B_EQUIP_SPELL),
        "equipping a trigger-1 item must dispatch its spell as an aura"
    );
}

#[test]
fn probe_454_ammo_applies() {
    let mut bow = item_proto(B5B_BOW_PROTO, 2, 2, 15, 1);
    bow.damages[0] = mangos_world_data::item_prototype::ItemDamage {
        min: 10.0,
        max: 20.0,
        damage_type: 0,
    };
    bow.delay = 2000;
    let mut arrows = item_proto(B5B_ARROW_PROTO, 6, 2, 24, 200);
    arrows.damages[0] = mangos_world_data::item_prototype::ItemDamage {
        min: 4.0,
        max: 6.0,
        damage_type: 0,
    };
    arrows.allowable_class = 1;
    arrows.allowable_race = 1;
    let Fixture {
        mut map, caster, ..
    } = setup_with(
        102,
        1,
        vec![
            b5b_row(B5B_BOW_PROTO, 502, 0, 17),
            b5b_row(B5B_ARROW_PROTO, 503, 1, 0),
        ],
        |stores| {
            stores.item_prototypes.insert_for_tests(bow.clone());
            stores.item_prototypes.insert_for_tests(arrows.clone());
        },
    );
    let ranged_before = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_MINRANGEDDAMAGE);
    assert!(ranged_before > 0.0, "bow must route to the ranged slot");
    map.set_ammo(caster, B5B_ARROW_PROTO);
    let ammo_id = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_u32(offsets::PLAYER_AMMO_ID);
    assert_eq!(ammo_id, B5B_ARROW_PROTO, "set_ammo must pass its gates");
    {
        let stores = Arc::clone(&map.stores);
        map.players
            .get_mut(&caster)
            .expect("caster")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
    }
    let ranged_after = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_MINRANGEDDAMAGE);
    assert!(
        (ranged_after - ranged_before).abs() > 0.001,
        "setting ammo must move ranged damage, stayed {ranged_before}"
    );
}

fn b5b_skip_packed_guid(body: &[u8], mut at: usize) -> usize {
    let mask = body[at];
    at += 1;
    at += mask.count_ones() as usize;
    at
}

fn b5b_attacker_state_counts(body: &[u8]) -> (u32, u8, Vec<u32>) {
    let mut at = 4;
    at = b5b_skip_packed_guid(body, at);
    at = b5b_skip_packed_guid(body, at);
    let damage = u32::from_le_bytes(body[at..at + 4].try_into().expect("damage"));
    at += 4;
    let count = body[at];
    at += 1;
    let mut schools = Vec::new();
    for _ in 0..count {
        let school = u32::from_le_bytes(body[at..at + 4].try_into().expect("school"));
        schools.push(school);
        at += 4 + 4 + 4 + 4 + 4;
    }
    (damage, count, schools)
}

#[test]
fn probe_454_multirow_count_school() {
    let mut sword = item_proto(B5B_TWOROW_PROTO, 2, 7, 13, 1);
    sword.damages[0] = mangos_world_data::item_prototype::ItemDamage {
        min: 10.0,
        max: 20.0,
        damage_type: 0,
    };
    sword.damages[1] = mangos_world_data::item_prototype::ItemDamage {
        min: 5.0,
        max: 15.0,
        damage_type: 2,
    };
    sword.delay = 2000;
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup_with(
        103,
        1,
        vec![b5b_row(B5B_TWOROW_PROTO, 504, 0, 15)],
        |stores| {
            stores.item_prototypes.insert_for_tests(sword.clone());
        },
    );
    let _ = map.drain_events();
    map.unit_base_mut(caster).expect("base").melee_victim = Some(victim);
    let mut saw_two_row_hit = false;
    let mut damaging_hits = 0;
    for _ in 0..30 {
        map.unit_base_mut(caster).expect("base").attack_timers = [0, 0];
        map.update_melee_attacking(caster);
        for event in map.drain_events() {
            if let MapEvent::Packet { packet, .. } = event {
                if packet.opcode() != SMSG_ATTACKERSTATEUPDATE {
                    continue;
                }
                let (damage, count, schools) = b5b_attacker_state_counts(packet.body());
                if damage > 0 {
                    damaging_hits += 1;
                }
                if count == 2 && schools == vec![0, 2] {
                    saw_two_row_hit = true;
                }
            }
        }
    }
    assert!(damaging_hits > 0, "fixture must land damaging swings");
    assert!(
        saw_two_row_hit,
        "a damaging swing must land both rows with schools [0, 2]"
    );
}

#[test]
fn leg_454_enchant_stats_apply() {
    const ENCHANT_SPELL: u32 = 91_210;
    let mut chest = item_proto(B5B_ENCHANT_PROTO, 4, 1, 5, 1);
    chest.stats[0] = mangos_world_data::item_prototype::ItemStat {
        stat_type: 4,
        value: 10,
    };
    let mut row = b5b_row(B5B_ENCHANT_PROTO, 505, 0, 4);
    row.item.enchantments = "1 0 0 0 0 0 0".to_owned();
    let Fixture { map, caster, .. } = setup_with(104, 1, vec![row], |stores| {
        stores.item_prototypes.insert_for_tests(chest.clone());
        stores.item_prototypes.insert_enchantment_for_tests(
            mangos_world_data::item_enchantment::ItemEnchantmentEntry {
                id: 1,
                slot: 0,
                effects: [
                    mangos_world_data::item_enchantment::ItemEnchantmentEffect {
                        effect_type:
                            mangos_world_data::item_enchantment::ITEM_ENCHANTMENT_TYPE_STAT,
                        amount: 7,
                        spell_id: 4,
                    },
                    mangos_world_data::item_enchantment::ItemEnchantmentEffect {
                        effect_type:
                            mangos_world_data::item_enchantment::ITEM_ENCHANTMENT_TYPE_EQUIP_SPELL,
                        amount: 0,
                        spell_id: ENCHANT_SPELL,
                    },
                    mangos_world_data::item_enchantment::ItemEnchantmentEffect::default(),
                ],
            },
        );
    });
    let player = &map.players.get(&caster).expect("caster").player;
    let strength = player.unit.stat(STAT_STRENGTH);
    let create = player.unit.create_stats[STAT_STRENGTH];
    assert!(
        (strength - (create + 10.0 + 7.0)).abs() < f32::EPSILON,
        "FIX PIN: enchanted row contributes proto stats plus the enchant term (str {strength}, create {create})"
    );
    #[allow(clippy::cast_possible_truncation)]
    let idx = STAT_STRENGTH as u16;
    let pos = player
        .unit
        .world
        .object
        .values()
        .get_f32(offsets::PLAYER_FIELD_POSSTAT0 + idx);
    assert!(
        (pos - 17.0).abs() < f32::EPSILON,
        "FIX PIN: enchant term seeds the pos display half with the proto split (pos {pos})"
    );
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == ENCHANT_SPELL && h.from_equip),
        "FIX PIN: enchant EQUIP_SPELL joins the equip-spell desired set"
    );
}

#[test]
fn leg_454_set_threshold_dispatches() {
    const SET_SPELL: u32 = 91_209;
    let mut piece_a = item_proto(B5B_SET_PROTO_A, 4, 1, 5, 1);
    piece_a.item_set = 99;
    let mut piece_b = item_proto(B5B_SET_PROTO_B, 4, 1, 7, 1);
    piece_b.item_set = 99;
    let Fixture {
        mut map, caster, ..
    } = setup_with(
        105,
        1,
        vec![
            b5b_row(B5B_SET_PROTO_A, 506, 0, 4),
            b5b_row(B5B_SET_PROTO_B, 507, 0, 6),
        ],
        |stores| {
            stores.item_prototypes.insert_for_tests(piece_a.clone());
            stores.item_prototypes.insert_for_tests(piece_b.clone());
            stores.item_prototypes.insert_set_for_tests(
                mangos_world_data::item_set::ItemSetEntry {
                    id: 99,
                    spells: [SET_SPELL, 0, 0, 0, 0, 0, 0, 0],
                    thresholds: [2, 0, 0, 0, 0, 0, 0, 0],
                    required_skill: 0,
                    required_skill_rank: 0,
                },
            );
            stores.spells.spells.insert(
                SET_SPELL,
                SpellEntry {
                    id: SET_SPELL,
                    effects: [
                        SpellEffectData {
                            effect: effect::APPLY_AURA,
                            apply_aura_name: aura_type::MOD_STAT,
                            misc_value: 0,
                            base_points: 9,
                            die_sides: 1,
                            ..Default::default()
                        },
                        SpellEffectData::default(),
                        SpellEffectData::default(),
                    ],
                    ..Default::default()
                },
            );
        },
    );
    // 2pc: materialize stages the threshold holder.
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == SET_SPELL && h.from_equip),
        "FIX PIN: 2pc set must grant its threshold aura"
    );
    // Upgrade the staged minimal through the post-refresh so the drop
    // below exercises the removal funnel, not the minimal prune.
    map.reconcile_equipped_spells(caster);
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == SET_SPELL && h.effects.iter().any(Option::is_some)),
        "FIX PIN: post-refresh must upgrade the threshold holder to real effects"
    );
    // 1pc: unequipping a piece drops the threshold aura.
    let pre = map
        .players
        .get(&caster)
        .expect("caster")
        .player
        .deferred
        .inventory
        .clone();
    map.players
        .get_mut(&caster)
        .expect("caster")
        .player
        .deferred
        .inventory
        .retain(|row| row.item.item_id != B5B_SET_PROTO_B);
    map.sync_inventory(caster, &pre);
    assert!(
        !map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == SET_SPELL),
        "FIX PIN: dropping to 1pc must remove the threshold aura"
    );
}

// Batch-5b red legs (JEF-455 part 1, coordinator-written,
// #[ignore]d for fixer adoption). All assert FIXED behavior.
const B5B_RANGED_AP_SPELL: u32 = 91_301;
const B5B_AP_PCT_SPELL: u32 = 91_302;
const B5B_RESIST_SPELL: u32 = 91_303;
const B5B_INT_ARMOR_SPELL: u32 = 91_304;
const B5B_DMG_FLAT_SPELL: u32 = 91_305;
const B5B_DRV26_PCT_SPELL: u32 = 91_306;
const B5B_DRV26_FLAT_SPELL: u32 = 91_307;
const B5B_DRV26_ENERGY_SPELL: u32 = 91_308;
const B5B_POWER_PCT_SPELL: u32 = 91_309;
const B5B_SCORPID_STING_SPELL: u32 = 91_310;
const B5B_OVERRIDE_SCRIPTS_SPELL: u32 = 91_311;
const B5B_OFFHAND_PROTO: u32 = 91_312;
const B5B_WAND_GATE_SPELL: u32 = 91_313;
const B5B_AURA100_PIN_SPELL: u32 = 91_314;
const B5B_PREDATORY_SPELL: u32 = 91_315;
const B5B_PREDATORY_ICON_DECOY_SPELL: u32 = 91_316;
const B5B_PREDATORY_TYPE_DECOY_SPELL: u32 = 91_317;
const B5B_PREDATORY_TRIGGER_SPELL: u32 = 91_318;
const B5B_PREDATORY_CAT_SPELL: u32 = 91_319;
const B5B_RESIST_FLOOR_SPELL: u32 = 91_333;
const B5B_RESIST_EXCL_SPELL: u32 = 91_334;

fn b5b_aura_entry(id: u32, aura_name: u32, misc: i32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura_name,
                misc_value: misc,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[test]
fn probe_455_ranged_ap_applies() {
    let Fixture {
        mut map, caster, ..
    } = setup(106, 1, Vec::new());
    // Oracle-corrected (JEF-455 ruling): the ranged-AP
    // aura is 124 (`SpellAuraDefines.h:262`), not the
    // triage guess 100 (`AURAS_VISIBLE`, visibility-only).
    let spell = b5b_aura_entry(B5B_RANGED_AP_SPELL, aura_type::MOD_RANGED_ATTACK_POWER, 0);
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(50), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == B5B_RANGED_AP_SPELL),
        "fixture must land the ranged-AP holder"
    );
    // Oracle-corrected (JEF-455 ruling): half 0 is the
    // positive half (`StatSystem.cpp:334-335`), so +50
    // lands (50, 0).
    let (pos, neg) = {
        let v = map
            .players
            .get_mut(&caster)
            .expect("caster")
            .player
            .unit
            .values();
        (
            v.get_i16(offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MODS, 0),
            v.get_i16(offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MODS, 1),
        )
    };
    assert_eq!(
        (pos, neg),
        (50, 0),
        "ranged-AP +50 must land in the ranged mods halves"
    );
}

#[test]
fn probe_455_ap_pct_applies() {
    let Fixture {
        mut map, caster, ..
    } = setup(107, 1, Vec::new());
    let spell = b5b_aura_entry(B5B_AP_PCT_SPELL, aura_type::MOD_ATTACK_POWER_PCT, 0);
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(20), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == B5B_AP_PCT_SPELL),
        "fixture must land the AP-PCT holder"
    );
    let mult = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_ATTACK_POWER_MULTIPLIER);
    assert!(
        (mult - 0.2).abs() < 0.001,
        "AP-PCT +20 must write mult 0.2, got {mult}"
    );
}

#[test]
fn probe_455_ranged_ap_priest_control() {
    // Wand-gate control (JEF-455 ruling): priests use
    // wands, so the ranged-AP aura lands its holder but
    // never moves their ranged mods
    // (`CLASSMASK_WAND_USERS`, `SharedDefines.h:102`;
    // `SpellAuras.cpp:5036-5037`). Control, not a RED
    // leg: zero before and after.
    let Fixture {
        mut map, caster, ..
    } = setup(110, 5, Vec::new());
    let spell = b5b_aura_entry(B5B_WAND_GATE_SPELL, aura_type::MOD_RANGED_ATTACK_POWER, 0);
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(50), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == B5B_WAND_GATE_SPELL),
        "fixture must land the ranged-AP holder"
    );
    let (pos, neg) = {
        let v = map
            .players
            .get_mut(&caster)
            .expect("caster")
            .player
            .unit
            .values();
        (
            v.get_i16(offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MODS, 0),
            v.get_i16(offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MODS, 1),
        )
    };
    assert_eq!(
        (pos, neg),
        (0, 0),
        "priest ranged mods must stay zero under a ranged-AP aura"
    );
}

#[test]
fn probe_455_aura100_moves_no_ap() {
    // Wrong-id pin (JEF-455 ruling): aura 100 is
    // `AURAS_VISIBLE` (visibility-only,
    // `SpellAuras.cpp:164`), not ranged AP — planting
    // it must move no AP field. Fails loudly on any
    // future regression to the triage id.
    let Fixture {
        mut map, caster, ..
    } = setup(111, 1, Vec::new());
    let spell = b5b_aura_entry(B5B_AURA100_PIN_SPELL, 100, 0);
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(50), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == B5B_AURA100_PIN_SPELL),
        "fixture must land the aura-100 holder"
    );
    let (ranged, melee, mults) = {
        let v = map
            .players
            .get_mut(&caster)
            .expect("caster")
            .player
            .unit
            .values();
        (
            (
                v.get_i16(offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MODS, 0),
                v.get_i16(offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MODS, 1),
            ),
            (
                v.get_i16(offsets::UNIT_FIELD_ATTACK_POWER_MODS, 0),
                v.get_i16(offsets::UNIT_FIELD_ATTACK_POWER_MODS, 1),
            ),
            (
                v.get_f32(offsets::UNIT_FIELD_ATTACK_POWER_MULTIPLIER),
                v.get_f32(offsets::UNIT_FIELD_RANGED_ATTACK_POWER_MULTIPLIER),
            ),
        )
    };
    assert_eq!((ranged, melee), ((0, 0), (0, 0)));
    assert!(
        mults.0.abs() < 0.001 && mults.1.abs() < 0.001,
        "aura 100 must leave both mult fields at 0, got {mults:?}"
    );
}

#[test]
// Adopted JEF-455 DRV-12 leg: the read composes all
// four aura slots over the field.
fn probe_455_resist_slots_compose() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(108, 1, Vec::new());
    map.creatures
        .get_mut(&victim)
        .expect("victim")
        .unit
        .world
        .object
        .values_mut()
        .set_i32(offsets::UNIT_FIELD_RESISTANCES + 2, 100);
    for (id, aura_name, amount) in [
        (B5B_RESIST_SPELL, aura_type::MOD_RESISTANCE, 20),
        (B5B_RESIST_SPELL + 1, aura_type::MOD_BASE_RESISTANCE, 30),
        (B5B_RESIST_SPELL + 2, aura_type::MOD_BASE_RESISTANCE_PCT, 10),
        (B5B_RESIST_SPELL + 3, aura_type::MOD_RESISTANCE_PCT, 50),
    ] {
        let spell = b5b_aura_entry(id, aura_name, 1 << 2);
        map.apply_spell_aura(
            caster,
            &spell,
            victim,
            None,
            [Some(amount), None, None],
            false,
            false,
            [false; 3],
        );
    }
    let got = map.unit_resistance(victim, 2);
    assert_eq!(got, 244, "((100+30)*1.1+20)*1.5 composes to 244");
}

#[test]
// Adopted JEF-455 DRV-12 leg: the armor field write
// adds the 182 intellect term at refresh.
fn probe_455_intellect_armor_term() {
    let Fixture {
        mut map, caster, ..
    } = setup(109, 1, Vec::new());
    let (intellect, armor_before) = {
        let player = &mut map.players.get_mut(&caster).expect("caster").player;
        (
            player.unit.stat(mangos_entities::unit::STAT_INTELLECT),
            player
                .unit
                .values()
                .get_i32(offsets::UNIT_FIELD_RESISTANCES),
        )
    };
    let spell = b5b_aura_entry(
        B5B_INT_ARMOR_SPELL,
        aura_type::MOD_RESISTANCE_OF_STAT_PERCENT,
        1,
    );
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(50), None, None],
        false,
        false,
        [false; 3],
    );
    {
        let stores = Arc::clone(&map.stores);
        map.players
            .get_mut(&caster)
            .expect("caster")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
    }
    let armor_after = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES);
    // Coordinator allow: owned by the DRV-12 slice, which adopts this leg.
    #[allow(clippy::cast_precision_loss)]
    let moved = (armor_after - armor_before) as f32;
    assert!(
        (moved - intellect * 0.5).abs() < 1.0,
        "182 +50% must add int*0.5 armor (int {intellect}), moved {}",
        armor_after - armor_before
    );
}

#[test]
fn probe_455_resist_total_pct_floor() {
    // DRV-12 control (JEF-455): TOTAL_PCT <= 0 zeroes the
    // read (`Unit.cpp:8010-8011`). The boundary plant
    // (-100) zeroes via the guarded near-zero factor; the
    // vulnerable-victim plant (-150 on a negative field)
    // pins the floor itself — un-floored it would read
    // +25, and the 1.9 clamp passes negatives through on
    // a vulnerable field, so only the floor gives 0.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(120, 1, Vec::new());
    map.creatures
        .get_mut(&victim)
        .expect("victim")
        .unit
        .world
        .object
        .values_mut()
        .set_i32(offsets::UNIT_FIELD_RESISTANCES + 2, 100);
    let spell = b5b_aura_entry(
        B5B_RESIST_FLOOR_SPELL,
        aura_type::MOD_RESISTANCE_PCT,
        1 << 2,
    );
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [Some(-100), None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.unit_resistance(victim, 2),
        0,
        "101 -100% must zero the read"
    );
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(121, 1, Vec::new());
    map.creatures
        .get_mut(&victim)
        .expect("victim")
        .unit
        .world
        .object
        .values_mut()
        .set_i32(offsets::UNIT_FIELD_RESISTANCES + 2, -50);
    let spell = b5b_aura_entry(
        B5B_RESIST_FLOOR_SPELL,
        aura_type::MOD_RESISTANCE_PCT,
        1 << 2,
    );
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [Some(-150), None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.unit_resistance(victim, 2),
        0,
        "101 -150% on a vulnerable field must floor at 0, not +25"
    );
}

#[test]
fn probe_455_resist_exclusive_max() {
    // DRV-12 (JEF-455): aura 143 is exclusive-max per
    // school (`SpellAuras.cpp:4388-4411`): the largest
    // bonus and the largest malus apply, the rest drop.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(122, 1, Vec::new());
    map.creatures
        .get_mut(&victim)
        .expect("victim")
        .unit
        .world
        .object
        .values_mut()
        .set_i32(offsets::UNIT_FIELD_RESISTANCES + 2, 100);
    for (id, amount) in [(B5B_RESIST_EXCL_SPELL, 30), (B5B_RESIST_EXCL_SPELL + 1, 50)] {
        let spell = b5b_aura_entry(id, aura_type::MOD_RESISTANCE_EXCLUSIVE, 1 << 2);
        map.apply_spell_aura(
            caster,
            &spell,
            victim,
            None,
            [Some(amount), None, None],
            false,
            false,
            [false; 3],
        );
    }
    assert_eq!(
        map.unit_resistance(victim, 2),
        150,
        "143 max bonus wins: 100 + max(30, 50)"
    );
    let spell = b5b_aura_entry(
        B5B_RESIST_EXCL_SPELL + 2,
        aura_type::MOD_RESISTANCE_EXCLUSIVE,
        1 << 2,
    );
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [Some(-20), None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.unit_resistance(victim, 2),
        130,
        "143 max malus coexists: 100 + 50 - 20"
    );
}

#[test]
fn probe_455_intellect_armor_refresh_hook() {
    // DRV-12 (JEF-455): the 182 armor term lands on
    // apply and lifts on remove with no manual refresh
    // (C++ recalculates armor in the 182 handler,
    // `SpellAuras.cpp:4663`).
    let Fixture {
        mut map, caster, ..
    } = setup(123, 1, Vec::new());
    let armor_before = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES);
    let spell = b5b_aura_entry(
        B5B_INT_ARMOR_SPELL,
        aura_type::MOD_RESISTANCE_OF_STAT_PERCENT,
        1,
    );
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(50), None, None],
        false,
        false,
        [false; 3],
    );
    let armor_after = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES);
    assert!(
        armor_after > armor_before,
        "182 apply must move the armor field without a manual refresh: {armor_before} -> {armor_after}"
    );
    map.remove_auras_due_to_spell(caster, B5B_INT_ARMOR_SPELL);
    let armor_restored = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RESISTANCES);
    assert_eq!(
        armor_restored, armor_before,
        "182 remove must restore the armor field"
    );
}

#[test]
fn probe_455_damage_group_flat_applies() {
    // Adopted JEF-455 DRV-18 leg, oracle-corrected per the
    // parent ruling (434 precedent): the flat aura plants
    // misc 1 (`SPELL_SCHOOL_MASK_NORMAL` — the oracle gates
    // the physical write on `misc & NORMAL`,
    // `SpellAuras.cpp:5111`, so the filed misc-0 plant is a
    // no-op in both stacks), and the source is inserted in
    // the spell store so the generic fit resolves.
    let sword = item_proto(91_306, 2, 7, 13, 1);
    let Fixture {
        mut map, caster, ..
    } = setup_with(110, 1, vec![b5b_row(91_306, 507, 0, 15)], |stores| {
        stores.item_prototypes.insert_for_tests(sword.clone());
        stores.spells.spells.insert(
            B5B_DMG_FLAT_SPELL,
            b5b_aura_entry(B5B_DMG_FLAT_SPELL, aura_type::MOD_DAMAGE_DONE, 1),
        );
    });
    let min_before = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_MINDAMAGE);
    let spell = map.stores.spells.spells[&B5B_DMG_FLAT_SPELL].clone();
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(50), None, None],
        false,
        false,
        [false; 3],
    );
    {
        let stores = Arc::clone(&map.stores);
        map.players
            .get_mut(&caster)
            .expect("caster")
            .player
            .refresh_equipped_bonuses(Some(&stores.item_prototypes));
    }
    let min_after = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_MINDAMAGE);
    assert!(
        (min_after - min_before - 50.0).abs() < 0.01,
        "flat +50 damage aura must move MINDAMAGE by 50, moved {}",
        min_after - min_before
    );
}

#[test]
fn probe_455_shapeshift_overrides_range() {
    // Adopted JEF-455 DRV-18 leg, oracle-corrected per the
    // parent ruling (434 precedent): the form overrides the
    // WEAPON only — the AP-fed base survives
    // (`StatSystem.cpp:373` + `:444-445`), so CAT reads
    // base + 51*speed/75*speed, not the filed pure weapon.
    let mut sword = item_proto(91_307, 2, 7, 13, 1);
    sword.damages[0] = mangos_world_data::item_prototype::ItemDamage {
        min: 10.0,
        max: 20.0,
        damage_type: 0,
    };
    sword.delay = 2000;
    let Fixture {
        mut map, caster, ..
    } = setup_with(111, 1, vec![b5b_row(91_307, 508, 0, 15)], |stores| {
        stores.item_prototypes.insert_for_tests(sword.clone());
    });
    let attack_ms = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_BASEATTACKTIME);
    assert!(attack_ms > 0.0, "fixture must seed attack time");
    map.players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 2, 1);
    let (min, max) = map
        .players
        .get(&caster)
        .expect("caster")
        .player
        .unit
        .calculate_min_max_damage(0);
    let speed_s = attack_ms / 1000.0;
    let live_ap = map
        .players
        .get(&caster)
        .expect("caster")
        .player
        .unit
        .total_attack_power(0);
    // The AP-fed base survives the override: base + weapon.
    let base = live_ap / 14.0 * speed_s;
    assert!(
        (min - (base + 60.0 * 0.85 * speed_s)).abs() < 0.01
            && (max - (base + 60.0 * 1.25 * speed_s)).abs() < 0.01,
        "cat form must override to base+lvl*0.85/1.25*speed, got ({min}, {max})"
    );
}

#[test]
fn probe_455_broken_offhand_fists() {
    // Adopted JEF-455 DRV-18 leg, oracle-corrected per the
    // parent ruling (434 precedent): a broken offhand reads
    // weapon 0/0 (the `HaveOffhandWeapon` gate,
    // `Unit.cpp:8165-8166`) with the AP base kept and the
    // 0.5 offhand pct (`Unit.cpp:121`) — (base+0)*0.5, not
    // the filed 1.0/2.0 (the 1.0/2.0 arm never fires for
    // offhand: `CanUseEquippedWeapon` is always true there,
    // `Unit.h:986-988`).
    let mut offhand = item_proto(91_308, 2, 7, 13, 1);
    offhand.damages[0] = mangos_world_data::item_prototype::ItemDamage {
        min: 10.0,
        max: 20.0,
        damage_type: 0,
    };
    offhand.delay = 2000;
    offhand.max_durability = 100;
    let mut row = b5b_row(91_308, 509, 0, 16);
    row.item.durability = 0;
    let Fixture { map, caster, .. } = setup_with(112, 1, vec![row], |stores| {
        stores.item_prototypes.insert_for_tests(offhand.clone());
    });
    let player = &map.players.get(&caster).expect("caster").player;
    let attack_ms = player
        .unit
        .world
        .object
        .values()
        .get_f32(offsets::UNIT_FIELD_BASEATTACKTIME + 1);
    let (min, max) = player.unit.calculate_min_max_damage(1);
    let base = player.unit.total_attack_power(1) / 14.0 * (attack_ms / 1000.0);
    let want = base * 0.5;
    assert!(
        (min - want).abs() < 0.01 && (max - want).abs() < 0.01,
        "broken offhand must read (base+0)*0.5, got ({min}, {max})"
    );
}

#[test]
fn probe_455_disarmed_mainhand_fists() {
    // New JEF-455 DRV-18 leg per the parent ruling: the
    // 1.0/2.0 arm belongs to a DISARMED mainhand
    // (`CanUseEquippedWeapon` false for BASE while
    // `UNIT_FLAG_DISARMED` is set, `Unit.h:976-990` →
    // fists + no total, `StatSystem.cpp:425-430`). The
    // AP-fed base survives, like the form override.
    let mut sword = item_proto(91_320, 2, 7, 13, 1);
    sword.damages[0] = mangos_world_data::item_prototype::ItemDamage {
        min: 10.0,
        max: 20.0,
        damage_type: 0,
    };
    sword.delay = 2000;
    let Fixture {
        mut map, caster, ..
    } = setup_with(113, 1, vec![b5b_row(91_320, 510, 0, 15)], |stores| {
        stores.item_prototypes.insert_for_tests(sword.clone());
    });
    let flags = map
        .players
        .get(&caster)
        .expect("caster")
        .player
        .unit
        .world
        .object
        .values()
        .get_u32(offsets::UNIT_FIELD_FLAGS);
    map.players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .set_u32(
            offsets::UNIT_FIELD_FLAGS,
            flags | mangos_entities::unit::UNIT_FLAG_DISARMED,
        );
    let player = &map.players.get(&caster).expect("caster").player;
    let attack_ms = player
        .unit
        .world
        .object
        .values()
        .get_f32(offsets::UNIT_FIELD_BASEATTACKTIME);
    let (min, max) = player.unit.calculate_min_max_damage(0);
    let base = player.unit.total_attack_power(0) / 14.0 * (attack_ms / 1000.0);
    assert!(
        (min - (base + 1.0)).abs() < 0.01 && (max - (base + 2.0)).abs() < 0.01,
        "disarmed mainhand must read base+fists, got ({min}, {max})"
    );
}

#[test]
fn probe_455_soc_reduces_mainhand_pct() {
    // JEF-455 DRV-18 control pin (not a Group-B leg): a
    // Seal-of-the-Crusader-family MOD_ATTACKSPEED aura
    // reduces mainhand TOTAL_PCT by -100*m/(m+100)
    // (`SpellAuras.cpp:4959-4965`) while a non-family
    // haste aura leaves damage alone.
    const SOC_SPELL: u32 = 91_323;
    const HASTE_SPELL: u32 = 91_324;
    let sword = item_proto(91_325, 2, 7, 13, 1);
    let Fixture {
        mut map, caster, ..
    } = setup_with(114, 1, vec![b5b_row(91_325, 511, 0, 15)], |stores| {
        stores.item_prototypes.insert_for_tests(sword.clone());
        let mut soc = b5b_aura_entry(SOC_SPELL, aura_type::MOD_ATTACKSPEED, 0);
        soc.spell_family_name = 10;
        soc.spell_family_flags = 0x200;
        stores.spells.spells.insert(SOC_SPELL, soc);
        stores.spells.spells.insert(
            HASTE_SPELL,
            b5b_aura_entry(HASTE_SPELL, aura_type::MOD_ATTACKSPEED, 0),
        );
    });
    let min_before = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_MINDAMAGE);
    // Non-family haste first: the damage register must
    // not move (the field may shift via the hasted base —
    // only the register pins the no-write).
    let haste = map.stores.spells.spells[&HASTE_SPELL].clone();
    map.apply_spell_aura(
        caster,
        &haste,
        caster,
        None,
        [Some(40), None, None],
        false,
        false,
        [false; 3],
    );
    let (plain_pct, min_haste) = {
        let unit = &map.players.get(&caster).expect("caster").player.unit;
        (
            unit.damage_mods[0].total_pct,
            unit.world
                .object
                .values()
                .get_f32(offsets::UNIT_FIELD_MINDAMAGE),
        )
    };
    assert!(
        (plain_pct - 1.0).abs() < 0.0001,
        "plain haste must not write mainhand pct, got {plain_pct}"
    );
    // SoC-family haste: pct 1.0 -> (100-4000/140)/100, and
    // the field drops below its hasted level (pct cut on
    // top of the hasted base).
    let soc = map.stores.spells.spells[&SOC_SPELL].clone();
    map.apply_spell_aura(
        caster,
        &soc,
        caster,
        None,
        [Some(40), None, None],
        false,
        false,
        [false; 3],
    );
    let want_pct = (100.0 - 4000.0 / 140.0) / 100.0;
    let (got_pct, min_soc) = {
        let unit = &map.players.get(&caster).expect("caster").player.unit;
        (
            unit.damage_mods[0].total_pct,
            unit.world
                .object
                .values()
                .get_f32(offsets::UNIT_FIELD_MINDAMAGE),
        )
    };
    assert!(
        (got_pct - want_pct).abs() < 0.001,
        "SoC must set mainhand pct to {want_pct}, got {got_pct}"
    );
    assert!(
        min_soc < min_haste && min_soc < min_before,
        "SoC must drop MINDAMAGE below {min_haste}, got {min_soc}"
    );
}

#[test]
fn probe_455_restricted_flat_lands_per_hand() {
    // JEF-455 DRV-18 control pin (not a Group-B leg): a
    // weapon-restricted MOD_DAMAGE_DONE aura lands on the
    // fitted hand's TOTAL_VALUE
    // (`_ApplyWeaponDependentAuraDamageMod`,
    // `Player.cpp:7162-7204`) — never on physical — and a
    // misfitted weapon takes nothing.
    const FIT_SPELL: u32 = 91_326;
    fn restricted() -> SpellEntry {
        let mut entry = b5b_aura_entry(FIT_SPELL, aura_type::MOD_DAMAGE_DONE, 1);
        entry.equipped_item_class = 2;
        entry.equipped_item_subclass_mask = 1 << 7;
        entry
    }
    // Fit: sword (subclass 7) mainhand takes +30 on the hand.
    let sword = item_proto(91_327, 2, 7, 13, 1);
    let Fixture {
        mut map, caster, ..
    } = setup_with(115, 1, vec![b5b_row(91_327, 512, 0, 15)], |stores| {
        stores.item_prototypes.insert_for_tests(sword.clone());
        stores.spells.spells.insert(FIT_SPELL, restricted());
    });
    let min_before = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_MINDAMAGE);
    let spell = map.stores.spells.spells[&FIT_SPELL].clone();
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(30), None, None],
        false,
        false,
        [false; 3],
    );
    let (hand, phys, min_after) = {
        let unit = &map.players.get(&caster).expect("caster").player.unit;
        (
            unit.damage_mods[0].total_value,
            unit.damage_phys_mod.total_value,
            unit.world
                .object
                .values()
                .get_f32(offsets::UNIT_FIELD_MINDAMAGE),
        )
    };
    assert!(
        (hand - 30.0).abs() < 0.001 && phys.abs() < 0.001,
        "fitted hand must take +30 with phys 0, got hand {hand} phys {phys}"
    );
    assert!(
        (min_after - min_before - 30.0).abs() < 0.01,
        "fitted MINDAMAGE must move 30, moved {}",
        min_after - min_before
    );
    // Misfit: axe (subclass 0) mainhand takes nothing.
    let axe = item_proto(91_328, 2, 0, 13, 1);
    let Fixture {
        mut map, caster, ..
    } = setup_with(116, 1, vec![b5b_row(91_328, 513, 0, 15)], |stores| {
        stores.item_prototypes.insert_for_tests(axe.clone());
        stores.spells.spells.insert(FIT_SPELL, restricted());
    });
    let min_before = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_MINDAMAGE);
    let spell = map.stores.spells.spells[&FIT_SPELL].clone();
    map.apply_spell_aura(
        caster,
        &spell,
        caster,
        None,
        [Some(30), None, None],
        false,
        false,
        [false; 3],
    );
    let (hand, phys, min_after) = {
        let unit = &map.players.get(&caster).expect("caster").player.unit;
        (
            unit.damage_mods[0].total_value,
            unit.damage_phys_mod.total_value,
            unit.world
                .object
                .values()
                .get_f32(offsets::UNIT_FIELD_MINDAMAGE),
        )
    };
    assert!(
        hand.abs() < 0.001 && phys.abs() < 0.001,
        "misfit must take nothing, got hand {hand} phys {phys}"
    );
    assert!(
        (min_after - min_before).abs() < 0.01,
        "misfit MINDAMAGE must not move, moved {}",
        min_after - min_before
    );
}

#[test]
fn probe_455_enchant_damage_applies() {
    // JEF-455 DRV-18 control pin (not a Group-B leg): a
    // DAMAGE enchant lands its amount on the hand's total
    // (`Player.cpp:11703-11710`), and a TOTEM (Rockbiter)
    // enchant lands amount × delay/1000 on main/off for
    // shamans only (`:11768-11785`).
    use mangos_world_data::item_enchantment::{
        ITEM_ENCHANTMENT_TYPE_DAMAGE, ITEM_ENCHANTMENT_TYPE_TOTEM, ItemEnchantmentEffect,
        ItemEnchantmentEntry,
    };
    fn sword_with(proto_id: u32, enchant_id: u32) -> (ItemPrototype, InventoryRow) {
        let mut sword = item_proto(proto_id, 2, 7, 13, 1);
        sword.damages[0] = mangos_world_data::item_prototype::ItemDamage {
            min: 10.0,
            max: 20.0,
            damage_type: 0,
        };
        sword.delay = 2000;
        let mut row = b5b_row(proto_id, 520 + enchant_id, 0, 15);
        row.item.enchantments = format!("{enchant_id} 0 0 0 0 0 0");
        (sword, row)
    }
    fn damage_entry(id: u32) -> ItemEnchantmentEntry {
        ItemEnchantmentEntry {
            id,
            slot: 0,
            effects: [
                ItemEnchantmentEffect {
                    effect_type: ITEM_ENCHANTMENT_TYPE_DAMAGE,
                    amount: 5,
                    spell_id: 0,
                },
                ItemEnchantmentEffect::default(),
                ItemEnchantmentEffect::default(),
            ],
        }
    }
    fn totem_entry(id: u32) -> ItemEnchantmentEntry {
        ItemEnchantmentEntry {
            id,
            slot: 0,
            effects: [
                ItemEnchantmentEffect {
                    effect_type: ITEM_ENCHANTMENT_TYPE_TOTEM,
                    amount: 3,
                    spell_id: 0,
                },
                ItemEnchantmentEffect::default(),
                ItemEnchantmentEffect::default(),
            ],
        }
    }
    fn min_damage(map: &Map, caster: ObjectGuid) -> (f32, f32, f32) {
        let unit = &map.players.get(&caster).expect("caster").player.unit;
        let attack_ms = unit
            .world
            .object
            .values()
            .get_f32(offsets::UNIT_FIELD_BASEATTACKTIME);
        let base = unit.total_attack_power(0) / 14.0 * (attack_ms / 1000.0);
        let min = unit
            .world
            .object
            .values()
            .get_f32(offsets::UNIT_FIELD_MINDAMAGE);
        (base, unit.damage_enchant_total[0], min)
    }
    // DAMAGE +5 on a warrior mainhand: total 5, field base+10+5.
    let (sword, row) = sword_with(91_330, 2);
    let Fixture { map, caster, .. } = setup_with(117, 1, vec![row], |stores| {
        stores.item_prototypes.insert_for_tests(sword.clone());
        stores
            .item_prototypes
            .insert_enchantment_for_tests(damage_entry(2));
    });
    let (base, total, min) = min_damage(&map, caster);
    assert!(
        (total - 5.0).abs() < 0.001,
        "DAMAGE enchant must set hand total 5, got {total}"
    );
    assert!(
        (min - (base + 10.0 + 5.0)).abs() < 0.01,
        "DAMAGE enchant must move MINDAMAGE 5, got {min} at base {base}"
    );
    // TOTEM on a warrior: nothing (shaman-only gate; the
    // shaman-positive arm pins at the entities aggregate
    // level — `probe_drv18_tests::totem_rockbiter_shaman_only`
    // — because the s9x2 fixture race (human) cannot
    // materialize a shaman).
    let (sword, row) = sword_with(91_332, 3);
    let Fixture { map, caster, .. } = setup_with(119, 1, vec![row], |stores| {
        stores.item_prototypes.insert_for_tests(sword.clone());
        stores
            .item_prototypes
            .insert_enchantment_for_tests(totem_entry(3));
    });
    let (base, total, min) = min_damage(&map, caster);
    assert!(
        total.abs() < 0.001,
        "TOTEM enchant must not land for warriors, got {total}"
    );
    assert!(
        (min - (base + 10.0)).abs() < 0.01,
        "TOTEM enchant must not move warrior MINDAMAGE, got {min} at base {base}"
    );
}

#[test]
fn probe_455_druid_form_ap() {
    // Adopted JEF-455 DRV-19 red leg (RED: caster
    // defaults 180/70): CAT form is 1
    // (`SharedDefines.h:1437`), Predatory Strikes 40 is
    // mult 0.4 (`StatSystem.cpp:259-268`).
    let melee = UnitBase::attack_power_for_stats(11, 60.0, 100.0, 80.0, false, 1, 0.4);
    assert!(
        (melee - 284.0).abs() < 0.01,
        "CAT + Predatory Strikes 40 must read 284, got {melee}"
    );
    let ranged = UnitBase::attack_power_for_stats(11, 60.0, 100.0, 80.0, true, 1, 0.4);
    assert!(
        ranged.abs() < 0.01,
        "ranged AP in form must read 0.0, got {ranged}"
    );
}

#[test]
fn probe_455_druid_form_ap_no_talent_control() {
    // No-talent CAT control: the form arm without the
    // mult (60*0 + 100*2 + 80 - 20 = 260), ranged
    // still 0 in form; the caster-form defaults stay
    // pinned (180/70).
    let melee = UnitBase::attack_power_for_stats(11, 60.0, 100.0, 80.0, false, 1, 0.0);
    assert!(
        (melee - 260.0).abs() < 0.01,
        "CAT without the talent must read 260, got {melee}"
    );
    let ranged = UnitBase::attack_power_for_stats(11, 60.0, 100.0, 80.0, true, 1, 0.0);
    assert!(
        ranged.abs() < 0.01,
        "ranged AP in form must read 0.0, got {ranged}"
    );
    let caster_melee = UnitBase::attack_power_for_stats(11, 60.0, 100.0, 80.0, false, 0, 0.0);
    assert!(
        (caster_melee - 180.0).abs() < 0.01,
        "caster-form melee must stay 180, got {caster_melee}"
    );
    let caster_ranged = UnitBase::attack_power_for_stats(11, 60.0, 100.0, 80.0, true, 0, 0.0);
    assert!(
        (caster_ranged - 70.0).abs() < 0.01,
        "caster-form ranged must stay 70, got {caster_ranged}"
    );
}

#[test]
fn probe_455_predatory_strikes_recompute() {
    // DRV-19 mult feed: the scan takes the first
    // DUMMY effect under an icon-1563 spell, amount /
    // 100. Phase 1 lands decoys only (wrong icon, and
    // right icon with a non-DUMMY effect — the stat
    // perturbation is irrelevant to the register);
    // phase 2 lands the talent.
    let mut pred = b5b_aura_entry(B5B_PREDATORY_SPELL, aura_type::DUMMY, 0);
    pred.spell_icon_id = 1563;
    let mut icon_decoy = b5b_aura_entry(B5B_PREDATORY_ICON_DECOY_SPELL, aura_type::DUMMY, 0);
    icon_decoy.spell_icon_id = 9999;
    let mut type_decoy = b5b_aura_entry(B5B_PREDATORY_TYPE_DECOY_SPELL, aura_type::MOD_STAT, 0);
    type_decoy.spell_icon_id = 1563;
    let Fixture {
        mut map, caster, ..
    } = setup_with(130, 1, Vec::new(), |stores| {
        // Warrior fixture: the icon scan is
        // class-agnostic, so no druid is needed.
        stores
            .spells
            .spells
            .insert(B5B_PREDATORY_SPELL, pred.clone());
        stores
            .spells
            .spells
            .insert(B5B_PREDATORY_ICON_DECOY_SPELL, icon_decoy.clone());
        stores
            .spells
            .spells
            .insert(B5B_PREDATORY_TYPE_DECOY_SPELL, type_decoy.clone());
    });
    for spell in [&icon_decoy, &type_decoy] {
        map.apply_spell_aura(
            caster,
            spell,
            caster,
            None,
            [Some(40), None, None],
            false,
            false,
            [false; 3],
        );
    }
    map.recompute_predatory_strikes_mult(caster);
    let mult = map
        .players
        .get(&caster)
        .expect("caster")
        .player
        .unit
        .predatory_strikes_mult;
    assert!(
        mult.abs() < 0.0001,
        "decoys must not feed the mult, got {mult}"
    );
    map.apply_spell_aura(
        caster,
        &pred,
        caster,
        None,
        [Some(40), None, None],
        false,
        false,
        [false; 3],
    );
    map.recompute_predatory_strikes_mult(caster);
    let mult = map
        .players
        .get(&caster)
        .expect("caster")
        .player
        .unit
        .predatory_strikes_mult;
    assert!(
        (mult - 0.4).abs() < 0.0001,
        "Predatory Strikes 40 must feed mult 0.4, got {mult}"
    );
}

#[test]
fn probe_455_druid_form_ap_refresh() {
    // DRV-19 end to end: a CAT-form druid holding the
    // talent recomputes base AP through the refresh
    // cascade. The parry-percent trigger re-runs
    // derived stats without touching strength/agility,
    // so the fields must read the CAT arm over the
    // fixture's natural stats (read back post-refresh).
    let mut pred = b5b_aura_entry(B5B_PREDATORY_SPELL, aura_type::DUMMY, 0);
    pred.spell_icon_id = 1563;
    let trigger = b5b_aura_entry(B5B_PREDATORY_TRIGGER_SPELL, aura_type::MOD_PARRY_PERCENT, 0);
    let Fixture {
        mut map, caster, ..
    } = setup_with(131, 1, Vec::new(), |stores| {
        stores
            .spells
            .spells
            .insert(B5B_PREDATORY_SPELL, pred.clone());
    });
    map.apply_spell_aura(
        caster,
        &pred,
        caster,
        None,
        [Some(40), None, None],
        false,
        false,
        [false; 3],
    );
    // The shared fixture only materializes humans, so
    // the warrior is re-classed to druid (11) in the
    // class field, which the AP cascade reads live
    // (the production path); CAT form rides byte 2 of
    // `UNIT_FIELD_BYTES_1` per the shapeshift damage
    // test's precedent.
    {
        let v = map
            .players
            .get_mut(&caster)
            .expect("caster")
            .player
            .unit
            .values();
        v.set_byte(offsets::UNIT_FIELD_BYTES_0, 1, 11);
        v.set_byte(offsets::UNIT_FIELD_BYTES_1, 2, 1);
    }
    map.apply_spell_aura(
        caster,
        &trigger,
        caster,
        None,
        [Some(5), None, None],
        false,
        false,
        [false; 3],
    );
    let entry = map.players.get(&caster).expect("caster");
    #[allow(clippy::cast_precision_loss)]
    let level = entry.player.unit.level() as f32;
    let strength = entry.player.unit.stat(STAT_STRENGTH);
    let agility = entry.player.unit.stat(STAT_AGILITY);
    let expected = level * 0.4 + strength * 2.0 + agility - 20.0;
    assert!(
        (entry.player.unit.base_attack_power - expected).abs() < 0.01,
        "CAT + talent must recompute base AP {expected}, got {}",
        entry.player.unit.base_attack_power
    );
    let melee = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_ATTACK_POWER);
    #[allow(clippy::cast_possible_truncation)]
    let expected_field = expected as i32;
    assert_eq!(
        melee, expected_field,
        "CAT + talent must write the AP field {expected_field}, got {melee}"
    );
    let ranged = map
        .players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .get_i32(offsets::UNIT_FIELD_RANGED_ATTACK_POWER);
    assert_eq!(ranged, 0, "ranged AP in form must write 0, got {ranged}");
}

#[test]
fn probe_455_predatory_strikes_apply_remove_refresh() {
    // DRV-19 apply-time correctness: landing the talent
    // refreshes the mult through the has_pred gate with
    // NO manual recompute call, and the CAT fields move
    // with it; removal restores register and fields.
    let mut pred = b5b_aura_entry(B5B_PREDATORY_SPELL, aura_type::DUMMY, 0);
    pred.spell_icon_id = 1563;
    // CAT form rides a real shapeshift holder (misc =
    // form 1): the display refresh maintains the form
    // byte from live holders, so a hand-set byte would
    // not survive the add/remove cycle. The class byte
    // patch stays — the shared fixture only
    // materializes humans, and nothing maintains the
    // class byte.
    let cat = b5b_aura_entry(B5B_PREDATORY_CAT_SPELL, aura_type::MOD_SHAPESHIFT, 1);
    let Fixture {
        mut map, caster, ..
    } = setup_with(132, 1, Vec::new(), |stores| {
        stores
            .spells
            .spells
            .insert(B5B_PREDATORY_SPELL, pred.clone());
    });
    map.players
        .get_mut(&caster)
        .expect("caster")
        .player
        .unit
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_0, 1, 11);
    map.apply_spell_aura(
        caster,
        &cat,
        caster,
        None,
        [Some(0), None, None],
        false,
        false,
        [false; 3],
    );
    map.apply_spell_aura(
        caster,
        &pred,
        caster,
        None,
        [Some(40), None, None],
        false,
        false,
        [false; 3],
    );
    let entry = map.players.get(&caster).expect("caster");
    assert!(
        (entry.player.unit.predatory_strikes_mult - 0.4).abs() < 0.0001,
        "landing the talent must feed mult 0.4, got {}",
        entry.player.unit.predatory_strikes_mult
    );
    #[allow(clippy::cast_precision_loss)]
    let level = entry.player.unit.level() as f32;
    let strength = entry.player.unit.stat(STAT_STRENGTH);
    let agility = entry.player.unit.stat(STAT_AGILITY);
    let expected = level * 0.4 + strength * 2.0 + agility - 20.0;
    assert!(
        (entry.player.unit.base_attack_power - expected).abs() < 0.01,
        "landing the talent must recompute base AP {expected}, got {}",
        entry.player.unit.base_attack_power
    );
    map.remove_auras_due_to_spell(caster, B5B_PREDATORY_SPELL);
    let entry = map.players.get(&caster).expect("caster");
    assert!(
        entry.player.unit.predatory_strikes_mult.abs() < 0.0001,
        "removing the talent must restore mult 0, got {}",
        entry.player.unit.predatory_strikes_mult
    );
    let strength = entry.player.unit.stat(STAT_STRENGTH);
    let agility = entry.player.unit.stat(STAT_AGILITY);
    let expected = strength * 2.0 + agility - 20.0;
    assert!(
        (entry.player.unit.base_attack_power - expected).abs() < 0.01,
        "removing the talent must restore base AP {expected}, got {}",
        entry.player.unit.base_attack_power
    );
}

// Batch-5b red legs, part 2 (JEF-455 DRV-22/23/24/26, coordinator-written,
// #[ignore]d for fixer adoption). All assert FIXED behavior except the DRV-24
// keep-pin, which asserts current saturation pending the parent keep-vs-fix
// ruling (flip it if the parent rules emulate-the-wrap).
fn b5b_creature_info(damage_school: u32, level: u32, armor_mult: f32) -> CreatureInfo {
    CreatureInfo {
        entry: VICTIM_ENTRY,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        level_min: level,
        level_max: level,
        armor_multiplier: armor_mult,
        damage_school,
        ..Default::default()
    }
}

#[test]
fn probe_455_ignore_armor_flag_bypasses() {
    let run = |custom: u32| {
        let Fixture {
            mut map,
            caster,
            victim,
        } = setup_with(112, 1, Vec::new(), |stores| {
            stores.creature_templates =
                CreatureTemplates::from_entries_for_tests(vec![b5b_creature_info(0, 60, 50.0)]);
        });
        let armor = map.unit_resistance(victim, school::NORMAL);
        assert!(
            armor > 500,
            "precondition: victim must be armored, got {armor}"
        );
        let mut spell = map.stores.spells.spells[&MAGIC_SPELL].clone();
        spell.school = school::NORMAL;
        spell.custom = custom;
        let before = health(&map, victim);
        map.school_damage(caster, &spell, victim, 100, 0, None, None, None);
        before - health(&map, victim)
    };
    let control = run(0);
    assert!(
        (1..100).contains(&control),
        "precondition: unflagged NORMAL must armor-reduce 100, dealt {control}"
    );
    let flagged = run(0x020);
    assert!(
        flagged > control,
        "0x020-flagged NORMAL must bypass armor: flagged {flagged} vs control {control}"
    );
}

#[test]
fn probe_455_elemental_melee_bypasses_armor() {
    let run = |damage_school: u32| {
        let Fixture {
            mut map,
            caster,
            victim: attacker,
        } = setup_with(113, 1, Vec::new(), |stores| {
            stores.creature_templates =
                CreatureTemplates::from_entries_for_tests(vec![b5b_creature_info(
                    damage_school,
                    60,
                    50.0,
                )]);
        });
        let pos = map.unit_position(caster).expect("caster positioned");
        let victim = map
            .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
            .expect("summon victim");
        let armor = map.unit_resistance(victim, school::NORMAL);
        assert!(
            armor > 500,
            "precondition: victim must be armored, got {armor}"
        );
        // Fixed weapon roll so the comparative leg measures armor only.
        if let Some(creature) = map.creatures.get_mut(&attacker) {
            creature
                .unit
                .world
                .object
                .values_mut()
                .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 500.0);
            creature
                .unit
                .world
                .object
                .values_mut()
                .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 500.0);
        }
        map.melee_base_damage(attacker, victim, false)
    };
    let phys = run(0);
    let fire = run(2);
    assert!(
        fire > phys,
        "fire-school melee must bypass armor: fire {fire} vs phys {phys}"
    );
}

#[test]
fn probe_455_elemental_pet_still_armors() {
    // Post-1.9 pets swing NORMAL regardless of template
    // (`Pet.cpp:1292`): a fire-template pet armors like
    // physical, unlike a fire-template creature.
    let run = |damage_school: u32, as_pet: bool| {
        let Fixture {
            mut map,
            caster,
            victim: attacker,
        } = setup_with(115, 1, Vec::new(), |stores| {
            stores.creature_templates =
                CreatureTemplates::from_entries_for_tests(vec![b5b_creature_info(
                    damage_school,
                    60,
                    50.0,
                )]);
        });
        if as_pet {
            map.pets.insert(
                attacker,
                PetState {
                    owner: caster,
                    pet_number: 1,
                    pet_type: PET_TYPE_SUMMON,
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
        }
        let pos = map.unit_position(caster).expect("caster positioned");
        let victim = map
            .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
            .expect("summon victim");
        let armor = map.unit_resistance(victim, school::NORMAL);
        assert!(
            armor > 500,
            "precondition: victim must be armored, got {armor}"
        );
        // Fixed weapon roll so the comparative leg measures armor only.
        if let Some(creature) = map.creatures.get_mut(&attacker) {
            creature
                .unit
                .world
                .object
                .values_mut()
                .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 500.0);
            creature
                .unit
                .world
                .object
                .values_mut()
                .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 500.0);
        }
        map.melee_base_damage(attacker, victim, false)
    };
    let phys = run(0, false);
    let fire = run(2, false);
    let pet_fire = run(2, true);
    assert!(
        pet_fire < fire,
        "fire-template pet must armor where a fire creature bypasses: pet {pet_fire} vs fire {fire}"
    );
    assert_eq!(
        pet_fire, phys,
        "fire-template pet must armor exactly like physical: pet {pet_fire} vs phys {phys}"
    );
}

#[test]
#[ignore = "JEF-455 DRV-24 keep-pin: hostile power pct saturates at 0 (flip if parent rules emulate)"]
fn probe_455_negative_power_saturates() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(114, 1, Vec::new());
    let max_before = map.unit_base(victim).expect("victim base").max_power(0);
    assert!(max_before > 0, "precondition: victim must have mana");
    let spell = b5b_aura_entry(
        B5B_POWER_PCT_SPELL,
        aura_type::MOD_INCREASE_ENERGY_PERCENT,
        0,
    );
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [Some(-150), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(victim)
            .iter()
            .any(|h| h.spell_id == B5B_POWER_PCT_SPELL),
        "fixture must land the power-pct holder"
    );
    assert_eq!(
        map.unit_base(victim).expect("victim base").max_power(0),
        0,
        "hostile -150% power must saturate at 0 (C++ uint32 cast is UB; keep-pin)"
    );
}

#[test]
fn probe_455_lifegiving_gem_heals() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(115, 1, Vec::new());
    map.unit_base_mut(victim)
        .expect("victim base")
        .set_health(100);
    let spell = b5b_aura_entry(23782, aura_type::MOD_INCREASE_HEALTH, 0);
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [Some(500), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(victim).iter().any(|h| h.spell_id == 23782),
        "fixture must land the 23782 holder"
    );
    let unit = map.unit_base(victim).expect("victim base");
    let max_new = u64::from(unit.max_health());
    let expected = (100 + 500 + (max_new * 15) / 100).min(max_new) as u32;
    let got = unit.health();
    assert!(
        (i64::from(got) - i64::from(expected)).abs() <= 2,
        "Lifegiving Gem must heal flat 500 + 15% of max {max_new}: got {got} want {expected}"
    );
}

#[test]
fn probe_455_max_one_percent_aura_kills() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(116, 1, Vec::new());
    let m = map.unit_base(victim).expect("victim base").max_health();
    let shrink = i32::try_from(m.saturating_sub(1)).expect("max fits i32");
    let flat = b5b_aura_entry(B5B_DRV26_FLAT_SPELL, aura_type::MOD_INCREASE_HEALTH, 0);
    map.apply_spell_aura(
        caster,
        &flat,
        victim,
        None,
        [Some(-shrink), None, None],
        false,
        false,
        [false; 3],
    );
    assert_eq!(
        map.unit_base(victim).expect("victim base").max_health(),
        1,
        "precondition: flat aura must shrink max to 1"
    );
    let pct = b5b_aura_entry(
        B5B_DRV26_PCT_SPELL,
        aura_type::MOD_INCREASE_HEALTH_PERCENT,
        0,
    );
    map.apply_spell_aura(
        caster,
        &pct,
        victim,
        None,
        [Some(1), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        !map.unit_base(victim).expect("victim base").is_alive(),
        "max==1 victim must die on %health aura apply (C++ :4831-4832)"
    );
}

#[test]
fn probe_455_percent_preserve_min_one() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(117, 1, Vec::new());
    let pct = b5b_aura_entry(
        B5B_DRV26_PCT_SPELL,
        aura_type::MOD_INCREASE_HEALTH_PERCENT,
        0,
    );
    map.apply_spell_aura(
        caster,
        &pct,
        victim,
        None,
        [Some(900), None, None],
        false,
        false,
        [false; 3],
    );
    let max_big = map.unit_base(victim).expect("victim base").max_health();
    map.unit_base_mut(victim)
        .expect("victim base")
        .set_health(1);
    map.remove_auras_due_to_spell(victim, B5B_DRV26_PCT_SPELL);
    let unit = map.unit_base(victim).expect("victim base");
    let max_small = unit.max_health();
    assert!(
        max_big > max_small,
        "precondition: remove must shrink max ({max_big} -> {max_small})"
    );
    assert_eq!(
        unit.health(),
        1,
        "1hp scaled onto a smaller pool must floor at 1 (C++ SetHealthPercent)"
    );
}

#[test]
fn probe_455_dead_power_still_drops() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(118, 1, Vec::new());
    let spell = b5b_aura_entry(B5B_DRV26_ENERGY_SPELL, aura_type::MOD_INCREASE_ENERGY, 0);
    map.apply_spell_aura(
        caster,
        &spell,
        victim,
        None,
        [Some(30), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(victim)
            .iter()
            .any(|h| h.spell_id == B5B_DRV26_ENERGY_SPELL),
        "fixture must land the energy holder"
    );
    // Park current power below (max - 30) so the max-clamp and the C++
    // unconditional subtract give different answers (clamp keeps, C++ drops).
    map.unit_base_mut(victim)
        .expect("victim base")
        .set_power(0, 35);
    let cur = map.unit_base(victim).expect("victim base").power(0);
    assert_eq!(cur, 35, "precondition: parked current power must stick");
    map.kill_unit(victim, Some(caster));
    assert!(
        map.aura_holders(victim)
            .iter()
            .all(|h| h.spell_id != B5B_DRV26_ENERGY_SPELL),
        "precondition: death must strip the energy holder"
    );
    assert_eq!(
        map.unit_base(victim).expect("victim base").power(0),
        cur.saturating_sub(30),
        "death-strip must still drop power by 30 on the corpse (C++ ModifyPower unconditional)"
    );
}

// Batch-5b red legs, part 3 (JEF-456 DRV-27/32, coordinator-written,
// #[ignore]d for fixer adoption). All assert FIXED behavior.
fn b5b_offhand_proto() -> ItemPrototype {
    let mut proto = item_proto(B5B_OFFHAND_PROTO, 2, 7, 22, 1);
    proto.damages[0] = mangos_world_data::item_prototype::ItemDamage {
        min: 10.0,
        max: 20.0,
        damage_type: 0,
    };
    proto.delay = 2000;
    proto.allowable_class = 1;
    proto.allowable_race = 1;
    proto
}

fn b5b_min_offhand(map: &mut Map, guid: ObjectGuid) -> f32 {
    map.players
        .get_mut(&guid)
        .expect("player")
        .player
        .unit
        .values()
        .get_f32(offsets::UNIT_FIELD_MINOFFHANDDAMAGE)
}

fn b5b_refresh_weapons(map: &mut Map, guid: ObjectGuid) {
    let stores = Arc::clone(&map.stores);
    map.players
        .get_mut(&guid)
        .expect("player")
        .player
        .refresh_equipped_bonuses(Some(&stores.item_prototypes));
    map.players
        .get_mut(&guid)
        .expect("player")
        .player
        .refresh_derived_stats();
    map.refresh_weapon_damage_fields(guid);
}

#[test]
fn probe_456_scorpid_casts_19486() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(119, 1, Vec::new());
    // Caster talent: Improved Scorpid Sting rank 2 (20%).
    let scripts = b5b_aura_entry(
        B5B_OVERRIDE_SCRIPTS_SPELL,
        aura_type::OVERRIDE_CLASS_SCRIPTS,
        2389,
    );
    map.apply_spell_aura(
        caster,
        &scripts,
        caster,
        None,
        [Some(1), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(caster)
            .iter()
            .any(|h| h.spell_id == B5B_OVERRIDE_SCRIPTS_SPELL),
        "fixture must land the 112 holder on the caster"
    );
    let mut sting = b5b_aura_entry(
        B5B_SCORPID_STING_SPELL,
        aura_type::MOD_STAT,
        i32::try_from(STAT_STRENGTH).expect("stat fits i32"),
    );
    sting.spell_family_name = 9;
    sting.spell_family_flags = 1 << 15;
    map.apply_spell_aura(
        caster,
        &sting,
        victim,
        None,
        [Some(100), None, None],
        false,
        false,
        [false; 3],
    );
    assert!(
        map.aura_holders(victim)
            .iter()
            .any(|h| h.spell_id == B5B_SCORPID_STING_SPELL),
        "fixture must land the sting holder on the victim"
    );
    let holders = map.aura_holders(victim);
    let triggered: Vec<_> = holders.iter().filter(|h| h.spell_id == 19486).collect();
    assert_eq!(
        triggered.len(),
        1,
        "Scorpid Sting + rank-2 talent must trigger exactly one 19486 on the victim"
    );
    let amount = triggered[0]
        .effects
        .iter()
        .flatten()
        .next()
        .expect("19486 effect")
        .amount;
    assert_eq!(
        amount, 20,
        "rank-2 talent must remove 20% of 100 stamina (fix adapts if the custom-cast stores the value elsewhere)"
    );
}

fn b5b_apply_bp0(
    map: &mut Map,
    caster: ObjectGuid,
    spell: &SpellEntry,
    victim: ObjectGuid,
    bp0: i32,
) {
    map.apply_spell_aura(
        caster,
        spell,
        victim,
        None,
        [Some(bp0), None, None],
        false,
        false,
        [false; 3],
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn probe_456_scorpid_refresh_resets_19486() {
    // DRV-27 refresh round-trip (coordinator-ordered):
    // a re-cast sting strips 19486 and re-casts it at
    // full duration (C++ `Aura::Refresh`
    // unapply/reapply, `SpellAuras.cpp:344-350`).
    const STING_19486_DUR_IDX: u32 = 77;
    const STING_19486_DUR_MS: i32 = 20_000;
    let mut sting = b5b_aura_entry(
        B5B_SCORPID_STING_SPELL,
        aura_type::MOD_STAT,
        i32::try_from(STAT_STRENGTH).expect("stat fits i32"),
    );
    sting.spell_family_name = 9;
    sting.spell_family_flags = 1 << 15;
    let scripts = b5b_aura_entry(
        B5B_OVERRIDE_SCRIPTS_SPELL,
        aura_type::OVERRIDE_CLASS_SCRIPTS,
        2389,
    );
    let mut stamina = b5b_aura_entry(
        19486,
        aura_type::MOD_STAT,
        i32::try_from(STAT_STAMINA).expect("stat fits i32"),
    );
    stamina.attributes = 0x0400_0000; // SPELL_ATTR_AURA_IS_DEBUFF
    stamina.duration_index = STING_19486_DUR_IDX;
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup_with(123, 1, Vec::new(), |stores| {
        stores.spells.spells.insert(19486, stamina.clone());
        stores.spells.tables.durations.insert(
            STING_19486_DUR_IDX,
            DurationEntry {
                duration: STING_19486_DUR_MS,
                duration_per_level: 0,
                max_duration: STING_19486_DUR_MS,
            },
        );
    });
    b5b_apply_bp0(&mut map, caster, &scripts, caster, 1);
    b5b_apply_bp0(&mut map, caster, &sting, victim, 100);
    let holders = map.aura_holders(victim);
    let triggered: Vec<_> = holders.iter().filter(|h| h.spell_id == 19486).collect();
    assert_eq!(triggered.len(), 1, "sting must trigger one 19486");
    assert_eq!(
        (triggered[0].duration_ms, triggered[0].max_duration_ms),
        (STING_19486_DUR_MS, STING_19486_DUR_MS),
        "triggered 19486 must land at full finite duration"
    );
    map.update_auras(5_000);
    let ticked = map
        .aura_holders(victim)
        .iter()
        .find(|h| h.spell_id == 19486)
        .expect("19486 survives the tick")
        .duration_ms;
    assert_eq!(
        ticked,
        STING_19486_DUR_MS - 5_000,
        "tick must run the 19486 clock down"
    );
    // Re-cast the sting: the fresh apply re-fires the trigger and
    // resets 19486 (same handler as the refresh unapply/reapply).
    // JEF-587: re-stage the talent (crafted 0-row expires under the
    // tick; the C++ talent aura persists) — sting stays absent.
    b5b_apply_bp0(&mut map, caster, &scripts, caster, 1);
    // JEF-548 instrumentation (routing fact, no prod change):
    // is the old sting holder present at re-cast, and what are
    // the 19486 clocks around it?
    let pre_sting = map
        .aura_holders(victim)
        .iter()
        .find(|h| h.spell_id == B5B_SCORPID_STING_SPELL)
        .map(|h| (h.duration_ms, h.max_duration_ms));
    let pre_19486 = map
        .aura_holders(victim)
        .iter()
        .find(|h| h.spell_id == 19486)
        .map(|h| (h.duration_ms, h.max_duration_ms));
    eprintln!("548-instrument sting at re-cast => {pre_sting:?}, 19486 before => {pre_19486:?}");
    b5b_apply_bp0(&mut map, caster, &sting, victim, 100);
    let post_19486 = map
        .aura_holders(victim)
        .iter()
        .find(|h| h.spell_id == 19486)
        .map(|h| (h.duration_ms, h.max_duration_ms));
    eprintln!("548-instrument 19486 after re-cast => {post_19486:?}");
    let holders = map.aura_holders(victim);
    assert_eq!(
        holders
            .iter()
            .filter(|h| h.spell_id == B5B_SCORPID_STING_SPELL)
            .count(),
        1,
        "re-cast must refresh, not stack, the sting"
    );
    let triggered: Vec<_> = holders.iter().filter(|h| h.spell_id == 19486).collect();
    assert_eq!(triggered.len(), 1, "refresh must leave one 19486");
    assert_eq!(
        (triggered[0].duration_ms, triggered[0].max_duration_ms),
        (STING_19486_DUR_MS, STING_19486_DUR_MS),
        "re-cast sting must reset 19486 to full duration"
    );
    let amount = triggered[0]
        .effects
        .iter()
        .flatten()
        .next()
        .expect("19486 effect")
        .amount;
    assert_eq!(amount, 20, "re-triggered cut keeps the held rank-2 amount");
}

#[test]
// JEF-456 DRV-32, adopted: re-derive after unlearn restores offhand
// (C++ sticky latch, zero unset sites).
fn probe_456_unlearn_keeps_offhand() {
    let proto = b5b_offhand_proto();
    let Fixture {
        mut map, caster, ..
    } = setup_with(
        120,
        1,
        vec![b5b_row(B5B_OFFHAND_PROTO, 502, 0, 16)],
        |stores| {
            stores.item_prototypes.insert_for_tests(proto.clone());
        },
    );
    map.players
        .get_mut(&caster)
        .expect("player")
        .player
        .learn_spell(674);
    b5b_refresh_weapons(&mut map, caster);
    assert!(
        b5b_min_offhand(&mut map, caster) > 0.0,
        "precondition: learned 674 + offhand must set offhand fields"
    );
    assert!(
        map.remove_spell_full(caster, 674),
        "precondition: unlearn must remove 674"
    );
    assert!(
        !map.players
            .get(&caster)
            .expect("player")
            .player
            .deferred
            .spells
            .iter()
            .any(|r| r.spell == 674),
        "precondition: 674 must be gone from learned spells"
    );
    // Both deny arms skip the write (stale fields persist), so force the
    // recompute-from-clean that a re-equip or relog performs: C++ restores
    // from the sticky latch, pre-fix Rust leaves the zero.
    if let Some(entry) = map.players.get_mut(&caster) {
        let v = entry.player.unit.values();
        v.set_f32(offsets::UNIT_FIELD_MINOFFHANDDAMAGE, 0.0);
        v.set_f32(offsets::UNIT_FIELD_MAXOFFHANDDAMAGE, 0.0);
    }
    b5b_refresh_weapons(&mut map, caster);
    assert!(
        b5b_min_offhand(&mut map, caster) > 0.0,
        "unlearned 674 must restore offhand fields on re-derive (C++ sticky latch, zero unset sites)"
    );
}

#[test]
// JEF-456 DRV-32, adopted: equip gate and damage gates agree on
// inactive 674 (all three read the sticky latch).
fn probe_456_equip_damage_agree() {
    // Phase 1: the equip gate (Gate C) on an inactive-674 row.
    let proto = b5b_offhand_proto();
    let Fixture {
        mut map, caster, ..
    } = setup(121, 1, Vec::new());
    {
        let player = &mut map.players.get_mut(&caster).expect("player").player;
        player.learn_spell(674);
        player
            .deferred
            .spells
            .iter_mut()
            .find(|r| r.spell == 674)
            .expect("674 row")
            .active = 0;
        player.deferred.skills.push(SkillRow {
            skill: 43,
            value: 300,
            max: 300,
        });
    }
    let player = map.players.get(&caster).expect("player").player.clone();
    let allowed = map.can_equip_item(&player, 16, &proto, None, false).is_ok();
    // Phase 2: the damage gates (A + B) with the offhand worn.
    let Fixture {
        mut map, caster, ..
    } = setup_with(
        122,
        1,
        vec![b5b_row(B5B_OFFHAND_PROTO, 502, 0, 16)],
        |stores| {
            stores.item_prototypes.insert_for_tests(proto.clone());
        },
    );
    {
        let player = &mut map.players.get_mut(&caster).expect("player").player;
        player.learn_spell(674);
        player
            .deferred
            .spells
            .iter_mut()
            .find(|r| r.spell == 674)
            .expect("674 row")
            .active = 0;
    }
    b5b_refresh_weapons(&mut map, caster);
    let fields_set = b5b_min_offhand(&mut map, caster) > 0.0;
    assert_eq!(
        allowed, fields_set,
        "equip gate ({allowed}) and damage gates ({fields_set}) must agree on inactive 674 (direction-free: the fix picks the latch rule)"
    );
}

// JEF-456 DRV-32: 674 in race/class defaults with no learned row
// seeds the latch at materialize, so the equip gate and both
// damage gates allow together (the pre-fix divergence input:
// Gate A denied while Gate B wrote).
#[test]
fn probe_456_defaults_only_agree() {
    let proto = b5b_offhand_proto();
    let mut infos = test_infos();
    infos.set_create_spells_for_tests(HashMap::from([((1, 1), vec![674])]));
    // Phase 1: the equip gate (Gate C) with defaults-only 674.
    let Fixture {
        mut map, caster, ..
    } = setup_with_infos(123, 1, Vec::new(), &infos, |_| {});
    {
        let player = &mut map.players.get_mut(&caster).expect("player").player;
        assert!(
            !player.deferred.spells.iter().any(|r| r.spell == 674),
            "precondition: no learned 674 row"
        );
        assert!(
            player.can_dual_wield,
            "precondition: defaults 674 must seed the latch at materialize"
        );
        player.deferred.skills.push(SkillRow {
            skill: 43,
            value: 300,
            max: 300,
        });
    }
    let player = map.players.get(&caster).expect("player").player.clone();
    let allowed = map.can_equip_item(&player, 16, &proto, None, false).is_ok();
    // Phase 2: the damage gates (A + B) with the offhand worn.
    let Fixture {
        mut map, caster, ..
    } = setup_with_infos(
        124,
        1,
        vec![b5b_row(B5B_OFFHAND_PROTO, 502, 0, 16)],
        &infos,
        |stores| {
            stores.item_prototypes.insert_for_tests(proto.clone());
        },
    );
    assert!(
        map.players
            .get(&caster)
            .expect("player")
            .player
            .can_dual_wield,
        "precondition: defaults 674 must seed the latch at materialize"
    );
    b5b_refresh_weapons(&mut map, caster);
    let fields_set = b5b_min_offhand(&mut map, caster) > 0.0;
    assert!(
        allowed && fields_set,
        "defaults-only 674 must allow at every gate (equip {allowed}, damage {fields_set})"
    );
}
