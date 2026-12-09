//! S12 GO entity + instance trigger tests: the D14 type-constant
//! correction (`DoRespawnGameObject` exclusion set), the D33
//! trigger store (scripted map-event read, Gothik trigger
//! collection/classification/summon points, gnomeregan red-rocket
//! and charge respawns), and the D55/S8b GO-arm remainders
//! (dusty-rug reward arming, kindal cage opening, snufflenose
//! search/uncover, GO script-target search + dest fallback).
//! Oracle references are the per-test cites; no DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{cast_result, target};
use mangos_spells::entry::SpellEntry;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureSpawn, GameObjectSpawn, SpawnData, WorldLocation};
use mangos_world_data::spell_script_target::{SpellScriptTargetEntry, SpellScriptTargets};

use crate::WorldRng;
use crate::content::InstanceState;
use crate::map::{Map, MapConfig};
use crate::spells::CastTarget;
use crate::stores::WorldStores;

const HOME: (f32, f32, f32) = (-8_948.0, -130.0, 83.5);

const GO_DOOR: u32 = 100_001;
const GO_BUTTON: u32 = 100_002;
const GO_QUESTGIVER: u32 = 100_003;
const GO_TRAP: u32 = 100_004;
const GO_CHEST: u32 = 100_005;
const GO_FISHINGNODE: u32 = 100_006;
const GO_RUG: u32 = 1_727;
const GO_KEG: u32 = 1_729;
const GO_TUBER: u32 = 20_920;
const GO_CAGE: u32 = 143_979;
const GO_COMBAT_GATE: u32 = 181_170;
const GO_RED_ROCKET: u32 = 103_820;

const NPC_GOTHIK: u32 = 16_060;
const NPC_SUB_BOSS_TRIGGER: u32 = 16_137;
const NPC_GOPHER: u32 = 4_781;
const NPC_SPRITE_DARTER: u32 = 7_997;
/// Stand-in entry (the oracle binds by script name
/// `npc_kindal_moonweaver`; the entry value is test-local).
const NPC_KINDAL: u32 = 3_618;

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

fn go_info(entry: u32, go_type: u32, script: &str, flags: u32) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type,
        display_id: 100,
        name: format!("S12GO{entry}"),
        script_name: script.into(),
        flags,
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

fn go_spawn(low: u32, entry: u32, at: (f32, f32, f32)) -> (u32, GameObjectSpawn) {
    (
        low,
        GameObjectSpawn {
            id: entry,
            spawntimesecsmin: 3600,
            spawntimesecsmax: 3600,
            position: WorldLocation {
                map_id: 0,
                x: at.0,
                y: at.1,
                z: at.2,
                o: 0.0,
            },
            ..Default::default()
        },
    )
}

