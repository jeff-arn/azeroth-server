//! S10 quest DB-script command tests: `QUEST_EXPLORED` (7),
//! `KILL_CREDIT` (8), `FAIL_QUEST` (70), and `QUEST_CREDIT` (83)
//! through the real `script_command_start_direct` dispatch.
//! Oracle: `ScriptCommands.cpp` quest arms, `Player.cpp`
//! `GroupEventHappens` / `TalkedToCreature` /
//! `RewardPlayerAndGroupAtEvent`. No DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::corpse::{Corpse, CorpseAppearance, CorpseType};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::update_field_table::offsets;
use mangos_scripts_engine::{SF_GENERAL_ABORT_ON_FAILURE, ScriptInfo, command};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

const KILL_QUEST: u32 = 10_001;
const TALK_QUEST: u32 = 10_002;
const EXPLORE_QUEST: u32 = 10_003;
const KILL_ENTRY: u32 = 11_001;
const TALK_ENTRY: u32 = 11_002;
/// `QUEST_SPECIAL_FLAG_EXPLORATION_OR_EVENT` (`QuestDef.h:174`).
const EXPLORATION_FLAG: u32 = 0x002;
const TALK_SPAWN_LOW: u32 = 200_001;
const HOME_X: f32 = -8948.0;
const HOME_Y: f32 = -130.0;
const HOME_Z: f32 = 83.5;

fn test_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 1),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 14,
                position_x: HOME_X,
                position_y: HOME_Y,
                position_z: HOME_Z,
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
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S10{guid}"),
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
            position_x: HOME_X,
            position_y: HOME_Y,
            position_z: HOME_Z,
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

fn materialize(guid: u32, infos: &PlayerInfos) -> Player {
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

#[allow(clippy::cast_possible_wrap)] // test entry ids are small
fn quest_template(quest: u32, req_id: u32, req_count: u32, special_flags: u32) -> QuestTemplate {
    QuestTemplate {
        entry: quest,
        method: 2,
        special_flags,
        req_creature_or_go_ids: [req_id as i32, 0, 0, 0],
        req_creature_or_go_counts: [req_count, 0, 0, 0],
        ..Default::default()
    }
}

fn s10_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: TALK_ENTRY,
        name: "S10talk".into(),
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
    let mut spawn = CreatureSpawn::default();
    spawn.creature_id[0] = TALK_ENTRY;
    spawn.spawntimesecsmin = 3600;
    spawn.spawntimesecsmax = 3600;
    spawn.position = WorldLocation {
        map_id: 0,
        x: HOME_X,
        y: HOME_Y,
        z: HOME_Z,
        o: 0.0,
    };
    stores.spawns = SpawnData::from_creatures_for_tests(vec![(TALK_SPAWN_LOW, spawn)]);
    stores.quest_templates = QuestTemplates::from_entries(vec![
        quest_template(KILL_QUEST, KILL_ENTRY, 1, 0),
        quest_template(TALK_QUEST, TALK_ENTRY, 2, 0),
        quest_template(EXPLORE_QUEST, TALK_ENTRY, 1, EXPLORATION_FLAG),
    ]);
    stores
}

fn mk_info(cmd: u32, d: [u32; 4], abort: bool) -> ScriptInfo {
    ScriptInfo {
        id: 900_001,
        delay: 0,
        command: cmd,
        condition_id: 0,
        datalong: d,
        data_flags: if abort {
            SF_GENERAL_ABORT_ON_FAILURE
        } else {
            0
        },
        dataint: [0; 4],
        target_type: 0,
        target_param1: 0,
        target_param2: 0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        o: 0.0,
    }
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
    mate: ObjectGuid,
    talker: ObjectGuid,
}

fn setup() -> Fixture {
    setup_on_stores(s10_stores())
}

/// Raid-map variant: map 0 reads as a raid, so group credit
/// ignores distance (`IsWithinLootXPDist` raid arm).
fn setup_raid() -> Fixture {
    let mut stores = s10_stores();
    stores.maps = MapStore::from_entries_for_tests(vec![MapEntry {
        id: 0,
        parent: 0,
        map_type: map_type::RAID,
        linked_zone: 0,
        max_players: 40,
        reset_delay: 0,
        ghost_entrance_map: 0,
        ghost_entrance_x: 0.0,
        ghost_entrance_y: 0.0,
        name: "S10raid".into(),
        script_name: String::new(),
    }]);
    setup_on_stores(stores)
}

