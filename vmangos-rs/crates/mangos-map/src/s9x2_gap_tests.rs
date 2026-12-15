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

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, dmg_class, effect, power, school, spellmod};
use mangos_spells::entry::{SpellEffectData, SpellEntry, SpellThreatEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemPrototypes};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::map::TotemState;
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
        ]),
        HashMap::from([
            ((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            ((1, 2), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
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
    let infos = test_infos();
    let mut stores = s9x2_stores();
    tune(&mut stores);
    let stores = Arc::new(stores);
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, caster_class, &infos, inventory, &stores.item_prototypes);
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
    set_melee_ap(&mut map, caster, 140, 2000.0);
    let spell = map.stores.spells.spells[&MELEE_SPELL].clone();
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
