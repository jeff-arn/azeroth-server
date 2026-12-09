//! F2 (JEF-290 D47) damage/spell lane: the six-item filing batch.
//!
//! Implemented end-to-end with loopback pins: warrior Execute
//! (`spell_warrior_execute_dummy` `OnCast` rage-threading into 20647),
//! Heavy Armor Kit item-target check (`CastTarget::Item` channel +
//! `TARGET_FLAG_ITEM` parse/echo), Darkmoon turret/flamethrower
//! energize-log packet (`SMSG_SPELLENERGIZELOG`), and the
//! Sweeping Strikes retention proof (oracle script exempts only the
//! unmodeled shape-lost loop, so the interrupt-flags-only strip
//! retains it — pinned with a stripped control so the test is not
//! vacuous). Ashbringer stays routed (reputation lane, no owner).
//!
//! No DB, no extracted client data (fixture stores only).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::{HighGuid, ObjectGuid};
use mangos_movement::movement_info::Position;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, cast_result, effect, power};
use mangos_spells::entry::{CastTimeEntry, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::ItemPrototype;
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::spells::{CastOptions, CastOutcome, CastTarget, PeriodicTick};
use crate::stores::WorldStores;

/// Execute rank stand-in (real 5308).
const EXECUTE_RANK: u32 = 5308;
/// Execute damage stand-in (real 20647).
const EXECUTE_HIT: u32 = 20_647;
/// Heavy Armor Kit stand-in (real 2833).
const ARMOR_KIT: u32 = 2833;
/// Timed echo stand-in (item-target START wire shape).
const ECHO_SPELL: u32 = 97_100;
/// Activate MG Turret stand-in (real 25026).
const TURRET: u32 = 25_026;
/// Flamethrower stand-in (real 25027).
const FLAMETHROWER: u32 = 25_027;
/// Sweeping Strikes stand-in (real 12292).
const SWEEP: u32 = 12_292;
/// Shape-cancel control aura (stripped on form change).
const CONTROL_AURA: u32 = 97_101;
/// Battle Stance stand-in (form 17).
const STANCE: u32 = 97_102;
/// Creature template entry for victims.
const VICTIM_ENTRY: u32 = 9402;
/// `TARGET_UNIT` implicit target.
const TARGET_UNIT: u32 = 25;
/// Low-level armor piece (item level 14).
const LOW_ITEM: u32 = 2001;
/// High-level armor piece (item level 15).
const HIGH_ITEM: u32 = 2002;
/// Live item guid for the low piece.
const LOW_GUID: u32 = 1001;
/// Live item guid for the high piece.
const HIGH_GUID: u32 = 1002;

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

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn test_load(guid: u32, inventory: Vec<InventoryRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("F2{guid}"),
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

fn materialize(guid: u32, infos: &PlayerInfos, inventory: Vec<InventoryRow>) -> Player {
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
    Player::materialize(test_load(guid, inventory), &inputs).expect("materialize")
}

fn inventory_row(item_guid: u32, item_id: u32) -> InventoryRow {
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
            durability: 0,
            text: 0,
            item_guid,
            item_id,
            generated_loot: 0,
        },
        bag: 0,
        slot: 5,
    }
}