#[allow(clippy::too_many_lines)] // one store row per covered arm
fn s12_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        creature_info(NPC_GOTHIK, ""),
        creature_info(NPC_SUB_BOSS_TRIGGER, ""),
        creature_info(NPC_GOPHER, "npc_snufflenose_gopher"),
        creature_info(NPC_SPRITE_DARTER, "npc_captured_sprite_darter"),
        creature_info(NPC_KINDAL, "npc_kindal_moonweaver"),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores.spawns = SpawnData::from_creatures_for_tests(vec![
        creature_spawn(300_101, NPC_GOTHIK, HOME),
        creature_spawn(
            300_102,
            NPC_SUB_BOSS_TRIGGER,
            (HOME.0 + 10.0, HOME.1, HOME.2),
        ),
        creature_spawn(
            300_103,
            NPC_SUB_BOSS_TRIGGER,
            (HOME.0 - 10.0, HOME.1, HOME.2 + 10.0),
        ),
        creature_spawn(
            300_104,
            NPC_SUB_BOSS_TRIGGER,
            (HOME.0 - 20.0, HOME.1, HOME.2),
        ),
        creature_spawn(300_105, NPC_GOPHER, HOME),
        creature_spawn(300_106, NPC_SPRITE_DARTER, (HOME.0 + 5.0, HOME.1, HOME.2)),
        creature_spawn(300_107, NPC_KINDAL, HOME),
    ]);
    for (low, spawn) in [
        go_spawn(400_101, GO_DOOR, HOME),
        go_spawn(400_102, GO_BUTTON, HOME),
        go_spawn(400_103, GO_QUESTGIVER, HOME),
        go_spawn(400_104, GO_TRAP, HOME),
        go_spawn(400_105, GO_CHEST, HOME),
        go_spawn(400_106, GO_FISHINGNODE, HOME),
        go_spawn(400_107, GO_RUG, HOME),
        go_spawn(400_108, GO_KEG, (HOME.0 + 3.0, HOME.1, HOME.2)),
        go_spawn(400_109, GO_TUBER, (HOME.0 + 8.0, HOME.1, HOME.2)),
        go_spawn(400_110, GO_CAGE, HOME),
        go_spawn(400_111, GO_COMBAT_GATE, (HOME.0, HOME.1 + 50.0, HOME.2)),
        go_spawn(400_112, GO_RED_ROCKET, HOME),
    ] {
        stores.spawns.insert_gameobject_for_tests(low, spawn);
    }
    // GO types mirror the oracle `GameObjectDefines.h:27-47` values
    // the S12 correction pins (door 0, button 1, questgiver 2,
    // chest 3, trap 6, fishing-node 17, generic 5).
    // GO script-target row for the D37(3) search test (type
    // `GAMEOBJECT` = 0 resolves the tuber entry).
    stores.spell_script_targets = SpellScriptTargets::from_entries_for_tests(vec![(
        9_001,
        SpellScriptTargetEntry {
            target_type: 0,
            target_entry: GO_TUBER,
            condition_id: 0,
            inverse_effect_mask: 0,
        },
    )]);
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![
        go_info(GO_DOOR, 0, "", 0),
        go_info(GO_BUTTON, 1, "", 0),
        go_info(GO_QUESTGIVER, 2, "", 0),
        go_info(GO_TRAP, 6, "", 0),
        go_info(GO_CHEST, 3, "", 0),
        go_info(GO_FISHINGNODE, 17, "", 0),
        go_info(GO_RUG, 5, "go_dusty_rug", 0),
        go_info(GO_KEG, 5, "", 0),
        // Tuber spawns flagged INTERACT_COND, as the uncover
        // arm expects (`razorfen_kraul.cpp:255-272`).
        go_info(GO_TUBER, 5, "", 0x04),
        go_info(GO_CAGE, 0, "", 0),
        go_info(GO_COMBAT_GATE, 0, "", 0),
        go_info(GO_RED_ROCKET, 5, "", 0),
    ]);
    stores
}

fn setup() -> Map {
    Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(s12_stores()),
        WorldRng::from_seed(12),
    )
}

