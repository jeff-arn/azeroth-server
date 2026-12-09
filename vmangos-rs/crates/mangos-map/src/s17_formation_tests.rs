//! S17 formation-framework proofs: the D22 `CreatureGroups` group model
//! (group model + spawn-time creation + join), the S4b Vectus/Marduke
//! delinks, the didier group arm, the Tuubid-leader gates, the Demetria
//! ring joins, and the DB-script 78/79 join/leave arms. Oracle cites sit
//! on the covered arms; no DB, no client.
//!
//! Not covered here (reviewed, not probed): the 90 creature-group fan-out
//! shares the two probed seams (`creature_group_leader` + members), and
//! formation *movement* stays unmodeled (S7b owns the follow half).

use std::sync::Arc;

use mangos_scripts_engine::{ScriptInfo, command};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::map_template::{MapEntry, MapStore};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureGroupRow, CreatureSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::content::{AQ20_NPC_CAPTAIN_TUUBID, SCH_DATA_MARDUKE, SCH_DATA_VECTUS};
use crate::creature_groups::{
    OPTION_AGGRO_TOGETHER, OPTION_ESCORT_FORMATION, OPTION_EVADE_TOGETHER, OPTION_FORMATION_MOVE,
    OPTION_INFORM_LEADER_ON_MEMBER_DIED, OPTION_INFORM_MEMBERS_ON_ANY_DIED,
};
use crate::map::{Map, MapConfig};
use crate::pets::{REACT_AGGRESSIVE, REACT_PASSIVE};
use crate::stores::WorldStores;

const HOME: (f32, f32, f32) = (-8_948.0, -130.0, 83.5);

/// Test-local entries (real ids where the oracle names them).
const ENTRY_TUUBID: u32 = AQ20_NPC_CAPTAIN_TUUBID;
const ENTRY_WARRIOR: u32 = 15_391;
const ENTRY_DEMETRIA: u32 = 12_350;
const ENTRY_TROOPER: u32 = 12_352;
const ENTRY_DIDIER: u32 = 12_360;
const ENTRY_MULE: u32 = 12_361;
const ENTRY_FOE: u32 = 12_362;
const ENTRY_VECTUS: u32 = 10_432;
const ENTRY_MARDUKE: u32 = 10_433;
const ENTRY_STUDENT: u32 = 10_475;
const DEMETRIA_LOW: u32 = 50_001;
/// `SPELL_VIEWING_ROOM_STUDENT_TRANSFORM_EFFECT`
/// (`boss_vectus.cpp:38`).
const SPELL_STUDENT_TRANSFORM: u32 = 18_115;

fn creature_info(entry: u32, script: &str) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction: 14,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        detection_range: 25.0,
        level_min: 60,
        level_max: 60,
        inhabit_type: 1,
        script_name: script.into(),
        ..Default::default()
    }
}

fn creature_spawn(low: u32, entry: u32, at: (f32, f32, f32)) -> (u32, CreatureSpawn) {
    let mut spawn = CreatureSpawn::default();
    spawn.creature_id[0] = entry;
    spawn.spawntimesecsmin = 3600;
    spawn.spawntimesecsmax = 3600;
    spawn.position = WorldLocation {
        map_id: 0,
        x: at.0,
        y: at.1,
        z: at.2,
        o: 0.0,
    };
    (low, spawn)
}

fn group_row(leader_low: u32, member_low: u32, flags: u32) -> CreatureGroupRow {
    CreatureGroupRow {
        leader_low,
        member_low,
        dist: 3.0,
        angle: 0.5,
        flags,
    }
}