fn unit_target_effect(effect_id: u32, base_points: i32) -> SpellEffectData {
    SpellEffectData {
        effect: effect_id,
        implicit_target_a: TARGET_UNIT,
        base_points,
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)] // one spell/item stand-in table per arm
fn f2_stores() -> WorldStores {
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
    // Armor-kit armor pieces: level 14 fails, level 15 passes.
    for (item_id, level) in [(LOW_ITEM, 14_u32), (HIGH_ITEM, 15_u32)] {
        stores.item_prototypes.insert_for_tests(ItemPrototype {
            item_id,
            item_level: level,
            ..Default::default()
        });
    }
    // Execute rank: no own effect kinds (the oracle damage rides
    // 20647); the OnCast arm reads effect 0's base/dice/mult,
    // so the stand-in carries rank-shaped numbers. All-NONE
    // still reads as caster-centered at check time.
    stores.spells.spells.insert(
        EXECUTE_RANK,
        SpellEntry {
            id: EXECUTE_RANK,
            script_name: "spell_warrior_execute_dummy".to_string(),
            effects: [
                SpellEffectData {
                    effect: effect::NONE,
                    base_points: 10,
                    base_dice: 1,
                    dmg_multiplier: 2.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Execute hit: rage-scaled custom base points land here.
    stores.spells.spells.insert(
        EXECUTE_HIT,
        SpellEntry {
            id: EXECUTE_HIT,
            school: 0,
            script_name: "spell_warrior_execute_damage".to_string(),
            effects: [
                unit_target_effect(effect::SCHOOL_DAMAGE, 0),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Heavy Armor Kit: the check arm is the behavior; the
    // effect is engine-owned (unenchanted here).
    stores.spells.spells.insert(
        ARMOR_KIT,
        SpellEntry {
            id: ARMOR_KIT,
            script_name: "spell_heavy_armor_kit".to_string(),
            ..Default::default()
        },
    );
    // Timed echo spell: carries the item target to START.
    stores.spells.spells.insert(
        ECHO_SPELL,
        SpellEntry {
            id: ECHO_SPELL,
            casting_time_index: 1,
            ..Default::default()
        },
    );
    stores.spells.tables.cast_times.insert(
        1,
        CastTimeEntry {
            cast_time: 1500,
            cast_time_per_level: 0,
            min_cast_time: 0,
        },
    );
    // Turret / flamethrower: only the script name matters.
    for (id, name) in [
        (TURRET, "spell_activate_mg_turret"),
        (FLAMETHROWER, "spell_flamethrower"),
    ] {
        stores.spells.spells.insert(
            id,
            SpellEntry {
                id,
                script_name: name.to_string(),
                ..Default::default()
            },
        );
    }
    // Sweeping class: no shape-cancel flag (retained).
    stores.spells.spells.insert(
        SWEEP,
        SpellEntry {
            id: SWEEP,
            aura_interrupt_flags: 0,
            ..Default::default()
        },
    );
    // Shape-cancel control: stripped on form change.
    stores.spells.spells.insert(
        CONTROL_AURA,
        SpellEntry {
            id: CONTROL_AURA,
            aura_interrupt_flags: 0x0000_8000,
            ..Default::default()
        },
    );
    // Battle Stance shape (form 17).
    stores.spells.spells.insert(
        STANCE,
        SpellEntry {
            id: STANCE,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_SHAPESHIFT,
                    misc_value: 17,
                    implicit_target_a: 1,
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
    caster: ObjectGuid,
}

fn setup(seed: u64, inventory: Vec<InventoryRow>) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(f2_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let player = materialize(7, &infos, inventory);
    let caster = player.unit.guid();
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, 0);
    let _ = map.drain_events();
    Fixture { map, caster }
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

fn summon_victim(map: &mut Map) -> ObjectGuid {
    map.summon_creature(
        VICTIM_ENTRY,
        Position::new(-8945.0, -130.0, 83.5, 0.0),
        ObjectGuid::EMPTY,
        0,
        0,
    )
    .expect("summon stand-in")
}

fn victim_health(map: &Map, victim: ObjectGuid) -> u32 {
    map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH)
}

fn push_holder(map: &mut Map, owner: ObjectGuid, spell_id: u32) {
    let mut holder = AuraHolder::new(spell_id, owner, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura_type::DUMMY,
        amount: 0,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: 0,
        mod_charges: 0,
    });
    map.unit_base_mut(owner)
        .expect("owner base")
        .auras
        .push(holder);
}

fn holder_ids(map: &Map, guid: ObjectGuid) -> Vec<u32> {
    map.aura_holders(guid).iter().map(|h| h.spell_id).collect()
}

fn item_guid(guid: u32) -> ObjectGuid {
    ObjectGuid::with_entry(HighGuid::ITEM, 0, guid)
}

/// Execute end-to-end (`spell_warrior.cpp:82-99`): the rank cast
/// threads rage through the `OnCast` arm into 20647, which lands
/// the scaled damage on the victim and drains the rage pool.
/// Same seed both sides: rage must strictly scale the damage.
#[test]
fn execute_threads_rage_into_damage_and_drains() {
    let mut fx = setup(99, Vec::new());
    let victim = summon_victim(&mut fx.map);
    fx.map.unit_set_power(fx.caster, power::RAGE, 300);
    let before = victim_health(&fx.map, victim);
    let outcome = fx.map.cast_spell(
        fx.caster,
        EXECUTE_RANK,
        CastTarget::Unit(victim),
        cast_options(),
    );
    assert!(
        matches!(outcome, CastOutcome::Started),
        "execute rank must start, got {outcome:?}"
    );
    let raged_damage = before - victim_health(&fx.map, victim);
    // Drain-then-reward (`spell_warrior.cpp:67-80` drains all
    // rage in 20647; the damage then grants attacker rage via
    // the standard reward): without the drain the pool could
    // only grow past 300, so landing strictly below proves the
    // drain ran.
    let rage_after = fx.map.unit_power(fx.caster, power::RAGE);
    assert!(
        rage_after < 300,
        "20647 must drain the rage pool (reward alone only adds): {rage_after}"
    );
    assert!(raged_damage > 0, "scaled execute must damage the victim");

    let mut fx = setup(99, Vec::new());
    let victim = summon_victim(&mut fx.map);
    fx.map.unit_set_power(fx.caster, power::RAGE, 0);
    let before = victim_health(&fx.map, victim);
    let outcome = fx.map.cast_spell(
        fx.caster,
        EXECUTE_RANK,
        CastTarget::Unit(victim),
        cast_options(),
    );
    assert!(
        matches!(outcome, CastOutcome::Started),
        "rageless execute must start, got {outcome:?}"
    );
    let flat_damage = before - victim_health(&fx.map, victim);
    assert!(
        raged_damage > flat_damage,
        "rage 300 must scale damage above the flat hit ({raged_damage} vs {flat_damage})"
    );
}

/// Execute victim channel: without a unit target the `OnCast` arm
/// returns before the custom cast, so the rage pool survives.
#[test]
fn execute_without_unit_target_keeps_rage() {
    let mut fx = setup(100, Vec::new());
    fx.map.unit_set_power(fx.caster, power::RAGE, 300);
    fx.map.spell_script_on_cast(
        fx.caster,
        &fx.map.stores.spells.spells[&EXECUTE_RANK].clone(),
        CastTarget::SelfCast,
    );
    assert_eq!(
        fx.map.unit_power(fx.caster, power::RAGE),
        300,
        "no victim means no 20647, rage untouched"
    );
}

/// Heavy Armor Kit (`spell_item.cpp:19-31`): the item target's
/// proto level gates the cast (15+ passes, below fails 43).
#[test]
fn armor_kit_item_level_gate() {
    let mut fx = setup(
        101,
        vec![
            inventory_row(LOW_GUID, LOW_ITEM),
            inventory_row(HIGH_GUID, HIGH_ITEM),
        ],
    );
    let spell = fx.map.stores.spells.spells[&ARMOR_KIT].clone();
    assert_eq!(
        fx.map
            .spell_script_on_check_cast(fx.caster, &spell, CastTarget::Item(item_guid(LOW_GUID))),
        Some(cast_result::FAILED_LOWLEVEL),
        "item level 14 must fail LOWLEVEL"
    );
    assert_eq!(
        fx.map.spell_script_on_check_cast(
            fx.caster,
            &spell,
            CastTarget::Item(item_guid(HIGH_GUID))
        ),
        None,
        "item level 15 must pass"
    );
    assert_eq!(
        fx.map
            .spell_script_on_check_cast(fx.caster, &spell, CastTarget::Unit(fx.caster)),
        Some(cast_result::FAILED_BAD_TARGETS),
        "non-item target fails closed"
    );
    assert_eq!(
        fx.map
            .spell_script_on_check_cast(fx.caster, &spell, CastTarget::Item(item_guid(999_999))),
        Some(cast_result::FAILED_BAD_TARGETS),
        "unknown item fails closed"
    );
}

/// Heavy Armor Kit end-to-end: the low-level item fails the cast
/// with 43 through the real prepare path; the level-15 piece starts.
#[test]
fn armor_kit_cast_fails_low_level_item() {
    let mut fx = setup(
        102,
        vec![
            inventory_row(LOW_GUID, LOW_ITEM),
            inventory_row(HIGH_GUID, HIGH_ITEM),
        ],
    );
    assert!(
        matches!(
            fx.map.cast_spell(
                fx.caster,
                ARMOR_KIT,
                CastTarget::Item(item_guid(LOW_GUID)),
                cast_options(),
            ),
            CastOutcome::Failed(43)
        ),
        "low-level armor must fail the cast with LOWLEVEL"
    );
    assert!(
        matches!(
            fx.map.cast_spell(
                fx.caster,
                ARMOR_KIT,
                CastTarget::Item(item_guid(HIGH_GUID)),
                cast_options(),
            ),
            CastOutcome::Started
        ),
        "level-15 armor must start the cast"
    );
}

/// Item-target wire shape: a timed item-targeted cast echoes
/// `TARGET_FLAG_ITEM` + the packed item guid in `SMSG_SPELL_START`.
#[test]
fn item_target_start_echoes_item_mask() {
    let mut fx = setup(103, vec![inventory_row(HIGH_GUID, HIGH_ITEM)]);
    let outcome = fx.map.cast_spell(
        fx.caster,
        ECHO_SPELL,
        CastTarget::Item(item_guid(HIGH_GUID)),
        cast_options(),
    );
    assert!(
        matches!(outcome, CastOutcome::Started),
        "timed echo cast must start, got {outcome:?}"
    );
    let mut expected = 0x0010u16.to_le_bytes().to_vec();
    expected.extend_from_slice(&Map::packed_guid_bytes(item_guid(HIGH_GUID)));
    let mut saw_start = false;
    for event in fx.map.drain_events() {
        if let MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == opcode_id::SMSG_SPELL_START {
                saw_start = true;
                assert!(
                    packet.body().ends_with(&expected),
                    "START must echo the item mask + guid"
                );
            }
        }
    }
    assert!(saw_start, "timed cast must send SMSG_SPELL_START");
}

/// Turret upkeep (`spell_special.cpp:341-359`): with mana the arm
/// debits 10 mana, then logs the energize packet.
#[test]
fn turret_trigger_logs_energize_then_debits() {
    let mut fx = setup(104, Vec::new());
    fx.map.unit_set_power(fx.caster, power::MANA, 100);
    let spell = fx.map.stores.spells.spells[&TURRET].clone();
    let tick = PeriodicTick {
        target: fx.caster,
        caster: fx.caster,
        spell_id: TURRET,
        aura_type: 0,
        amount: 0,
        effect_index: 0,
        misc_value: 0,
    };
    let _ = fx.map.drain_events();
    let mut trigger = Some(TURRET);
    fx.map
        .aura_script_on_periodic_trigger(&tick, &spell, fx.caster, &mut trigger);
    assert_eq!(trigger, Some(TURRET), "funded upkeep keeps the trigger");
    assert_eq!(
        fx.map.unit_power(fx.caster, power::MANA),
        90,
        "upkeep debits 10 mana"
    );
    let mut expected = Map::packed_guid_bytes(fx.caster);
    expected.extend_from_slice(&Map::packed_guid_bytes(fx.caster));
    expected.extend_from_slice(&TURRET.to_le_bytes());
    expected.extend_from_slice(&0u32.to_le_bytes());
    expected.extend_from_slice(&(-10_i32).to_le_bytes());
    let mut saw_log = false;
    for event in fx.map.drain_events() {
        if let MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == opcode_id::SMSG_SPELLENERGIZELOG {
                saw_log = true;
                assert_eq!(
                    packet.body(),
                    expected.as_slice(),
                    "energize log carries victim, caster, spell, power, wrapped amount"
                );
            }
        }
    }
    assert!(saw_log, "funded upkeep must send SMSG_SPELLENERGIZELOG");
}

/// Flamethrower upkeep (same `DarkmoonFaireManaConsumptionAuraScript`):
/// the dispatch routes the second script name to the same debit + log.
#[test]
fn flamethrower_trigger_logs_energize_then_debits() {
    let mut fx = setup(107, Vec::new());
    fx.map.unit_set_power(fx.caster, power::MANA, 100);
    let spell = fx.map.stores.spells.spells[&FLAMETHROWER].clone();
    let tick = PeriodicTick {
        target: fx.caster,
        caster: fx.caster,
        spell_id: FLAMETHROWER,
        aura_type: 0,
        amount: 0,
        effect_index: 0,
        misc_value: 0,
    };
    let _ = fx.map.drain_events();
    let mut trigger = Some(FLAMETHROWER);
    fx.map
        .aura_script_on_periodic_trigger(&tick, &spell, fx.caster, &mut trigger);
    assert_eq!(
        trigger,
        Some(FLAMETHROWER),
        "funded upkeep keeps the trigger"
    );
    assert_eq!(
        fx.map.unit_power(fx.caster, power::MANA),
        90,
        "upkeep debits 10 mana"
    );
    // Full wire body: packed guids are variable-length, so
    // compare the whole packet like the turret arm does.
    let mut expected = Map::packed_guid_bytes(fx.caster);
    expected.extend_from_slice(&Map::packed_guid_bytes(fx.caster));
    expected.extend_from_slice(&FLAMETHROWER.to_le_bytes());
    expected.extend_from_slice(&0u32.to_le_bytes());
    expected.extend_from_slice(&(-10_i32).to_le_bytes());
    let mut saw_log = false;
    for event in fx.map.drain_events() {
        if let MapEvent::Packet { packet, .. } = event {
            if packet.opcode() == opcode_id::SMSG_SPELLENERGIZELOG {
                saw_log = true;
                assert_eq!(
                    packet.body(),
                    expected.as_slice(),
                    "log carries victim, caster, flamethrower id, power, amount"
                );
            }
        }
    }
    assert!(saw_log, "funded upkeep must send SMSG_SPELLENERGIZELOG");
}

/// Turret upkeep out of mana: the aura is removed, the trigger is
/// suppressed, and no energize packet goes out.
#[test]
fn turret_trigger_broke_suppresses_without_packet() {
    let mut fx = setup(105, Vec::new());
    fx.map.unit_set_power(fx.caster, power::MANA, 5);
    push_holder(&mut fx.map, fx.caster, TURRET);
    let spell = fx.map.stores.spells.spells[&TURRET].clone();
    let tick = PeriodicTick {
        target: fx.caster,
        caster: fx.caster,
        spell_id: TURRET,
        aura_type: 0,
        amount: 0,
        effect_index: 0,
        misc_value: 0,
    };
    let _ = fx.map.drain_events();
    let mut trigger = Some(TURRET);
    fx.map
        .aura_script_on_periodic_trigger(&tick, &spell, fx.caster, &mut trigger);
    assert_eq!(trigger, None, "broke upkeep suppresses the trigger");
    assert!(
        !holder_ids(&fx.map, fx.caster).contains(&TURRET),
        "broke upkeep removes the aura"
    );
    for event in fx.map.drain_events() {
        if let MapEvent::Packet { packet, .. } = event {
            assert_ne!(
                packet.opcode(),
                opcode_id::SMSG_SPELLENERGIZELOG,
                "broke upkeep must not log"
            );
        }
    }
}

/// Sweeping Strikes retention (F2/D47 proved-equivalent): a
/// 12292-class holder (no shape-cancel flag) survives the form
/// change whose interrupt-flags strip removes the control aura.
#[test]
fn sweeping_class_survives_form_change() {
    let mut fx = setup(106, Vec::new());
    push_holder(&mut fx.map, fx.caster, SWEEP);
    push_holder(&mut fx.map, fx.caster, CONTROL_AURA);
    let outcome = fx
        .map
        .cast_spell(fx.caster, STANCE, CastTarget::SelfCast, cast_options());
    assert!(
        matches!(outcome, CastOutcome::Started),
        "stance must start, got {outcome:?}"
    );
    let ids = holder_ids(&fx.map, fx.caster);
    assert!(
        ids.contains(&SWEEP),
        "12292-class holder must survive the form change, got {ids:?}"
    );
    assert!(
        !ids.contains(&CONTROL_AURA),
        "shape-cancel control must be stripped, proving the strip ran: {ids:?}"
    );
}
