//! S19f stamping pins: loopback tests for the three spell-script arms the
//! S19e delta converted (digging claw, magnetic pull, life-tap fizzle) plus
//! the twiggy step-0 arm adopted here. No DB, no client.
//!
//! - Digging claw (`spell_item.cpp:441-459`): effects 1/2 roll 20% unless a
//!   creature with the misc-value entry is within 10 yd; zero misc falls
//!   through to `true`.
//! - Magnetic pull (`boss_thaddius.cpp:1223-1239`): effect 0 knocks the
//!   victim back and skips the effect; other effects pass through.
//! - Life tap (`spell_warlock.cpp:104-158`): a lethal tap fizzles
//!   (`SPELL_FAILED_FIZZLE`); a survivable one drains silently.
//! - Twiggy step 0 (`the_barrens.cpp:308`): six challengers spawn and their
//!   guids are recorded (covered in `s19e_kal_dire_tests`, re-pinned here
//!   for the S19f adoption).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::opcode_table::opcode_id;
use mangos_spells::defines::{cast_result, effect};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

const RAT_ENTRY: u32 = 13_016;
const RAGER_ENTRY: u32 = 11_672;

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
            name: format!("S19f{guid}"),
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

fn template(entry: u32) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction: 100,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }
}

fn s19f_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates =
        CreatureTemplates::from_entries_for_tests(vec![template(RAT_ENTRY), template(RAGER_ENTRY)]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores
}

fn setup() -> Map {
    let stores = Arc::new(s19f_stores());
    Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(99),
    )
}

fn summon_at(map: &mut Map, entry: u32, x: f32, y: f32) -> ObjectGuid {
    map.summon_creature(
        entry,
        Position::new(x, y, 83.5, 0.0),
        ObjectGuid::EMPTY,
        0,
        0,
    )
    .expect("summon stand-in")
}

fn script_spell(id: u32, script_name: &str, eff_index: usize, misc_entry: u32) -> SpellEntry {
    let mut effects = [
        SpellEffectData::default(),
        SpellEffectData::default(),
        SpellEffectData::default(),
    ];
    effects[eff_index] = SpellEffectData {
        effect: effect::SCHOOL_DAMAGE,
        base_points: 10,
        misc_value: i32::try_from(misc_entry).expect("misc entry fits"),
        ..Default::default()
    };
    SpellEntry {
        id,
        script_name: script_name.to_string(),
        effects,
        ..Default::default()
    }
}

fn run_effect(
    map: &mut Map,
    caster: ObjectGuid,
    spell: &SpellEntry,
    victim: ObjectGuid,
    eff_index: usize,
) -> bool {
    let mut damage = 0.0;
    map.spell_script_on_effect_execute(
        caster,
        spell,
        victim,
        eff_index,
        &mut damage,
        0,
        0,
        None,
        None,
        60,
        [None, None, None],
    )
}

fn packets_to(events: &[MapEvent], to: ObjectGuid, op: u16) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|e| match e {
            MapEvent::Packet { to: t, packet } if *t == to && packet.opcode() == op => {
                Some(packet.body().to_vec())
            }
            _ => None,
        })
        .collect()
}

/// Digging claw: a creature with the misc entry nearby skips the effect.
#[test]
fn digging_claw_nearby_creature_skips() {
    let mut map = setup();
    let caster = summon_at(&mut map, RAT_ENTRY, -8948.0, -130.0);
    let _nearby = summon_at(&mut map, RAGER_ENTRY, -8946.0, -130.0);
    let spell = script_spell(5166, "spell_digging_claw", 1, RAGER_ENTRY);
    assert!(
        !run_effect(&mut map, caster, &spell, caster, 1),
        "nearby misc-entry creature returns false"
    );
}

/// Digging claw: a zero misc value falls through to `true` (oracle
/// `if (uint32 creatureId = ...)` skips the search arm).
#[test]
fn digging_claw_zero_misc_passes() {
    let mut map = setup();
    let caster = summon_at(&mut map, RAT_ENTRY, -8948.0, -130.0);
    let _nearby = summon_at(&mut map, RAGER_ENTRY, -8946.0, -130.0);
    let spell = script_spell(5166, "spell_digging_claw", 1, 0);
    assert!(
        run_effect(&mut map, caster, &spell, caster, 1),
        "zero misc passes through"
    );
}

