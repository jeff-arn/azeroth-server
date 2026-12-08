//! S11b quest-end tests: the `quest_end_scripts` store plus the
//! rewarded-hook gate. Covers `scripts_start_quest_end` scheduling and
//! end-to-end execution through `scripts_process`, the Terenthis
//! return-false arms (`darkshore.cpp:855-884`), and the oracle-cited
//! handled/unhandled return of every other `pQuestRewardedNPC` /
//! `pQuestRewardedGO` arm. Oracle references are the per-arm files
//! named on each test plus `ScriptMgr.cpp` (`LoadQuestEndScripts`) and
//! `Player::RewardQuest`. No DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_scripts_engine::{ScriptInfo, command};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::item_prototype::{ItemPrototype, ItemPrototypes};
use mangos_world_data::quest_template::{
    QuestTemplate, QuestTemplateLite, QuestTemplates, QuestTemplatesLite,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{CreatureSpawn, GameObjectSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

const QUEST_END_SCRIPT: u32 = 9101;
const GRANT_ITEM_ID: u32 = 5001;
const TERENTHIS_ENTRY: u32 = 1225;
const TERENTHIS_SPAWN_LOW: u32 = 300_101;
const SENTINEL_ENTRY: u32 = 3694;
const GRIMCLAW_ENTRY: u32 = 3695;
const SIRRA_ENTRY: u32 = 1226;
const SIRRA_SPAWN_LOW: u32 = 300_104;
const STITCHES_ENTRY: u32 = 412;
const HELCULAR_ENTRY: u32 = 2433;
const PLANT_CORRUPTED: u32 = 164_885;
const PLANT_CLEANSED: u32 = 164_881;
const PLANT_SPAWN_LOW: u32 = 300_111;
const GONG_ENTRY: u32 = 180_001;
const GONG_SPAWN_LOW: u32 = 300_112;
const TRAP_ENTRY: u32 = 180_002;
const TRAP_SPAWN_LOW: u32 = 300_113;
const HELCULAR_GO_ENTRY: u32 = 180_003;
const HELCULAR_GO_SPAWN_LOW: u32 = 300_114;
const RUG_GO_ENTRY: u32 = 180_004;
const RUG_GO_SPAWN_LOW: u32 = 300_115;
const HOME_X: f32 = -8948.0;
const HOME_Y: f32 = -130.0;
const HOME_Z: f32 = 83.5;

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
            name: format!("S11b{guid}"),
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
            reset_talents_multiplier: 0,
            reset_talents_time: 0,
            logout_time: 0,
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

fn template(entry: u32, script: &str) -> CreatureInfo {
    CreatureInfo {
        entry,
        name: format!("S11b{entry}"),
        script_name: script.to_string(),
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }
}

fn quest_end_step() -> ScriptInfo {
    ScriptInfo {
        id: QUEST_END_SCRIPT,
        delay: 0,
        command: command::CREATE_ITEM,
        condition_id: 0,
        datalong: [GRANT_ITEM_ID, 3, 0, 0],
        data_flags: 0,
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

#[allow(clippy::too_many_lines)] // one store row per covered family
fn s11b_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(TERENTHIS_ENTRY, "npc_terenthis"),
        template(SENTINEL_ENTRY, ""),
        template(GRIMCLAW_ENTRY, ""),
        template(SIRRA_ENTRY, "npc_sirra_vonindi"),
        template(STITCHES_ENTRY, ""),
        template(HELCULAR_ENTRY, ""),
        template(180_010, "npc_treshala_fallowbrook"),
        template(180_011, "npc_Geologist_Larksbane"),
        template(180_012, "npc_yehkinya"),
        template(180_013, "npc_archmage_tervosh"),
        template(180_014, "npc_witch_doctor_unbagwa"),
        template(180_015, "npc_mistress_nagmara"),
        template(180_016, "npc_rocknot"),
        template(180_017, "npc_knot_thimblejack"),
        template(180_018, "npc_riggle_bassbait"),
        template(180_019, "npc_kwee_peddlefeet"),
        template(180_020, "npc_AQwar_collector"),
        template(180_021, "npc_AV_blood_collector"),
        template(180_022, "npc_AV_troops_chief"),
        template(180_023, "unrelated_script"),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    let spawn_at = |entry: u32, low: u32| {
        let mut spawn = CreatureSpawn::default();
        spawn.creature_id[0] = entry;
        spawn.spawntimesecsmin = 3600;
        spawn.spawntimesecsmax = 3600;
        spawn.position = WorldLocation {
            map_id: 0,
            x: HOME_X,
            y: HOME_Y,
            z: HOME_Z,
            o: 0.0,
        };
        (low, spawn)
    };
    // Note: no creature spawns for Sentinel Selarin or Grimclaw: cell
    // activation on `add_player` materializes every registered spawn, so
    // the absence arms need them absent at setup. The nearby tests build
    // proximity through the oracle's own summon paths instead.
    stores.spawns = SpawnData::from_creatures_for_tests(vec![
        spawn_at(TERENTHIS_ENTRY, TERENTHIS_SPAWN_LOW),
        spawn_at(SIRRA_ENTRY, SIRRA_SPAWN_LOW),
        spawn_at(180_010, 300_120),
        spawn_at(180_011, 300_121),
        spawn_at(180_012, 300_122),
        spawn_at(180_013, 300_123),
        spawn_at(180_014, 300_124),
        spawn_at(180_015, 300_125),
        spawn_at(180_016, 300_126),
        spawn_at(180_017, 300_127),
        spawn_at(180_018, 300_128),
        spawn_at(180_019, 300_129),
        spawn_at(180_020, 300_130),
        spawn_at(180_021, 300_131),
        spawn_at(180_022, 300_132),
        spawn_at(180_023, 300_133),
    ]);
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![
        GameObjectInfo {
            id: PLANT_CORRUPTED,
            name: "S11bplant".into(),
            script_name: "go_corrupted_plant".into(),
            ..Default::default()
        },
        GameObjectInfo {
            id: PLANT_CLEANSED,
            name: "S11bclean".into(),
            ..Default::default()
        },
        GameObjectInfo {
            id: GONG_ENTRY,
            name: "S11bgong".into(),
            script_name: "go_scarab_gong".into(),
            ..Default::default()
        },
        GameObjectInfo {
            id: TRAP_ENTRY,
            name: "S11btrap".into(),
            script_name: "go_broken_trap".into(),
            ..Default::default()
        },
        GameObjectInfo {
            id: HELCULAR_GO_ENTRY,
            name: "S11bhelcular".into(),
            script_name: "go_helcular_s_grave".into(),
            ..Default::default()
        },
        GameObjectInfo {
            id: RUG_GO_ENTRY,
            name: "S11brug".into(),
            script_name: "go_dusty_rug".into(),
            ..Default::default()
        },
        GameObjectInfo {
            id: 180_005,
            name: "S11bplain".into(),
            script_name: "unrelated_go".into(),
            ..Default::default()
        },
    ]);
    let go_spawn_at = |id: u32, low: u32| {
        (
            low,
            GameObjectSpawn {
                id,
                position: WorldLocation {
                    map_id: 0,
                    x: HOME_X,
                    y: HOME_Y,
                    z: HOME_Z,
                    o: 0.0,
                },
                spawntimesecsmin: 3600,
                spawntimesecsmax: 3600,
                ..Default::default()
            },
        )
    };
    for (low, spawn) in [
        go_spawn_at(PLANT_CORRUPTED, PLANT_SPAWN_LOW),
        go_spawn_at(GONG_ENTRY, GONG_SPAWN_LOW),
        go_spawn_at(TRAP_ENTRY, TRAP_SPAWN_LOW),
        go_spawn_at(HELCULAR_GO_ENTRY, HELCULAR_GO_SPAWN_LOW),
        go_spawn_at(RUG_GO_ENTRY, RUG_GO_SPAWN_LOW),
        go_spawn_at(180_005, 300_116),
    ] {
        stores.spawns.insert_gameobject_for_tests(low, spawn);
    }
    stores.item_prototypes = ItemPrototypes::from_entries_for_tests(HashMap::from([(
        GRANT_ITEM_ID,
        ItemPrototype {
            item_id: GRANT_ITEM_ID,
            class: 0,
            subclass: 0,
            inventory_type: 0,
            stackable: 20,
            max_count: 0,
            buy_count: 1,
            ..Default::default()
        },
    )]));
    let mut collector_quest = QuestTemplate {
        entry: 9241,
        method: 2,
        min_level: 1,
        ..Default::default()
    };
    collector_quest.req_item_ids = [8831, 0, 0, 0];
    collector_quest.req_item_counts = [20, 0, 0, 0];
    stores.quest_templates = QuestTemplates::from_entries([collector_quest]);
    stores.quests = QuestTemplatesLite::from_entries([
        (
            6901,
            QuestTemplateLite {
                req_item_ids: [1234, 0, 0, 0],
                req_item_counts: [5, 0, 0, 0],
                limit_time: 0,
            },
        ),
        (
            7500,
            QuestTemplateLite {
                req_item_ids: [99999, 0, 0, 0],
                req_item_counts: [5, 0, 0, 0],
                limit_time: 0,
            },
        ),
    ]);
    stores
        .scripts
        .quest_end_scripts
        .insert(QUEST_END_SCRIPT, vec![quest_end_step()]);
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup() -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s11b_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(10),
    );
    let player = materialize(71, &infos).unit.guid();
    map.add_player(
        materialize(71, &infos),
        &RespawnTimes::default(),
        1_800_000_000,
        0,
    );
    let _ = map.drain_events();
    Fixture { map, player }
}

fn spawn(map: &mut Map, low: u32) -> ObjectGuid {
    map.spawn_creature(low, &RespawnTimes::default())
        .expect("spawn")
}

fn inv_count(map: &Map, player: ObjectGuid, item_id: u32) -> u32 {
    map.players.get(&player).map_or(0, |e| {
        e.player
            .deferred
            .inventory
            .iter()
            .filter(|r| r.item.item_id == item_id)
            .map(|r| r.item.count)
            .sum()
    })
}

fn creature_count(map: &Map, entry: u32) -> usize {
    map.creatures
        .values()
        .filter(|c| c.info.entry == entry)
        .count()
}

/// A known `quest_end_scripts` id schedules its steps with the ender
/// as source and the player as target (`Map::ScriptsStart`).
#[test]
fn quest_end_known_id_schedules_with_ender_and_player() {
    let mut fx = setup();
    let ender = spawn(&mut fx.map, TERENTHIS_SPAWN_LOW);
    fx.map
        .scripts_start_quest_end(QUEST_END_SCRIPT, ender, fx.player);
    let scheduled: Vec<_> = fx
        .map
        .script_schedule
        .values()
        .filter(|s| s.info.id == QUEST_END_SCRIPT)
        .collect();
    assert_eq!(scheduled.len(), 1);
    assert_eq!(scheduled[0].source, ender);
    assert_eq!(scheduled[0].target, fx.player);
}

/// An unknown script id schedules nothing (the oracle `ScriptsStart`
/// miss arm).
#[test]
fn quest_end_unknown_id_schedules_nothing() {
    let mut fx = setup();
    let ender = spawn(&mut fx.map, TERENTHIS_SPAWN_LOW);
    fx.map.scripts_start_quest_end(999_999, ender, fx.player);
    assert!(fx.map.script_schedule.is_empty());
}

/// The scheduled quest-end steps execute through `scripts_process`
/// end to end (store -> schedule -> executor).
#[test]
fn quest_end_scheduled_steps_execute() {
    let mut fx = setup();
    let ender = spawn(&mut fx.map, TERENTHIS_SPAWN_LOW);
    fx.map
        .scripts_start_quest_end(QUEST_END_SCRIPT, ender, fx.player);
    fx.map.scripts_process();
    assert_eq!(inv_count(&fx.map, fx.player, GRANT_ITEM_ID), 3);
}

/// Quests 994/995 with no sentinel nearby summon Sentinel Selarin and
/// let the DB script take over (`darkshore.cpp:863-871`).
#[test]
fn terenthis_escape_summons_and_returns_false() {
    for quest_id in [994, 995] {
        let mut fx = setup();
        let terenthis = spawn(&mut fx.map, TERENTHIS_SPAWN_LOW);
        assert_eq!(creature_count(&fx.map, SENTINEL_ENTRY), 0);
        let handled = fx
            .map
            .quest_script_on_rewarded(fx.player, terenthis, quest_id);
        assert!(!handled, "quest {quest_id} lets the DB script take over");
        assert_eq!(creature_count(&fx.map, SENTINEL_ENTRY), 1);
    }
}

/// A nearby sentinel suppresses the DB script run
/// (`darkshore.cpp:865-866`) and summons nothing new. The oracle
/// summon anchor is a Darkshore coordinate, so the proximity half is
/// staged with a co-located summon (the summon-at-anchor half is
/// covered by the escape test above).
#[test]
fn terenthis_escape_with_sentinel_nearby_returns_true() {
    use mangos_movement::movement_info::Position;
    let mut fx = setup();
    let terenthis = spawn(&mut fx.map, TERENTHIS_SPAWN_LOW);
    let at = Position::new(HOME_X, HOME_Y, HOME_Z, 0.0);
    fx.map
        .summon_creature(SENTINEL_ENTRY, at, terenthis, 9, 120_000)
        .expect("sentinel summon");
    let before = fx.map.creatures.len();
    let handled = fx.map.quest_script_on_rewarded(fx.player, terenthis, 994);
    assert!(handled, "nearby sentinel prevents the DB script");
    assert_eq!(fx.map.creatures.len(), before, "no second summon");
}

/// Quest 985 with no Grimclaw nearby lets the DB script take over
/// (`darkshore.cpp:875-881`).
#[test]
fn terenthis_threat_without_grimclaw_returns_false() {
    let mut fx = setup();
    let terenthis = spawn(&mut fx.map, TERENTHIS_SPAWN_LOW);
    let handled = fx.map.quest_script_on_rewarded(fx.player, terenthis, 985);
    assert!(!handled);
    assert_eq!(creature_count(&fx.map, GRIMCLAW_ENTRY), 0);
}

/// Quest 985 with Grimclaw nearby suppresses the DB script run: the
/// summon stands on the quest giver, inside the 40.0 check.
#[test]
fn terenthis_threat_with_grimclaw_nearby_returns_true() {
    use mangos_movement::movement_info::Position;
    let mut fx = setup();
    let terenthis = spawn(&mut fx.map, TERENTHIS_SPAWN_LOW);
    let at = Position::new(HOME_X, HOME_Y, HOME_Z, 0.0);
    fx.map
        .summon_creature(GRIMCLAW_ENTRY, at, terenthis, 9, 120_000)
        .expect("grimclaw summon");
    let handled = fx.map.quest_script_on_rewarded(fx.player, terenthis, 985);
    assert!(handled);
}

/// Any other quest lets the DB script take over without summoning
/// (`darkshore.cpp:883`).
#[test]
fn terenthis_other_quest_returns_false_without_summon() {
    let mut fx = setup();
    let terenthis = spawn(&mut fx.map, TERENTHIS_SPAWN_LOW);
    let handled = fx.map.quest_script_on_rewarded(fx.player, terenthis, 1);
    assert!(!handled);
    assert_eq!(creature_count(&fx.map, SENTINEL_ENTRY), 0);
}

/// Quest 401 without the sirra AI falls through to false (the oracle
/// `static_cast` gate).
#[test]
fn sirra_without_ai_returns_false() {
    let mut fx = setup();
    let sirra = spawn(&mut fx.map, SIRRA_SPAWN_LOW);
    let handled = fx.map.quest_script_on_rewarded(fx.player, sirra, 401);
    assert!(!handled);
    assert_eq!(creature_count(&fx.map, STITCHES_ENTRY), 0);
}

/// A failed Stitches summon reports handled (`!SummonStitches()`);
/// nothing is summoned.
#[test]
fn sirra_failed_summon_returns_true() {
    let mut fx = setup();
    let sirra = spawn(&mut fx.map, SIRRA_SPAWN_LOW);
    fx.map.ensure_ai(sirra);
    let handled = fx.map.quest_script_on_rewarded(fx.player, sirra, 401);
    assert!(handled, "failed summon suppresses the DB script");
    assert_eq!(creature_count(&fx.map, STITCHES_ENTRY), 0);
}

/// A successful Stitches summon lets the DB script take over and the
/// summon stands at the oracle anchor.
#[test]
fn sirra_successful_summon_returns_false() {
    let mut fx = setup();
    let sirra = spawn(&mut fx.map, SIRRA_SPAWN_LOW);
    fx.map.ensure_ai(sirra);
    // The out-of-combat timer arms the summon (`sirra_vonindi_update`).
    fx.map.creature_script_update(sirra, 4000);
    let handled = fx.map.quest_script_on_rewarded(fx.player, sirra, 401);
    assert!(!handled, "summoned Stitches lets the DB script take over");
    assert_eq!(creature_count(&fx.map, STITCHES_ENTRY), 1);
}

/// A non-401 turn-in on sirra falls through to false.
#[test]
fn sirra_other_quest_returns_false() {
    let mut fx = setup();
    let sirra = spawn(&mut fx.map, SIRRA_SPAWN_LOW);
    fx.map.ensure_ai(sirra);
    let handled = fx.map.quest_script_on_rewarded(fx.player, sirra, 7);
    assert!(!handled);
}

/// Treshala always lets the DB script take over (`teldrassil.cpp`),
/// on and off quest 1142.
#[test]
fn treshala_always_returns_false() {
    for quest_id in [1142, 1] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_120);
        let handled = fx.map.quest_script_on_rewarded(fx.player, npc, quest_id);
        assert!(!handled, "quest {quest_id} lets the DB script take over");
    }
}

