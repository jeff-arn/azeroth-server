//! S11 (JEF-222): CL enemy cast data over the real cast lifecycle.
//!
//! A scripted combat session: the player casts timed, channeled,
//! instant, and triggered spells through `cast_spell` (the real
//! prepare path: power/GCD/target gates, `SMSG_SPELL_START`),
//! takes damage mid-cast (the real pushback path), and is
//! interrupted, cancelled, and killed mid-cast — and the CL event
//! queue plus snapshots mirror exactly the bars the service would
//! push. Bodies are asserted through the `Casting.lua`
//! `HandlePacket` oracle: start/update/stop shapes, role-agnostic
//! fields, duration changes, and the silent cases (instant,
//! triggered, unknown spell/caster).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::wnl as codec;
use mangos_spells::defines::{effect, spell_interrupt_flag, target};
use mangos_spells::entry::{CastTimeEntry, DurationEntry, RangeEntry, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spell_icons::SpellIcons;

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

/// Creature under test.
const HOGGER_ENTRY: u32 = 9401;
/// Timed nuke (3 s prepare, pushback on damage).
const FIREBALL_SPELL: u32 = 9301;
/// Instant nuke (never shows a bar).
const INSTANT_SPELL: u32 = 9302;
/// Channeled drain (8 s channel, shortens on damage).
const DRAIN_SPELL: u32 = 9303;
/// Ranged timed nuke (3 s prepare, `SPELL_ATTR_USES_RANGED_SLOT`):
/// START/GO carry `CAST_FLAG_AMMO` + the `WriteAmmoToPacket` tail.
const RANGED_SPELL: u32 = 9304;
/// Timed self buff (3 s prepare, aura on the caster): START/GO
/// carry the bare `TARGET_FLAG_SELF` target section (JEF-252).
const SELF_SPELL: u32 = 9305;
/// Channeled trigger-tick nuke (Arcane Missiles shape,
/// JEF-258): the periodic-trigger aura rides the caster and each
/// tick fires the trigger spell at the channel target.
const AM_SPELL: u32 = 9308;
/// Trigger damage spell for the AM stand-in (7268 shape):
/// instant school damage on the explicit enemy target.
const AM_TRIGGER_SPELL: u32 = 9309;
/// Instant magic nuke (Fire school) for the engine-produced
/// REFLECT entry (JEF-251).
const REFLECT_NUKE_SPELL: u32 = 9306;
/// Reflect-granting buff for the engine-produced REFLECT
/// entry (JEF-251).
const REFLECT_AURA_SPELL: u32 = 9307;
/// Gameobject caster for the GO-cast reflect probe (JEF-515).
const GO_TRAP_ENTRY: u32 = 9402;

const FIREBALL_ICON: u32 = 120;
const DRAIN_ICON: u32 = 172;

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
            name: format!("Cl{guid}"),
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
            instance: 0,
            zone: 0,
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
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: None,
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(test_load(guid), &inputs).expect("materialize")
}