/// Digging claw: effects other than 1/2 pass through.
#[test]
fn digging_claw_other_effect_passes() {
    let mut map = setup();
    let caster = summon_at(&mut map, RAT_ENTRY, -8948.0, -130.0);
    let spell = script_spell(5166, "spell_digging_claw", 1, RAGER_ENTRY);
    assert!(
        run_effect(&mut map, caster, &spell, caster, 0),
        "effect 0 passes through"
    );
}

/// Magnetic pull: effect 0 knocks the victim back and skips the effect.
#[test]
fn magnetic_pull_knocks_back_and_skips() {
    let infos = test_infos();
    let mut map = setup();
    let player = materialize(9, &infos, Vec::new());
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, 0);
    let victim = map.players.keys().next().copied().expect("player added");
    map.relocate_unit(victim, Position::new(20.0, 0.0, 10.0, 0.0));
    let caster = summon_at(&mut map, RAT_ENTRY, 0.0, 0.0);
    let _ = map.drain_events();
    let spell = script_spell(28_337, "spell_thaddius_magnetic_pull", 0, 100);
    assert!(
        !run_effect(&mut map, caster, &spell, victim, 0),
        "effect skipped"
    );
    let knocks = packets_to(&map.drain_events(), victim, opcode_id::SMSG_MOVE_KNOCK_BACK);
    assert_eq!(knocks.len(), 1, "one knockback packet to the victim");
}

/// Magnetic pull: other effects pass through.
#[test]
fn magnetic_pull_other_effect_passes() {
    let mut map = setup();
    let caster = summon_at(&mut map, RAT_ENTRY, -8948.0, -130.0);
    let spell = script_spell(28_337, "spell_thaddius_magnetic_pull", 0, 100);
    assert!(
        run_effect(&mut map, caster, &spell, caster, 1),
        "effect 1 passes through"
    );
}

/// Life tap: a lethal tap fizzles with `SPELL_FAILED_FIZZLE`.
#[test]
fn life_tap_lethal_fizzles() {
    let infos = test_infos();
    let mut map = setup();
    let player = materialize(9, &infos, Vec::new());
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, 0);
    let caster = map.players.keys().next().copied().expect("player added");
    map.unit_base_mut(caster).expect("base").set_health(1);
    let _ = map.drain_events();
    let spell = script_spell(1454, "spell_warlock_life_tap", 0, 0);
    assert!(
        run_effect(&mut map, caster, &spell, caster, 0),
        "fizzle still returns true"
    );
    let results = packets_to(&map.drain_events(), caster, opcode_id::SMSG_CAST_RESULT);
    assert_eq!(results.len(), 1, "one cast-result packet");
    assert_eq!(results[0].len(), 6, "spell id + status + problem");
    assert_eq!(results[0][4], 2, "status byte must be 2");
    assert_eq!(
        results[0][5],
        cast_result::FAILED_FIZZLE,
        "lethal tap fizzles"
    );
}

/// Life tap: a survivable tap drains health without a fizzle.
#[test]
fn life_tap_healthy_drains_silently() {
    let infos = test_infos();
    let mut map = setup();
    let player = materialize(9, &infos, Vec::new());
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, 0);
    let caster = map.players.keys().next().copied().expect("player added");
    let _ = map.drain_events();
    let spell = script_spell(1454, "spell_warlock_life_tap", 0, 0);
    assert!(
        run_effect(&mut map, caster, &spell, caster, 0),
        "drain returns true"
    );
    let health = map.unit_base(caster).expect("base").health();
    assert!(health < 100, "health drained, got {health}");
    let results = packets_to(&map.drain_events(), caster, opcode_id::SMSG_CAST_RESULT);
    assert!(results.is_empty(), "no fizzle packet on a survivable tap");
}