/// Only quest 8315 is handled on Larksbane (`silithus.cpp:906-917`).
#[test]
fn larksbane_only_calling_returns_true() {
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_121);
    assert!(fx.map.quest_script_on_rewarded(fx.player, npc, 8315));
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_121);
    assert!(!fx.map.quest_script_on_rewarded(fx.player, npc, 1));
}

/// Yehkinya is always handled (`tanaris.cpp:361-380`), on and off
/// quest 8181.
#[test]
fn yehkinya_always_returns_true() {
    for quest_id in [8181, 1] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_122);
        assert!(
            fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "quest {quest_id} stays handled"
        );
    }
}

/// Tervosh is always handled (`dustwallow_marsh.cpp:182-203`); the
/// null guard cannot fire at this call site.
#[test]
fn tervosh_always_returns_true() {
    for quest_id in [1265, 999] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_123);
        assert!(
            fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "quest {quest_id} stays handled"
        );
    }
}

/// Unbagwa is always handled (`stranglethorn_vale.cpp`), on and off
/// quest 349.
#[test]
fn unbagwa_always_returns_true() {
    for quest_id in [349, 1] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_124);
        assert!(
            fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "quest {quest_id} stays handled"
        );
    }
}

/// Nagmara is always handled (`blackrock_depths.cpp`), on and off
/// quest 4201.
#[test]
fn nagmara_always_returns_true() {
    for quest_id in [4201, 1] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_125);
        assert!(
            fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "quest {quest_id} stays handled"
        );
    }
}

