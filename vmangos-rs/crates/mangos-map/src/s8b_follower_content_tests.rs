//! S8b (JEF-281b-rest) proofs: the D34 follower-content remainder on the
//! S8 framework — `npc_kerlonian`, `npc_threshwackonator`,
//! `npc_rabid_thistle_bear`, `npc_tooga`, `npc_ringo` end-to-end at
//! loopback level (accept/select, follow, proximity credit + complete,
//! `UpdateFollowerAI` timers, `MovementInform`, spell-hit wake, trap dummy
//! morph + captured timer). `npc_snufflenose_gopher` stays narrowed to
//! the GO-entity slice (S12): no GO grid-list scan, GO-radius contact,
//! GO `Refresh`, or GO flag-shape respawn writes (LOS itself is covered
//! by generic `object_los_clear`, delay by `set_gameobject_respawn_time`).
//! All against fixture stores, no DB or client data.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::content::CreatureScriptAi;
use crate::escort::{
    STATE_FOLLOW_COMPLETE, STATE_FOLLOW_INPROGRESS, STATE_FOLLOW_PAUSED, STATE_FOLLOW_POSTEVENT,
};
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

/// Player template id under test.
const PLAYER_TPL: u32 = 1;
/// Monster template id: hostile to the player template.
const MONSTER_TPL: u32 = 100;
/// Display stand-in.
const DISPLAY_ID: u32 = 100;

const KERLONIAN_ENTRY: u32 = 9_601;
const LILADRIS_ENTRY: u32 = 11_219;
const THRESH_ENTRY: u32 = 9_603;
const GELKAK_ENTRY: u32 = 6_667;
const TOOGA_ENTRY: u32 = 9_605;
const TORTA_ENTRY: u32 = 6_015;
const RINGO_ENTRY: u32 = 9_607;
const SPRAGGLE_ENTRY: u32 = 9_997;
const BEAR_ENTRY: u32 = 9_609;
const CAPTURED_BEAR_ENTRY: u32 = 11_836;

const QUEST_SLEEPER_AWAKENED: u32 = 5_321;
const QUEST_TOOGA: u32 = 1_560;
const QUEST_A_LITTLE_HELP: u32 = 4_491;

const SPELL_AWAKEN: u32 = 17_536;
const SPELL_REVIVE_RINGO: u32 = 15_591;
const SPELL_TRAPPED_BEAR: u32 = 9_439;

const PLAYER_POS: (f32, f32, f32) = (-8_948.0, -130.0, 83.5);

fn tpl(id: u32, our: u32, friendly: u32, hostile: u32) -> FactionTemplateEntry {
    FactionTemplateEntry {
        id,
        faction: id,
        faction_flags: 0,
        our_mask: our,
        friendly_mask: friendly,
        hostile_mask: hostile,
        enemy_factions: [0; 4],
        friend_factions: [0; 4],
    }
}

fn info(entry: u32, template: u32, script: &str) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction: template,
        display_id: [DISPLAY_ID, 0, 0, 0],
        display_probability: [DISPLAY_ID, 0, 0, 0],
        display_total_probability: DISPLAY_ID,
        detection_range: 25.0,
        level_min: 60,
        level_max: 60,
        inhabit_type: 1,
        script_name: script.into(),
        ..Default::default()
    }
}

