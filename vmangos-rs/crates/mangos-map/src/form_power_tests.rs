//! Form-driven power/stat transition + Overpower enable
//! (JEF-289): the atomic shapeshift power arm
//! (`apply_form_power`: power-type switch, Furor,
//! Tactical Mastery caps, druid remove-arm reset, form
//! attack times) and the warrior dodge-triggered
//! Overpower arm (combo mark + `REACTIVE_OVERPOWER`
//! window, cleared on expiry by the tick sweep).
//!
//! Behavior pins: cat entry switches to energy and
//! zeroes it, bear entry preserves rage, stances cap
//! rage to Tactical Mastery (or wipe it), unshift
//! restores mana + regular attack times, cat is 1000ms
//! and bear 2500ms, Furor rolls the icon-238 dummy
//! chance into 17099/17057, and a warrior finisher
//! lands on the combo victim while the mark stands —
//! the dodge window is enforced by expiry clearing,
//! not a cast-time read (410-GAT-6).
//!
//! No DB, no extracted client data (fixture stores only).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, aura_state, effect, proc_ex};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

/// Cat Form stand-in (form 1).
const CAT_FORM: u32 = 97_001;
/// Bear Form stand-in (form 5).
const BEAR_FORM: u32 = 97_002;
/// Travel Form stand-in (form 3, no power arm).
const TRAVEL_FORM: u32 = 97_003;
/// Battle Stance stand-in (form 17).
const BATTLE_STANCE: u32 = 97_004;
/// Cat Form (Passive) stand-in (boost table pair).
const CAT_PASSIVE: u32 = 3025;
/// Furor dummy aura stand-in (icon 238).
const FUROR_AURA: u32 = 97_010;
/// Furor cat-energy trigger (17099).
const FUROR_ENERGY: u32 = 17099;
/// Furor bear-rage trigger (17057).
const FUROR_RAGE: u32 = 17057;
/// Tactical Mastery stand-in (override-scripts aura).
const TACTICAL_AURA: u32 = 97_011;
/// Overpower-shaped finisher (finishing-move damage
/// bit + explicit unit target, like the combo Tests'
/// finisher).
const OVERPOWER: u32 = 97_012;
/// Warrior class id.
const WARRIOR: u8 = 1;
/// Druid class id.
const DRUID: u8 = 11;

fn create_info() -> PlayerCreateInfo {
    PlayerCreateInfo {
        map_id: 0,
        area_id: 14,
        position_x: -8948.0,
        position_y: -130.0,
        position_z: 83.5,
        orientation: 0.0,
        display_id_m: 51,
        display_id_f: 52,
    }
}

fn test_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([
            ((1, u32::from(DRUID)), create_info()),
            ((1, u32::from(WARRIOR)), create_info()),
        ]),
        HashMap::from([
            (
                u32::from(DRUID),
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            ),
            (
                u32::from(WARRIOR),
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
            (
                (1, u32::from(DRUID)),
                vec![PlayerLevelInfo { stats: [20; 5] }; 60],
            ),
            (
                (1, u32::from(WARRIOR)),
                vec![PlayerLevelInfo { stats: [20; 5] }; 60],
            ),
        ]),
        vec![400; 61],
    )
}

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn test_load(guid: u32, class: u8) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("FormPower{guid}"),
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