/// Rocknot is always handled (`blackrock_depths.cpp`), on and off
/// quest 4295.
#[test]
fn rocknot_always_returns_true() {
    for quest_id in [4295, 1] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_126);
        assert!(
            fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "quest {quest_id} stays handled"
        );
    }
}

/// Thimblejack without instance data is never handled
/// (`instance_dire_maul.cpp:989-1007`), on any quest.
#[test]
fn thimblejack_without_instance_returns_false() {
    for quest_id in [5525, 7429, 1] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_127);
        assert!(
            !fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "quest {quest_id} lets the DB script take over"
        );
    }
}

/// Riggle is always handled (`npcs_special.cpp`), on and off quest
/// 8193.
#[test]
fn riggle_always_returns_true() {
    for quest_id in [8193, 1] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_128);
        assert!(
            fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "quest {quest_id} stays handled"
        );
        if quest_id == 8193 {
            assert_eq!(
                fx.map.saved_variables.get(&30056).copied().unwrap_or(0),
                1,
                "winner var is set"
            );
        }
    }
}

/// Kwee is always handled (`npcs_special.cpp:1849-1879`), on and off
/// quests 8981/8993.
#[test]
fn kwee_always_returns_true() {
    for quest_id in [8981, 8993, 1] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_129);
        assert!(
            fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "quest {quest_id} stays handled"
        );
    }
}

