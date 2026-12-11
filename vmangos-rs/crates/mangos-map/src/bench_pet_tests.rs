//! Bench hunter-pet attack chain (JEF-85 substrate slice 3).
//!
//! The live Combat legs order Selvara's arranged pet through the
//! production `pet_command` path and record the orders (`pet_attack`)
//! plus pet presence (`pet:true`) in the trace. This module proves the
//! driven half of that chain offline: an ATTACK order on a live
//! hunter-state pet makes pet AI engage the victim and melee swings
//! land damage, and a defensive pet engages its owner's attacker
//! uncommanded (the tanking trigger). Stats mirror level-11 Silverpine
//! values (wolf melee ~17, worgen HP ~222, both level 11); no DB, no
//! client.

use std::sync::Arc;

use mangos_entities::PET_TYPE_HUNTER;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::pets::{COMMAND_ATTACK, COMMAND_FOLLOW, PetState, REACT_DEFENSIVE};
use crate::stores::WorldStores;

const DISPLAY_ID: u32 = 100;
const PET_ENTRY: u32 = 9001;
const VICTIM_ENTRY: u32 = 9002;
const OWNER_ENTRY: u32 = 9003;

/// Mirror of the target-select template stand-in: faction and display
/// only; no hostility modeling needed (pet AI takes commanded victims
/// directly and melee swings are not hostility-gated).
fn info(entry: u32) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction: 100,
        display_id: [DISPLAY_ID, 0, 0, 0],
        display_probability: [DISPLAY_ID, 0, 0, 0],
        display_total_probability: DISPLAY_ID,
        detection_range: 25.0,
        level_min: 11,
        level_max: 11,
        inhabit_type: 1,
        ..Default::default()
    }
}

fn stores() -> WorldStores {
    let mut out = WorldStores::empty();
    out.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        info(PET_ENTRY),
        info(VICTIM_ENTRY),
        info(OWNER_ENTRY),
    ]);
    out.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: DISPLAY_ID,
            ..Default::default()
        }]);
    out
}

struct Fixture {
    map: Map,
    owner: ObjectGuid,
    pet: ObjectGuid,
    victim: ObjectGuid,
}

fn health(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

/// Mirror of an L11 wolf's arranged stats: mid-teens melee at a 2s
/// swing, full health. Values stand in for the class-level-stat rows
/// the live load path computes from (`creature_classlevelstats`
/// level 11 melee ~17, HP ~222).
fn make_pet(map: &mut Map, owner: ObjectGuid, at: (f32, f32, f32)) -> ObjectGuid {
    let pet = map
        .summon_creature(
            PET_ENTRY,
            Position::new(at.0, at.1, at.2, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon pet");
    map.pets.insert(
        pet,
        PetState {
            owner,
            pet_number: 1,
            pet_type: PET_TYPE_HUNTER,
            created_by_spell: 0,
            react_state: REACT_DEFENSIVE,
            command_state: COMMAND_FOLLOW,
            commanded_victim: None,
            action_bar: [(0, 0); 10],
            spells: vec![],
            teach_spells: vec![],
            loyalty_points: 0,
            training_points: 0,
            reset_talents_cost: 0,
            reset_talents_time: 0,
            enabled: true,
        },
    );
    if let Some(creature) = map.creatures.get_mut(&pet) {
        let values = creature.unit.world.object.values_mut();
        values.set_f32(offsets::UNIT_FIELD_MINDAMAGE, 12.0);
        values.set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 22.0);
        values.set_u32(offsets::UNIT_FIELD_BASEATTACKTIME, 2000);
    }
    pet
}

fn setup() -> Fixture {
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(stores()),
        WorldRng::from_seed(7),
    );
    let owner = map
        .summon_creature(
            OWNER_ENTRY,
            Position::new(5.0, 0.0, 0.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon owner");
    let pet = make_pet(&mut map, owner, (0.0, 0.0, 0.0));
    let victim = map
        .summon_creature(
            VICTIM_ENTRY,
            Position::new(2.0, 0.0, 0.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon victim");
    // Mirror of a worgen's arranged health (class-level-stat HP ~222).
    if let Some(creature) = map.creatures.get_mut(&victim) {
        let values = creature.unit.world.object.values_mut();
        values.set_u32(offsets::UNIT_FIELD_HEALTH, 5000);
        values.set_u32(offsets::UNIT_FIELD_MAXHEALTH, 5000);
    }
    Fixture {
        map,
        owner,
        pet,
        victim,
    }
}

/// Swing until the victim's health drops (hit rolls can miss at
/// ~5%/swing, so this retries with a reset timer rather than
/// asserting on one roll).
fn swing_until_hurt(map: &mut Map, attacker: ObjectGuid, victim: ObjectGuid) {
    let start = health(map, victim);
    for _ in 0..20 {
        if let Some(u) = map.unit_base_mut(attacker) {
            u.attack_timers[0] = 0;
        }
        map.update_melee_attacking(attacker);
        if health(map, victim) < start {
            return;
        }
    }
    panic!("no damage landed in 20 swings");
}

/// An ATTACK order engages the victim and melee lands damage: the
/// exact production path the bench Combat driver uses.
#[test]
fn commanded_pet_engages_and_hurts_victim() {
    let mut fx = setup();
    fx.map
        .pet_command(fx.owner, fx.pet, COMMAND_ATTACK, Some(fx.victim));
    assert_eq!(
        fx.map.pet_commanded_victim(fx.pet),
        Some(fx.victim),
        "order must stick"
    );
    fx.map.pet_ai_update(fx.pet);
    let engaged = fx.map.unit_base(fx.pet).and_then(|u| u.melee_victim);
    assert_eq!(engaged, Some(fx.victim), "pet AI must engage the victim");
    swing_until_hurt(&mut fx.map, fx.pet, fx.victim);
}

/// A defensive pet engages its owner's attacker with no order: the
/// tanking trigger the live legs rely on when mobs reach the hunter.
#[test]
fn defensive_pet_engages_owners_attacker() {
    let mut fx = setup();
    if let Some(u) = fx.map.unit_base_mut(fx.victim) {
        u.melee_victim = Some(fx.owner);
    }
    fx.map.pet_ai_update(fx.pet);
    let engaged = fx.map.unit_base(fx.pet).and_then(|u| u.melee_victim);
    assert_eq!(
        engaged,
        Some(fx.victim),
        "defensive pet must engage the owner's attacker"
    );
    swing_until_hurt(&mut fx.map, fx.pet, fx.victim);
}