fn s17_stores(rows: &[CreatureGroupRow]) -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        creature_info(ENTRY_TUUBID, ""),
        creature_info(ENTRY_WARRIOR, ""),
        creature_info(ENTRY_DEMETRIA, "npc_demetria"),
        creature_info(ENTRY_TROOPER, ""),
        creature_info(ENTRY_DIDIER, "npc_guard_didier"),
        creature_info(ENTRY_MULE, ""),
        creature_info(ENTRY_FOE, ""),
        creature_info(ENTRY_VECTUS, ""),
        creature_info(ENTRY_MARDUKE, ""),
        creature_info(ENTRY_STUDENT, "npc_scholomance_student"),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    let mut spawns = SpawnData::from_creatures_for_tests(vec![
        creature_spawn(51_001, ENTRY_TUUBID, HOME),
        creature_spawn(51_002, ENTRY_WARRIOR, (HOME.0 + 5.0, HOME.1, HOME.2)),
        creature_spawn(51_003, ENTRY_WARRIOR, (HOME.0 - 5.0, HOME.1, HOME.2)),
        creature_spawn(DEMETRIA_LOW, ENTRY_DEMETRIA, HOME),
        creature_spawn(52_001, ENTRY_DIDIER, HOME),
        creature_spawn(52_002, ENTRY_MULE, (HOME.0 + 5.0, HOME.1, HOME.2)),
        creature_spawn(52_003, ENTRY_FOE, (HOME.0 - 5.0, HOME.1, HOME.2)),
        creature_spawn(53_001, ENTRY_VECTUS, HOME),
        creature_spawn(53_002, ENTRY_MARDUKE, (HOME.0 + 5.0, HOME.1, HOME.2)),
        creature_spawn(53_003, ENTRY_STUDENT, (HOME.0 - 5.0, HOME.1, HOME.2)),
    ]);
    for row in rows {
        spawns.insert_creature_group_for_tests(*row);
    }
    stores.spawns = spawns;
    stores
}

fn setup(rows: &[CreatureGroupRow]) -> Map {
    Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(s17_stores(rows)),
        WorldRng::from_seed(17),
    )
}

fn setup_scholomance(rows: &[CreatureGroupRow]) -> Map {
    let mut stores = s17_stores(rows);
    stores.maps = MapStore::from_entries_for_tests(vec![MapEntry {
        id: 289,
        parent: 0,
        map_type: 1,
        linked_zone: 0,
        max_players: 5,
        reset_delay: 0,
        ghost_entrance_map: 0,
        ghost_entrance_x: 0.0,
        ghost_entrance_y: 0.0,
        name: "Scholomance".into(),
        script_name: "instance_scholomance".into(),
    }]);
    Map::new(
        289,
        1,
        MapConfig::default(),
        Arc::new(stores),
        WorldRng::from_seed(17),
    )
}

fn group_options(map: &Map, member: mangos_guid::ObjectGuid) -> u32 {
    let low = map
        .creature_group_leader_low(member)
        .expect("member is grouped");
    map.creature_groups
        .get(&low)
        .map_or(0, |group| group.options)
}

fn mk_info(cmd: u32) -> ScriptInfo {
    ScriptInfo {
        id: 900_017,
        delay: 0,
        command: cmd,
        condition_id: 0,
        datalong: [OPTION_ESCORT_FORMATION, 0, 0, 0],
        data_flags: 0,
        dataint: [0; 4],
        target_type: 0,
        target_param1: 0,
        target_param2: 0,
        x: 3.0,
        y: 0.0,
        z: 0.0,
        o: 0.5,
    }
}

/// Spawn-time creation, leader first (`Creature::AddToWorld`,
/// `Creature.cpp:220-228` + `LoadCreatureGroup`, `CreatureGroups.cpp:534`):
/// the member attaches to the leader's rows on materialize.
#[test]
fn spawn_rows_seed_group_leader_first() {
    let mut map = setup(&[group_row(
        51_001,
        51_002,
        OPTION_FORMATION_MOVE | OPTION_AGGRO_TOGETHER,
    )]);
    let leader = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let member = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert_eq!(map.creature_group_leader_low(member), Some(51_001));
    assert_eq!(map.creature_group_leader(member), Some(leader));
    assert_eq!(map.creature_group_members(member), vec![member]);
    assert_eq!(
        group_options(&map, member),
        OPTION_FORMATION_MOVE | OPTION_AGGRO_TOGETHER
    );
}