/// The AQ collector bumps the resource stock when the req gate passes
/// and lets the DB script take over otherwise
/// (`world_event_wareffort.cpp`).
#[test]
fn aq_collector_req_gate_drives_return() {
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_130);
    assert!(fx.map.quest_script_on_rewarded(fx.player, npc, 9241));
    // 8831 is a shared objective: the human (Alliance) turn-in lands on
    // `SHARED_VARS_ALLIANCE[1]` (30026), not on the item id itself.
    assert_eq!(
        fx.map.saved_variables.get(&30026).copied().unwrap_or(0),
        20,
        "shared item lands on the Alliance shared var"
    );
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_130);
    assert!(!fx.map.quest_script_on_rewarded(fx.player, npc, 5555));
}

/// The blood collector lets the DB script take over on unlinked or
/// unknown-item quests, and stays handled on the tamed-cavalry quests
/// even off a live battleground (`battleground_alterac.cpp`).
#[test]
fn blood_collector_gate_drives_return() {
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_131);
    assert!(!fx.map.quest_script_on_rewarded(fx.player, npc, 1));
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_131);
    assert!(!fx.map.quest_script_on_rewarded(fx.player, npc, 7500));
    for quest_id in [7001, 7027] {
        let mut fx = setup();
        let npc = spawn(&mut fx.map, 300_131);
        assert!(
            fx.map.quest_script_on_rewarded(fx.player, npc, quest_id),
            "tamed quest {quest_id} stays handled off-BG"
        );
    }
}

