//! S9x1 custom-proc, chain-select, and ammo tests: the oracle
//! arms converted in this slice, driven through the real
//! raise/cast paths with fixture auras and trigger spells.
//!
//! Behavior pins: Aegis trigger override; Mana Drain dual
//! cast; Deadly Swiftness owner buff; Talisman AoE/script
//! veto; Persistent Shield victim base points; Pyroclasm
//! tick gates; Cheat Death health gate; lock icon-11
//! no-self-proc; Shadowguard rank map; Blessed Recovery
//! rank map + owner base points; Lightning Shield set
//! chain; Mana Surge refund; Setup main-target gate;
//! chain 2/3 near-caster fills + mode-4 no-fill; wand
//! ammo exemption vs bow ammo consumption (D36).
//!
//! No DB, no extracted client data (fixture stores only).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::target as tgt;
use mangos_spells::defines::{aura as aura_type, dmg_class, effect, proc_ex, proc_flag};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemPrototypes};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::procs::{ProcRaiseCtx, att_type};
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

const VICTIM_ENTRY: u32 = 96_020;
const TARGET_UNIT: u32 = 25;

/// Benign self-aura trigger (positive via the target
/// fallback, so the shared tail routes it to the owner).
fn benign_trigger(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura_type::DUMMY,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

/// Benign victim-aura trigger applied on the proc target.
fn victim_trigger(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: tgt::UNIT_ENEMY,
                apply_aura_name: aura_type::DUMMY,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

/// Damage trigger stand-in (negative, enemy-targeted).
fn damage_trigger(id: u32, base_points: i32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MELEE,
        school: 0,
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: tgt::UNIT_ENEMY,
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

/// Holder-aura stand-in: `PROC_TRIGGER_SPELL` with the DBC
/// trigger, 100% DBC chance so gates decide.
fn proc_trigger_aura(
    id: u32,
    family: u32,
    icon: u32,
    trigger: u32,
    base_points: i32,
    proc_flags: u32,
) -> SpellEntry {
    SpellEntry {
        id,
        spell_family_name: family,
        spell_icon_id: icon,
        proc_flags,
        proc_chance: 100,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura_type::PROC_TRIGGER_SPELL,
                trigger_spell: trigger,
                base_points,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn magic_proc_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        school: 2,
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: tgt::UNIT_ENEMY,
                base_points: 10,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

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

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S9x1{guid}"),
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

struct Fixture {
    map: Map,
    caster: ObjectGuid,
    victim: ObjectGuid,
}

#[allow(clippy::too_many_lines)]
fn proc_stores() -> WorldStores {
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
    // Aegis pair.
    stores.spells.spells.insert(
        23_780,
        proc_trigger_aura(23_780, 0, 0, 0, 0, proc_flag::DEAL_MELEE_SWING),
    );
    stores.spells.spells.insert(23_781, benign_trigger(23_781));
    // Mana Drain pair (self mana + victim drain).
    stores.spells.spells.insert(
        27_522,
        proc_trigger_aura(27_522, 0, 0, 0, 0, proc_flag::DEAL_MELEE_SWING),
    );
    stores.spells.spells.insert(29_471, benign_trigger(29_471));
    stores.spells.spells.insert(27_526, victim_trigger(27_526));
    // Deadly Swiftness.
    stores.spells.spells.insert(
        31_255,
        proc_trigger_aura(31_255, 0, 0, 0, 0, proc_flag::DEAL_MELEE_SWING),
    );
    stores.spells.spells.insert(22_588, benign_trigger(22_588));
    // Talisman (DBC trigger benign; veto arms gate).
    stores.spells.spells.insert(
        28_200,
        proc_trigger_aura(28_200, 0, 0, 96_100, 0, proc_flag::DEAL_HARMFUL_SPELL),
    );
    stores.spells.spells.insert(96_100, benign_trigger(96_100));
    // Persistent Shield (mage).
    stores.spells.spells.insert(
        26_467,
        proc_trigger_aura(26_467, 3, 0, 0, 0, proc_flag::DEAL_MELEE_SWING),
    );
    stores.spells.spells.insert(26_470, victim_trigger(26_470));
    // Pyroclasm ranks (warlock, icon 1137).
    for id in [18_096_u32, 18_073] {
        stores.spells.spells.insert(
            id,
            proc_trigger_aura(id, 5, 1137, 0, 0, proc_flag::DEAL_HARMFUL_SPELL),
        );
    }
    stores.spells.spells.insert(18_093, benign_trigger(18_093));
    // Cheat Death + lock icon-11 (warlock customs share
    // the benign DBC trigger).
    stores.spells.spells.insert(
        28_845,
        proc_trigger_aura(28_845, 5, 0, 96_101, 0, proc_flag::TAKE_MELEE_SWING),
    );
    stores.spells.spells.insert(
        96_011,
        proc_trigger_aura(96_011, 5, 11, 96_101, 0, proc_flag::DEAL_MELEE_SWING),
    );
    stores.spells.spells.insert(96_101, benign_trigger(96_101));
    // Shadowguard ranks (priest, icon 19).
    for id in [18_137_u32, 19_308, 19_309, 19_310, 19_311, 19_312] {
        stores.spells.spells.insert(
            id,
            proc_trigger_aura(id, 6, 19, 0, 0, proc_flag::DEAL_MELEE_SWING),
        );
    }
    for id in [28_377_u32, 28_378, 28_379, 28_380, 28_381, 28_382] {
        stores.spells.spells.insert(id, damage_trigger(id, 5));
    }
    // Blessed Recovery ranks (priest, icon 1875).
    for id in [27_811_u32, 27_815, 27_816] {
        stores.spells.spells.insert(
            id,
            proc_trigger_aura(id, 6, 1875, 0, 10, proc_flag::TAKE_MELEE_SWING),
        );
    }
    for id in [27_813_u32, 27_817, 27_818] {
        stores.spells.spells.insert(id, benign_trigger(id));
    }
    // Lightning Shield set (shaman).
    stores.spells.spells.insert(
        23_551,
        proc_trigger_aura(23_551, 11, 0, 0, 0, proc_flag::DEAL_MELEE_SWING),
    );
    stores.spells.spells.insert(
        23_552,
        proc_trigger_aura(23_552, 11, 0, 0, 0, proc_flag::DEAL_MELEE_SWING),
    );
    stores
        .spells
        .spells
        .insert(27_635, damage_trigger(27_635, 7));
    // Mana Surge (shaman).
    stores.spells.spells.insert(
        23_572,
        proc_trigger_aura(23_572, 11, 0, 0, 0, proc_flag::DEAL_HARMFUL_SPELL),
    );
    stores.spells.spells.insert(23_571, benign_trigger(23_571));
    // Setup (rogue trigger gate; DBC trigger is the
    // combo-point spell).
    stores.spells.spells.insert(
        96_152,
        proc_trigger_aura(96_152, 8, 0, 15_250, 0, proc_flag::DEAL_MELEE_SWING),
    );
    stores.spells.spells.insert(15_250, benign_trigger(15_250));
    // Seal Fate / Ruthlessness (rogue combo customs;
    // the DBC triggers fire through the immediate arm).
    for (holder, trigger) in [(96_153_u32, 14_189_u32), (96_154, 14_157)] {
        stores.spells.spells.insert(
            holder,
            proc_trigger_aura(holder, 8, 0, trigger, 0, proc_flag::DEAL_MELEE_SWING),
        );
        stores
            .spells
            .spells
            .insert(trigger, benign_trigger(trigger));
    }
    // Elemental Mastery (no-consume mapping) + a generic
    // control with the same shape.
    stores.spells.spells.insert(
        16_166,
        proc_trigger_aura(16_166, 3, 0, 96_102, 0, proc_flag::DEAL_HARMFUL_SPELL),
    );
    stores.spells.spells.insert(
        96_160,
        proc_trigger_aura(96_160, 0, 0, 96_102, 0, proc_flag::DEAL_HARMFUL_SPELL),
    );
    stores.spells.spells.insert(96_102, benign_trigger(96_102));
    // Proc-spell stand-ins.
    stores
        .spells
        .spells
        .insert(96_001, magic_proc_spell(96_001));
    let mut aoe_proc = magic_proc_spell(96_002);
    aoe_proc.effects[0].implicit_target_a = 15;
    stores.spells.spells.insert(96_002, aoe_proc);
    let mut script_proc = magic_proc_spell(96_003);
    script_proc.effects[0].effect = effect::SCRIPT_EFFECT;
    stores.spells.spells.insert(96_003, script_proc);
    let mut hellfire = magic_proc_spell(96_004);
    hellfire.spell_family_name = 5;
    hellfire.spell_family_flags = 0x40;
    stores.spells.spells.insert(96_004, hellfire);
    let mut rain = magic_proc_spell(96_005);
    rain.spell_family_name = 5;
    rain.spell_family_flags = 0x20;
    stores.spells.spells.insert(96_005, rain);
    let mut soul = magic_proc_spell(96_006);
    soul.spell_icon_id = 184;
    soul.spell_visual = 2253;
    stores.spells.spells.insert(96_006, soul);
    let mut mana_proc = magic_proc_spell(96_007);
    mana_proc.mana_cost = 200;
    stores.spells.spells.insert(96_007, mana_proc);
    stores
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(proc_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let caster = materialize(7, &infos).unit.guid();
    assert!(caster.is_player());
    map.add_player(
        materialize(7, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    let pos = map.unit_position(caster).expect("caster positioned");
    let victim = map
        .summon_creature(VICTIM_ENTRY, pos, caster, 0, 0)
        .expect("summon victim");
    let _ = map.drain_events();
    Fixture {
        map,
        caster,
        victim,
    }
}

fn push_holder(
    map: &mut Map,
    owner: ObjectGuid,
    caster: ObjectGuid,
    aura_spell_id: u32,
    aura: u32,
    base_points: i32,
) {
    let mut holder = AuraHolder::new(aura_spell_id, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura,
        amount: base_points,
        base_points,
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

fn has_aura(map: &Map, owner: ObjectGuid, spell_id: u32) -> bool {
    map.aura_holders(owner)
        .iter()
        .any(|h| h.spell_id == spell_id)
}

fn holder_amount(map: &Map, owner: ObjectGuid, spell_id: u32) -> Option<i32> {
    map.aura_holders(owner)
        .iter()
        .find(|h| h.spell_id == spell_id)
        .and_then(|h| h.effects[0])
        .map(|e| e.amount)
}

fn health(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

fn set_health(map: &mut Map, guid: ObjectGuid, hp: u32) {
    map.unit_base_mut(guid)
        .expect("unit base")
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_FIELD_HEALTH, hp);
}

fn raise_melee(map: &mut Map, dealer: ObjectGuid, victim: ObjectGuid, amount: u32) {
    map.raise_melee_procs(dealer, victim, proc_ex::NORMAL_HIT, amount, false);
}

fn raise_dealer_spell(
    map: &mut Map,
    dealer: ObjectGuid,
    victim: ObjectGuid,
    proc_spell: u32,
    amount: u32,
) {
    let ctx = ProcRaiseCtx {
        attacker_flags: proc_flag::DEAL_HARMFUL_SPELL,
        victim_flags: proc_flag::NONE,
        can_trigger: true,
        triggered_by_aura: false,
        att_type: att_type::BASE,
        applied_mods: Vec::new(),
    };
    map.raise_damage_procs(
        dealer,
        victim,
        Some(proc_spell),
        &ctx,
        proc_ex::NORMAL_HIT,
        amount,
        amount,
    );
}

fn raise_victim_melee(map: &mut Map, dealer: ObjectGuid, victim: ObjectGuid, amount: u32) {
    let ctx = ProcRaiseCtx {
        attacker_flags: proc_flag::NONE,
        victim_flags: proc_flag::TAKE_MELEE_SWING,
        can_trigger: true,
        triggered_by_aura: false,
        att_type: att_type::BASE,
        applied_mods: Vec::new(),
    };
    map.raise_damage_procs(
        dealer,
        victim,
        None,
        &ctx,
        proc_ex::NORMAL_HIT,
        amount,
        amount,
    );
}

#[test]
fn aegis_overrides_trigger() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(1);
    push_holder(
        &mut map,
        caster,
        caster,
        23_780,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        has_aura(&map, caster, 23_781),
        "Aegis of Preservation fires its fixed trigger on the owner"
    );
}

#[test]
fn mana_drain_dual_cast() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(2);
    push_holder(
        &mut map,
        caster,
        caster,
        27_522,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        has_aura(&map, caster, 29_471),
        "Mana Drain Trigger restores the owner"
    );
    assert!(
        has_aura(&map, victim, 27_526),
        "Mana Drain Trigger drains the victim"
    );
}

#[test]
fn deadly_swiftness_owner_buff() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(3);
    push_holder(
        &mut map,
        caster,
        caster,
        31_255,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        has_aura(&map, caster, 22_588),
        "Deadly Swiftness buffs the owner"
    );
}

#[test]
fn talisman_veto_and_pass() {
    // AoE proc: vetoed.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(4);
    push_holder(
        &mut map,
        caster,
        caster,
        28_200,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_dealer_spell(&mut map, caster, victim, 96_002, 100);
    assert!(
        !has_aura(&map, caster, 96_100),
        "Talisman of Ascendance ignores AoE procs"
    );
    // Script-effect proc: vetoed.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(5);
    push_holder(
        &mut map,
        caster,
        caster,
        28_200,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_dealer_spell(&mut map, caster, victim, 96_003, 100);
    assert!(
        !has_aura(&map, caster, 96_100),
        "Talisman of Ascendance ignores script-effect procs"
    );
    // Plain proc: fires.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(6);
    push_holder(
        &mut map,
        caster,
        caster,
        28_200,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_dealer_spell(&mut map, caster, victim, 96_001, 100);
    assert!(
        has_aura(&map, caster, 96_100),
        "Talisman of Ascendance answers plain procs"
    );
}

#[test]
fn persistent_shield_base_points() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(7);
    push_holder(
        &mut map,
        caster,
        caster,
        26_467,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, victim, 100);
    assert_eq!(
        holder_amount(&map, victim, 26_470),
        Some(15),
        "Persistent Shield carries 15% of the proc damage to the victim"
    );
}

#[test]
fn pyroclasm_tick_gates() {
    // Non-periodic proc: always fails.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(8);
    push_holder(
        &mut map,
        caster,
        caster,
        18_096,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_dealer_spell(&mut map, caster, victim, 96_001, 100);
    assert!(
        !has_aura(&map, caster, 18_093),
        "Pyroclasm ignores non-periodic procs"
    );
    // Hellfire proc: 13/15 passes on seed 67 (seed-swept;
    // the ~0.9% rate needs a proven seed).
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(67);
    push_holder(
        &mut map,
        caster,
        caster,
        18_096,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_dealer_spell(&mut map, caster, victim, 96_004, 100);
    assert!(
        has_aura(&map, caster, 18_093),
        "Pyroclasm answers Hellfire ticks"
    );
    // Hellfire self-hit: the victim gates fire first.
    let Fixture {
        mut map, caster, ..
    } = setup(68);
    push_holder(
        &mut map,
        caster,
        caster,
        18_096,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, caster, 100);
    assert!(
        !has_aura(&map, caster, 18_093),
        "Pyroclasm ignores self procs"
    );
}

#[test]
fn cheat_death_health_gate() {
    // 25/100 hp, 10 damage: crosses below 20% — fires.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(10);
    push_holder(
        &mut map,
        caster,
        caster,
        28_845,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    set_health(&mut map, caster, 25);
    raise_victim_melee(&mut map, victim, caster, 10);
    assert!(
        has_aura(&map, caster, 96_101),
        "Cheat Death fires when the hit crosses below 20%"
    );
    // Same health, 1 damage: stays above 20% — fails.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(11);
    push_holder(
        &mut map,
        caster,
        caster,
        28_845,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    set_health(&mut map, caster, 25);
    raise_victim_melee(&mut map, victim, caster, 1);
    assert!(
        !has_aura(&map, caster, 96_101),
        "Cheat Death ignores hits that stay above 20%"
    );
    // Already below 20%: fails.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(12);
    push_holder(
        &mut map,
        caster,
        caster,
        28_845,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    set_health(&mut map, caster, 10);
    raise_victim_melee(&mut map, victim, caster, 5);
    assert!(
        !has_aura(&map, caster, 96_101),
        "Cheat Death ignores hits while already below 20%"
    );
}

#[test]
fn lock_icon_no_self_proc() {
    // Victim proc: fires.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(13);
    push_holder(
        &mut map,
        caster,
        caster,
        96_011,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        has_aura(&map, caster, 96_101),
        "icon-11 aura answers other victims"
    );
    // Self proc: fails.
    let Fixture {
        mut map, caster, ..
    } = setup(14);
    push_holder(
        &mut map,
        caster,
        caster,
        96_011,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, caster, 100);
    assert!(
        !has_aura(&map, caster, 96_101),
        "icon-11 aura never procs on self"
    );
}

#[test]
fn shadowguard_rank_map() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(15);
    push_holder(
        &mut map,
        caster,
        caster,
        19_310,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let before = health(&map, victim);
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        health(&map, victim) < before,
        "Shadowguard rank 4 answers with its damage trigger"
    );
}

#[test]
fn blessed_recovery_owner_base_points() {
    // 300 damage at 10% recovery: 300 * 10 / 100 / 3 = 10.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(16);
    push_holder(
        &mut map,
        caster,
        caster,
        27_816,
        aura_type::PROC_TRIGGER_SPELL,
        10,
    );
    raise_victim_melee(&mut map, victim, caster, 300);
    assert_eq!(
        holder_amount(&map, caster, 27_818),
        Some(10),
        "Blessed Recovery carries a third of the scaled damage to the owner"
    );
}

#[test]
fn lightning_set_chain() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(17);
    push_holder(
        &mut map,
        caster,
        caster,
        23_551,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        has_aura(&map, victim, 23_552),
        "Ten Storms rank chains onto the victim"
    );
    // The chained rank itself triggers the damage arm.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(18);
    push_holder(
        &mut map,
        caster,
        caster,
        23_552,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let before = health(&map, victim);
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        health(&map, victim) < before,
        "Ten Storms damage rank answers with 27635"
    );
}

#[test]
fn mana_surge_refund() {
    // 200-mana proc at 35%: 70.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(19);
    push_holder(
        &mut map,
        caster,
        caster,
        23_572,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_dealer_spell(&mut map, caster, victim, 96_007, 100);
    assert_eq!(
        holder_amount(&map, caster, 23_571),
        Some(70),
        "Mana Surge refunds 35% of the proc mana cost on the owner"
    );
}

#[test]
fn setup_main_target_gate() {
    // Melee victim: fires.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(20);
    push_holder(
        &mut map,
        caster,
        caster,
        96_152,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    map.unit_base_mut(caster).expect("caster base").melee_victim = Some(victim);
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        has_aura(&map, caster, 15_250),
        "Setup answers the melee victim"
    );
    // No melee victim: fails.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(21);
    push_holder(
        &mut map,
        caster,
        caster,
        96_152,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_melee(&mut map, caster, victim, 100);
    assert!(
        !has_aura(&map, caster, 15_250),
        "Setup ignores non-melee-victim procs"
    );
}

#[test]
fn seal_fate_ruthlessness_fire_immediately() {
    // No batching-interval timer exists (procs run
    // synchronously), so both DBC triggers take the
    // immediate arm and land on the owner.
    for (seed, holder, trigger) in [(24_u64, 96_153_u32, 14_189_u32), (25, 96_154, 14_157)] {
        let Fixture {
            mut map,
            caster,
            victim,
        } = setup(seed);
        push_holder(
            &mut map,
            caster,
            caster,
            holder,
            aura_type::PROC_TRIGGER_SPELL,
            0,
        );
        raise_melee(&mut map, caster, victim, 100);
        assert!(
            has_aura(&map, caster, trigger),
            "trigger {trigger} fires immediately"
        );
    }
}

#[test]
fn elemental_mastery_not_consumed_by_normal_hits() {
    // S9a implemented the no-consume mapping
    // (`UnitAuraProcHandler.cpp:257` pre-section); this
    // pins it: a normal hit never answers, while the
    // identically-shaped generic aura fires.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(22);
    push_holder(
        &mut map,
        caster,
        caster,
        16_166,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_dealer_spell(&mut map, caster, victim, 96_001, 100);
    assert!(
        !has_aura(&map, caster, 96_102),
        "Elemental Mastery is not consumed by normal hits"
    );
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(23);
    push_holder(
        &mut map,
        caster,
        caster,
        96_160,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    raise_dealer_spell(&mut map, caster, victim, 96_001, 100);
    assert!(
        has_aura(&map, caster, 96_102),
        "generic control aura fires on the same event"
    );
}

// ---------------------------------------------------------------------------
// Chain selects (2/3) and the mode-4 no-fill.
// ---------------------------------------------------------------------------

const CHAIN_RADIUS_INDEX: u32 = 7;
const CHAIN_RADIUS: f32 = 30.0;
const CHAIN_ENEMY: u32 = 96_201;
const CHAIN_FRIEND: u32 = 96_202;
const NOFILL: u32 = 96_203;

fn chain_stores() -> WorldStores {
    let mut stores = proc_stores();
    stores
        .spells
        .tables
        .radii
        .insert(CHAIN_RADIUS_INDEX, CHAIN_RADIUS);
    stores.spells.spells.insert(
        CHAIN_ENEMY,
        SpellEntry {
            id: CHAIN_ENEMY,
            dmg_class: dmg_class::MELEE,
            school: 0,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: 2,
                    base_points: 20,
                    radius_index: CHAIN_RADIUS_INDEX,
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
        CHAIN_FRIEND,
        SpellEntry {
            id: CHAIN_FRIEND,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: 3,
                    apply_aura_name: aura_type::DUMMY,
                    radius_index: CHAIN_RADIUS_INDEX,
                    chain_target: 2,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        NOFILL,
        SpellEntry {
            id: NOFILL,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: 4,
                    apply_aura_name: aura_type::DUMMY,
                    radius_index: CHAIN_RADIUS_INDEX,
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

fn chain_setup(seed: u64) -> (Fixture, ObjectGuid, ObjectGuid, ObjectGuid, ObjectGuid) {
    let infos = test_infos();
    let stores = Arc::new(chain_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let caster = materialize(7, &infos).unit.guid();
    let ally = materialize(8, &infos).unit.guid();
    map.add_player(
        materialize(7, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    map.add_player(
        materialize(8, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    let _ = map.drain_events();
    // Caster and ally share the spawn point; victims at
    // +2, +8, and +48 yards on +X.
    let summon_at = |map: &mut Map, x: f32| {
        map.summon_creature(
            VICTIM_ENTRY,
            Position::new(x, -130.0, 83.5, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon stand-in")
    };
    let near = summon_at(&mut map, -8946.0);
    let mid = summon_at(&mut map, -8940.0);
    let far = summon_at(&mut map, -8900.0);
    (
        Fixture {
            map,
            caster,
            victim: near,
        },
        ally,
        near,
        mid,
        far,
    )
}

fn triggered_options() -> CastOptions {
    CastOptions {
        triggered: true,
        triggered_by_aura: false,
        skip_known: true,
        cast_item: None,
        custom_base_points: [None; 3],
        triggered_by_aura_spell: 0,
        triggered_by_spell: 0,
    }
}

#[test]
fn chain_enemy_jumps_within_ten_yards() {
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
        near,
        mid,
        far,
    ) = chain_setup(30);
    let (near_hp, mid_hp, far_hp) = (health(&map, near), health(&map, mid), health(&map, far));
    let outcome = map.cast_spell(
        caster,
        CHAIN_ENEMY,
        CastTarget::SelfCast,
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "chain cast starts");
    assert!(
        health(&map, near) < near_hp && health(&map, mid) < mid_hp,
        "both in-radius victims take the chain"
    );
    assert_eq!(
        health(&map, far),
        far_hp,
        "the out-of-jump-range victim is untouched"
    );
}

#[test]
fn chain_friend_covers_caster_and_ally() {
    let (
        Fixture {
            mut map, caster, ..
        },
        ally,
        ..,
    ) = chain_setup(31);
    let outcome = map.cast_spell(
        caster,
        CHAIN_FRIEND,
        CastTarget::SelfCast,
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "friend chain starts");
    assert!(
        has_aura(&map, caster, CHAIN_FRIEND) && has_aura(&map, ally, CHAIN_FRIEND),
        "friend chain reaches the caster and the ally"
    );
}

#[test]
fn near_caster_mode_has_no_fill() {
    let (
        Fixture {
            mut map, caster, ..
        },
        _,
        near,
        _,
        _,
    ) = chain_setup(32);
    let outcome = map.cast_spell(caster, NOFILL, CastTarget::SelfCast, triggered_options());
    assert_eq!(outcome, CastOutcome::Started, "mode-4 cast starts");
    assert!(
        !has_aura(&map, caster, NOFILL) && !has_aura(&map, near, NOFILL),
        "mode 4 applies to nobody, not even the caster fallback"
    );
}

// ---------------------------------------------------------------------------
// Ammo consumption (D36 wand item).
// ---------------------------------------------------------------------------

const BOW_ID: u32 = 96_301;
const WAND_ID: u32 = 96_302;
const THROWN_ID: u32 = 96_303;
const AMMO_ID: u32 = 96_304;
const RANGED_SHOOT: u32 = 96_401;
const WAND_SHOOT: u32 = 96_402;
const BLIND_EXEMPT: u32 = 2094;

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

fn inv_row(item_guid: u32, item_id: u32, count: u32, slot: u8) -> InventoryRow {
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
            durability: 0,
            text: 0,
            item_guid,
            item_id,
            generated_loot: 0,
        },
        bag: 0,
        slot,
    }
}

fn ranged_spell(id: u32, dmg: u32, ex2: u32) -> SpellEntry {
    SpellEntry {
        id,
        // USES_RANGED_SLOT rides along for the packet
        // flag; the ammo gate keys on the damage class
        // / auto-repeat arm instead.
        attributes: 0x2,
        attributes_ex2: ex2,
        dmg_class: dmg,
        effects: [
            SpellEffectData {
                effect: effect::DUMMY,
                implicit_target_a: TARGET_UNIT,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn ammo_fixture(seed: u64, ranged_id: u32, ranged_guid: u32, ranged_count: u32) -> Fixture {
    let infos = test_infos();
    let mut stores = proc_stores();
    stores.item_prototypes = ItemPrototypes::from_entries_for_tests(HashMap::from([
        (BOW_ID, item_proto(BOW_ID, 2, 2, 0, 1)),
        (WAND_ID, item_proto(WAND_ID, 2, 19, 0, 1)),
        (THROWN_ID, item_proto(THROWN_ID, 2, 16, 25, 20)),
        (AMMO_ID, item_proto(AMMO_ID, 4, 0, 24, 200)),
    ]));
    stores.spells.spells.insert(
        RANGED_SHOOT,
        ranged_spell(RANGED_SHOOT, dmg_class::RANGED, 0),
    );
    stores
        .spells
        .spells
        .insert(WAND_SHOOT, ranged_spell(WAND_SHOOT, dmg_class::NONE, 0x20));
    stores.spells.spells.insert(
        BLIND_EXEMPT,
        ranged_spell(BLIND_EXEMPT, dmg_class::RANGED, 0),
    );
    let stores = Arc::new(stores);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let caster = materialize(7, &infos).unit.guid();
    map.add_player(
        materialize(7, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    let pos = map.unit_position(caster).expect("caster positioned");
    let victim = map
        .summon_creature(VICTIM_ENTRY, pos, caster, 0, 0)
        .expect("summon victim");
    map.player_mut(caster)
        .expect("caster player")
        .deferred
        .inventory
        .push(inv_row(ranged_guid, ranged_id, ranged_count, 17));
    map.player_mut(caster)
        .expect("caster player")
        .deferred
        .inventory
        .push(inv_row(7002, AMMO_ID, 5, 30));
    map.unit_base_mut(caster)
        .expect("caster base")
        .world
        .object
        .values_mut()
        .set_u32(offsets::PLAYER_AMMO_ID, AMMO_ID);
    let _ = map.drain_events();
    Fixture {
        map,
        caster,
        victim,
    }
}

fn ammo_count(map: &Map, caster: ObjectGuid) -> u32 {
    map.player(caster)
        .expect("caster player")
        .deferred
        .inventory
        .iter()
        .filter(|r| r.item.item_id == AMMO_ID)
        .map(|r| r.item.count)
        .sum()
}

fn ammo_events(map: &mut Map) -> Vec<(u32, u32)> {
    map.drain_events()
        .into_iter()
        .filter_map(|e| match e {
            MapEvent::ItemCountsChanged { changes, .. } => Some(changes),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn bow_consumes_pouch_ammo() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = ammo_fixture(40, BOW_ID, 7001, 1);
    let outcome = map.cast_spell(
        caster,
        RANGED_SHOOT,
        CastTarget::Unit(victim),
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "ranged cast starts");
    assert_eq!(ammo_count(&map, caster), 4, "bow cast consumes one round");
    assert!(
        !ammo_events(&mut map).is_empty(),
        "ammo consumption emits an inventory event"
    );
}

#[test]
fn wand_takes_no_ammo() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = ammo_fixture(41, WAND_ID, 7001, 1);
    let outcome = map.cast_spell(
        caster,
        WAND_SHOOT,
        CastTarget::Unit(victim),
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "wand cast starts");
    assert_eq!(
        ammo_count(&map, caster),
        5,
        "wands don't have ammo (oracle TakeAmmo early-return)"
    );
    assert!(
        ammo_events(&mut map).is_empty(),
        "wand cast emits no inventory event"
    );
}

#[test]
fn thrown_consumes_equipped_round() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = ammo_fixture(42, THROWN_ID, 7001, 3);
    let outcome = map.cast_spell(
        caster,
        RANGED_SHOOT,
        CastTarget::Unit(victim),
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "thrown cast starts");
    let count: u32 = map
        .player(caster)
        .expect("caster player")
        .deferred
        .inventory
        .iter()
        .filter(|r| r.item.item_id == THROWN_ID)
        .map(|r| r.item.count)
        .sum();
    assert_eq!(count, 2, "stackable thrown loses one equipped round");
}

#[test]
fn exempt_spell_takes_no_ammo() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = ammo_fixture(43, BOW_ID, 7001, 1);
    let outcome = map.cast_spell(
        caster,
        BLIND_EXEMPT,
        CastTarget::Unit(victim),
        triggered_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "exempt cast starts");
    assert_eq!(ammo_count(&map, caster), 5, "Blind (2094) takes no ammo");
}
