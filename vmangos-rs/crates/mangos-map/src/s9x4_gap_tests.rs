//! S9x4 gap-closure tests: the D46 stragglers — proc-site
//! equipment-subclass gate, off-hand swing proc attribution,
//! reactive dodge/parry windows + hunter check-casts, the
//! mount/dismount channel interrupt, and the transform-removal
//! shapeshift-display fallback.
//!
//! Behavior pins: weapon-fit procs need the attack-type
//! weapon (or the offhand shield for armor-class auras),
//! present, unbroken, class- and subclass-fitting, unless
//! `NO_PROC_EQUIP_REQUIREMENT` exempts the aura; off-hand
//! swings raise `OFF_HAND_WEAPON_SWING` / `OFF` and match
//! only off-hand-flagged events (main-hand mirrors);
//! victim dodge (non-rogue) / parry / block starts the 4s
//! reactive windows (hunter parry also awards the combo
//! point) that Mongoose Bite / Counterattack read with
//! expiry-as-absent; mount/dismount interrupts live
//! channeled casts by channel flags; transform removal
//! while shapeshifted restores the form display.
//!
//! No DB, no extracted client data (fixture stores only).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{
    aura as aura_type, aura_interrupt_flag, cast_result, dmg_class, effect, proc_ex, proc_flag,
};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemPrototypes};
use mangos_world_data::player_info::PlayerInfos;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{ActiveCast, CastTarget};
use crate::stores::WorldStores;

/// Damage trigger stand-in (melee class, 40 base damage).
const TRIGGER_DMG: u32 = 96_001;
/// Aura proc stand-in with an equipped-weapon requirement
/// (class 2, sword-only mask).
const EQUIP_AURA: u32 = 96_002;
/// Armor-class twin (class 4, shield-only mask).
const ARMOR_AURA: u32 = 96_003;
/// Exempt twin (`NO_PROC_EQUIP_REQUIREMENT`).
const EXEMPT_AURA: u32 = 96_004;
/// Off-hand-flagged melee aura.
const OFFHAND_AURA: u32 = 96_005;
/// Main-hand-flagged melee aura.
const MAINHAND_AURA: u32 = 96_006;
/// Mount aura stand-in (misc = template entry).
const MOUNT_SPELL: u32 = 96_010;
/// Channeled cast carrying `MOUNT_CANCELS`.
const CHANNEL_MOUNT: u32 = 96_011;
/// Channeled cast without channel flags.
const CHANNEL_PLAIN: u32 = 96_012;
/// Transform aura stand-in (misc = template entry).
const TRANSFORM_SPELL: u32 = 96_013;
/// Shapeshift aura stand-in (misc = cat form).
const SHAPESHIFT_SPELL: u32 = 96_014;
/// Mongoose Bite script stand-in.
const MONGOOSE: u32 = 96_015;
/// Counterattack script stand-in.
const COUNTERATTACK: u32 = 96_016;
/// Creature template entry for victims/displays.
const VICTIM_ENTRY: u32 = 96_020;
/// Sword item stand-in (class 2, subclass 7).
const SWORD_ITEM: u32 = 50_001;
/// Axe item stand-in (class 2, subclass 0).
const AXE_ITEM: u32 = 50_002;
/// Shield item stand-in (class 4, subclass 6).
const SHIELD_ITEM: u32 = 50_003;
/// `TARGET_UNIT` implicit target.
const TARGET_UNIT: u32 = 25;
/// Sword subclass (`ITEM_SUBCLASS_WEAPON_SWORD`).
const SUBCLASS_SWORD: u32 = 7;
/// Shield subclass (`ITEM_SUBCLASS_ARMOR_SHIELD`).
const SUBCLASS_SHIELD: u32 = 6;
/// Mainhand equipment slot.
const SLOT_MAINHAND: u8 = 15;
/// Offhand equipment slot.
const SLOT_OFFHAND: u8 = 16;