fn s8b_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        info(KERLONIAN_ENTRY, MONSTER_TPL, "npc_kerlonian"),
        info(LILADRIS_ENTRY, MONSTER_TPL, ""),
        info(THRESH_ENTRY, MONSTER_TPL, "npc_threshwackonator"),
        info(GELKAK_ENTRY, MONSTER_TPL, ""),
        info(TOOGA_ENTRY, MONSTER_TPL, "npc_tooga"),
        info(TORTA_ENTRY, MONSTER_TPL, ""),
        info(RINGO_ENTRY, MONSTER_TPL, "npc_ringo"),
        info(SPRAGGLE_ENTRY, MONSTER_TPL, ""),
        info(BEAR_ENTRY, MONSTER_TPL, "npc_rabid_thistle_bear"),
        info(CAPTURED_BEAR_ENTRY, MONSTER_TPL, "npc_rabid_thistle_bear"),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: DISPLAY_ID,
            ..Default::default()
        }]);
    stores.gameobject_templates =
        GameObjectTemplates::from_entries_for_tests(Vec::<GameObjectInfo>::new());
    stores.factions.set_templates(vec![
        tpl(PLAYER_TPL, 0x1, 0, 0),
        tpl(MONSTER_TPL, 0x2, 0, 0x1),
    ]);
    stores.quest_templates = QuestTemplates::from_entries(
        vec![QUEST_SLEEPER_AWAKENED, QUEST_TOOGA, QUEST_A_LITTLE_HELP]
            .into_iter()
            .map(|entry| QuestTemplate {
                entry,
                method: 2,
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    );
    stores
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
                position_x: PLAYER_POS.0,
                position_y: PLAYER_POS.1,
                position_z: PLAYER_POS.2,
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
fn test_load(guid: u32, quest: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S8b{guid}"),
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
            position_x: PLAYER_POS.0,
            position_y: PLAYER_POS.1,
            position_z: PLAYER_POS.2,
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
        quest_status: vec![mangos_db::character_load::QuestStatusRow {
            quest,
            status: 3,
            rewarded: 0,
            explored: 0,
            timer: 0,
            mob_count: [0; 4],
            item_count: [0; 4],
            reward_choice: 0,
        }],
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

fn materialize(
    guid: u32,
    infos: &mangos_world_data::player_info::PlayerInfos,
    quest: u32,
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
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(test_load(guid, quest), &inputs).expect("materialize")
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup(seed: u64, quest: u32) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s8b_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos, quest), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player added");
    if let Some(u) = map.unit_base_mut(player) {
        u.set_faction_template(PLAYER_TPL);
    }
    // Quest sits in log slot 0 for the credit/fail arms.
    if let Some(entry) = map.players.get_mut(&player) {
        entry.player.set_quest_slot(0, quest, 0);
    }
    Fixture { map, player }
}

fn summon_at(map: &mut Map, entry: u32, pos: (f32, f32, f32)) -> ObjectGuid {
    map.summon_creature(
        entry,
        Position::new(pos.0, pos.1, pos.2, 0.0),
        ObjectGuid::EMPTY,
        0,
        0,
    )
    .expect("summon")
}

fn script_of(map: &Map, guid: ObjectGuid) -> String {
    match map.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
        Some(CreatureScriptAi::Kerlonian(_)) => "kerlonian".to_string(),
        Some(CreatureScriptAi::Threshwackonator) => "threshwackonator".to_string(),
        Some(CreatureScriptAi::RabidThistleBear(_)) => "bear".to_string(),
        Some(CreatureScriptAi::Tooga(_)) => "tooga".to_string(),
        Some(CreatureScriptAi::Ringo(_)) => "ringo".to_string(),
        _ => "other".to_string(),
    }
}

fn quest_status(fx: &Fixture, quest: u32) -> i32 {
    fx.map
        .players
        .get(&fx.player)
        .map_or(-1, |e| e.player.quest_status(quest))
}

fn stand_byte(fx: &Fixture, guid: ObjectGuid) -> u8 {
    (fx.map.object_get_field(guid, offsets::UNIT_FIELD_BYTES_1) & 0xFF) as u8
}

fn near_player(dx: f32) -> (f32, f32, f32) {
    (PLAYER_POS.0 + dx, PLAYER_POS.1, PLAYER_POS.2)
}

/// Quest accept starts the Kerlonian follow with the escort faction
/// (`darkshore.cpp:181-195`).
#[test]
fn kerlonian_accept_starts_follow() {
    let mut fx = setup(11, QUEST_SLEEPER_AWAKENED);
    let kerlonian = summon_at(&mut fx.map, KERLONIAN_ENTRY, near_player(0.0));
    assert_eq!(script_of(&fx.map, kerlonian), "kerlonian");
    fx.map
        .quest_script_on_accept(fx.player, kerlonian, QUEST_SLEEPER_AWAKENED);
    assert!(fx.map.escort_has_state(kerlonian, STATE_FOLLOW_INPROGRESS));
    assert_eq!(fx.map.follower_leader(kerlonian), Some(fx.player));
    assert_eq!(fx.map.unit_faction_template_id(kerlonian), 10);
}

/// Reaching Liladris credits quest 5321 and completes the follow
/// (`darkshore.cpp:79-98`).
#[test]
fn kerlonian_proximity_credits_and_completes() {
    let mut fx = setup(12, QUEST_SLEEPER_AWAKENED);
    let kerlonian = summon_at(&mut fx.map, KERLONIAN_ENTRY, near_player(0.0));
    let liladris = summon_at(&mut fx.map, LILADRIS_ENTRY, near_player(5.0));
    fx.map
        .quest_script_on_accept(fx.player, kerlonian, QUEST_SLEEPER_AWAKENED);
    fx.map
        .creature_script_move_in_line_of_sight(kerlonian, liladris);
    assert_eq!(quest_status(&fx, QUEST_SLEEPER_AWAKENED), 1);
    assert!(fx.map.escort_has_state(kerlonian, STATE_FOLLOW_COMPLETE));
}

/// The fall-asleep timer pauses the follow asleep; Awaken wakes it
/// (`darkshore.cpp:100-176`).
#[test]
fn kerlonian_sleep_wake_cycle() {
    let mut fx = setup(13, QUEST_SLEEPER_AWAKENED);
    let kerlonian = summon_at(&mut fx.map, KERLONIAN_ENTRY, near_player(0.0));
    fx.map
        .quest_script_on_accept(fx.player, kerlonian, QUEST_SLEEPER_AWAKENED);
    fx.map.creature_script_reset(kerlonian);
    fx.map.creature_script_escort_update(kerlonian, 50_000);
    assert!(fx.map.escort_has_state(kerlonian, STATE_FOLLOW_PAUSED));
    assert_eq!(stand_byte(&fx, kerlonian), 3);
    assert_eq!(fx.map.unit_faction_template_id(kerlonian), 35);
    fx.map
        .creature_script_spell_hit(kerlonian, fx.player, SPELL_AWAKEN);
    assert!(!fx.map.escort_has_state(kerlonian, STATE_FOLLOW_PAUSED));
    assert_eq!(stand_byte(&fx, kerlonian), 0);
    assert_eq!(fx.map.unit_faction_template_id(kerlonian), 10);
}

/// A completed Kerlonian follow despawns on the next follower tick.
#[test]
fn kerlonian_completed_tick_despawns() {
    let mut fx = setup(14, QUEST_SLEEPER_AWAKENED);
    let kerlonian = summon_at(&mut fx.map, KERLONIAN_ENTRY, near_player(0.0));
    let liladris = summon_at(&mut fx.map, LILADRIS_ENTRY, near_player(5.0));
    fx.map
        .quest_script_on_accept(fx.player, kerlonian, QUEST_SLEEPER_AWAKENED);
    fx.map
        .creature_script_move_in_line_of_sight(kerlonian, liladris);
    fx.map.update_escorts(400);
    assert!(!fx.map.escorts.contains_key(&kerlonian));
}

/// Gossip select starts the Threshwackonator follow with the template
/// faction (`darkshore.cpp:386-400`).
#[test]
fn threshwackonator_select_starts_follow() {
    let mut fx = setup(15, QUEST_SLEEPER_AWAKENED);
    let thresh = summon_at(&mut fx.map, THRESH_ENTRY, near_player(0.0));
    assert_eq!(script_of(&fx.map, thresh), "threshwackonator");
    fx.map.gossip_script_on_select(fx.player, thresh, 1, 1001);
    assert!(fx.map.escort_has_state(thresh, STATE_FOLLOW_INPROGRESS));
    assert_eq!(fx.map.follower_leader(thresh), Some(fx.player));
}

/// Reaching Gelkak turns Threshwackonator hostile, attacks the leader,
/// and completes the follow (`darkshore.cpp:350-372`).
#[test]
fn threshwackonator_proximity_turns_hostile() {
    let mut fx = setup(16, QUEST_SLEEPER_AWAKENED);
    let thresh = summon_at(&mut fx.map, THRESH_ENTRY, near_player(0.0));
    let gelkak = summon_at(&mut fx.map, GELKAK_ENTRY, near_player(5.0));
    fx.map.gossip_script_on_select(fx.player, thresh, 1, 1001);
    fx.map.creature_script_move_in_line_of_sight(thresh, gelkak);
    assert_eq!(fx.map.unit_faction_template_id(thresh), 14);
    assert_eq!(fx.map.current_victim(thresh), Some(fx.player));
    assert!(fx.map.escort_has_state(thresh, STATE_FOLLOW_COMPLETE));
}

/// The trap-capture dummy morphs the bear, credits, and starts the
/// captured follow (`darkshore.cpp:823-843`).
#[test]
fn bear_trap_dummy_morphs_and_follows() {
    let mut fx = setup(17, QUEST_SLEEPER_AWAKENED);
    let bear = summon_at(&mut fx.map, BEAR_ENTRY, near_player(0.0));
    assert_eq!(script_of(&fx.map, bear), "bear");
    assert!(
        fx.map
            .effect_dummy_creature(fx.player, SPELL_TRAPPED_BEAR, 0, bear)
    );
    assert_eq!(fx.map.object_entry(bear), Some(CAPTURED_BEAR_ENTRY));
    assert_eq!(script_of(&fx.map, bear), "bear");
    assert!(fx.map.escort_has_state(bear, STATE_FOLLOW_INPROGRESS));
    assert_eq!(fx.map.follower_leader(bear), Some(fx.player));
}

/// The 300 s captured timer ends the bear follow; the framework tick
/// then despawns it (`darkshore.cpp:785-806`).
#[test]
fn bear_captured_timer_expires() {
    let mut fx = setup(18, QUEST_SLEEPER_AWAKENED);
    let bear = summon_at(&mut fx.map, BEAR_ENTRY, near_player(0.0));
    assert!(
        fx.map
            .effect_dummy_creature(fx.player, SPELL_TRAPPED_BEAR, 0, bear)
    );
    fx.map.creature_script_escort_update(bear, 300_001);
    assert!(fx.map.escort_has_state(bear, STATE_FOLLOW_COMPLETE));
    fx.map.update_escorts(400);
    assert!(!fx.map.escorts.contains_key(&bear));
}

/// Quest accept starts the Tooga follow (`tanaris.cpp:177-186`).
#[test]
fn tooga_accept_starts_follow() {
    let mut fx = setup(19, QUEST_TOOGA);
    let tooga = summon_at(&mut fx.map, TOOGA_ENTRY, near_player(0.0));
    assert_eq!(script_of(&fx.map, tooga), "tooga");
    fx.map.quest_script_on_accept(fx.player, tooga, QUEST_TOOGA);
    assert!(fx.map.escort_has_state(tooga, STATE_FOLLOW_INPROGRESS));
    assert_eq!(fx.map.follower_leader(tooga), Some(fx.player));
    assert_eq!(fx.map.unit_faction_template_id(tooga), 290);
}

/// Reaching Torta credits quest 1560 and starts the end event
/// (`tanaris.cpp:76-94`).
#[test]
fn tooga_proximity_starts_post_event() {
    let mut fx = setup(20, QUEST_TOOGA);
    let tooga = summon_at(&mut fx.map, TOOGA_ENTRY, near_player(0.0));
    let torta = summon_at(&mut fx.map, TORTA_ENTRY, near_player(3.0));
    fx.map.quest_script_on_accept(fx.player, tooga, QUEST_TOOGA);
    fx.map.creature_script_move_in_line_of_sight(tooga, torta);
    assert_eq!(quest_status(&fx, QUEST_TOOGA), 1);
    assert!(fx.map.escort_has_state(tooga, STATE_FOLLOW_COMPLETE));
    assert!(fx.map.escort_has_state(tooga, STATE_FOLLOW_POSTEVENT));
}

/// A dead Torta ends the post event with no end event
/// (`tanaris.cpp:117-124`).
#[test]
fn tooga_dead_torta_completes() {
    let mut fx = setup(21, QUEST_TOOGA);
    let tooga = summon_at(&mut fx.map, TOOGA_ENTRY, near_player(0.0));
    let torta = summon_at(&mut fx.map, TORTA_ENTRY, near_player(3.0));
    fx.map.quest_script_on_accept(fx.player, tooga, QUEST_TOOGA);
    fx.map.creature_script_reset(tooga);
    fx.map.creature_script_move_in_line_of_sight(tooga, torta);
    fx.map.kill_unit(torta, Some(fx.player));
    fx.map.creature_script_escort_update(tooga, 2_000);
    assert!(fx.map.escort_has_state(tooga, STATE_FOLLOW_COMPLETE));
    assert!(!fx.map.escort_has_state(tooga, STATE_FOLLOW_POSTEVENT));
    fx.map.update_escorts(400);
    assert!(!fx.map.escorts.contains_key(&tooga));
}

/// Arriving at the water point ends the escort with no end event
/// (`tanaris.cpp:96-105`).
#[test]
fn tooga_water_point_completes() {
    let mut fx = setup(22, QUEST_TOOGA);
    let tooga = summon_at(&mut fx.map, TOOGA_ENTRY, near_player(0.0));
    let torta = summon_at(&mut fx.map, TORTA_ENTRY, near_player(3.0));
    fx.map.quest_script_on_accept(fx.player, tooga, QUEST_TOOGA);
    fx.map.creature_script_reset(tooga);
    fx.map.creature_script_move_in_line_of_sight(tooga, torta);
    // Six post-event phases, then the water move, then arrival.
    for _ in 0..7 {
        fx.map.creature_script_escort_update(tooga, 6_000);
    }
    fx.map.creature_script_movement_inform(tooga, 1);
    assert!(fx.map.escort_has_state(tooga, STATE_FOLLOW_COMPLETE));
    assert!(!fx.map.escort_has_state(tooga, STATE_FOLLOW_POSTEVENT));
    fx.map.update_escorts(400);
    assert!(!fx.map.escorts.contains_key(&tooga));
}

/// Quest accept starts the Ringo follow (`ungoro_crater.cpp:308-321`).
#[test]
fn ringo_accept_starts_follow() {
    let mut fx = setup(23, QUEST_A_LITTLE_HELP);
    let ringo = summon_at(&mut fx.map, RINGO_ENTRY, near_player(0.0));
    assert_eq!(script_of(&fx.map, ringo), "ringo");
    fx.map
        .quest_script_on_accept(fx.player, ringo, QUEST_A_LITTLE_HELP);
    assert!(fx.map.escort_has_state(ringo, STATE_FOLLOW_INPROGRESS));
    assert_eq!(fx.map.follower_leader(ringo), Some(fx.player));
    assert_eq!(fx.map.unit_faction_template_id(ringo), 113);
}

/// The faint timer pauses Ringo asleep; Revive wakes him
/// (`ungoro_crater.cpp:195-225`).
#[test]
fn ringo_faint_revive_cycle() {
    let mut fx = setup(24, QUEST_A_LITTLE_HELP);
    let ringo = summon_at(&mut fx.map, RINGO_ENTRY, near_player(0.0));
    fx.map
        .quest_script_on_accept(fx.player, ringo, QUEST_A_LITTLE_HELP);
    fx.map.creature_script_reset(ringo);
    fx.map.creature_script_escort_update(ringo, 70_000);
    assert!(fx.map.escort_has_state(ringo, STATE_FOLLOW_PAUSED));
    assert_eq!(stand_byte(&fx, ringo), 3);
    fx.map
        .creature_script_spell_hit(ringo, fx.player, SPELL_REVIVE_RINGO);
    assert!(!fx.map.escort_has_state(ringo, STATE_FOLLOW_PAUSED));
    assert_eq!(stand_byte(&fx, ringo), 0);
}

/// Reaching Spraggle runs the nine-phase end event to completion
/// (`ungoro_crater.cpp:175-193`, `:227-278`).
#[test]
fn ringo_end_event_completes() {
    let mut fx = setup(25, QUEST_A_LITTLE_HELP);
    let ringo = summon_at(&mut fx.map, RINGO_ENTRY, near_player(0.0));
    let spraggle = summon_at(&mut fx.map, SPRAGGLE_ENTRY, near_player(3.0));
    fx.map
        .quest_script_on_accept(fx.player, ringo, QUEST_A_LITTLE_HELP);
    fx.map.creature_script_reset(ringo);
    fx.map
        .creature_script_move_in_line_of_sight(ringo, spraggle);
    assert_eq!(quest_status(&fx, QUEST_A_LITTLE_HELP), 1);
    assert!(fx.map.escort_has_state(ringo, STATE_FOLLOW_POSTEVENT));
    for _ in 0..10 {
        fx.map.creature_script_escort_update(ringo, 11_000);
    }
    assert!(fx.map.escort_has_state(ringo, STATE_FOLLOW_COMPLETE));
    assert!(!fx.map.escort_has_state(ringo, STATE_FOLLOW_POSTEVENT));
    fx.map.update_escorts(400);
    assert!(!fx.map.escorts.contains_key(&ringo));
}