fn damage_effect() -> SpellEffectData {
    SpellEffectData {
        effect: effect::SCHOOL_DAMAGE,
        base_points: 1,
        die_sides: 1,
        base_dice: 1,
        implicit_target_a: target::UNIT_ENEMY,
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)] // one fixture assembly, one block per store
fn cl_stores() -> WorldStores {
    use mangos_spells::defines::aura_interrupt_flag;
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: HOGGER_ENTRY,
        name: "Hogger".to_string(),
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
    stores.gameobject_templates =
        mangos_world_data::gameobject_template::GameObjectTemplates::from_entries_for_tests(vec![
            mangos_world_data::gameobject_template::GameObjectInfo {
                id: GO_TRAP_ENTRY,
                name: "Trap test".to_string(),
                ..Default::default()
            },
        ]);
    // 3 s timed nuke, pushback on damage (Fireball shape).
    stores.spells.spells.insert(
        FIREBALL_SPELL,
        SpellEntry {
            id: FIREBALL_SPELL,
            name: "Fireball".to_string(),
            casting_time_index: 1,
            spell_icon_id: FIREBALL_ICON,
            interrupt_flags: spell_interrupt_flag::DAMAGE_PUSHBACK,
            effects: [
                damage_effect(),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Instant nuke: executes inline, never shows a bar.
    stores.spells.spells.insert(
        INSTANT_SPELL,
        SpellEntry {
            id: INSTANT_SPELL,
            name: "Fire Blast".to_string(),
            spell_icon_id: FIREBALL_ICON,
            effects: [
                damage_effect(),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Ranged timed nuke (Shoot shape): same 3 s prepare as
    // Fireball plus `SPELL_ATTR_USES_RANGED_SLOT`, so the
    // START/GO builders set `CAST_FLAG_AMMO` with the
    // `WriteAmmoToPacket` tail.
    stores.spells.spells.insert(
        RANGED_SPELL,
        SpellEntry {
            id: RANGED_SPELL,
            name: "Shoot".to_string(),
            casting_time_index: 1,
            spell_icon_id: FIREBALL_ICON,
            attributes: 0x0000_0002,
            effects: [
                damage_effect(),
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Instant magic nuke (Fire school): the engine-produced
    // REFLECT path fires only for magic-class spells
    // (`SpellEntry::IsReflectableSpell`, `SpellEntry.cpp:1010`).
    stores.spells.spells.insert(
        REFLECT_NUKE_SPELL,
        SpellEntry {
            id: REFLECT_NUKE_SPELL,
            name: "Reflect Nuke".to_string(),
            spell_icon_id: FIREBALL_ICON,
            dmg_class: 1, // SPELL_DAMAGE_CLASS_MAGIC
            school: 2,    // SPELL_SCHOOL_FIRE
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    base_points: 100,
                    die_sides: 1,
                    base_dice: 1,
                    implicit_target_a: target::UNIT_ENEMY,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Reflect-granting buff: applies
    // `SPELL_AURA_REFLECT_SPELLS_SCHOOL` (74) with the
    // Fire-school mask at 100+ chance, so the victim's
    // reflect roll (`SpellCaster.cpp:200-205`) always fires.
    stores.spells.spells.insert(
        REFLECT_AURA_SPELL,
        SpellEntry {
            id: REFLECT_AURA_SPELL,
            name: "Reflect Aura".to_string(),
            spell_icon_id: FIREBALL_ICON,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: 74, // SPELL_AURA_REFLECT_SPELLS_SCHOOL
                    misc_value: 4,       // 1 << SPELL_SCHOOL_FIRE
                    base_points: 100,
                    die_sides: 1,
                    base_dice: 1,
                    implicit_target_a: target::UNIT_ENEMY,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Channeled trigger-tick nuke (Arcane Missiles 5143
    // shape, JEF-258): instant prepare, 5 s channel; effect 1
    // is the caster-riding periodic-trigger aura (amplitude
    // 1 s, fires AM_TRIGGER_SPELL), effect 2 the enemy dummy
    // aura. Matches the rank-1 DBC row (build 5464).
    stores.spells.spells.insert(
        AM_SPELL,
        SpellEntry {
            id: AM_SPELL,
            name: "Arcane Missiles".to_string(),
            duration_index: 7,
            school: 6, // SPELL_SCHOOL_ARCANE
            attributes_ex: 0x0000_0004,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: 23, // SPELL_AURA_PERIODIC_TRIGGER_SPELL
                    trigger_spell: AM_TRIGGER_SPELL,
                    amplitude: 1000,
                    implicit_target_a: target::UNIT_CASTER,
                    ..Default::default()
                },
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: 4, // SPELL_AURA_DUMMY
                    implicit_target_a: target::UNIT_ENEMY,
                    ..Default::default()
                },
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Trigger damage spell (7268 shape): instant school
    // damage on the explicit enemy target.
    stores.spells.spells.insert(
        AM_TRIGGER_SPELL,
        SpellEntry {
            id: AM_TRIGGER_SPELL,
            name: "Arcane Missiles Tick".to_string(),
            school: 6, // SPELL_SCHOOL_ARCANE
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    base_points: 10,
                    die_sides: 1,
                    base_dice: 1,
                    implicit_target_a: target::UNIT_ENEMY,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Timed self buff (Stealth shape, 3 s prepare):
    // `CastTarget::SelfCast` starts like any timed cast, so
    // START/GO exercise the self-target echo arm (JEF-252).
    stores.spells.spells.insert(
        SELF_SPELL,
        SpellEntry {
            id: SELF_SPELL,
            name: "Stealth".to_string(),
            casting_time_index: 1,
            spell_icon_id: FIREBALL_ICON,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: 36, // MOD_SHAPESHIFT
                    misc_value: 30,      // FORM_STEALTH
                    implicit_target_a: target::UNIT_CASTER,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Channeled drain: instant prepare, 8 s channel that
    // shortens on damage (Drain Life shape).
    stores.spells.spells.insert(
        DRAIN_SPELL,
        SpellEntry {
            id: DRAIN_SPELL,
            name: "Drain Life".to_string(),
            duration_index: 4,
            spell_icon_id: DRAIN_ICON,
            attributes_ex: 0x0000_0004,
            channel_interrupt_flags: aura_interrupt_flag::DAMAGE_CHANNEL_DURATION,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: 23,
                    implicit_target_a: target::UNIT_ENEMY,
                    amplitude: 60_000,
                    base_points: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.tables.cast_times.insert(
        1,
        CastTimeEntry {
            cast_time: 3_000,
            cast_time_per_level: 0,
            min_cast_time: 3_000,
        },
    );
    stores.spells.tables.durations.insert(
        4,
        DurationEntry {
            duration: 8_000,
            duration_per_level: 0,
            max_duration: 8_000,
        },
    );
    stores.spells.tables.durations.insert(
        7,
        DurationEntry {
            duration: 5_000,
            duration_per_level: 0,
            max_duration: 5_000,
        },
    );
    stores.spells.tables.ranges.insert(
        9001,
        RangeEntry {
            min: 0.0,
            max: 100.0,
        },
    );
    stores.spell_icons = SpellIcons::from_entries_for_tests([
        (
            FIREBALL_ICON,
            "Interface\\Icons\\Spell_Fire_Fireball02".to_string(),
        ),
        (
            DRAIN_ICON,
            "Interface\\Icons\\Spell_Shadow_LifeDrain02".to_string(),
        ),
    ]);
    stores
}

struct Fight {
    map: Map,
    caster: ObjectGuid,
    other: ObjectGuid,
    hogger: ObjectGuid,
}

/// Caster + bystander around one creature, HP buffed so the
/// scripted hits never kill it.
fn setup() -> Fight {
    let infos = test_infos();
    let stores = Arc::new(cl_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    map.add_player(materialize(8, &infos), &respawns, 1_800_000_000, 0);
    let caster = materialize(7, &infos).unit.guid();
    let other = materialize(8, &infos).unit.guid();
    let pos = map.unit_position(caster).expect("caster positioned");
    let hogger = map
        .summon_creature(HOGGER_ENTRY, pos, caster, 0, 0)
        .expect("summon hogger");
    if let Some(unit) = map.unit_base_mut(hogger) {
        unit.set_max_health(100_000);
        unit.set_health(100_000);
    }
    if let Some(unit) = map.unit_base_mut(caster) {
        unit.set_max_health(100_000);
        unit.set_health(100_000);
    }
    let _ = map.drain_events();
    let _ = map.take_cl_events();
    Fight {
        map,
        caster,
        other,
        hogger,
    }
}

/// Advance the map clock `count` 50 ms ticks (the real cast
/// countdown and channel ticks run here).
fn tick(map: &mut Map, count: u32) {
    let mut now_ms = map.now_ms;
    for _ in 0..count {
        now_ms += 50;
        map.tick(50, now_ms, 1_800_000_000);
        let _ = map.drain_events();
    }
}

fn cast_options() -> CastOptions {
    CastOptions {
        skip_known: true,
        ..Default::default()
    }
}

fn start_fireball(map: &mut Map, caster: ObjectGuid, hogger: ObjectGuid) {
    let outcome = map.cast_spell(
        caster,
        FIREBALL_SPELL,
        CastTarget::Unit(hogger),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "fireball must start");
}

/// `Casting.lua` `HandlePacket` oracle: the start fields the
/// client clocks, plus the stop close.
fn client_start(body: &str) -> (String, String, String, u32, bool, Option<String>, bool) {
    let parsed = codec::parse_cl(body).expect("CL body parses");
    match parsed {
        codec::ClBody::Start {
            role,
            caster,
            spell,
            dur_ms,
            interruptible,
            icon,
            channel,
        } => (
            role.as_str().to_string(),
            caster,
            spell,
            dur_ms,
            interruptible,
            icon,
            channel,
        ),
        codec::ClBody::Stop { .. } => panic!("expected a start: {body}"),
    }
}

fn client_stop(body: &str) -> (String, String, bool) {
    let parsed = codec::parse_cl(body).expect("CL body parses");
    match parsed {
        codec::ClBody::Stop {
            role,
            caster,
            interrupted,
        } => (role.as_str().to_string(), caster, interrupted),
        codec::ClBody::Start { .. } => panic!("expected a stop: {body}"),
    }
}

/// Scripted session (S11/JEF-222 acceptance core): a timed cast
/// opens a bar from real cast state and closes it on finish.
#[test]
fn cl_start_finish_round_trip() {
    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    start_fireball(&mut map, caster, hogger);
    let events = map.take_cl_events();
    assert_eq!(events.len(), 1, "one start beside SPELL_START");
    assert!(matches!(
        events[0].kind,
        crate::spells::cl::ClEventKind::Start
    ));
    let snapshot = map.cl_snapshot_for(caster).expect("live slot cast");
    assert_eq!(snapshot.caster_name, "Cl7");
    assert_eq!(snapshot.spell_name, "Fireball");
    assert_eq!(snapshot.total_ms, 3_000);
    assert_eq!(snapshot.remaining_ms, 3_000);
    assert_eq!(snapshot.icon.as_deref(), Some("Spell_Fire_Fireball02"));
    assert!(!snapshot.channel);

    // The wire body the service would push clocks the full
    // duration and parses like the client reads it.
    let body = codec::format_cl_start(&codec::ClStart {
        role: codec::ClRole::Target,
        caster: snapshot.caster_name.clone(),
        spell: snapshot.spell_name.clone(),
        dur_ms: snapshot.total_ms,
        interruptible: true,
        icon: snapshot.icon.clone(),
        channel: snapshot.channel,
    });
    assert_eq!(body, "target,Cl7,Fireball,3000,1,Spell_Fire_Fireball02");
    let (role, caster_name, spell, dur_ms, interruptible, icon, channel) = client_start(&body);
    assert_eq!(
        (role.as_str(), caster_name.as_str(), spell.as_str(), dur_ms),
        ("target", "Cl7", "Fireball", 3_000)
    );
    assert!(interruptible && !channel);
    assert_eq!(icon.as_deref(), Some("Spell_Fire_Fireball02"));

    // 3 s pass on the map clock: the cast finishes with a quiet
    // close, and the slot is gone.
    tick(&mut map, 60);
    let events = map.take_cl_events();
    assert_eq!(events.len(), 1, "one stop on finish");
    assert_eq!(
        events[0].kind,
        crate::spells::cl::ClEventKind::Stop { interrupted: false }
    );
    assert!(map.cl_snapshot_for(caster).is_none());
    let stop = codec::format_cl_stop(codec::ClRole::Target, "Cl7", false);
    assert_eq!(
        client_stop(&stop),
        ("target".to_string(), "Cl7".to_string(), false)
    );
}

/// Interrupts flash the bar red; silent cancels (evade, loot
/// release, dismiss) close it quietly.
#[test]
fn cl_interrupt_flashes_red_and_silent_cancel_closes_quietly() {
    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    start_fireball(&mut map, caster, hogger);
    let _ = map.take_cl_events();
    map.cancel_cast(caster, true);
    let events = map.take_cl_events();
    assert_eq!(
        events.iter().map(|event| event.kind).collect::<Vec<_>>(),
        vec![crate::spells::cl::ClEventKind::Stop { interrupted: true }]
    );
    let stop = codec::format_cl_stop(codec::ClRole::Plate, "Cl7", true);
    assert_eq!(
        client_stop(&stop),
        ("plate".to_string(), "Cl7".to_string(), true)
    );

    // A fresh cast cancelled silently (evade path) closes
    // without the red flash.
    tick(&mut map, 32);
    start_fireball(&mut map, caster, hogger);
    let _ = map.take_cl_events();
    map.cancel_cast(caster, false);
    let events = map.take_cl_events();
    assert_eq!(
        events.iter().map(|event| event.kind).collect::<Vec<_>>(),
        vec![crate::spells::cl::ClEventKind::Stop { interrupted: false }]
    );
}

/// Pushback re-sends the bar with the new remaining total, so
/// duration changes track the real cast (design §7.9).
#[test]
fn cl_pushback_resends_remaining_duration() {
    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    start_fireball(&mut map, caster, hogger);
    let _ = map.take_cl_events();
    // A hit at full remaining clamps to zero delay (stock MaNGOS
    // behavior): the bar did not move, so nothing re-sends.
    map.deal_damage(hogger, caster, 5, false);
    assert!(
        map.take_cl_events().is_empty(),
        "zero-delay pushback stays silent"
    );

    // 1 s passes (remaining 2000): a real landed hit pushes 800
    // ms (second on the 1000/800 schedule — the zero-delay hit
    // already consumed the first step) to 2800 — the duration
    // change the service re-sends.
    tick(&mut map, 20);
    let before = map
        .cl_snapshot_for(caster)
        .expect("cast ticking")
        .remaining_ms;
    assert_eq!(before, 2_000);
    let mut pushbacks = 0;
    for _ in 0..10 {
        map.deal_damage(hogger, caster, 5, false);
        pushbacks += map
            .take_cl_events()
            .iter()
            .filter(|event| matches!(event.kind, crate::spells::cl::ClEventKind::Pushback))
            .count();
        if pushbacks >= 1 {
            break;
        }
    }
    assert_eq!(pushbacks, 1, "one landed hit pushes once");
    let snapshot = map.cl_snapshot_for(caster).expect("cast survives pushback");
    assert_eq!(snapshot.remaining_ms, 2_800);

    let ticking = codec::format_cl_start(&codec::ClStart {
        role: codec::ClRole::Plate,
        caster: "Cl7".to_string(),
        spell: "Fireball".to_string(),
        dur_ms: before,
        interruptible: true,
        icon: snapshot.icon.clone(),
        channel: false,
    });
    let pushed = codec::format_cl_start(&codec::ClStart {
        role: codec::ClRole::Plate,
        caster: "Cl7".to_string(),
        spell: "Fireball".to_string(),
        dur_ms: snapshot.remaining_ms,
        interruptible: true,
        icon: snapshot.icon.clone(),
        channel: false,
    });
    assert_ne!(ticking, pushed);
    let (_, _, _, dur_ms, _, _, _) = client_start(&pushed);
    assert_eq!(dur_ms, 2_800);
}

/// Channels render countdown-style and shorten on damage; death
/// closes the bar quietly, never with the red flash.
#[test]
fn cl_channel_counts_down_and_dies_quietly() {
    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    // Instant prepare (cast time 0): no prepare start, one
    // channel start with the 8 s duration.
    let outcome = map.cast_spell(
        caster,
        DRAIN_SPELL,
        CastTarget::Unit(hogger),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "drain must start");
    let events = map.take_cl_events();
    assert_eq!(
        events.iter().map(|event| event.kind).collect::<Vec<_>>(),
        vec![crate::spells::cl::ClEventKind::Start]
    );
    let snapshot = map.cl_snapshot_for(caster).expect("channel live");
    assert!(snapshot.channel);
    assert_eq!(snapshot.total_ms, 8_000);
    let body = codec::format_cl_start(&codec::ClStart {
        role: codec::ClRole::Plate,
        caster: snapshot.caster_name.clone(),
        spell: snapshot.spell_name.clone(),
        dur_ms: snapshot.total_ms,
        interruptible: true,
        icon: snapshot.icon.clone(),
        channel: snapshot.channel,
    });
    assert_eq!(
        body,
        "plate,Cl7,Drain Life,8000,1,Spell_Shadow_LifeDrain02,1"
    );
    let (_, _, _, dur_ms, _, icon, channel) = client_start(&body);
    assert_eq!(dur_ms, 8_000);
    assert!(channel);
    assert_eq!(icon.as_deref(), Some("Spell_Shadow_LifeDrain02"));

    // Real damage shortens the channel: a pushback re-send
    // with less remaining.
    let mut pushbacks = 0;
    for _ in 0..10 {
        map.deal_damage(hogger, caster, 5, false);
        pushbacks += map
            .take_cl_events()
            .iter()
            .filter(|event| matches!(event.kind, crate::spells::cl::ClEventKind::Pushback))
            .count();
        if pushbacks >= 1 {
            break;
        }
    }
    assert_eq!(pushbacks, 1, "one landed hit shortens once");
    let shortened = map
        .cl_snapshot_for(caster)
        .expect("channel survives")
        .remaining_ms;
    assert!(shortened < 8_000, "channel shortened: {shortened}");

    // Death ends the channel with a quiet close.
    map.kill_unit(caster, Some(hogger));
    let events = map.take_cl_events();
    assert!(
        events.iter().any(|event| matches!(
            event.kind,
            crate::spells::cl::ClEventKind::Stop { interrupted: false }
        )),
        "death closes quietly: {events:?}"
    );
}

/// Instant casts, triggered casts, and unknown spells record
/// nothing; unknown casters resolve to the `unit <low>` fallback
/// instead of an empty key.
#[test]
fn cl_instant_triggered_and_unknown_casts_stay_silent() {
    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    // Instant nuke executes inline: no bar, no events.
    let outcome = map.cast_spell(
        caster,
        INSTANT_SPELL,
        CastTarget::Unit(hogger),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "instant executes");
    assert!(map.take_cl_events().is_empty(), "instant casts stay silent");

    // GCD before the next cast.
    tick(&mut map, 32);
    // Triggered timed cast ticks on the pending list with no
    // `SMSG_SPELL_START`: no bar, and none when it executes.
    let outcome = map.cast_spell(
        caster,
        FIREBALL_SPELL,
        CastTarget::Unit(hogger),
        CastOptions {
            triggered: true,
            skip_known: true,
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started, "triggered starts");
    assert!(
        map.take_cl_events().is_empty(),
        "triggered casts stay silent"
    );
    tick(&mut map, 70);
    assert!(
        map.take_cl_events().is_empty(),
        "triggered finish stays silent"
    );

    // Unknown spell: rejected, silent.
    tick(&mut map, 32);
    assert_eq!(
        map.cast_spell(caster, 999_999, CastTarget::Unit(hogger), cast_options()),
        CastOutcome::UnknownSpell
    );
    assert!(map.take_cl_events().is_empty());

    // Unknown caster: no snapshot, fallback name never empty.
    let unknown = ObjectGuid::new(mangos_guid::HighGuid::UNIT, 4242);
    assert!(map.cl_snapshot_for(unknown).is_none());
    assert_eq!(map.cl_caster_name(unknown), "unit 4242");
    assert_eq!(map.cl_caster_name(hogger), "Hogger");
    assert_eq!(map.cl_caster_name(caster), "Cl7");
}

/// Recipients and roles: in-range players see the caster, and the
/// role follows their live selection.
#[test]
fn cl_recipients_come_from_visibility_and_role_from_selection() {
    let Fight {
        mut map,
        caster,
        other,
        hogger,
        ..
    } = setup();

    tick(&mut map, 2);
    let mut viewers = map.cl_visible_players(hogger);
    viewers.sort_by_key(|guid| guid.raw());
    let mut expected = vec![caster, other];
    expected.sort_by_key(|guid| guid.raw());
    assert_eq!(viewers, expected, "both players see hogger");

    // Nobody selected hogger: no target.
    assert!(map.cl_player_target(caster).is_empty());
    // Select it (the `CMSG_SET_SELECTION` write): the role flips.
    map.player_mut(caster)
        .expect("caster")
        .unit
        .values()
        .set_guid(
            mangos_protocol::update_field_table::offsets::UNIT_FIELD_TARGET,
            hogger,
        );
    assert_eq!(map.cl_player_target(caster), hogger);
    assert!(map.cl_player_target(other).is_empty());
}

/// JEF-251: step a `SMSG_SPELL_GO` miss list per entry. A
/// `SPELL_MISS_REFLECT` entry carries the trailing
/// `reflectResult` byte (`Spell.cpp:4773-4774`), so a fixed
/// `misses * 9` stride desyncs every target field past the
/// first reflect.
fn go_rest_after_misses(rest: &[u8], misses: usize) -> &[u8] {
    use crate::spells::SPELL_MISS_REFLECT;

    let mut cur = rest;
    for _ in 0..misses {
        let cond = cur[8];
        cur = &cur[9..];
        if cond == SPELL_MISS_REFLECT {
            cur = &cur[1..];
        }
    }
    cur
}

/// JEF-299: a successful timed cast sends success `SMSG_CAST_RESULT`
/// (spell id + status 0, `Spell.cpp:3823`) ahead of `SMSG_SPELL_GO`.
/// The stock client needs it to fire `SPELLCAST_STOP` and clear the
/// cast bar; without it the bar holds full and the next cast fails
/// locally with zero client-to-server bytes.
#[test]
fn successful_cast_sends_cast_result_before_go() {
    use mangos_protocol::opcode_table::opcode_id;

    use crate::map::MapEvent;

    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    start_fireball(&mut map, caster, hogger);
    let _ = map.drain_events();
    let mut order: Vec<(u16, Vec<u8>)> = Vec::new();
    for _ in 0..200 {
        let now_ms = map.now_ms + 50;
        map.tick(50, now_ms, 1_800_000_000);
        for event in map.drain_events() {
            if let MapEvent::Packet { packet, .. } = event {
                let op = packet.opcode();
                if op == opcode_id::SMSG_CAST_RESULT || op == opcode_id::SMSG_SPELL_GO {
                    order.push((op, packet.body().to_vec()));
                }
            }
        }
        if order.iter().any(|(op, _)| *op == opcode_id::SMSG_SPELL_GO) {
            break;
        }
    }
    let go_pos = order
        .iter()
        .position(|(op, _)| *op == opcode_id::SMSG_SPELL_GO)
        .expect("finished cast emits SMSG_SPELL_GO");
    let (result_pos, result_body) = order
        .iter()
        .enumerate()
        .find_map(|(i, (op, body))| (*op == opcode_id::SMSG_CAST_RESULT).then_some((i, body)))
        .expect("finished cast emits success SMSG_CAST_RESULT");
    let mut expected = FIREBALL_SPELL.to_le_bytes().to_vec();
    expected.push(0);
    assert_eq!(
        result_body, &expected,
        "success CAST_RESULT is spell id + status 0"
    );
    assert!(result_pos < go_pos, "CAST_RESULT must precede SPELL_GO");
}

/// JEF-232: the stock 1.12.1 client parses `SMSG_SPELL_START` /
/// `SMSG_SPELL_GO` at fixed offsets (`Spell::SendSpellStart` /
/// `SendSpellGo` + `WriteSpellGoTargets`): item-or-caster guid,
/// caster-unit guid, spell id, u16 flags, cast time (START only),
/// hit/miss lists (GO only), targets. A cast counter, 32-bit flags,
/// or GO timestamp shift every later field, so the client reads a
/// garbage spell id and shows no cast bar.
#[allow(clippy::too_many_lines)] // two wire round trips: base flags + ranged AMMO tail
#[test]
fn spell_start_go_wire_layout_matches_1_12_1() {
    use mangos_protocol::buffer::PacketWriter;
    use mangos_protocol::opcode_table::opcode_id;

    use crate::map::MapEvent;
    use crate::spells::{SPELL_MISS_NONE, SPELL_MISS_REFLECT};

    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    start_fireball(&mut map, caster, hogger);
    let start = map
        .drain_events()
        .into_iter()
        .find_map(|event| match event {
            MapEvent::Packet { packet, .. } if packet.opcode() == opcode_id::SMSG_SPELL_START => {
                Some(packet.body().to_vec())
            }
            _ => None,
        })
        .expect("timed cast emits SMSG_SPELL_START");
    // guid, guid, u32 spell, u16 flags, u32 ms, targets.
    let guids = Map::packed_guid_bytes(caster);
    assert!(start.starts_with(&guids), "START first guid is the caster");
    let rest = &start[guids.len()..];
    assert!(
        rest.starts_with(&guids),
        "START second guid is the caster unit, not the target"
    );
    let rest = &rest[guids.len()..];
    assert_eq!(
        u32::from_le_bytes(rest[..4].try_into().expect("spell id")),
        FIREBALL_SPELL,
        "START spell id at the 1.12.1 offset"
    );
    assert_eq!(
        u16::from_le_bytes(rest[4..6].try_into().expect("flags")),
        0x0002,
        "START base flags"
    );
    assert_eq!(
        u32::from_le_bytes(rest[6..10].try_into().expect("cast time")),
        3_000,
        "START cast time ms"
    );
    // Targets: u16 unit mask + packed victim.
    let targets = &rest[10..];
    assert_eq!(
        u16::from_le_bytes(targets[..2].try_into().expect("mask")),
        0x0002,
        "unit target mask"
    );
    assert_eq!(
        &targets[2..],
        &Map::packed_guid_bytes(hogger),
        "unit target"
    );

    // Run the cast out (a Hogger swing may push it back, so poll):
    // the GO prefix is guid, guid, u32 spell, u16 flags, then the
    // hit/miss lists.
    let mut go = None;
    for _ in 0..200 {
        let now_ms = map.now_ms + 50;
        map.tick(50, now_ms, 1_800_000_000);
        for event in map.drain_events() {
            if let MapEvent::Packet { packet, .. } = event
                && packet.opcode() == opcode_id::SMSG_SPELL_GO
            {
                go = Some(packet.body().to_vec());
            }
        }
        if go.is_some() {
            break;
        }
    }
    let go = go.expect("finished cast emits SMSG_SPELL_GO");
    assert!(go.starts_with(&guids), "GO first guid is the caster");
    let rest = &go[guids.len()..];
    assert!(
        rest.starts_with(&guids),
        "GO second guid is the caster unit, not the target"
    );
    let rest = &rest[guids.len()..];
    assert_eq!(
        u32::from_le_bytes(rest[..4].try_into().expect("spell id")),
        FIREBALL_SPELL,
        "GO spell id at the 1.12.1 offset"
    );
    assert_eq!(
        u16::from_le_bytes(rest[4..6].try_into().expect("flags")),
        0x0100,
        "GO base flags"
    );

    // JEF-243: a ranged spell sets `CAST_FLAG_AMMO` (0x0020) on
    // both packets and appends the `WriteAmmoToPacket` tail
    // (u32 display id + u32 inventory type) after targets. The
    // fixture caster has no ranged weapon or ammo equipped, so
    // the oracle fallthrough writes zeros.
    let outcome = map.cast_spell(
        caster,
        RANGED_SPELL,
        CastTarget::Unit(hogger),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "ranged cast must start");
    let start = map
        .drain_events()
        .into_iter()
        .find_map(|event| match event {
            MapEvent::Packet { packet, .. } if packet.opcode() == opcode_id::SMSG_SPELL_START => {
                Some(packet.body().to_vec())
            }
            _ => None,
        })
        .expect("ranged cast emits SMSG_SPELL_START");
    let rest = &start[guids.len() * 2..];
    assert_eq!(
        u32::from_le_bytes(rest[..4].try_into().expect("spell id")),
        RANGED_SPELL,
        "ranged START spell id at the 1.12.1 offset"
    );
    assert_eq!(
        u16::from_le_bytes(rest[4..6].try_into().expect("flags")),
        0x0002 | 0x0020,
        "ranged START flags carry AMMO"
    );
    // JEF-544: `USES_RANGED_SLOT` non-autorepeat adds +500 to the
    // row value (`SpellEntry::GetCastTime`, `SpellEntry.cpp`
    // `USES_RANGED_SLOT` arm; `m_casttime` at `Spell.cpp:3532` →
    // `ReSetTimer` → `SendSpellStart` writes `m_timer`), so START
    // carries the computed 3500, not the bare 3000 row.
    assert_eq!(
        u32::from_le_bytes(rest[6..10].try_into().expect("cast time")),
        3_500,
        "ranged START cast time ms"
    );
    let targets = &rest[10..];
    assert_eq!(
        u16::from_le_bytes(targets[..2].try_into().expect("mask")),
        0x0002,
        "ranged unit target mask"
    );
    let packed = Map::packed_guid_bytes(hogger);
    assert_eq!(&targets[2..2 + packed.len()], &packed, "ranged unit target");
    assert_eq!(
        &targets[2 + packed.len()..],
        &[0u8; 8],
        "ranged START ammo tail (no weapon/ammo equipped)"
    );

    let mut go = None;
    for _ in 0..200 {
        let now_ms = map.now_ms + 50;
        map.tick(50, now_ms, 1_800_000_000);
        for event in map.drain_events() {
            if let MapEvent::Packet { packet, .. } = event
                && packet.opcode() == opcode_id::SMSG_SPELL_GO
                && u32::from_le_bytes(
                    packet.body()[guids.len() * 2..guids.len() * 2 + 4]
                        .try_into()
                        .expect("GO spell id"),
                ) == RANGED_SPELL
            {
                go = Some(packet.body().to_vec());
            }
        }
        if go.is_some() {
            break;
        }
    }
    let go = go.expect("ranged cast emits SMSG_SPELL_GO");
    let rest = &go[guids.len() * 2..];
    assert_eq!(
        u32::from_le_bytes(rest[..4].try_into().expect("spell id")),
        RANGED_SPELL,
        "ranged GO spell id at the 1.12.1 offset"
    );
    assert_eq!(
        u16::from_le_bytes(rest[4..6].try_into().expect("flags")),
        0x0100 | 0x0020,
        "ranged GO flags carry AMMO"
    );
    let rest = &rest[6..];
    let hits = rest[0] as usize;
    let rest = &rest[1 + hits * 8..];
    let misses = rest[0] as usize;
    let rest = go_rest_after_misses(&rest[1..], misses);
    assert_eq!(
        u16::from_le_bytes(rest[..2].try_into().expect("mask")),
        0x0002,
        "ranged GO unit target mask"
    );
    assert_eq!(&rest[2..2 + packed.len()], &packed, "ranged GO unit target");
    assert_eq!(
        &rest[2 + packed.len()..],
        &[0u8; 8],
        "ranged GO ammo tail (no weapon/ammo equipped)"
    );

    // JEF-244: a `SPELL_MISS_REFLECT` miss entry carries the
    // trailing `reflectResult` byte (`Spell.cpp:4773-4774`);
    // every other condition stays guid + condition only. The
    // layout is asserted through the same `write_go_miss_list`
    // helper `send_spell_go` uses; the engine-produced entry
    // below (JEF-251) proves the cast path emits it.
    let mut payload = PacketWriter::new();
    // Parry (4) proves the carried value is written through —
    // the oracle's double-reflect fallthrough stamps parry
    // (`Spell.cpp:1138-1139`).
    let spell_miss_parry: u8 = 4;
    let spell_miss_miss: u8 = 1;
    Map::write_go_miss_list(
        &mut payload,
        &[
            (hogger, SPELL_MISS_REFLECT, Some(spell_miss_parry)),
            (caster, spell_miss_miss, None),
        ],
    );
    let bytes = payload.into_vec();
    let mut expected = Vec::new();
    expected.extend_from_slice(&hogger.raw().to_le_bytes());
    expected.push(SPELL_MISS_REFLECT);
    expected.push(spell_miss_parry);
    expected.extend_from_slice(&caster.raw().to_le_bytes());
    expected.push(spell_miss_miss);
    assert_eq!(bytes, expected, "reflect miss entry layout");
    assert_eq!(bytes.len(), 10 + 9, "reflect entry is 10 bytes, plain 9");

    // A reflect entry with no carried value falls back to the
    // oracle default `SPELL_MISS_NONE` (`Spell.cpp:1145-1146`).
    let mut payload = PacketWriter::new();
    Map::write_go_miss_list(&mut payload, &[(hogger, SPELL_MISS_REFLECT, None)]);
    let bytes = payload.into_vec();
    assert_eq!(bytes[8], SPELL_MISS_REFLECT, "condition byte");
    assert_eq!(
        bytes[9], SPELL_MISS_NONE,
        "absent reflect value defaults to NONE"
    );
    assert_eq!(bytes.len(), 10, "defaulted reflect entry is 10 bytes");

    // JEF-251: the engine-produced REFLECT entry. Hogger holds
    // a Fire-school reflect aura at 100+ chance, so the
    // magic-class nuke reflects (`SpellCaster.cpp:198-211`):
    // the GO miss entry carries the trailing `reflectResult`
    // byte (`Spell.cpp:4773-4774`), and the effect pass lands
    // on the caster (`Spell.cpp:1379-1382`), not the victim.
    map.apply_aura_by_id(caster, REFLECT_AURA_SPELL, hogger);
    let caster_hp_before = map.unit_base(caster).expect("caster").health();
    let hogger_hp_before = map.unit_base(hogger).expect("hogger").health();
    let outcome = map.cast_spell(
        caster,
        REFLECT_NUKE_SPELL,
        CastTarget::Unit(hogger),
        cast_options(),
    );
    assert_eq!(outcome, CastOutcome::Started, "reflect nuke executes");
    let go = map
        .drain_events()
        .into_iter()
        .find_map(|event| match event {
            MapEvent::Packet { packet, .. }
                if packet.opcode() == opcode_id::SMSG_SPELL_GO
                    && u32::from_le_bytes(
                        packet.body()[guids.len() * 2..guids.len() * 2 + 4]
                            .try_into()
                            .expect("GO spell id"),
                    ) == REFLECT_NUKE_SPELL =>
            {
                Some(packet.body().to_vec())
            }
            _ => None,
        })
        .expect("reflect nuke emits SMSG_SPELL_GO");
    let rest = &go[guids.len() * 2..];
    assert_eq!(
        u32::from_le_bytes(rest[..4].try_into().expect("spell id")),
        REFLECT_NUKE_SPELL,
        "reflect GO spell id at the 1.12.1 offset"
    );
    assert_eq!(
        u16::from_le_bytes(rest[4..6].try_into().expect("flags")),
        0x0100,
        "reflect GO base flags (not ranged, no AMMO tail)"
    );
    let rest = &rest[6..];
    assert_eq!(rest[0], 0, "reflected target is a miss, never a hit");
    let misses = rest[1] as usize;
    assert_eq!(misses, 1, "one reflect miss entry");
    let entry = &rest[2..];
    assert_eq!(
        &entry[..8],
        &hogger.raw().to_le_bytes(),
        "reflect miss carries the victim guid"
    );
    assert_eq!(entry[8], SPELL_MISS_REFLECT, "condition byte");
    assert_eq!(
        entry[9], SPELL_MISS_NONE,
        "engine reflectResult defaults to NONE"
    );
    let rest = go_rest_after_misses(&rest[2..], misses);
    assert_eq!(
        u16::from_le_bytes(rest[..2].try_into().expect("mask")),
        0x0002,
        "targets after a stepped reflect entry still parse"
    );
    // Chained resolution: the victim is spared, the caster takes
    // the nuke.
    assert_eq!(
        map.unit_base(hogger).expect("hogger").health(),
        hogger_hp_before,
        "reflected spell spares the victim"
    );
    assert!(
        map.unit_base(caster).expect("caster").health() < caster_hp_before,
        "reflected spell lands on the caster"
    );

    // JEF-515: a GO-cast nuke reflected by the victim fizzles on
    // the caster GO. The oracle stamps IMMUNE with no chained hit
    // when the caster is not a unit or the original caster is a
    // gameobject (`Spell.cpp:1118-1146`), and the reflected hit
    // never runs (`Spell.cpp:1379-1385`), so the victim's GO
    // entry carries `reflectResult` IMMUNE and the effect pass
    // never runs on the caster. RED pre-fix: the entry carries
    // NONE and the caster takes the nuke.
    {
        use mangos_protocol::opcode_table::opcode_id;

        use crate::map::MapEvent;
        use crate::spells::{SPELL_MISS_IMMUNE, SPELL_MISS_REFLECT};
        // Skip one packed guid (mask byte + set bits).
        fn skip_packed(body: &[u8], mut at: usize) -> usize {
            let mask = body[at];
            at += 1 + mask.count_ones() as usize;
            at
        }
        // Minimal `SMSG_SPELL_GO` decode: spell id, full hit
        // guids, and miss entries with the trailing reflect
        // byte on REFLECT conditions.
        type GoDecoded = (u32, Vec<u64>, Vec<(u64, u8, Option<u8>)>);
        fn decode_go(body: &[u8]) -> GoDecoded {
            let mut at = skip_packed(body, 0);
            at = skip_packed(body, at);
            let spell = u32::from_le_bytes(body[at..at + 4].try_into().expect("spell id"));
            at += 4 + 2;
            let hits = {
                let n = body[at] as usize;
                at += 1;
                let mut out = Vec::new();
                for _ in 0..n {
                    out.push(u64::from_le_bytes(
                        body[at..at + 8].try_into().expect("hit"),
                    ));
                    at += 8;
                }
                out
            };
            let n = body[at] as usize;
            at += 1;
            let mut misses = Vec::new();
            for _ in 0..n {
                let guid = u64::from_le_bytes(body[at..at + 8].try_into().expect("miss guid"));
                at += 8;
                let cond = body[at];
                at += 1;
                let reflect = if cond == SPELL_MISS_REFLECT {
                    let byte = body[at];
                    at += 1;
                    Some(byte)
                } else {
                    None
                };
                misses.push((guid, cond, reflect));
            }
            (spell, hits, misses)
        }
        fn go_body_for(map: &mut Map, spell_id: u32) -> Vec<u8> {
            map.drain_events()
                .into_iter()
                .filter_map(|event| match event {
                    MapEvent::Packet { packet, .. }
                        if packet.opcode() == opcode_id::SMSG_SPELL_GO =>
                    {
                        Some(packet.body().to_vec())
                    }
                    _ => None,
                })
                .find(|body| {
                    let at = skip_packed(body, 0);
                    let at = skip_packed(body, at);
                    u32::from_le_bytes(body[at..at + 4].try_into().expect("spell id")) == spell_id
                })
                .expect("GO-cast nuke emits SMSG_SPELL_GO")
        }
        // Victim holds the full-chance Fire reflect aura; the
        // GO casts from the victim's spot.
        map.apply_aura_by_id(caster, REFLECT_AURA_SPELL, hogger);
        let pos = map.unit_position(hogger).expect("victim positioned");
        let go = map
            .create_dynamic_gameobject(GO_TRAP_ENTRY, pos, [0.0; 4])
            .expect("GO caster");
        // The GO broadcast only reaches players who see it.
        if let Some(entry) = map.players.get_mut(&caster) {
            entry.visible.insert(go);
        }
        let _ = map.drain_events();
        // Leg 1: the gameobject casts at the reflecting victim.
        let hogger_hp = map.unit_base(hogger).expect("hogger").health();
        map.go_cast_spell(go, REFLECT_NUKE_SPELL, hogger);
        let (spell, hits, misses) = decode_go(&go_body_for(&mut map, REFLECT_NUKE_SPELL));
        assert_eq!(spell, REFLECT_NUKE_SPELL, "GO spell id");
        assert!(hits.is_empty(), "reflected GO cast hits nothing");
        assert_eq!(
            misses,
            vec![(hogger.raw(), SPELL_MISS_REFLECT, Some(SPELL_MISS_IMMUNE))],
            "GO-cast reflect fizzles with IMMUNE, never NONE"
        );
        assert_eq!(
            map.unit_base(hogger).expect("hogger").health(),
            hogger_hp,
            "reflected GO cast spares the victim"
        );
        // Leg 2: a unit caster acting for a GO original (trap
        // shape) is spared the same way.
        let caster_hp = map.unit_base(caster).expect("caster").health();
        map.cast_spell_with_original_caster(
            caster,
            go,
            REFLECT_NUKE_SPELL,
            CastTarget::Unit(hogger),
            crate::spells::CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        let (spell, hits, misses) = decode_go(&go_body_for(&mut map, REFLECT_NUKE_SPELL));
        assert_eq!(spell, REFLECT_NUKE_SPELL, "GO-original spell id");
        assert!(hits.is_empty(), "GO-original reflect hits nothing");
        assert_eq!(
            misses,
            vec![(hogger.raw(), SPELL_MISS_REFLECT, Some(SPELL_MISS_IMMUNE))],
            "GO-original reflect fizzles with IMMUNE, never NONE"
        );
        assert_eq!(
            map.unit_base(caster).expect("caster").health(),
            caster_hp,
            "GO-original reflect spares the acting caster"
        );
        assert_eq!(
            map.unit_base(hogger).expect("hogger").health(),
            hogger_hp,
            "GO-original reflect spares the victim"
        );
    }

    // JEF-252: a self cast echoes `TARGET_FLAG_SELF` (0) as a
    // bare u16 on both packets. The oracle writes the mask
    // with no target arm firing (`SpellCastTargets::write`,
    // `Spell.cpp:216-270`; `TARGET_FLAG_SELF` is 0,
    // `SpellDefines.h:96`), and the client returns on the
    // mask alone (`Spell.cpp:156-164`). Both builders share
    // the one `targets_write` site (`cast.rs`), so one timed
    // self cast pins START and GO together: each target
    // section is exactly these two bytes, with no packed
    // caster guid (that guid is the `0x0002` unit-target
    // encoding the pre-fix arm wrote).
    let outcome = map.cast_spell(caster, SELF_SPELL, CastTarget::SelfCast, cast_options());
    assert_eq!(outcome, CastOutcome::Started, "self cast must start");
    let start = map
        .drain_events()
        .into_iter()
        .find_map(|event| match event {
            MapEvent::Packet { packet, .. }
                if packet.opcode() == opcode_id::SMSG_SPELL_START
                    && u32::from_le_bytes(
                        packet.body()[guids.len() * 2..guids.len() * 2 + 4]
                            .try_into()
                            .expect("START spell id"),
                    ) == SELF_SPELL =>
            {
                Some(packet.body().to_vec())
            }
            _ => None,
        })
        .expect("self cast emits SMSG_SPELL_START");
    let rest = &start[guids.len() * 2..];
    assert_eq!(
        u32::from_le_bytes(rest[..4].try_into().expect("spell id")),
        SELF_SPELL,
        "self START spell id at the 1.12.1 offset"
    );
    assert_eq!(
        u16::from_le_bytes(rest[4..6].try_into().expect("flags")),
        0x0002,
        "self START base flags (not ranged, no AMMO tail)"
    );
    assert_eq!(
        u32::from_le_bytes(rest[6..10].try_into().expect("cast time")),
        3_000,
        "self START cast time ms"
    );
    assert_eq!(
        &rest[10..],
        &[0u8, 0],
        "self START target section is exactly the bare zero mask"
    );

    // Run the self cast out (same poll shape as above) and
    // pin the GO target section the same way.
    let mut go = None;
    for _ in 0..200 {
        let now_ms = map.now_ms + 50;
        map.tick(50, now_ms, 1_800_000_000);
        for event in map.drain_events() {
            if let MapEvent::Packet { packet, .. } = event
                && packet.opcode() == opcode_id::SMSG_SPELL_GO
                && u32::from_le_bytes(
                    packet.body()[guids.len() * 2..guids.len() * 2 + 4]
                        .try_into()
                        .expect("GO spell id"),
                ) == SELF_SPELL
            {
                go = Some(packet.body().to_vec());
            }
        }
        if go.is_some() {
            break;
        }
    }
    let go = go.expect("self cast emits SMSG_SPELL_GO");
    let rest = &go[guids.len() * 2..];
    assert_eq!(
        u32::from_le_bytes(rest[..4].try_into().expect("spell id")),
        SELF_SPELL,
        "self GO spell id at the 1.12.1 offset"
    );
    assert_eq!(
        u16::from_le_bytes(rest[4..6].try_into().expect("flags")),
        0x0100,
        "self GO base flags"
    );
    let rest = &rest[6..];
    let hits = rest[0] as usize;
    let rest = &rest[1 + hits * 8..];
    let misses = rest[0] as usize;
    // Per-entry stepping (JEF-251): a REFLECT entry is 10
    // bytes, so the old fixed stride would desync here.
    let rest = go_rest_after_misses(&rest[1..], misses);
    assert_eq!(
        rest,
        &[0u8, 0],
        "self GO target section is exactly the bare zero mask"
    );
}

/// JEF-258: a channeled periodic-trigger spell (Arcane Missiles
/// shape) damages the channel target once per amplitude, never
/// the caster. The periodic-trigger aura rides the caster; each
/// tick fires the trigger spell at the channel target (C++
/// `Aura::TriggerSpell`, channeled arms).
#[test]
fn channeled_trigger_spell_hits_channel_target() {
    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    // Stationary-dummy discipline (rig parity): the victim never
    // swings back, so any caster HP change is spell self-damage.
    if let Some(ai) = map.ai.get_mut(&hogger) {
        ai.melee_enabled = false;
    }
    let outcome = map.cast_spell(caster, AM_SPELL, CastTarget::Unit(hogger), cast_options());
    assert_eq!(outcome, CastOutcome::Started, "AM must start");
    // Channel runs 5 s: tick past the full channel plus the
    // delayed tail so every amplitude lands.
    tick(&mut map, 130);
    let hogger_hp = map.unit_value_u32(
        hogger,
        mangos_protocol::update_field_table::offsets::UNIT_FIELD_HEALTH,
    );
    let caster_hp = map.unit_value_u32(
        caster,
        mangos_protocol::update_field_table::offsets::UNIT_FIELD_HEALTH,
    );
    assert!(
        hogger_hp < 100_000,
        "channel target takes trigger-tick damage (hp {hogger_hp})"
    );
    assert_eq!(caster_hp, 100_000, "caster takes no self damage");
}