/// The troops chief lets the DB script take over on unlinked quests
/// and stays handled once the req gate passes, even off a live
/// battleground (`battleground_alterac.cpp`).
#[test]
fn troops_chief_gate_drives_return() {
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_132);
    assert!(!fx.map.quest_script_on_rewarded(fx.player, npc, 1));
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_132);
    assert!(fx.map.quest_script_on_rewarded(fx.player, npc, 6901));
}

/// A script name with no rewarded arm falls through to false, so the
/// `CompleteScript` run is not suppressed.
#[test]
fn unknown_script_name_returns_false() {
    let mut fx = setup();
    let npc = spawn(&mut fx.map, 300_133);
    assert!(!fx.map.quest_script_on_rewarded(fx.player, npc, 994));
}

fn go_by_entry(map: &Map, entry: u32) -> Option<ObjectGuid> {
    use mangos_protocol::update_field_table::offsets;
    map.gameobjects
        .iter()
        .find(|(_, go)| {
            go.world
                .object
                .values()
                .get_u32(offsets::OBJECT_FIELD_ENTRY)
                == entry
        })
        .map(|(guid, _)| *guid)
}

/// The corrupted plant always lets the DB script take over
/// (`felwood.cpp:534-541`) while still swapping the plant entries.
#[test]
fn corrupted_plant_always_returns_false_and_swaps() {
    let mut fx = setup();
    let plant = go_by_entry(&fx.map, PLANT_CORRUPTED).expect("plant spawns");
    let handled = fx.map.go_quest_script_on_rewarded(fx.player, plant, 933);
    assert!(!handled, "plant lets the DB script take over");
    assert!(go_by_entry(&fx.map, PLANT_CORRUPTED).is_none());
    assert!(go_by_entry(&fx.map, PLANT_CLEANSED).is_some());
}