fn materialize(guid: u32, class: u8, power_type: u8, infos: &PlayerInfos) -> Player {
    let inputs = MaterializeInputs {
        infos,
        race: None,
        power_type,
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
    Player::materialize(test_load(guid, class), &inputs).expect("materialize")
}

fn shapeshift_entry(id: u32, form: u8) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura_type::MOD_SHAPESHIFT,
                misc_value: i32::from(form),
                implicit_target_a: 1,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn dummy_trigger(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                apply_aura_name: aura_type::DUMMY,
                implicit_target_a: 1,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn finisher_entry(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: 1,
        attributes_ex: 0x0010_0000, // FINISHING_MOVE_DAMAGE
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: 25, // TARGET_UNIT
                base_points: 10,
                dmg_multiplier: 1.0,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn form_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores
        .spells
        .spells
        .insert(CAT_FORM, shapeshift_entry(CAT_FORM, 1));
    stores
        .spells
        .spells
        .insert(BEAR_FORM, shapeshift_entry(BEAR_FORM, 5));
    stores
        .spells
        .spells
        .insert(TRAVEL_FORM, shapeshift_entry(TRAVEL_FORM, 3));
    stores
        .spells
        .spells
        .insert(BATTLE_STANCE, shapeshift_entry(BATTLE_STANCE, 17));
    stores.spells.spells.insert(
        CAT_PASSIVE,
        SpellEntry {
            id: CAT_PASSIVE,
            attributes: 0x40,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_ATTACK_POWER,
                    base_points: 39,
                    implicit_target_a: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Furor aura: icon 238 is read from the stores; the
    // chance rides the holder's dummy amount.
    stores.spells.spells.insert(
        FUROR_AURA,
        SpellEntry {
            id: FUROR_AURA,
            spell_icon_id: 238,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::DUMMY,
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
        .spells
        .spells
        .insert(FUROR_ENERGY, dummy_trigger(FUROR_ENERGY));
    stores
        .spells
        .spells
        .insert(FUROR_RAGE, dummy_trigger(FUROR_RAGE));
    stores
        .spells
        .spells
        .insert(OVERPOWER, finisher_entry(OVERPOWER));
    stores
}

struct Fixture {
    map: Map,
    caster: ObjectGuid,
}

fn setup(seed: u64, class: u8, power_type: u8) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(form_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let caster = materialize(7, class, power_type, &infos).unit.guid();
    map.add_player(
        materialize(7, class, power_type, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = map.drain_events();
    Fixture { map, caster }
}

/// Second player on the same map (Overpower victim).
fn add_victim(fx: &mut Fixture, guid: u32, class: u8, power_type: u8) -> ObjectGuid {
    let infos = test_infos();
    let victim = materialize(guid, class, power_type, &infos).unit.guid();
    fx.map.add_player(
        materialize(guid, class, power_type, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = fx.map.drain_events();
    victim
}

/// Raw holder push (furor / tactical-mastery stand-ins):
/// the form refresh reads the full holder list, so a
/// pushed holder is visible to the transition.
fn push_holder(
    map: &mut Map,
    owner: ObjectGuid,
    aura_spell_id: u32,
    aura: u32,
    amount: i32,
    misc_value: i32,
) {
    let mut holder = AuraHolder::new(aura_spell_id, owner, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura,
        amount,
        base_points: amount,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value,
        mod_charges: 0,
    });
    map.unit_base_mut(owner)
        .expect("owner base")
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

fn form_of(map: &Map, guid: ObjectGuid) -> u8 {
    let raw = map.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_1);
    ((raw >> 16) & 0xFF) as u8
}

fn power_type_of(map: &Map, guid: ObjectGuid) -> u8 {
    map.unit_power_type(guid)
}

fn holder_ids(map: &Map, guid: ObjectGuid) -> Vec<u32> {
    map.aura_holders(guid).iter().map(|h| h.spell_id).collect()
}

fn attack_ms(map: &Map, guid: ObjectGuid, offhand: bool) -> f32 {
    let index = if offhand {
        offsets::UNIT_FIELD_BASEATTACKTIME + 1
    } else {
        offsets::UNIT_FIELD_BASEATTACKTIME
    };
    f32::from_bits(map.unit_value_u32(guid, index))
}

/// Exact attack-time pin (bitwise: the transition
/// writes exact literals, so exact equality is the
/// faithful assertion; `assert_eq!` on `f32` is
/// clippy-denied).
fn assert_attack_ms(map: &Map, guid: ObjectGuid, offhand: bool, want: f32, why: &str) {
    let got = attack_ms(map, guid, offhand);
    assert!(
        got.to_bits() == want.to_bits(),
        "{why}: got {got}, want {want}"
    );
}

fn cast(map: &mut Map, caster: ObjectGuid, spell: u32) -> CastOutcome {
    let outcome = map.cast_spell(caster, spell, CastTarget::SelfCast, cast_options());
    let _ = map.drain_events();
    outcome
}

#[test]
fn cat_entry_switches_power_and_zeroes_energy() {
    let Fixture { mut map, caster } = setup(1, DRUID, 0);
    let regular = attack_ms(&map, caster, false);
    assert_eq!(cast(&mut map, caster, CAT_FORM), CastOutcome::Started);
    assert_eq!(form_of(&map, caster), 1, "cat form byte must latch");
    assert_eq!(
        power_type_of(&map, caster),
        3,
        "cat must switch the pool to energy"
    );
    assert_eq!(
        map.unit_power(caster, 3),
        0,
        "cat entry zeroes the energy pool"
    );
    assert_attack_ms(&map, caster, false, 1000.0, "cat swings at 1000ms");
    assert_attack_ms(&map, caster, true, 1000.0, "cat off-hand swings at 1000ms");
    assert!(
        regular.to_bits() != 1000.0f32.to_bits(),
        "fixture regular time must differ so the test pins the switch"
    );
}

#[test]
fn cat_entry_furor_triggers_energy_spell() {
    let Fixture { mut map, caster } = setup(2, DRUID, 0);
    push_holder(&mut map, caster, FUROR_AURA, aura_type::DUMMY, 100, 0);
    assert_eq!(cast(&mut map, caster, CAT_FORM), CastOutcome::Started);
    assert!(
        holder_ids(&map, caster).contains(&FUROR_ENERGY),
        "certain furor must trigger 17099: {:?}",
        holder_ids(&map, caster)
    );
}

#[test]
fn cat_entry_chanceless_furor_stays_silent() {
    let Fixture { mut map, caster } = setup(3, DRUID, 0);
    push_holder(&mut map, caster, FUROR_AURA, aura_type::DUMMY, 0, 0);
    assert_eq!(cast(&mut map, caster, CAT_FORM), CastOutcome::Started);
    assert!(
        !holder_ids(&map, caster).contains(&FUROR_ENERGY),
        "zero-chance furor must not trigger 17099"
    );
}

#[test]
fn bear_entry_preserves_rage_and_sets_attack_time() {
    let Fixture { mut map, caster } = setup(4, DRUID, 0);
    map.unit_set_power(caster, 1, 200);
    assert_eq!(cast(&mut map, caster, BEAR_FORM), CastOutcome::Started);
    assert_eq!(form_of(&map, caster), 5, "bear form byte must latch");
    assert_eq!(
        power_type_of(&map, caster),
        1,
        "bear must switch the pool to rage"
    );
    assert_eq!(
        map.unit_power(caster, 1),
        200,
        "bear entry preserves the pre-switch rage value"
    );
    assert_attack_ms(&map, caster, false, 2500.0, "bear swings at 2500ms");
}

#[test]
fn bear_entry_furor_triggers_rage_spell() {
    let Fixture { mut map, caster } = setup(5, DRUID, 0);
    push_holder(&mut map, caster, FUROR_AURA, aura_type::DUMMY, 100, 0);
    assert_eq!(cast(&mut map, caster, BEAR_FORM), CastOutcome::Started);
    assert!(
        holder_ids(&map, caster).contains(&FUROR_RAGE),
        "certain furor must trigger 17057: {:?}",
        holder_ids(&map, caster)
    );
}

#[test]
fn stance_entry_caps_rage_with_tactical_mastery() {
    let Fixture { mut map, caster } = setup(6, WARRIOR, 1);
    map.unit_set_power(caster, 1, 300);
    // Override-scripts 833 (Tactical Mastery rank 3)
    // caps stance-entry rage at 150.
    push_holder(
        &mut map,
        caster,
        TACTICAL_AURA,
        aura_type::OVERRIDE_CLASS_SCRIPTS,
        0,
        833,
    );
    assert_eq!(cast(&mut map, caster, BATTLE_STANCE), CastOutcome::Started);
    assert_eq!(form_of(&map, caster), 17, "stance form byte must latch");
    assert_eq!(
        map.unit_power(caster, 1),
        150,
        "tactical mastery must cap entry rage at 150"
    );
}

#[test]
fn stance_entry_wipes_rage_without_tactical_mastery() {
    let Fixture { mut map, caster } = setup(7, WARRIOR, 1);
    map.unit_set_power(caster, 1, 300);
    assert_eq!(cast(&mut map, caster, BATTLE_STANCE), CastOutcome::Started);
    assert_eq!(
        map.unit_power(caster, 1),
        0,
        "stance entry without tactical mastery wipes rage"
    );
}

#[test]
fn unshift_restores_mana_and_attack_time() {
    let Fixture { mut map, caster } = setup(8, DRUID, 0);
    let regular = attack_ms(&map, caster, false);
    assert_eq!(cast(&mut map, caster, CAT_FORM), CastOutcome::Started);
    assert_eq!(power_type_of(&map, caster), 3);
    map.remove_auras_due_to_spell(caster, CAT_FORM);
    let _ = map.drain_events();
    assert_eq!(form_of(&map, caster), 0, "unshift must clear the form byte");
    assert_eq!(
        power_type_of(&map, caster),
        0,
        "druid unshift must restore the mana pool"
    );
    assert_eq!(
        map.unit_power(caster, 1),
        0,
        "druid unshift must empty the rage pool"
    );
    assert_attack_ms(
        &map,
        caster,
        false,
        regular,
        "unshift must restore the regular attack time",
    );
}

#[test]
fn direct_cat_to_bear_switch_removes_then_applies() {
    let Fixture { mut map, caster } = setup(9, DRUID, 0);
    assert_eq!(cast(&mut map, caster, CAT_FORM), CastOutcome::Started);
    assert_eq!(power_type_of(&map, caster), 3);
    assert_eq!(cast(&mut map, caster, BEAR_FORM), CastOutcome::Started);
    assert_eq!(form_of(&map, caster), 5, "bear must win the switch");
    assert_eq!(
        power_type_of(&map, caster),
        1,
        "direct switch must land the rage pool"
    );
    assert_attack_ms(
        &map,
        caster,
        false,
        2500.0,
        "direct switch must land the bear attack time",
    );
}

#[test]
fn travel_form_keeps_mana_pool() {
    let Fixture { mut map, caster } = setup(10, DRUID, 0);
    let regular = attack_ms(&map, caster, false);
    assert_eq!(cast(&mut map, caster, TRAVEL_FORM), CastOutcome::Started);
    assert_eq!(form_of(&map, caster), 3, "travel form byte must latch");
    assert_eq!(
        power_type_of(&map, caster),
        0,
        "travel must keep the mana pool"
    );
    assert_attack_ms(
        &map,
        caster,
        false,
        regular,
        "travel must keep the regular attack time",
    );
}

#[test]
fn overpower_dodge_marks_combo_and_window() {
    let mut fx = setup(11, WARRIOR, 1);
    let victim = add_victim(&mut fx, 8, WARRIOR, 1);
    let now = fx.map.now_ms;
    fx.map
        .raise_melee_procs(fx.caster, victim, proc_ex::DODGE, 0, false);
    assert_eq!(
        fx.map.combo_points(fx.caster),
        1,
        "dodged warrior swing must mark one combo point"
    );
    assert_eq!(
        fx.map.combo_target(fx.caster),
        victim,
        "the mark must sit on the dodger"
    );
    assert_eq!(
        fx.map
            .unit_base(fx.caster)
            .expect("caster base")
            .reactive_overpower,
        Some((victim, now + 4000)),
        "dodged warrior swing must open the 4s overpower window"
    );
}

#[test]
fn overpower_mark_enables_sweep_clears_expiry() {
    use mangos_spells::defines::cast_result;
    let mut fx = setup(12, WARRIOR, 1);
    let victim = add_victim(&mut fx, 8, WARRIOR, 1);
    let cast_on_victim = |map: &mut Map, caster: ObjectGuid| {
        let outcome = map.cast_spell(caster, OVERPOWER, CastTarget::Unit(victim), cast_options());
        let _ = map.drain_events();
        outcome
    };
    // No mark: the warrior finisher reads
    // BAD_TARGETS (Overpower marking rides this path).
    assert_eq!(
        cast_on_victim(&mut fx.map, fx.caster),
        CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS),
        "unmarked overpower must be rejected"
    );
    // A dodge marks the victim; the mark alone enables
    // the cast (410-GAT-6: the gate reads combo-target
    // only, no cast-time reactive check).
    fx.map
        .raise_melee_procs(fx.caster, victim, proc_ex::DODGE, 0, false);
    assert_eq!(
        cast_on_victim(&mut fx.map, fx.caster),
        CastOutcome::Started,
        "marked overpower must cast"
    );
    // Re-mark, then tick past the deadline: the sweep
    // clears the mark (`update_reactives`,
    // `Unit.cpp:9496-9537`), so the cast fails on the
    // cleared combo — expiry is enforced by clearing,
    // not a cast-time deadline read.
    fx.map
        .raise_melee_procs(fx.caster, victim, proc_ex::DODGE, 0, false);
    assert_eq!(
        fx.map.combo_target(fx.caster),
        victim,
        "the re-mark must sit on the victim before the expiry check"
    );
    let now = fx.map.now_ms;
    fx.map.tick(4001, now + 4001, 1_800_000_000);
    let _ = fx.map.drain_events();
    assert_eq!(
        fx.map.combo_target(fx.caster),
        ObjectGuid::EMPTY,
        "the sweep must clear the expired mark"
    );
    assert_eq!(
        cast_on_victim(&mut fx.map, fx.caster),
        CastOutcome::Failed(cast_result::FAILED_BAD_TARGETS),
        "overpower past the swept window must be rejected"
    );
}

#[test]
fn overpower_redodge_after_expiry_starts_from_zero() {
    let mut fx = setup(14, WARRIOR, 1);
    let victim = add_victim(&mut fx, 8, WARRIOR, 1);
    fx.map
        .raise_melee_procs(fx.caster, victim, proc_ex::DODGE, 0, false);
    assert_eq!(
        fx.map.combo_points(fx.caster),
        1,
        "first dodge must mark one point"
    );
    // Re-dodge inside the window accumulates (the
    // oracle only clears on expiry, `Unit.cpp:9518`).
    fx.map
        .raise_melee_procs(fx.caster, victim, proc_ex::DODGE, 0, false);
    assert_eq!(
        fx.map.combo_points(fx.caster),
        2,
        "live-window re-dodge must accumulate"
    );
    // Re-dodge after expiry restarts from zero: the
    // lapsed window clears the stale mark first.
    fx.map.now_ms += 4001;
    fx.map
        .raise_melee_procs(fx.caster, victim, proc_ex::DODGE, 0, false);
    assert_eq!(
        fx.map.combo_points(fx.caster),
        1,
        "post-expiry re-dodge must yield 0+1, not stale+1"
    );
    assert_eq!(
        fx.map.combo_target(fx.caster),
        victim,
        "the fresh mark must sit on the dodger"
    );
}

#[test]
fn aura_state_seam_reads_windows_with_expiry() {
    let mut fx = setup(13, WARRIOR, 1);
    let victim = add_victim(&mut fx, 8, WARRIOR, 1);
    assert_eq!(
        fx.map.aura_state_target(fx.caster, aura_state::DEFENSE),
        None,
        "no window before the dodge"
    );
    fx.map
        .raise_melee_procs(victim, fx.caster, proc_ex::DODGE, 0, false);
    // The caster (non-rogue) dodging the victim's swing
    // opens DEFENSE on the caster, read through the seam.
    assert_eq!(
        fx.map.aura_state_target(fx.caster, aura_state::DEFENSE),
        Some(victim),
        "the seam must report the live defense target"
    );
    assert_eq!(
        fx.map
            .aura_state_target(fx.caster, aura_state::HUNTER_PARRY),
        None,
        "a dodge must not open the hunter-parry state"
    );
    fx.map.now_ms += 4001;
    assert_eq!(
        fx.map.aura_state_target(fx.caster, aura_state::DEFENSE),
        None,
        "expiry must read as no aura state"
    );
}