/// Spawn-time creation, member first: the shell builds without a live
/// leader; the leader's own spawn fills the leader record in.
#[test]
fn spawn_rows_seed_group_member_first() {
    let mut map = setup(&[group_row(51_001, 51_002, OPTION_EVADE_TOGETHER)]);
    let member = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert_eq!(map.creature_group_leader_low(member), Some(51_001));
    assert_eq!(map.creature_group_leader(member), None);
    let leader = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert_eq!(map.creature_group_leader(member), Some(leader));
    assert_eq!(map.creature_group_members(leader), vec![member]);
}

/// Runtime self-join + member join (`Creature::JoinCreatureGroup`,
/// `Creature.cpp:4041-4061`): the self-join only ensures the group —
/// the oracle `AddMember` early-returns on the leader guid
/// (`CreatureGroups.cpp:28-29`), OR-ing nothing — and each member join
/// ORs its own flags into the group options.
#[test]
fn runtime_join_self_and_member_options_or() {
    let mut map = setup(&[]);
    let leader = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let member = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert!(map.join_creature_group(
        leader,
        51_001,
        leader,
        51_001,
        0.0,
        0.0,
        OPTION_FORMATION_MOVE
    ));
    assert_eq!(group_options(&map, leader), 0);
    assert!(map.join_creature_group(
        member,
        51_002,
        leader,
        51_001,
        3.0,
        0.5,
        OPTION_AGGRO_TOGETHER
    ));
    assert_eq!(group_options(&map, member), OPTION_AGGRO_TOGETHER);
}

/// Joining twice is rejected (the oracle logs and returns,
/// `Creature.cpp:4043-4047`).
#[test]
fn double_join_rejected() {
    let mut map = setup(&[]);
    let leader = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let member = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert!(map.join_creature_group(leader, 51_001, leader, 51_001, 0.0, 0.0, 0));
    assert!(map.join_creature_group(member, 51_002, leader, 51_001, 3.0, 0.0, 0));
    assert!(!map.join_creature_group(member, 51_002, leader, 51_001, 3.0, 0.0, 0));
}

/// Student delink (`boss_vectus.cpp:138-145`): `RemoveMember` + clearing
/// the pointer drops the link while the group shell survives.
#[test]
fn remove_member_delink() {
    let mut map = setup(&[]);
    let leader = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let member = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert!(map.join_creature_group(leader, 51_001, leader, 51_001, 0.0, 0.0, 0));
    assert!(map.join_creature_group(member, 51_002, leader, 51_001, 3.0, 0.0, 0));
    assert!(map.remove_creature_group_member(member));
    assert_eq!(map.creature_group_leader_low(member), None);
    assert!(!map.remove_creature_group_member(member));
}

/// The original leader leaves by disbanding (`Creature::LeaveCreatureGroup`,
/// `Creature.cpp:4063-4072` + `DisbandGroup`, `CreatureGroups.cpp:268-292`).
#[test]
fn leave_leader_disbands() {
    let mut map = setup(&[]);
    let leader = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let member = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert!(map.join_creature_group(leader, 51_001, leader, 51_001, 0.0, 0.0, 0));
    assert!(map.join_creature_group(member, 51_002, leader, 51_001, 3.0, 0.0, 0));
    assert!(map.leave_creature_group(leader, 51_001));
    assert_eq!(map.creature_group_leader_low(leader), None);
    assert_eq!(map.creature_group_leader_low(member), None);
    assert!(!map.leave_creature_group(member, 51_002));
}

