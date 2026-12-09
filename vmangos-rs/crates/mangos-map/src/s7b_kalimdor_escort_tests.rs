//! S7b (JEF-281 escort-content remainder) proofs: the Kalimdor escort
//! batch at loopback level — accept → waypoints → completion/fail for
//! `npc_torek`, `npc_feero_ironhand`, `npc_stinky_ignatz`,
//! `npc_lakota_windsong`, `npc_paoka_swiftmountain`, plus the
//! regression machines (`npc_stitches` emergency launch + aura recast,
//! `npc_captured_arkonarin` morph preservation, `npc_keeper_remulos`
//! first shade wave, `npc_shay_leafrunner` bell resume, `npc_volcor`
//! stealth completion). All against fixture stores, no DB or client data.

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
use mangos_world_data::script_waypoints::{ScriptWaypoint, ScriptWaypointStore};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::content::CreatureScriptAi;
use crate::escort::{
    STATE_ESCORT_ESCORTING, STATE_ESCORT_PAUSED, STATE_FOLLOW_INPROGRESS, STATE_FOLLOW_PAUSED,
};
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

const PLAYER_TPL: u32 = 1;
const MONSTER_TPL: u32 = 100;
const DISPLAY_ID: u32 = 100;

// Mains.
const TOREK_ENTRY: u32 = 17_693;
const FEERO_ENTRY: u32 = 3_436;
const STINKY_ENTRY: u32 = 15_521;
const STITCHES_ENTRY: u32 = 1_018;
const REMULOS_ENTRY: u32 = 11_832;
const ARK_ENTRY: u32 = 10_974;
const ARK_MORPH_ENTRY: u32 = 11_018;
const SHAY_ENTRY: u32 = 7_738;
const LAKOTA_ENTRY: u32 = 8_898;
const PAOKA_ENTRY: u32 = 8_899;
const VOLCOR_ENTRY: u32 = 3_703;
// Adds.
const DURIEL_ENTRY: u32 = 12_860;
const SENTINEL_ENTRY: u32 = 12_896;
const WARRIOR_ENTRY: u32 = 12_897;
const ASSASSIN_ENTRY: u32 = 3_879;
const PHANTASM_ENTRY: u32 = 15_629;
const TREY_ENTRY: u32 = 11_141;
const BANDIT_ENTRY: u32 = 10_758;
const WYVERN_ENTRY: u32 = 4_107;
const ROCKBITER_ENTRY: u32 = 7_765;

const PLAYER_POS: (f32, f32, f32) = (-8_948.0, -130.0, 83.5);

const QUEST_TOREK: u32 = 6_544;
const QUEST_FEERO: u32 = 976;
const QUEST_STINKY_A: u32 = 1_222;
const QUEST_LAKOTA: u32 = 4_904;
const QUEST_PAOKA: u32 = 4_770;
const QUEST_NIGHTMARE: u32 = 8_736;
const QUEST_RESCUE: u32 = 5_203;
const QUEST_WANDERING: u32 = 2_845;
const QUEST_STEALTH: u32 = 995;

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