fn test_infos() -> PlayerInfos {
    use mangos_world_data::player_info::{PlayerClassLevelInfo, PlayerCreateInfo, PlayerLevelInfo};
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
fn test_load(guid: u32, class: u8, inventory: Vec<InventoryRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S9x4{guid}"),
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
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: None,
        item_prototypes: Some(protos),
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(test_load(guid, class, inventory), &inputs).expect("materialize")
}

fn inv_row(item_guid: u32, item_id: u32, slot: u8, durability: u16) -> InventoryRow {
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

fn item_proto(id: u32, class: u32, subclass: u32, max_durability: u32) -> ItemPrototype {
    ItemPrototype {
        item_id: id,
        class,
        subclass,
        max_durability,
        ..Default::default()
    }
}

fn damage_spell(id: u32, base_points: i32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MELEE,
        school: 0,
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: 25,
                base_points,
                dmg_multiplier: 1.0,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

/// Dealer-side trigger-damage aura with weapon-fit fields.
fn equip_aura(
    id: u32,
    proc_flags: u32,
    equipped_class: i32,
    subclass_mask: u32,
    no_equip_req: bool,
) -> SpellEntry {
    SpellEntry {
        id,
        proc_flags,
        proc_chance: 100,
        equipped_item_class: equipped_class,
        equipped_item_subclass_mask: subclass_mask,
        attributes_ex3: if no_equip_req { 0x0000_0002 } else { 0 },
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura_type::PROC_TRIGGER_DAMAGE,
                trigger_spell: TRIGGER_DMG,
                base_points: 40,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn named_spell(id: u32, script_name: &str) -> SpellEntry {
    SpellEntry {
        id,
        script_name: script_name.to_string(),
        ..Default::default()
    }
}

fn channel_spell(id: u32, channel_flags: u32) -> SpellEntry {
    SpellEntry {
        id,
        channel_interrupt_flags: channel_flags,
        ..Default::default()
    }
}

fn mount_spell() -> SpellEntry {
    SpellEntry {
        id: MOUNT_SPELL,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura_type::MOUNTED,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn transform_spell() -> SpellEntry {
    SpellEntry {
        id: TRANSFORM_SPELL,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura_type::TRANSFORM,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn shapeshift_spell() -> SpellEntry {
    SpellEntry {
        id: SHAPESHIFT_SPELL,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura_type::MOD_SHAPESHIFT,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)] // one stand-in table per arm
fn proc_stores() -> (WorldStores, ItemPrototypes) {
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
    stores
        .spells
        .spells
        .insert(TRIGGER_DMG, damage_spell(TRIGGER_DMG, 40));
    stores.spells.spells.insert(
        EQUIP_AURA,
        equip_aura(
            EQUIP_AURA,
            proc_flag::DEAL_MELEE_SWING,
            2,
            1 << SUBCLASS_SWORD,
            false,
        ),
    );
    stores.spells.spells.insert(
        ARMOR_AURA,
        equip_aura(
            ARMOR_AURA,
            proc_flag::DEAL_MELEE_SWING,
            4,
            1 << SUBCLASS_SHIELD,
            false,
        ),
    );
    stores.spells.spells.insert(
        EXEMPT_AURA,
        equip_aura(
            EXEMPT_AURA,
            proc_flag::DEAL_MELEE_SWING,
            2,
            1 << SUBCLASS_SWORD,
            true,
        ),
    );
    stores.spells.spells.insert(
        OFFHAND_AURA,
        equip_aura(
            OFFHAND_AURA,
            proc_flag::DEAL_MELEE_SWING | proc_flag::OFF_HAND_WEAPON_SWING,
            -1,
            0,
            false,
        ),
    );
    stores.spells.spells.insert(
        MAINHAND_AURA,
        equip_aura(
            MAINHAND_AURA,
            proc_flag::DEAL_MELEE_SWING | proc_flag::MAIN_HAND_WEAPON_SWING,
            -1,
            0,
            false,
        ),
    );
    stores.spells.spells.insert(MOUNT_SPELL, mount_spell());
    stores.spells.spells.insert(
        CHANNEL_MOUNT,
        channel_spell(CHANNEL_MOUNT, aura_interrupt_flag::MOUNT_CANCELS),
    );
    stores
        .spells
        .spells
        .insert(CHANNEL_PLAIN, channel_spell(CHANNEL_PLAIN, 0));
    stores
        .spells
        .spells
        .insert(TRANSFORM_SPELL, transform_spell());
    stores
        .spells
        .spells
        .insert(SHAPESHIFT_SPELL, shapeshift_spell());
    stores.spells.spells.insert(
        MONGOOSE,
        named_spell(MONGOOSE, "spell_hunter_mongoose_bite"),
    );
    stores.spells.spells.insert(
        COUNTERATTACK,
        named_spell(COUNTERATTACK, "spell_hunter_counterattack"),
    );
    let protos = ItemPrototypes::from_entries_for_tests(HashMap::from([
        (SWORD_ITEM, item_proto(SWORD_ITEM, 2, SUBCLASS_SWORD, 100)),
        (AXE_ITEM, item_proto(AXE_ITEM, 2, 0, 100)),
        (
            SHIELD_ITEM,
            item_proto(SHIELD_ITEM, 4, SUBCLASS_SHIELD, 100),
        ),
    ]));
    stores.item_prototypes = ItemPrototypes::from_entries_for_tests(HashMap::from([
        (SWORD_ITEM, item_proto(SWORD_ITEM, 2, SUBCLASS_SWORD, 100)),
        (AXE_ITEM, item_proto(AXE_ITEM, 2, 0, 100)),
        (
            SHIELD_ITEM,
            item_proto(SHIELD_ITEM, 4, SUBCLASS_SHIELD, 100),
        ),
    ]));
    (stores, protos)
}

struct Fixture {
    map: Map,
    attacker: ObjectGuid,
    victim: ObjectGuid,
}

fn setup(seed: u64, attacker_class: u8, attacker_inv: Vec<InventoryRow>) -> Fixture {
    let infos = test_infos();
    let (stores, protos) = proc_stores();
    let stores = Arc::new(stores);
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let attacker = materialize(7, attacker_class, &infos, vec![], &protos)
        .unit
        .guid();
    assert!(attacker.is_player());
    map.add_player(
        materialize(7, attacker_class, &infos, attacker_inv, &protos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    let pos = map.unit_position(attacker).expect("attacker positioned");
    let victim = map
        .summon_creature(VICTIM_ENTRY, pos, attacker, 0, 0)
        .expect("summon victim");
    let _ = map.drain_events();
    Fixture {
        map,
        attacker,
        victim,
    }
}

/// Attacker plus a second player victim. The victim
/// materializes as a warrior; tests needing another
/// class overwrite the class byte directly (the
/// fixture `PlayerInfos` only covers warriors, and the
/// system under test reads the byte).
fn setup_pair(seed: u64, victim_class: u8) -> (Fixture, ObjectGuid) {
    let mut fx = setup(seed, 1, vec![]);
    let infos = test_infos();
    let (_, protos) = proc_stores();
    let victim_player = materialize(8, 1, &infos, vec![], &protos).unit.guid();
    fx.map.add_player(
        materialize(8, 1, &infos, vec![], &protos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    if victim_class != 1 {
        fx.map
            .unit_base_mut(victim_player)
            .expect("victim base")
            .values()
            .set_byte(offsets::UNIT_FIELD_BYTES_0, 1, victim_class);
    }
    let _ = fx.map.drain_events();
    (fx, victim_player)
}

/// Push a fixture holder with `proc_charges` 0 and
/// apply time 0 (before the map clock).
fn push_holder(
    map: &mut Map,
    owner: ObjectGuid,
    caster: ObjectGuid,
    aura_spell_id: u32,
    aura: u32,
    base_points: i32,
) {
    push_holder_misc(map, owner, caster, aura_spell_id, aura, base_points, 0);
}

/// Holder push with an effect-0 misc value (mount /
/// transform / shapeshift entries).
#[allow(clippy::too_many_arguments)] // fixture push mirrors AuraEffectState fields
fn push_holder_misc(
    map: &mut Map,
    owner: ObjectGuid,
    caster: ObjectGuid,
    aura_spell_id: u32,
    aura: u32,
    base_points: i32,
    misc_value: u32,
) {
    let mut holder = AuraHolder::new(aura_spell_id, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura,
        amount: base_points,
        base_points,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: i32::try_from(misc_value).expect("fixture entry fits"),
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

/// One main/off-hand swing raise; returns the victim
/// health delta (40 per trigger that fires).
fn swing_delta(map: &mut Map, attacker: ObjectGuid, victim: ObjectGuid, offhand: bool) -> i64 {
    let before = health(map, victim) as i64;
    map.raise_melee_procs(attacker, victim, proc_ex::NORMAL_HIT, 100, offhand);
    before - health(map, victim) as i64
}

fn check_cast(map: &mut Map, caster: ObjectGuid, spell_id: u32, target: ObjectGuid) -> Option<u8> {
    let spell = map.stores.spells.spells[&spell_id].clone();
    map.spell_script_on_check_cast(caster, &spell, CastTarget::Unit(target))
}

#[test]
fn equip_gate_fitting_weapon_procs() {
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(801, 1, vec![inv_row(101, SWORD_ITEM, SLOT_MAINHAND, 100)]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        EQUIP_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert!(
        swing_delta(&mut map, attacker, victim, false) > 0,
        "fitting sword main-hand swing procs"
    );
}

#[test]
fn equip_gate_missing_weapon_silent() {
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(802, 1, vec![]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        EQUIP_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert_eq!(
        swing_delta(&mut map, attacker, victim, false),
        0,
        "weaponless main-hand swing stays silent"
    );
}

#[test]
fn equip_gate_wrong_subclass_silent() {
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(803, 1, vec![inv_row(101, AXE_ITEM, SLOT_MAINHAND, 100)]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        EQUIP_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert_eq!(
        swing_delta(&mut map, attacker, victim, false),
        0,
        "axe under a sword-only aura stays silent"
    );
}

#[test]
fn equip_gate_broken_weapon_silent() {
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(804, 1, vec![inv_row(101, SWORD_ITEM, SLOT_MAINHAND, 0)]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        EQUIP_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert_eq!(
        swing_delta(&mut map, attacker, victim, false),
        0,
        "zero-durability sword stays silent"
    );
}

#[test]
fn equip_gate_exempt_aura_fires_weaponless() {
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(805, 1, vec![]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        EXEMPT_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert!(
        swing_delta(&mut map, attacker, victim, false) > 0,
        "NO_PROC_EQUIP_REQUIREMENT skips the gate"
    );
}

#[test]
fn equip_gate_armor_checks_offhand_shield() {
    // Shield equipped: fires.
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(806, 1, vec![inv_row(101, SHIELD_ITEM, SLOT_OFFHAND, 100)]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        ARMOR_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert!(
        swing_delta(&mut map, attacker, victim, false) > 0,
        "offhand shield satisfies the armor-class gate"
    );
    // Shield missing: silent.
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(807, 1, vec![]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        ARMOR_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert_eq!(
        swing_delta(&mut map, attacker, victim, false),
        0,
        "missing shield stays silent"
    );
}

#[test]
fn equip_gate_offhand_swing_reads_offhand_slot() {
    // Off-hand sword only: the off-hand swing procs,
    // the main-hand swing (empty mainhand) stays silent.
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(808, 1, vec![inv_row(101, SWORD_ITEM, SLOT_OFFHAND, 100)]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        EQUIP_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert!(
        swing_delta(&mut map, attacker, victim, true) > 0,
        "off-hand swing reads the offhand slot"
    );
    assert_eq!(
        swing_delta(&mut map, attacker, victim, false),
        0,
        "main-hand swing with empty mainhand stays silent"
    );
}

#[test]
fn equip_gate_shapeshift_override_blocks() {
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(809, 1, vec![inv_row(101, SWORD_ITEM, SLOT_MAINHAND, 100)]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        EQUIP_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    // Cat form overrides attack speed: the weapon is
    // unusable at the proc site.
    map.unit_base_mut(attacker)
        .expect("attacker base")
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 2, 1);
    assert_eq!(
        swing_delta(&mut map, attacker, victim, false),
        0,
        "cat-form weapon stays silent"
    );
}

#[test]
fn offhand_attribution_matches_hand() {
    // Main-hand holder only: the main swing fires, the
    // off swing stays silent (firing swing first so a
    // dead victim cannot mask the silent side).
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(810, 1, vec![]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        MAINHAND_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert!(
        swing_delta(&mut map, attacker, victim, false) > 0,
        "main-hand swing fires the main-hand aura"
    );
    assert_eq!(
        swing_delta(&mut map, attacker, victim, true),
        0,
        "off-hand swing stays silent on the main-hand aura"
    );
    // Off-hand holder only: mirror image.
    let Fixture {
        mut map,
        attacker,
        victim,
    } = setup(821, 1, vec![]);
    push_holder(
        &mut map,
        attacker,
        attacker,
        OFFHAND_AURA,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    assert!(
        swing_delta(&mut map, attacker, victim, true) > 0,
        "off-hand swing fires the off-hand aura"
    );
    assert_eq!(
        swing_delta(&mut map, attacker, victim, false),
        0,
        "main-hand swing stays silent on the off-hand aura"
    );
}

#[test]
fn reactive_dodge_sets_defense_window() {
    let (mut fx, victim_player) = setup_pair(811, 1);
    let now = fx.map.now_ms;
    fx.map
        .raise_melee_procs(fx.attacker, victim_player, proc_ex::DODGE, 0, false);
    let reactive = fx
        .map
        .unit_base(victim_player)
        .expect("victim base")
        .reactive_defense;
    assert_eq!(
        reactive,
        Some((fx.attacker, now + 4000)),
        "dodged attacker opens the 4s defense window"
    );
}

#[test]
fn reactive_rogue_dodge_sets_nothing() {
    let (mut fx, victim_player) = setup_pair(812, 4);
    fx.map
        .raise_melee_procs(fx.attacker, victim_player, proc_ex::DODGE, 0, false);
    let base = fx.map.unit_base(victim_player).expect("victim base");
    assert_eq!(base.reactive_defense, None, "rogue dodge opens nothing");
    assert_eq!(
        base.reactive_hunter_parry, None,
        "rogue dodge opens no parry window"
    );
}

#[test]
fn reactive_hunter_parry_sets_window_and_combo() {
    let (mut fx, victim_player) = setup_pair(813, 3);
    let now = fx.map.now_ms;
    fx.map
        .raise_melee_procs(fx.attacker, victim_player, proc_ex::PARRY, 0, false);
    let base = fx.map.unit_base(victim_player).expect("victim base");
    assert_eq!(
        base.reactive_hunter_parry,
        Some((fx.attacker, now + 4000)),
        "hunter parry opens the parry window"
    );
    assert_eq!(
        base.reactive_defense, None,
        "hunter parry opens no defense window"
    );
    assert_eq!(
        fx.map.combo_points(victim_player),
        1,
        "hunter parry awards one combo point"
    );
}

#[test]
fn reactive_parry_block_non_hunter_sets_defense() {
    // Non-hunter parry.
    let (mut fx, victim_player) = setup_pair(814, 1);
    let now = fx.map.now_ms;
    fx.map
        .raise_melee_procs(fx.attacker, victim_player, proc_ex::PARRY, 0, false);
    let base = fx.map.unit_base(victim_player).expect("victim base");
    assert_eq!(
        base.reactive_defense,
        Some((fx.attacker, now + 4000)),
        "non-hunter parry opens defense"
    );
    assert_eq!(
        base.reactive_hunter_parry, None,
        "non-hunter parry opens no parry window"
    );
    // Block.
    let (mut fx, victim_player) = setup_pair(815, 1);
    let now = fx.map.now_ms;
    fx.map
        .raise_melee_procs(fx.attacker, victim_player, proc_ex::BLOCK, 0, false);
    assert_eq!(
        fx.map
            .unit_base(victim_player)
            .expect("victim base")
            .reactive_defense,
        Some((fx.attacker, now + 4000)),
        "block opens defense"
    );
}

#[test]
fn mongoose_bite_reads_reactive_target() {
    let (mut fx, victim_player) = setup_pair(816, 1);
    let now = fx.map.now_ms;
    fx.map
        .raise_melee_procs(fx.attacker, victim_player, proc_ex::DODGE, 0, false);
    // The dodger (victim_player) casts at their
    // attacker: the window lives on the caster.
    assert_eq!(
        check_cast(&mut fx.map, victim_player, MONGOOSE, fx.attacker),
        None,
        "mongoose passes on the dodged target"
    );
    assert_eq!(
        check_cast(&mut fx.map, victim_player, MONGOOSE, fx.victim),
        Some(cast_result::FAILED_BAD_TARGETS),
        "mongoose fails on any other target"
    );
    // Expired window reads as absent.
    fx.map.now_ms = now + 4001;
    assert_eq!(
        check_cast(&mut fx.map, victim_player, MONGOOSE, fx.attacker),
        Some(cast_result::FAILED_BAD_TARGETS),
        "mongoose fails after the window lapses"
    );
}

#[test]
fn counterattack_reads_hunter_parry() {
    let (mut fx, victim_player) = setup_pair(817, 3);
    let now = fx.map.now_ms;
    fx.map
        .raise_melee_procs(fx.attacker, victim_player, proc_ex::PARRY, 0, false);
    assert_eq!(
        check_cast(&mut fx.map, fx.attacker, COUNTERATTACK, victim_player),
        Some(cast_result::FAILED_BAD_TARGETS),
        "counterattack fails with no window on the caster"
    );
    // The window lives on the hunter (victim): a hunter
    // casting at their parried attacker passes.
    assert_eq!(
        check_cast(&mut fx.map, victim_player, COUNTERATTACK, fx.attacker),
        None,
        "counterattack passes on the parried target"
    );
    fx.map.now_ms = now + 4001;
    assert_eq!(
        check_cast(&mut fx.map, victim_player, COUNTERATTACK, fx.attacker),
        Some(cast_result::FAILED_BAD_TARGETS),
        "counterattack fails after the window lapses"
    );
}

fn push_channel(map: &mut Map, caster: ObjectGuid, spell_id: u32) {
    let pos = map.unit_position(caster).expect("caster positioned");
    map.casts.insert(
        caster,
        ActiveCast {
            spell_id,
            target: CastTarget::SelfCast,
            remaining_ms: 60_000,
            total_ms: 60_000,
            triggered: false,
            triggered_by_aura: false,
            delay_count: 0,
            channeled: true,
            channeling: true,
            channel_cost_ms: 1000,
            applied_mods: Vec::new(),
            proc_attacker_flags: 0,
            proc_victim_flags: 0,
            can_trigger_procs: false,
            from_proc: false,
            cast_item: None,
            custom_base_points: [None; 3],
            triggered_by_aura_spell: 0,
            triggered_by_spell: 0,
            script_effect_pick: None,
            position: pos,
            original_caster: None,
        },
    );
}

#[test]
fn mount_interrupt_breaks_flagged_channel() {
    let Fixture {
        mut map,
        attacker,
        victim: _,
    } = setup(818, 1, vec![]);
    push_holder_misc(
        &mut map,
        attacker,
        attacker,
        MOUNT_SPELL,
        aura_type::MOUNTED,
        0,
        VICTIM_ENTRY,
    );
    push_channel(&mut map, attacker, CHANNEL_MOUNT);
    map.refresh_display(attacker);
    assert!(
        !map.casts.contains_key(&attacker),
        "mount interrupts the flagged channel"
    );
}

#[test]
fn mount_interrupt_spares_unflagged_channel() {
    let Fixture {
        mut map,
        attacker,
        victim: _,
    } = setup(819, 1, vec![]);
    push_holder_misc(
        &mut map,
        attacker,
        attacker,
        MOUNT_SPELL,
        aura_type::MOUNTED,
        0,
        VICTIM_ENTRY,
    );
    push_channel(&mut map, attacker, CHANNEL_PLAIN);
    map.refresh_display(attacker);
    assert!(
        map.casts.contains_key(&attacker),
        "mount spares the unflagged channel"
    );
}

#[test]
fn transform_removal_restores_form_display() {
    let Fixture {
        mut map,
        attacker,
        victim: _,
    } = setup(820, 1, vec![]);
    push_holder_misc(
        &mut map,
        attacker,
        attacker,
        TRANSFORM_SPELL,
        aura_type::TRANSFORM,
        0,
        VICTIM_ENTRY,
    );
    push_holder_misc(
        &mut map,
        attacker,
        attacker,
        SHAPESHIFT_SPELL,
        aura_type::MOD_SHAPESHIFT,
        0,
        1,
    );
    map.refresh_display(attacker);
    assert_eq!(
        map.unit_value_u32(attacker, offsets::UNIT_FIELD_DISPLAYID),
        100,
        "transform display wins while applied"
    );
    // Drop the transform holder; the shapeshift holder
    // stays, so removal must fall back to cat form.
    map.unit_base_mut(attacker)
        .expect("attacker base")
        .auras
        .retain(|h| h.spell_id != TRANSFORM_SPELL);
    map.refresh_display(attacker);
    assert_eq!(
        map.unit_value_u32(attacker, offsets::UNIT_FIELD_DISPLAYID),
        892,
        "transform removal falls back to the form display"
    );
}