/// A non-leader leave removes only that member.
#[test]
fn leave_member_only_removes_it() {
    let mut map = setup(&[]);
    let leader = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let first = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let second = map
        .spawn_creature(51_003, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert!(map.join_creature_group(leader, 51_001, leader, 51_001, 0.0, 0.0, 0));
    assert!(map.join_creature_group(first, 51_002, leader, 51_001, 3.0, 0.0, 0));
    assert!(map.join_creature_group(second, 51_003, leader, 51_001, 3.0, 1.0, 0));
    assert!(map.leave_creature_group(first, 51_002));
    assert_eq!(map.creature_group_leader_low(first), None);
    assert_eq!(map.creature_group_leader_low(second), Some(51_001));
    assert_eq!(map.creature_group_leader_low(leader), Some(51_001));
}

/// DB-script join/leave (78/79) run the formation store
/// (`ScriptCommands.cpp:2226-2261`); a missing target aborts with no
/// group change.
#[test]
fn script_join_leave_commands() {
    let mut map = setup(&[]);
    let leader = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let member = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert!(!map.script_command_start_direct(
        &mk_info(command::JOIN_CREATURE_GROUP),
        Some(member),
        Some(leader)
    ));
    assert_eq!(map.creature_group_leader_low(member), Some(51_001));
    assert_eq!(group_options(&map, member), OPTION_ESCORT_FORMATION);
    assert!(!map.script_command_start_direct(
        &mk_info(command::LEAVE_CREATURE_GROUP),
        Some(member),
        None
    ));
    assert_eq!(map.creature_group_leader_low(member), None);
    assert!(!map.script_command_start_direct(
        &mk_info(command::JOIN_CREATURE_GROUP),
        Some(member),
        None
    ));
    assert_eq!(map.creature_group_leader_low(member), None);
}

/// The Tuubid-gate predicate (`ruins_of_ahnqiraj.cpp:802-804`): the live
/// leader's entry decides; ungrouped members have no gate.
#[test]
fn tuubid_leader_entry_predicate() {
    let mut map = setup(&[]);
    let tuubid = map
        .spawn_creature(51_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let warrior = map
        .spawn_creature(51_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let other = map
        .spawn_creature(51_003, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    assert_eq!(map.creature_group_leader_entry(warrior), None);
    assert!(map.join_creature_group(tuubid, 51_001, tuubid, 51_001, 0.0, 0.0, 0));
    assert!(map.join_creature_group(warrior, 51_002, tuubid, 51_001, 3.0, 0.0, 0));
    assert_eq!(
        map.creature_group_leader_entry(warrior),
        Some((tuubid, ENTRY_TUUBID))
    );
    assert!(map.join_creature_group(other, 51_003, other, 51_003, 0.0, 0.0, 0));
    assert!(map.leave_creature_group(warrior, 51_002));
    assert!(map.join_creature_group(warrior, 51_002, other, 51_003, 3.0, 0.0, 0));
    assert_eq!(
        map.creature_group_leader_entry(warrior),
        Some((other, ENTRY_WARRIOR))
    );
}

/// Demetria ring joins (`eastern_plaguelands.cpp:738-748`): waypoint 0
/// self-joins Demetria and joins all nine summoned troopers with dist
/// 3.0 and the escort flags.
#[test]
fn demetria_ring_joins() {
    let mut map = setup(&[]);
    let demetria = map
        .spawn_creature(DEMETRIA_LOW, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    // Script AI attaches on the first world tick in prod
    // (`update_creature_ai`); tests attach it directly.
    map.ensure_ai(demetria);
    map.creature_script_movement_inform(demetria, 0);
    let members = map.creature_group_members(demetria);
    assert_eq!(members.len(), 9);
    assert_eq!(group_options(&map, demetria), OPTION_ESCORT_FORMATION);
    for member in &members {
        assert_eq!(map.creature_group_leader_low(*member), Some(DEMETRIA_LOW));
    }
    // Every summoned trooper is in the ring: no strays.
    let mut troopers: Vec<mangos_guid::ObjectGuid> = map
        .creatures
        .iter()
        .filter(|(_, c)| c.info.entry == ENTRY_TROOPER)
        .map(|(guid, _)| *guid)
        .collect();
    troopers.sort();
    let mut members_sorted = members;
    members_sorted.sort();
    assert_eq!(troopers, members_sorted);
}

/// Didier death-inform (`eastern_plaguelands.cpp:1759-1767` + `:1795`,
/// `CreatureGroup::OnMemberDied` inform arms): the mule's death latches
/// `mule_died` on Didier, so reaching home despawns the group and flips
/// the gossip menu. Without the inform flags the latch never arms.
#[test]
fn didier_death_inform_sets_latch() {
    let mut map = setup(&[group_row(
        52_001,
        52_002,
        OPTION_INFORM_LEADER_ON_MEMBER_DIED | OPTION_INFORM_MEMBERS_ON_ANY_DIED,
    )]);
    let didier = map
        .spawn_creature(52_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    // Script AI attaches on the first world tick in prod
    // (`update_creature_ai`); tests attach it directly.
    map.ensure_ai(didier);
    let mule = map
        .spawn_creature(52_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    map.creature_script_just_died(mule, None);
    assert!(map.creatures.contains_key(&mule));
    map.creature_script_just_reached_home(didier);
    // The latch fires the oracle arm: the group despawns (members via
    // the fan-out, Didier via its own `DespawnOrUnsummon(90s)`) with
    // respawns pending. Gossip 7168 rides the same branch but the
    // despawned Didier no longer exposes it, so presence + respawn
    // state are the observables.
    assert!(!map.creatures.contains_key(&mule));
    assert!(!map.creatures.contains_key(&didier));
    assert!(map.respawns_due.contains_key(&mule));
    assert!(map.respawns_due.contains_key(&didier));
}

/// Inform-flag gating: the same deaths without `INFORM_*` flags leave
/// the latch down and the group standing.
#[test]
fn didier_death_inform_flag_gated() {
    let mut map = setup(&[group_row(
        52_001,
        52_002,
        OPTION_FORMATION_MOVE | OPTION_AGGRO_TOGETHER,
    )]);
    let didier = map
        .spawn_creature(52_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    // Script AI attaches on the first world tick in prod
    // (`update_creature_ai`); tests attach it directly.
    map.ensure_ai(didier);
    let mule = map
        .spawn_creature(52_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    map.creature_script_just_died(mule, None);
    map.creature_script_just_reached_home(didier);
    assert!(map.creatures.contains_key(&mule));
    assert_ne!(
        map.creatures
            .get(&didier)
            .map_or(7168, |c| c.gossip_menu_id),
        7168
    );
}

/// Didier escort fan-out (`eastern_plaguelands.cpp:1803-1812`): damage
/// flips the group aggressive, not just Didier.
#[test]
fn didier_enable_combat_fanout() {
    let mut map = setup(&[group_row(52_001, 52_002, OPTION_ESCORT_FORMATION)]);
    let didier = map
        .spawn_creature(52_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    // Script AI attaches on the first world tick in prod
    // (`update_creature_ai`); tests attach it directly.
    map.ensure_ai(didier);
    let mule = map
        .spawn_creature(52_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let foe = map
        .spawn_creature(52_003, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    map.unit_set_react_state(didier, REACT_PASSIVE);
    map.unit_set_react_state(mule, REACT_PASSIVE);
    let mut damage = 10u32;
    map.creature_script_damage_taken(didier, foe, &mut damage);
    assert_eq!(map.react_state_of(mule), REACT_AGGRESSIVE);
}

/// Vectus/Marduke delink on last-student death
/// (`boss_vectus.cpp:264-281`): both leave their shared group while the
/// student despawns.
#[test]
fn vectus_marduke_delink_on_last_student_death() {
    let mut map = setup_scholomance(&[
        group_row(53_001, 53_002, OPTION_AGGRO_TOGETHER),
        group_row(53_001, 53_003, OPTION_AGGRO_TOGETHER),
    ]);
    let vectus = map
        .spawn_creature(53_001, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let marduke = map
        .spawn_creature(53_002, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    let student = map
        .spawn_creature(53_003, &RespawnTimes::default())
        .expect("fixture spawn materializes");
    // Script AI attaches on the first world tick in prod
    // (`update_creature_ai`); tests attach it directly.
    map.ensure_ai(student);
    assert_eq!(map.instance_get_data64(SCH_DATA_VECTUS), Some(vectus));
    assert_eq!(map.instance_get_data64(SCH_DATA_MARDUKE), Some(marduke));
    assert_eq!(map.creature_group_leader_low(vectus), Some(53_001));
    // Transform then kill the only student in range.
    map.creature_script_spell_hit(student, vectus, SPELL_STUDENT_TRANSFORM);
    map.creature_script_just_died(student, None);
    assert!(!map.creatures.contains_key(&student));
    assert_eq!(map.creature_group_leader_low(vectus), None);
    assert_eq!(map.creature_group_leader_low(marduke), None);
}