fn setup_on_stores(stores: WorldStores) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(stores);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(10),
    );
    let player = materialize(71, &infos).unit.guid();
    let mate = materialize(72, &infos).unit.guid();
    for p in [materialize(71, &infos), materialize(72, &infos)] {
        map.add_player(p, &RespawnTimes::default(), 1_800_000_000, 0);
    }
    let talker = map
        .spawn_creature(TALK_SPAWN_LOW, &RespawnTimes::default())
        .expect("talk spawn");
    let _ = map.drain_events();
    Fixture {
        map,
        player,
        mate,
        talker,
    }
}

fn set_quest(map: &mut Map, player: ObjectGuid, quest: u32) {
    // Incomplete row plus the first free log slot (quest-accept
    // subset: `AreaExploredOrEventHappens` and `FailQuest` only
    // act on slotted quests).
    let slot = {
        let entry = map.players.get(&player).expect("player");
        (0..20u16).find(|&s| {
            entry
                .player
                .unit
                .world
                .object
                .values()
                .get_u32(offsets::PLAYER_QUEST_LOG_1_1 + s * 3)
                == 0
        })
    };
    let entry = map.players.get_mut(&player).expect("player");
    entry.player.set_quest_status(quest, 3);
    if let Some(slot) = slot {
        entry.player.set_quest_slot(slot, quest, 0);
    }
}

fn mob_count(map: &Map, player: ObjectGuid, quest: u32) -> u32 {
    map.players
        .get(&player)
        .expect("player")
        .player
        .quest_row(quest)
        .expect("row")
        .mob_count[0]
}

fn quest_status(map: &Map, player: ObjectGuid, quest: u32) -> i32 {
    map.players
        .get(&player)
        .expect("player")
        .player
        .quest_status(quest)
}

fn explored(map: &Map, player: ObjectGuid, quest: u32) -> u8 {
    map.players
        .get(&player)
        .expect("player")
        .player
        .quest_row(quest)
        .expect("row")
        .explored
}