fn player_infos() -> mangos_world_data::player_info::PlayerInfos {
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
                position_x: HOME.0,
                position_y: HOME.1,
                position_z: HOME.2,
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
fn player_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S12{guid}"),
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
            position_x: HOME.0,
            position_y: HOME.1,
            position_z: HOME.2,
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
        inventory: Vec::<InventoryRow>::new(),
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

fn materialize_player(guid: u32, infos: &mangos_world_data::player_info::PlayerInfos) -> Player {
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
    Player::materialize(player_load(guid), &inputs).expect("materialize")
}

fn spawn_go(map: &mut Map, low: u32) -> ObjectGuid {
    map.spawn_gameobject(low, &RespawnTimes::default())
        .expect("GO spawn")
}

fn is_up(map: &Map, guid: ObjectGuid) -> bool {
    map.gameobjects
        .get(&guid)
        .is_some_and(mangos_entities::gameobject::GameObject::is_spawned)
}

/// D14: `DoRespawnGameObject` (`ScriptedInstance.cpp:31-44`)
/// excludes only fishing-node/door/button/trap. Doors (0) and
/// buttons (1) — not 1/2 — skip; questgivers (2) arm.
#[test]
fn do_respawn_excludes_oracle_set_only() {
    let mut map = setup();
    let door = spawn_go(&mut map, 400_101);
    let button = spawn_go(&mut map, 400_102);
    let giver = spawn_go(&mut map, 400_103);
    let trap = spawn_go(&mut map, 400_104);
    let chest = spawn_go(&mut map, 400_105);
    let node = spawn_go(&mut map, 400_106);
    // Static-spawned GOs with an armed timer read as not spawned.
    for go in [door, button, giver, trap, chest, node] {
        map.set_gameobject_respawn_time(go, 60);
        assert!(!is_up(&map, go));
    }
    for go in [door, button, giver, trap, chest, node] {
        map.do_respawn_gameobject(go, 3_600);
    }
    // Excluded: timer untouched (still the 60 s arm).
    for go in [door, button, trap, node] {
        assert!(map.gameobjects[&go].respawn_delay_time != 0);
        assert!(!is_up(&map, go));
    }
    // Included (questgiver 2, chest 3): re-armed to HOUR.
    for go in [giver, chest] {
        assert_eq!(
            map.gameobjects[&go].respawn_time,
            map.now_unix + 3_600,
            "GO type {} must re-arm",
            map.gameobjects[&go].info.go_type
        );
    }
}

/// D33: `spell_purify_and_place_food` (`spell_item.cpp:577-589`)
/// refuses with `NOT_READY` while scripted map-event 3938 runs.
#[test]
fn purify_check_cast_gates_on_map_event() {
    use crate::content::IN_PROGRESS;
    let _ = IN_PROGRESS;
    let mut map = setup();
    let spell = SpellEntry {
        id: 16072,
        script_name: "spell_purify_and_place_food".into(),
        ..Default::default()
    };
    let caster = ObjectGuid::EMPTY;
    assert_eq!(
        map.spell_script_on_check_cast(caster, &spell, CastTarget::Unit(caster)),
        None
    );
    assert!(map.start_scripted_event(3_938, None, None, 60, 0, 0, 0, 0));
    assert_eq!(
        map.spell_script_on_check_cast(caster, &spell, CastTarget::Unit(caster)),
        Some(cast_result::FAILED_NOT_READY)
    );
}

/// D33: Gothik trigger store (`instance_naxxramas.cpp:390-393`,
/// `1118-1185`): triggers register only while Gothik is not
/// `IN_PROGRESS`; `SetGothTriggers` classifies high anchors vs low
/// summon points against Gothik and the combat gate; summon points
/// come back nearest-first on the requested side.
#[test]
fn gothik_triggers_classify_by_gate_and_height() {
    use crate::content::{DONE, IN_PROGRESS, NAX_TYPE_GOTHIK};
    let mut map = setup();
    map.instance = Some(InstanceState::for_script("instance_naxxramas").unwrap());
    let gothik = map
        .spawn_creature(300_101, &RespawnTimes::default())
        .expect("gothik");
    // Gate sits at HOME.y + 50, so triggers at HOME.y read
    // right-side; the low-left one at y + 100 reads left.
    let low_right = map
        .spawn_creature(300_102, &RespawnTimes::default())
        .expect("low trigger");
    let high_right = map
        .spawn_creature(300_103, &RespawnTimes::default())
        .expect("high trigger");
    let low_left = map
        .spawn_creature(300_104, &RespawnTimes::default())
        .expect("low trigger 2");
    // Anchors sit within 5 below Gothik (`GetPositionZ() - 5 <= z`);
    // summon points are the pit triggers below that band.
    map.relocate_unit(
        low_right,
        Position::new(HOME.0 + 10.0, HOME.1, HOME.2 - 10.0, 0.0),
    );
    map.relocate_unit(
        high_right,
        Position::new(HOME.0 - 10.0, HOME.1, HOME.2, 0.0),
    );
    map.relocate_unit(
        low_left,
        Position::new(HOME.0 - 20.0, HOME.1 + 100.0, HOME.2 - 10.0, 0.0),
    );
    // Combat gate first: side classification reads it, and a
    // missing gate reads true (oracle null check).
    let gate = map
        .spawn_gameobject(400_111, &RespawnTimes::default())
        .expect("gate");
    // Registration happened at spawn (encounter NOT_STARTED).
    map.set_goth_triggers();
    let points = map.goth_summon_point_creatures(true);
    assert_eq!(points.len(), 1, "only the low right-side trigger summons");
    assert_eq!(points[0], low_right);
    let anchors_right = map.goth_closest_anchor(low_right, true);
    assert_eq!(anchors_right, Some(high_right));
    assert_eq!(map.goth_closest_anchor(low_left, false), None);
    assert!(map.is_in_right_side_goth_area(low_right));
    assert!(!map.is_in_right_side_goth_area(low_left));
    // Combat-gate write: `OpenTheGate` drives the stored gate ACTIVE.
    map.instance_set_data(NAX_TYPE_GOTHIK, IN_PROGRESS);
    assert_eq!(map.instance_get_data(NAX_TYPE_GOTHIK), Some(IN_PROGRESS));
    map.gothik_open_the_gate(gothik);
    assert_eq!(
        map.object_get_field(gate, offsets::GAMEOBJECT_STATE),
        0,
        "combat gate goes ACTIVE"
    );
    let _ = DONE;
}

/// D33: gnomeregan `TYPE_GRUBBIS/DONE`
/// (`instance_gnomeregan.cpp:126-131`): every registered red
/// rocket re-arms for HOUR.
#[test]
fn gnomeregan_done_respawns_red_rockets() {
    use crate::content::{DONE, GNO_TYPE_GRUBBIS};
    let mut map = setup();
    map.instance = Some(InstanceState::for_script("instance_gnomeregan").unwrap());
    let rocket = map
        .spawn_gameobject(400_112, &RespawnTimes::default())
        .expect("rocket");
    // Static-spawned rocket with an armed timer reads as not spawned.
    map.set_gameobject_respawn_time(rocket, 60);
    assert!(!is_up(&map, rocket));
    map.instance_set_data(GNO_TYPE_GRUBBIS, DONE);
    assert_eq!(map.gameobjects[&rocket].respawn_time, map.now_unix + 3_600);
}

/// D55: `QuestRewarded_go_dusty_rug`
/// (`hillsbrad_foothills.cpp:145-150`) always handles and arms the
/// rug step-machine; the keg gets its 120 s respawn.
#[test]
fn dusty_rug_reward_arms_keg_respawn() {
    let mut map = setup();
    let rug = map
        .spawn_gameobject(400_107, &RespawnTimes::default())
        .expect("rug");
    let keg = map
        .spawn_gameobject(400_108, &RespawnTimes::default())
        .expect("keg");
    assert!(is_up(&map, keg));
    let handled = map.go_quest_script_on_rewarded(ObjectGuid::EMPTY, rug, 1_045);
    assert!(handled);
    assert!(!is_up(&map, keg), "keg respawn armed by StartEvent");
}

/// D55: `BeginEvent` (`feralas.cpp:766-795`): the closest cage
/// door (143979) in 100.0 goes `READY`.
#[test]
fn kindal_begin_event_opens_cage() {
    let mut map = setup();
    let cage = map
        .spawn_gameobject(400_110, &RespawnTimes::default())
        .expect("cage");
    let kindal = map
        .spawn_creature(300_107, &RespawnTimes::default())
        .expect("kindal");
    assert_eq!(map.object_get_field(cage, offsets::GAMEOBJECT_STATE), 0);
    map.kindal_begin_event(kindal);
    assert_eq!(
        map.object_get_field(cage, offsets::GAMEOBJECT_STATE),
        1,
        "cage goes READY"
    );
}

/// S8b narrow converted (S12): the snufflenose search finds the
/// uncovered tuber and arrival uncovers it (respawn 3 min,
/// `INTERACT_COND` cleared, follow unpaused after the timer).
#[test]
fn snufflenose_search_and_uncover() {
    use crate::escort::STATE_FOLLOW_PAUSED;
    let mut map = setup();
    let gopher = map
        .spawn_creature(300_105, &RespawnTimes::default())
        .expect("gopher");
    let tuber = map
        .spawn_gameobject(400_109, &RespawnTimes::default())
        .expect("tuber");
    // Uncovered (despawned) tuber, still flagged: the only valid
    // shape (`razorfen_kraul.cpp:255-272`).
    map.set_gameobject_respawn_time(tuber, 60);
    assert!(!is_up(&map, tuber));
    // A follow must exist for the pause toggle (the ctor owner
    // follow has no Rust trigger; the search itself is AI-local).
    map.follower_start(gopher, gopher, 35, 1_221, 5.0);
    map.follower_set_paused(gopher, true);
    assert!(map.escort_has_state(gopher, STATE_FOLLOW_PAUSED));
    map.snufflenose_do_find_new_tuber(gopher);
    // Arrival uncovers: flag cleared, 3-minute respawn armed.
    map.snufflenose_movement_inform(gopher, 1);
    assert_eq!(
        map.object_get_field(tuber, offsets::GAMEOBJECT_FLAGS) & 0x04,
        0,
        "INTERACT_COND cleared"
    );
    assert!(!is_up(&map, tuber));
    // The 5 s pause timer runs down to the follow unpause.
    map.snufflenose_update(gopher, 5_001);
    assert!(!map.escort_has_state(gopher, STATE_FOLLOW_PAUSED));
}

/// D33: `HasLessPlayersPerSide` (`boss_gothik.cpp:329-365`) splits
/// live players at the stored combat gate (100 yd room, 0.5 gate
/// band); either side under count reads true. No gate counts
/// nobody.
#[test]
fn gothik_side_count_splits_at_gate() {
    let mut map = setup();
    map.instance = Some(InstanceState::for_script("instance_naxxramas").unwrap());
    let gothik = map
        .spawn_creature(300_101, &RespawnTimes::default())
        .expect("gothik");
    // No gate yet: nobody counts.
    assert!(map.gothik_has_less_players_per_side(gothik, 1));
    map.spawn_gameobject(400_111, &RespawnTimes::default())
        .expect("gate");
    let infos = player_infos();
    for p in [
        materialize_player(71, &infos),
        materialize_player(72, &infos),
    ] {
        map.add_player(p, &RespawnTimes::default(), 1_800_000_000, 0);
    }
    // Both at HOME (gate.y - 50): same side.
    let guids: Vec<ObjectGuid> = map.players.keys().copied().collect();
    assert_eq!(guids.len(), 2);
    assert!(map.gothik_has_less_players_per_side(gothik, 1));
    // Move one past the gate (within 100 yd, outside the band):
    // sides split 1/1.
    let other = guids.into_iter().find(|g| g.counter() == 72).unwrap();
    map.relocate_unit(other, Position::new(HOME.0, HOME.1 + 100.0, HOME.2, 0.0));
    assert!(!map.gothik_has_less_players_per_side(gothik, 1));
    assert!(map.gothik_has_less_players_per_side(gothik, 2));
}

/// D37(3): GO `spell_script_target` rows resolve by entry and the
/// 46 dest shape falls back to the GO row when no creature row
/// matches (`Spell.cpp:778-789`).
#[test]
fn script_target_go_search_and_dest_fallback() {
    let mut map = setup();
    let tuber = map
        .spawn_gameobject(400_109, &RespawnTimes::default())
        .expect("tuber");
    let caster = map
        .spawn_creature(300_105, &RespawnTimes::default())
        .expect("caster");
    let found = map.nearest_script_target_go(caster, 9_001, 0, 30.0);
    assert_eq!(found, Some(tuber));
    // Distance gate: the tuber sits 8 yd off, so a 5 yd radius
    // (`INTERACTION_DISTANCE`, the tonk-console arm) misses it.
    assert_eq!(map.nearest_script_target_go(caster, 9_001, 0, 5.0), None);
    let mut spell = SpellEntry {
        id: 9_001,
        ..Default::default()
    };
    spell.effects[0] = mangos_spells::entry::SpellEffectData {
        implicit_target_a: target::LOCATION_SCRIPT_NEAR_CASTER,
        ..Default::default()
    };
    let dest = map.script_near_caster_dest(caster, &spell, 0, 30.0);
    let tuber_pos = map.object_position(tuber).unwrap();
    let dest = dest.expect("GO fallback dest");
    assert!((dest.x - tuber_pos.x).abs() < 0.01);
}