/// The scarab gong bumps the bang counter on quest 8743 and lets the
/// DB script take over on any other quest (`silithus.cpp:2195-2213`).
#[test]
fn scarab_gong_quest_gate_drives_return() {
    let mut fx = setup();
    let gong = go_by_entry(&fx.map, GONG_ENTRY).expect("gong spawns");
    assert!(!fx.map.go_quest_script_on_rewarded(fx.player, gong, 1));
    let mut fx = setup();
    let gong = go_by_entry(&fx.map, GONG_ENTRY).expect("gong spawns");
    assert!(fx.map.go_quest_script_on_rewarded(fx.player, gong, 8743));
    assert_eq!(
        fx.map.saved_variables.get(&30053).copied().unwrap_or(0),
        1,
        "first bang is counted"
    );
}

/// The broken trap without instance data lets the DB script take over
/// (`instance_dire_maul.cpp:806-821`), on and off quest 1193.
#[test]
fn broken_trap_without_instance_returns_false() {
    for quest_id in [1193, 1] {
        let mut fx = setup();
        let trap = go_by_entry(&fx.map, TRAP_ENTRY).expect("trap spawns");
        assert!(
            !fx.map
                .go_quest_script_on_rewarded(fx.player, trap, quest_id),
            "quest {quest_id} lets the DB script take over"
        );
    }
}

/// Helcular's grave is always handled (`hillsbrad_foothills.cpp`).
#[test]
fn helcular_grave_always_returns_true() {
    let mut fx = setup();
    let go = go_by_entry(&fx.map, HELCULAR_GO_ENTRY).expect("grave spawns");
    assert!(fx.map.go_quest_script_on_rewarded(fx.player, go, 1));
    assert_eq!(creature_count(&fx.map, HELCULAR_ENTRY), 1);
}

/// The dusty rug is always handled; its step machine stays with S12.
#[test]
fn dusty_rug_always_returns_true() {
    let mut fx = setup();
    let go = go_by_entry(&fx.map, RUG_GO_ENTRY).expect("rug spawns");
    assert!(fx.map.go_quest_script_on_rewarded(fx.player, go, 1));
}

/// A GO script name with no rewarded arm falls through to false, so
/// the `CompleteScript` run is not suppressed.
#[test]
fn unknown_go_script_name_returns_false() {
    let mut fx = setup();
    let go = go_by_entry(&fx.map, 180_005).expect("plain GO spawns");
    assert!(!fx.map.go_quest_script_on_rewarded(fx.player, go, 8743));
}