/// Decoded `SMSG_QUESTUPDATE_ADD_KILL` bodies toward `to`:
/// (quest, entry, count, req, guid).
fn kill_packets(events: &[MapEvent], to: ObjectGuid) -> Vec<(u32, u32, u32, u32, u64)> {
    events
        .iter()
        .filter_map(|e| match e {
            MapEvent::Packet { to: dest, packet }
                if *dest == to && packet.opcode() == opcode_id::SMSG_QUESTUPDATE_ADD_KILL =>
            {
                let body = packet.body();
                if body.len() >= 24 {
                    let u =
                        |o: usize| u32::from_le_bytes(body[o..o + 4].try_into().unwrap_or([0; 4]));
                    let g = u64::from_le_bytes(body[16..24].try_into().unwrap_or([0; 8]));
                    Some((u(0), u(4), u(8), u(12), g))
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

fn has_opcode(events: &[MapEvent], to: ObjectGuid, opcode: u16) -> bool {
    events.iter().any(|e| match e {
        MapEvent::Packet { to: dest, packet } => *dest == to && packet.opcode() == opcode,
        _ => false,
    })
}

/// `QUEST_EXPLORED` solo credit through dispatch: target player,
/// no world object, zero distance.
#[test]
fn quest_explored_solo_credit_via_dispatch() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, KILL_QUEST);
    let info = mk_info(command::QUEST_EXPLORED, [KILL_QUEST, 0, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!aborted);
    assert_eq!(explored(&fx.map, fx.player, KILL_QUEST), 1);
    let events = fx.map.drain_events();
    assert!(has_opcode(
        &events,
        fx.player,
        opcode_id::SMSG_QUESTUPDATE_COMPLETE
    ));
}

/// `QUEST_EXPLORED` solo fail: world object out of range fails
/// the quest instead of crediting.
#[test]
fn quest_explored_distance_fail() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, KILL_QUEST);
    fx.map.relocate_unit(
        fx.player,
        Position {
            x: HOME_X + 500.0,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        },
    );
    let info = mk_info(command::QUEST_EXPLORED, [KILL_QUEST, 10, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), Some(fx.player));
    assert!(!aborted);
    assert_eq!(explored(&fx.map, fx.player, KILL_QUEST), 0);
    assert_eq!(quest_status(&fx.map, fx.player, KILL_QUEST), 2);
    let events = fx.map.drain_events();
    assert!(has_opcode(
        &events,
        fx.player,
        opcode_id::SMSG_QUESTUPDATE_FAILED
    ));
}

/// `QUEST_EXPLORED` group arm: the member in range credits, the
/// member out of range fails (no alive/ghost gate).
#[test]
fn quest_explored_group_mixed_credit_and_fail() {
    let mut fx = setup();
    for p in [fx.player, fx.mate] {
        set_quest(&mut fx.map, p, KILL_QUEST);
        fx.map.players.get_mut(&p).expect("player").player.group_id = Some(1);
    }
    fx.map.relocate_unit(
        fx.mate,
        Position {
            x: HOME_X + 500.0,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        },
    );
    let info = mk_info(command::QUEST_EXPLORED, [KILL_QUEST, 10, 1, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), Some(fx.player));
    assert!(!aborted);
    assert_eq!(explored(&fx.map, fx.player, KILL_QUEST), 1);
    assert_eq!(quest_status(&fx.map, fx.mate, KILL_QUEST), 2);
}

/// `KILL_CREDIT` solo arm through dispatch: one capped increment
/// plus the `ADD_KILL` packet carrying an empty guid.
#[test]
fn kill_credit_solo_via_dispatch() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, KILL_QUEST);
    let info = mk_info(command::KILL_CREDIT, [KILL_ENTRY, 0, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!aborted);
    assert_eq!(mob_count(&fx.map, fx.player, KILL_QUEST), 1);
    let events = fx.map.drain_events();
    let kills = kill_packets(&events, fx.player);
    assert_eq!(kills.len(), 1);
    assert_eq!(kills[0], (KILL_QUEST, KILL_ENTRY, 1, 1, 0));
}

/// `KILL_CREDIT` group arm: both members in range credit; the
/// member out of range does not.
#[test]
fn kill_credit_group_fanout_and_range() {
    let mut fx = setup();
    for p in [fx.player, fx.mate] {
        set_quest(&mut fx.map, p, KILL_QUEST);
        fx.map.players.get_mut(&p).expect("player").player.group_id = Some(1);
    }
    fx.map.relocate_unit(
        fx.mate,
        Position {
            x: HOME_X + 500.0,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        },
    );
    let info = mk_info(command::KILL_CREDIT, [KILL_ENTRY, 1, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!aborted);
    assert_eq!(mob_count(&fx.map, fx.player, KILL_QUEST), 1);
    assert_eq!(mob_count(&fx.map, fx.mate, KILL_QUEST), 0);
}

/// `KILL_CREDIT` group arm credits a dead member through the
/// corpse position when the corpse is in range and the body is
/// not released (no ghost flag).
#[test]
fn kill_credit_group_corpse_range() {
    let mut fx = setup();
    for p in [fx.player, fx.mate] {
        set_quest(&mut fx.map, p, KILL_QUEST);
        fx.map.players.get_mut(&p).expect("player").player.group_id = Some(1);
    }
    // Mate dies far away; their corpse stays near the player.
    fx.map.relocate_unit(
        fx.mate,
        Position {
            x: HOME_X + 500.0,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        },
    );
    {
        let entry = fx.map.players.get_mut(&fx.mate).expect("player");
        entry.player.unit.death_state = DeathState::Dead;
    }
    let corpse = Corpse::create(
        900_001,
        0,
        0,
        fx.mate,
        CorpseType::ResurrectablePvE,
        Position {
            x: HOME_X,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        },
        &CorpseAppearance::default(),
        1_800_000_000,
    );
    fx.map.add_corpse(corpse);
    let info = mk_info(command::KILL_CREDIT, [KILL_ENTRY, 1, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!aborted);
    assert_eq!(mob_count(&fx.map, fx.mate, KILL_QUEST), 1);
}

/// `KILL_CREDIT` group arm skips a released ghost even with the
/// corpse in range.
#[test]
fn kill_credit_group_released_ghost_skipped() {
    let mut fx = setup();
    for p in [fx.player, fx.mate] {
        set_quest(&mut fx.map, p, KILL_QUEST);
        fx.map.players.get_mut(&p).expect("player").player.group_id = Some(1);
    }
    {
        let entry = fx.map.players.get_mut(&fx.mate).expect("player");
        entry.player.unit.death_state = DeathState::Dead;
        let values = entry.player.unit.world.object.values_mut();
        let flags = values.get_u32(offsets::PLAYER_FLAGS);
        values.set_u32(offsets::PLAYER_FLAGS, flags | 0x0000_0010);
    }
    let corpse = Corpse::create(
        900_002,
        0,
        0,
        fx.mate,
        CorpseType::ResurrectablePvE,
        Position {
            x: HOME_X,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        },
        &CorpseAppearance::default(),
        1_800_000_000,
    );
    fx.map.add_corpse(corpse);
    let info = mk_info(command::KILL_CREDIT, [KILL_ENTRY, 1, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!aborted);
    assert_eq!(mob_count(&fx.map, fx.mate, KILL_QUEST), 0);
    // The live player still credits.
    assert_eq!(mob_count(&fx.map, fx.player, KILL_QUEST), 1);
}

/// `KILL_CREDIT` group arm on a raid map credits the member
/// out of range (raid-wide `IsWithinLootXPDist` arm).
#[test]
fn kill_credit_group_raid_ignores_distance() {
    let mut fx = setup_raid();
    for p in [fx.player, fx.mate] {
        set_quest(&mut fx.map, p, KILL_QUEST);
        fx.map.players.get_mut(&p).expect("player").player.group_id = Some(1);
    }
    fx.map.relocate_unit(
        fx.mate,
        Position {
            x: HOME_X + 500.0,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        },
    );
    let info = mk_info(command::KILL_CREDIT, [KILL_ENTRY, 1, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!aborted);
    assert_eq!(mob_count(&fx.map, fx.player, KILL_QUEST), 1);
    assert_eq!(mob_count(&fx.map, fx.mate, KILL_QUEST), 1);
}

/// A capped credit still runs the completion check
/// (`KilledMonsterCredit` tail): with the explore objective filled
/// by another path, re-crediting the capped creature objective
/// completes the quest without a second `ADD_KILL`.
#[test]
fn kill_credit_capped_still_checks_completion() {
    const CAPPED_QUEST: u32 = 10_004;
    {
        let mut fx_stores = s10_stores();
        let capped = quest_template(CAPPED_QUEST, KILL_ENTRY, 1, EXPLORATION_FLAG);
        let mut templates = vec![
            quest_template(KILL_QUEST, KILL_ENTRY, 1, 0),
            quest_template(TALK_QUEST, TALK_ENTRY, 2, 0),
            quest_template(EXPLORE_QUEST, TALK_ENTRY, 1, EXPLORATION_FLAG),
            capped,
        ];
        fx_stores.quest_templates = QuestTemplates::from_entries(templates.drain(..));
        let mut fx = setup_on_stores(fx_stores);
        set_quest(&mut fx.map, fx.player, CAPPED_QUEST);
        let info = mk_info(command::KILL_CREDIT, [KILL_ENTRY, 0, 0, 0], false);
        let aborted = fx
            .map
            .script_command_start_direct(&info, None, Some(fx.player));
        assert!(!aborted);
        assert_eq!(mob_count(&fx.map, fx.player, CAPPED_QUEST), 1);
        // Explore objective arrives through another path.
        fx.map
            .players
            .get_mut(&fx.player)
            .expect("player")
            .player
            .quest_row_or_insert(CAPPED_QUEST)
            .explored = 1;
        let _ = fx.map.drain_events();
        // Capped re-credit: no new ADD_KILL, but the quest completes.
        let aborted = fx
            .map
            .script_command_start_direct(&info, None, Some(fx.player));
        assert!(!aborted);
        let events = fx.map.drain_events();
        assert!(kill_packets(&events, fx.player).is_empty());
        assert!(has_opcode(
            &events,
            fx.player,
            opcode_id::SMSG_QUESTUPDATE_COMPLETE
        ));
        assert_eq!(quest_status(&fx.map, fx.player, CAPPED_QUEST), 1);
    }
}

/// `KILL_CREDIT` with no player on either side aborts when the
/// abort flag is set and changes nothing.
#[test]
fn kill_credit_no_player_aborts() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, KILL_QUEST);
    let info = mk_info(command::KILL_CREDIT, [KILL_ENTRY, 0, 0, 0], true);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), None);
    assert!(aborted);
    assert_eq!(mob_count(&fx.map, fx.player, KILL_QUEST), 0);
}

/// `FAIL_QUEST` through dispatch fails the incomplete quest for
/// every grouped member regardless of distance.
#[test]
fn fail_quest_group_via_dispatch() {
    let mut fx = setup();
    for p in [fx.player, fx.mate] {
        set_quest(&mut fx.map, p, KILL_QUEST);
        fx.map.players.get_mut(&p).expect("player").player.group_id = Some(1);
    }
    fx.map.relocate_unit(
        fx.mate,
        Position {
            x: HOME_X + 500.0,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        },
    );
    let info = mk_info(command::FAIL_QUEST, [KILL_QUEST, 0, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(!aborted);
    assert_eq!(quest_status(&fx.map, fx.player, KILL_QUEST), 2);
    assert_eq!(quest_status(&fx.map, fx.mate, KILL_QUEST), 2);
}

/// `QUEST_CREDIT` through dispatch: talk credit increments the
/// capped counter and the packet carries the talker's guid.
#[test]
fn quest_credit_talk_via_dispatch() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, TALK_QUEST);
    let info = mk_info(command::QUEST_CREDIT, [0, 0, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), Some(fx.player));
    assert!(!aborted);
    assert_eq!(mob_count(&fx.map, fx.player, TALK_QUEST), 1);
    let events = fx.map.drain_events();
    let kills = kill_packets(&events, fx.player);
    assert_eq!(kills.len(), 1);
    assert_eq!(kills[0].0, TALK_QUEST);
    assert_eq!(kills[0].1, TALK_ENTRY);
    assert_eq!(kills[0].4, fx.talker.raw());
    // Second talk reaches the required count of 2; a third caps.
    for _ in 0..2 {
        let aborted = fx
            .map
            .script_command_start_direct(&info, Some(fx.talker), Some(fx.player));
        assert!(!aborted);
    }
    assert_eq!(mob_count(&fx.map, fx.player, TALK_QUEST), 2);
}

/// `QUEST_CREDIT` skips exploration/event quests while the
/// normal talk quest with the same entry credits: same entry,
/// different treatment.
#[test]
fn quest_credit_skips_exploration_quest() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, TALK_QUEST);
    set_quest(&mut fx.map, fx.player, EXPLORE_QUEST);
    let info = mk_info(command::QUEST_CREDIT, [0, 0, 0, 0], false);
    let aborted = fx
        .map
        .script_command_start_direct(&info, Some(fx.talker), Some(fx.player));
    assert!(!aborted);
    assert_eq!(mob_count(&fx.map, fx.player, TALK_QUEST), 1);
    assert_eq!(mob_count(&fx.map, fx.player, EXPLORE_QUEST), 0);
}

/// `QUEST_CREDIT` with no world object aborts and credits nothing.
#[test]
fn quest_credit_no_world_object_aborts() {
    let mut fx = setup();
    set_quest(&mut fx.map, fx.player, TALK_QUEST);
    let info = mk_info(command::QUEST_CREDIT, [0, 0, 0, 0], true);
    let aborted = fx
        .map
        .script_command_start_direct(&info, None, Some(fx.player));
    assert!(aborted);
    assert_eq!(mob_count(&fx.map, fx.player, TALK_QUEST), 0);
}