fn s7b_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        info(TOREK_ENTRY, MONSTER_TPL, "npc_torek"),
        info(DURIEL_ENTRY, MONSTER_TPL, ""),
        info(SENTINEL_ENTRY, MONSTER_TPL, ""),
        info(WARRIOR_ENTRY, MONSTER_TPL, ""),
        info(FEERO_ENTRY, MONSTER_TPL, "npc_feero_ironhand"),
        info(ASSASSIN_ENTRY, MONSTER_TPL, ""),
        info(STINKY_ENTRY, MONSTER_TPL, "npc_stinky_ignatz"),
        info(STITCHES_ENTRY, MONSTER_TPL, "npc_stitches"),
        info(REMULOS_ENTRY, MONSTER_TPL, "npc_keeper_remulos"),
        info(PHANTASM_ENTRY, MONSTER_TPL, ""),
        info(ARK_ENTRY, MONSTER_TPL, "npc_captured_arkonarin"),
        info(ARK_MORPH_ENTRY, MONSTER_TPL, ""),
        info(TREY_ENTRY, MONSTER_TPL, ""),
        info(SHAY_ENTRY, MONSTER_TPL, "npc_shay_leafrunner"),
        info(ROCKBITER_ENTRY, MONSTER_TPL, ""),
        info(LAKOTA_ENTRY, MONSTER_TPL, "npc_lakota_windsong"),
        info(BANDIT_ENTRY, MONSTER_TPL, ""),
        info(PAOKA_ENTRY, MONSTER_TPL, "npc_paoka_swiftmountain"),
        info(WYVERN_ENTRY, MONSTER_TPL, ""),
        info(VOLCOR_ENTRY, MONSTER_TPL, "npc_volcor"),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: DISPLAY_ID,
            ..Default::default()
        }]);
    // `escort_start` refuses to start without `script_waypoint`
    // rows, so every escort entry gets the points its test
    // touches (coordinates are inert: the tests invoke the
    // handlers directly, they never walk the path).
    let wp = |ids: &[u32]| {
        ids.iter()
            .map(|&id| ScriptWaypoint {
                point_id: id,
                x: 0.0,
                y: 0.0,
                z: 0.0,
                wait_time_ms: 0,
            })
            .collect::<Vec<_>>()
    };
    stores.script_waypoints = ScriptWaypointStore::from_entries_for_tests(vec![
        (TOREK_ENTRY, wp(&[19, 20])),
        (FEERO_ENTRY, wp(&[14])),
        (STINKY_ENTRY, wp(&[18])),
        (STITCHES_ENTRY, wp(&[1])),
        (REMULOS_ENTRY, wp(&[30])),
        (ARK_ENTRY, wp(&[40, 107])),
        (LAKOTA_ENTRY, wp(&[8, 45])),
        (PAOKA_ENTRY, wp(&[15, 27])),
        (VOLCOR_ENTRY, wp(&[1])),
    ]);
    stores.gameobject_templates =
        GameObjectTemplates::from_entries_for_tests(Vec::<GameObjectInfo>::new());
    stores.factions.set_templates(vec![
        tpl(PLAYER_TPL, 0x1, 0, 0),
        tpl(MONSTER_TPL, 0x2, 0, 0x1),
    ]);
    stores.quest_templates = QuestTemplates::from_entries(
        vec![
            QUEST_TOREK,
            QUEST_FEERO,
            QUEST_STINKY_A,
            QUEST_LAKOTA,
            QUEST_PAOKA,
            QUEST_NIGHTMARE,
            QUEST_RESCUE,
            QUEST_WANDERING,
            QUEST_STEALTH,
        ]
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

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32, quest: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S7b{guid}"),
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
    let stores = Arc::new(s7b_stores());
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
    if let Some(entry) = map.players.get_mut(&player) {
        entry.player.set_quest_slot(0, quest, 0);
    }
    Fixture { map, player }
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

fn near_player(dx: f32) -> (f32, f32, f32) {
    (PLAYER_POS.0 + dx, PLAYER_POS.1, PLAYER_POS.2)
}

fn quest_status(fx: &Fixture, quest: u32) -> i32 {
    fx.map
        .players
        .get(&fx.player)
        .map_or(-1, |e| e.player.quest_status(quest))
}

fn count_entry(map: &Map, entry: u32) -> usize {
    map.creatures
        .values()
        .filter(|c| c.info.entry == entry)
        .count()
}

fn stand_byte(fx: &Fixture, guid: ObjectGuid) -> u8 {
    (fx.map.object_get_field(guid, offsets::UNIT_FIELD_BYTES_1) & 0xFF) as u8
}

/// Torek accept starts the escort; WP19 ambushes, WP20 credits
/// (`ashenvale.cpp:143-178`).
#[test]
fn torek_accept_and_waypoints() {
    let mut fx = setup(11, QUEST_TOREK);
    let torek = summon_at(&mut fx.map, TOREK_ENTRY, near_player(0.0));
    assert!(matches!(
        fx.map.ai.get(&torek).and_then(|ai| ai.script.as_ref()),
        Some(CreatureScriptAi::Torek(_))
    ));
    fx.map.quest_script_on_accept(fx.player, torek, QUEST_TOREK);
    assert!(fx.map.escort_has_state(torek, STATE_ESCORT_ESCORTING));
    fx.map.creature_script_escort_waypoint_reached(torek, 19);
    assert_eq!(count_entry(&fx.map, DURIEL_ENTRY), 1);
    assert_eq!(count_entry(&fx.map, SENTINEL_ENTRY), 1);
    assert_eq!(count_entry(&fx.map, WARRIOR_ENTRY), 1);
    fx.map.creature_script_escort_waypoint_reached(torek, 20);
    assert_eq!(quest_status(&fx, QUEST_TOREK), 1);
}

/// Feero WP14 raises four assassins that attack Feero
/// (`ashenvale.cpp:291-320,367-381`).
#[test]
fn feero_ambush_attacks_escort() {
    let mut fx = setup(12, QUEST_FEERO);
    let feero = summon_at(&mut fx.map, FEERO_ENTRY, near_player(0.0));
    fx.map.quest_script_on_accept(fx.player, feero, QUEST_FEERO);
    fx.map.creature_script_escort_waypoint_reached(feero, 14);
    assert_eq!(count_entry(&fx.map, ASSASSIN_ENTRY), 4);
    let add = fx
        .map
        .creatures
        .iter()
        .find(|(_, c)| c.info.entry == ASSASSIN_ENTRY)
        .map(|(g, _)| *g)
        .expect("assassin");
    // Oracle `:367-381`: the adds attack the escort's player,
    // not Feero himself.
    assert_eq!(fx.map.current_victim(add), Some(fx.player));
}

/// Stinky WP18 kneels (`dustwallow_marsh.cpp:502-504`).
#[test]
fn stinky_kneel_at_dig() {
    let mut fx = setup(13, QUEST_STINKY_A);
    let stinky = summon_at(&mut fx.map, STINKY_ENTRY, near_player(0.0));
    fx.map
        .quest_script_on_accept(fx.player, stinky, QUEST_STINKY_A);
    fx.map.creature_script_escort_waypoint_reached(stinky, 18);
    assert_eq!(stand_byte(&fx, stinky), 8);
}

/// Stitches emergency launch fires when the escort never starts
/// (`duskwood.cpp:587-603`).
#[test]
fn stitches_emergency_launch() {
    let mut fx = setup(14, QUEST_STINKY_A);
    let stitches = summon_at(&mut fx.map, STITCHES_ENTRY, near_player(0.0));
    assert!(!fx.map.escort_has_state(stitches, STATE_ESCORT_ESCORTING));
    fx.map.creature_script_escort_update(stitches, 11_000);
    assert!(fx.map.escort_has_state(stitches, STATE_ESCORT_ESCORTING));
}

/// Remulos WP30 pauses; the first shade tick summons the 4-shade
/// house wave and — per the oracle fall-through (`:456-507`) —
/// immediately rolls into the recurring wave in the same tick
/// (`moonglade.cpp:400-403,453-507`).
#[test]
fn remulos_first_shade_wave() {
    let mut fx = setup(15, QUEST_NIGHTMARE);
    let remulos = summon_at(&mut fx.map, REMULOS_ENTRY, near_player(0.0));
    fx.map.escort_start(
        remulos,
        false,
        Some(fx.player),
        QUEST_NIGHTMARE,
        false,
        false,
    );
    fx.map.creature_script_escort_waypoint_reached(remulos, 30);
    assert!(fx.map.escort_has_state(remulos, STATE_ESCORT_PAUSED));
    fx.map.creature_script_escort_update(remulos, 6_000);
    // 4 house shades + the recurring wave's `urand(3, 4)`.
    let waves = count_entry(&fx.map, PHANTASM_ENTRY);
    assert!((7..=8).contains(&waves), "waves = {waves}");
    // First wave clears the pause so the escort can walk on.
    assert!(!fx.map.escort_has_state(remulos, STATE_ESCORT_PAUSED));
}

/// Arkonarin WP40 morphs entry but keeps Trey, so WP107 attacks him
/// (`felwood.cpp:200-213,228-232`).
#[test]
fn arkonarin_morph_preserves_trey() {
    let mut fx = setup(16, QUEST_RESCUE);
    let ark = summon_at(&mut fx.map, ARK_ENTRY, near_player(0.0));
    fx.map.quest_script_on_accept(fx.player, ark, QUEST_RESCUE);
    let trey = summon_at(&mut fx.map, TREY_ENTRY, near_player(5.0));
    fx.map.arkonarin_just_summoned(ark, trey);
    fx.map.creature_script_escort_waypoint_reached(ark, 40);
    assert_eq!(
        fx.map.creature(ark).map(|c| c.info.entry),
        Some(ARK_MORPH_ENTRY)
    );
    assert!(matches!(
        fx.map.ai.get(&ark).and_then(|ai| ai.script.as_ref()),
        Some(CreatureScriptAi::Arkonarin(_))
    ));
    fx.map.creature_script_escort_waypoint_reached(ark, 107);
    assert_eq!(fx.map.current_victim(ark), Some(trey));
}

/// Shay's Bell resumes a paused follow (`feralas.cpp:226-239`).
#[test]
fn shay_bell_resume() {
    let mut fx = setup(17, QUEST_WANDERING);
    let shay = summon_at(&mut fx.map, SHAY_ENTRY, near_player(0.0));
    fx.map
        .quest_script_on_accept(fx.player, shay, QUEST_WANDERING);
    assert!(fx.map.escort_has_state(shay, STATE_FOLLOW_INPROGRESS));
    fx.map.follower_set_paused(shay, true);
    fx.map.effect_dummy_creature(fx.player, 11_402, 0, shay);
    assert!(!fx.map.escort_has_state(shay, STATE_FOLLOW_PAUSED));
}

/// Lakota WP8 raises two bandits; WP45 credits (`thousand_needles.cpp:62-86`).
#[test]
fn lakota_bandits_and_credit() {
    let mut fx = setup(18, QUEST_LAKOTA);
    let lakota = summon_at(&mut fx.map, LAKOTA_ENTRY, near_player(0.0));
    fx.map
        .quest_script_on_accept(fx.player, lakota, QUEST_LAKOTA);
    fx.map.creature_script_escort_waypoint_reached(lakota, 8);
    assert_eq!(count_entry(&fx.map, BANDIT_ENTRY), 2);
    fx.map.creature_script_escort_waypoint_reached(lakota, 45);
    assert_eq!(quest_status(&fx, QUEST_LAKOTA), 1);
}

/// Paoka WP15 raises three wyverns; WP27 credits (`:140-156`).
#[test]
fn paoka_wyverns_and_credit() {
    let mut fx = setup(19, QUEST_PAOKA);
    let paoka = summon_at(&mut fx.map, PAOKA_ENTRY, near_player(0.0));
    fx.map.quest_script_on_accept(fx.player, paoka, QUEST_PAOKA);
    fx.map.creature_script_escort_waypoint_reached(paoka, 15);
    assert_eq!(count_entry(&fx.map, WYVERN_ENTRY), 3);
    fx.map.creature_script_escort_waypoint_reached(paoka, 27);
    assert_eq!(quest_status(&fx, QUEST_PAOKA), 1);
}

/// Volcor stealth chain completes at the last point
/// (`darkshore.cpp:564-584`).
#[test]
fn volcor_stealth_completion() {
    let mut fx = setup(20, QUEST_STEALTH);
    let volcor = summon_at(&mut fx.map, VOLCOR_ENTRY, near_player(0.0));
    fx.map
        .quest_script_on_accept(fx.player, volcor, QUEST_STEALTH);
    fx.map.creature_script_movement_inform(volcor, 5);
    assert_eq!(quest_status(&fx, QUEST_STEALTH), 1);
    // `DisappearAndDie`: dead on the spot, respawn scheduled —
    // the row stays (respawn machinery owns removal).
    assert!(fx.map.creature(volcor).is_some_and(|c| !c.unit.is_alive()));
}
