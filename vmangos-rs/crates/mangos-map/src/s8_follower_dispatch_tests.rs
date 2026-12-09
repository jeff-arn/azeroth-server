//! S8 (JEF-281b) proofs: the FollowerAI-derived framework against the
//! C++ oracle plus the event-dispatch seams — one representative
//! follower (`npc_mist`: accept, follow, proximity credit + complete,
//! death/abandon cleanup) and one event-dispatch arm per family
//! (foulweald spell-hit `EventEnded`, D20 evade re-acquire x3,
//! D26 engineer destroy, killer-threaded just-died x2). All against
//! fixture stores, no DB or client data.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::content::{CreatureScriptAi, GoAiState};
use crate::escort::{STATE_FOLLOW_COMPLETE, STATE_FOLLOW_INPROGRESS};
use crate::map::{Map, MapConfig};
use crate::motion::HOME_MOTION_TYPE;
use crate::stores::WorldStores;

/// Player template id under test.
const PLAYER_TPL: u32 = 1;
/// Monster template id: hostile to the player template.
const MONSTER_TPL: u32 = 100;
/// Mist entry.
const MIST_ENTRY: u32 = 9_101;
/// Arynia entry (mist credit target).
const ARYNIA_ENTRY: u32 = 3_519;
/// Enraged foulweald entry.
const ENRAGED_ENTRY: u32 = 9_102;
/// Archaedas entry.
const ARCH_ENTRY: u32 = 9_203;
/// Archaedas minion entry.
const MINION_ENTRY: u32 = 9_204;
/// Stone keeper entry.
const KEEPER_ENTRY: u32 = 9_205;
/// Tendris entry.
const TENDRIS_ENTRY: u32 = 9_206;
/// Tendris spirit entry.
const HORSE_ENTRY: u32 = 14_566;
/// Hakkari doctor entry.
const HAKKARI_ENTRY: u32 = 9_207;
/// Hakkari spirit entry.
const SPIRIT_ENTRY: u32 = 15_009;
/// Cultist engineer entry.
const ENGINEER_ENTRY: u32 = 16_230;
/// Shadow of doom entry.
const SHADOW_ENTRY: u32 = 16_143;
/// Foulweald mound GO entry.
const MOUND_ENTRY: u32 = 178_206;
/// Karang's banner GO entry.
const BANNER_ENTRY: u32 = 178_205;
/// Mist quest.
const MIST_QUEST: u32 = 938;
/// Necrotic rune item.
const RUNE_ITEM: u32 = 22_484;
/// Destroy-banner spell.
const DESTROY_BANNER_2: u32 = 20_783;
/// Summon display stand-in.
const DISPLAY_ID: u32 = 100;
/// GO display stand-in.
const GO_DISPLAY: u32 = 6_671;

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

fn go_info(entry: u32) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type: 22,
        display_id: GO_DISPLAY,
        name: "S8".into(),
        size: 1.0,
        ..Default::default()
    }
}

fn s8_stores_with_shadow(with_shadow: bool) -> WorldStores {
    let mut stores = WorldStores::empty();
    let mut creatures = vec![
        info(MIST_ENTRY, MONSTER_TPL, "npc_mist"),
        info(ARYNIA_ENTRY, MONSTER_TPL, ""),
        info(ENRAGED_ENTRY, MONSTER_TPL, "npc_enraged_foulweald"),
        info(ARCH_ENTRY, MONSTER_TPL, "boss_archaedas"),
        info(MINION_ENTRY, MONSTER_TPL, "mob_archaedas_minions"),
        info(KEEPER_ENTRY, MONSTER_TPL, "mob_stone_keeper"),
        info(TENDRIS_ENTRY, MONSTER_TPL, "boss_tendris_warpwood"),
        info(HORSE_ENTRY, MONSTER_TPL, ""),
        info(HAKKARI_ENTRY, MONSTER_TPL, "npc_hakkari_doctor"),
        info(SPIRIT_ENTRY, MONSTER_TPL, ""),
        info(
            ENGINEER_ENTRY,
            MONSTER_TPL,
            "scourge_invasion_cultist_engineer",
        ),
        info(SHADOW_ENTRY, MONSTER_TPL, ""),
    ];
    // The fail-summon variant drops the shadow row so the summon
    // fails and the runes must survive.
    if !with_shadow {
        creatures.retain(|c| c.entry != SHADOW_ENTRY);
    }
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(creatures);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: DISPLAY_ID,
            ..Default::default()
        }]);
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![
        go_info(MOUND_ENTRY),
        go_info(BANNER_ENTRY),
    ]);
    stores.factions.set_templates(vec![
        tpl(PLAYER_TPL, 0x1, 0, 0),
        tpl(MONSTER_TPL, 0x2, 0, 0x1),
    ]);
    stores.quest_templates = QuestTemplates::from_entries(vec![QuestTemplate {
        entry: MIST_QUEST,
        method: 2,
        ..Default::default()
    }]);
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

fn inv_row(item_guid: u32, item_id: u32, count: u32, slot: u8) -> InventoryRow {
    InventoryRow {
        item: ItemInstanceRow {
            creator_guid: 0,
            gift_creator_guid: 0,
            count,
            duration: 0,
            charges: "0 0 0 0 0 ".to_string(),
            flags: 0,
            enchantments: "0 ".to_string(),
            random_property_id: 0,
            durability: 0,
            text: 0,
            item_guid,
            item_id,
            generated_loot: 0,
        },
        bag: 0,
        slot,
    }
}

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32, quest: u32, status: i32, inventory: Vec<InventoryRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S8{guid}"),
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
        quest_status: vec![mangos_db::character_load::QuestStatusRow {
            quest,
            status,
            rewarded: 0,
            explored: 0,
            timer: 0,
            mob_count: [0; 4],
            item_count: [0; 4],
            reward_choice: 0,
        }],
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

fn materialize(
    guid: u32,
    infos: &mangos_world_data::player_info::PlayerInfos,
    quest: u32,
    status: i32,
    inventory: Vec<InventoryRow>,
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
    Player::materialize(test_load(guid, quest, status, inventory), &inputs).expect("materialize")
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup(seed: u64, quest: u32, status: i32, inventory: Vec<InventoryRow>) -> Fixture {
    setup_with_shadow(seed, quest, status, inventory, true)
}

fn setup_with_shadow(
    seed: u64,
    quest: u32,
    status: i32,
    inventory: Vec<InventoryRow>,
    with_shadow: bool,
) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s8_stores_with_shadow(with_shadow));
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let respawns = RespawnTimes::default();
    map.add_player(
        materialize(7, &infos, quest, status, inventory),
        &respawns,
        1_800_000_000,
        0,
    );
    let player = map.players.keys().next().copied().expect("player added");
    if let Some(u) = map.unit_base_mut(player) {
        u.set_faction_template(PLAYER_TPL);
    }
    // Quest 938 sits in log slot 0 for the credit/fail arms.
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
        Some(CreatureScriptAi::Mist(_)) => "mist".to_string(),
        Some(CreatureScriptAi::Archaedas(_)) => "archaedas".to_string(),
        Some(CreatureScriptAi::ArchaedasMinion(_)) => "minion".to_string(),
        Some(CreatureScriptAi::StoneKeeper(_)) => "keeper".to_string(),
        Some(CreatureScriptAi::TendrisWarpwood(_)) => "tendris".to_string(),
        Some(CreatureScriptAi::HakkariDoctor(_)) => "hakkari".to_string(),
        Some(CreatureScriptAi::EnragedFoulweald(_)) => "enraged".to_string(),
        Some(CreatureScriptAi::CultistEngineer(_)) => "engineer".to_string(),
        _ => "other".to_string(),
    }
}

/// Quest accept starts the follow: leader + quest + Darnassus faction
/// recorded, NPC flags cleared (`teldrassil.cpp:95-108`).
#[test]
fn mist_accept_starts_follow() {
    let mut fx = setup(1, MIST_QUEST, 3, vec![]);
    let mist = summon_at(&mut fx.map, MIST_ENTRY, (0.0, 0.0, 0.0));
    assert_eq!(script_of(&fx.map, mist), "mist");
    fx.map.quest_script_on_accept(fx.player, mist, MIST_QUEST);
    assert!(fx.map.escort_has_state(mist, STATE_FOLLOW_INPROGRESS));
    assert_eq!(fx.map.follower_leader(mist), Some(fx.player));
    assert_eq!(fx.map.unit_faction_template_id(mist), 79);
}

/// Reaching Arynia within 10yd credits quest 938 and completes the
/// follow (`teldrassil.cpp:55-81`).
#[test]
fn mist_proximity_credits_and_completes() {
    let mut fx = setup(2, MIST_QUEST, 3, vec![]);
    let mist = summon_at(&mut fx.map, MIST_ENTRY, (0.0, 0.0, 0.0));
    let _arynia = summon_at(&mut fx.map, ARYNIA_ENTRY, (5.0, 0.0, 0.0));
    fx.map.quest_script_on_accept(fx.player, mist, MIST_QUEST);
    fx.map
        .creature_script_move_in_line_of_sight(mist, fx.player);
    assert_eq!(quest_status(&fx, MIST_QUEST), 1, "quest credited complete");
    assert!(fx.map.escort_has_state(mist, STATE_FOLLOW_COMPLETE));
}

/// No Arynia in range: the proximity arm stays silent.
#[test]
fn mist_proximity_without_arynia_is_silent() {
    let mut fx = setup(3, MIST_QUEST, 3, vec![]);
    let mist = summon_at(&mut fx.map, MIST_ENTRY, (0.0, 0.0, 0.0));
    fx.map.quest_script_on_accept(fx.player, mist, MIST_QUEST);
    fx.map
        .creature_script_move_in_line_of_sight(mist, fx.player);
    assert_eq!(quest_status(&fx, MIST_QUEST), 3, "quest still incomplete");
    assert!(!fx.map.escort_has_state(mist, STATE_FOLLOW_COMPLETE));
}

/// A completed follow despawns on the next follower tick
/// (`ScriptedFollowerAI.cpp:193-198`).
#[test]
fn mist_completed_tick_despawns() {
    let mut fx = setup(4, MIST_QUEST, 3, vec![]);
    let mist = summon_at(&mut fx.map, MIST_ENTRY, (0.0, 0.0, 0.0));
    let _arynia = summon_at(&mut fx.map, ARYNIA_ENTRY, (5.0, 0.0, 0.0));
    fx.map.quest_script_on_accept(fx.player, mist, MIST_QUEST);
    fx.map
        .creature_script_move_in_line_of_sight(mist, fx.player);
    fx.map.update_escorts(400);
    assert!(
        !fx.map.escorts.contains_key(&mist),
        "completed follow despawned"
    );
}

/// Follower death fails the quest for the leader
/// (`ScriptedFollowerAI.cpp:95-122`).
#[test]
fn mist_death_fails_quest() {
    let mut fx = setup(5, MIST_QUEST, 3, vec![]);
    let mist = summon_at(&mut fx.map, MIST_ENTRY, (0.0, 0.0, 0.0));
    fx.map.quest_script_on_accept(fx.player, mist, MIST_QUEST);
    fx.map.kill_unit(mist, Some(fx.player));
    assert_eq!(quest_status(&fx, MIST_QUEST), 2, "quest failed");
    assert!(!fx.map.escorts.contains_key(&mist), "dead follow cleared");
}

/// Quest abandon (status leaves INCOMPLETE) aborts the follow without
/// failing (`ScriptedFollowerAI.cpp:232-247`).
#[test]
fn mist_abandon_disappears_without_fail() {
    let mut fx = setup(6, MIST_QUEST, 3, vec![]);
    let mist = summon_at(&mut fx.map, MIST_ENTRY, (0.0, 0.0, 0.0));
    fx.map.quest_script_on_accept(fx.player, mist, MIST_QUEST);
    set_quest_status(&mut fx, MIST_QUEST, 0);
    fx.map.update_escorts(400);
    assert!(
        !fx.map.escorts.contains_key(&mist),
        "abandoned follow disappeared"
    );
    assert_eq!(quest_status(&fx, MIST_QUEST), 0, "no fail written");
}

fn quest_status(fx: &Fixture, quest: u32) -> i32 {
    fx.map
        .players
        .get(&fx.player)
        .map_or(-1, |e| e.player.quest_status(quest))
}

fn set_quest_status(fx: &mut Fixture, quest: u32, status: i32) {
    if let Some(entry) = fx.map.players.get_mut(&fx.player) {
        entry.player.set_quest_status(quest, status);
        if let Some(row) = entry
            .player
            .deferred
            .quest_status
            .iter_mut()
            .find(|r| r.quest == quest)
        {
            row.status = status;
        }
    }
}

/// The destroy-banner spell-hit ends the mound event: the banner is
/// despawned and the mound resets (`ashenvale.cpp:611-622`).
#[test]
fn enraged_spell_hit_ends_mound_event() {
    let mut fx = setup(7, MIST_QUEST, 3, vec![]);
    let fox = summon_at(&mut fx.map, ENRAGED_ENTRY, (0.0, 0.0, 0.0));
    assert_eq!(script_of(&fx.map, fox), "enraged");
    let mound = fx
        .map
        .create_dynamic_gameobject(MOUND_ENTRY, Position::new(1.0, 0.0, 0.0, 0.0), [0.0; 4])
        .expect("mound");
    let banner = fx
        .map
        .create_dynamic_gameobject(BANNER_ENTRY, Position::new(1.0, 0.0, 0.0, 0.0), [0.0; 4])
        .expect("banner");
    fx.map.go_ai.insert(
        mound,
        GoAiState::for_script("go_foulweald_totem_mound").expect("mound ai"),
    );
    // Wrong spell: silent.
    fx.map.creature_script_spell_hit(fox, fx.player, 1);
    assert!(fx.map.gameobjects.contains_key(&banner));
    // Destroy-banner spell: banner gone, mound reset.
    fx.map
        .creature_script_spell_hit(fox, fx.player, DESTROY_BANNER_2);
    assert!(
        !fx.map.gameobjects.contains_key(&banner),
        "banner despawned by EventEnded"
    );
    assert!(
        matches!(
            fx.map.go_ai.get(&mound),
            Some(GoAiState::FoulwealdTotemMound(_))
        ),
        "mound state kept after EventEnded"
    );
}

/// D20: archaedas re-acquires a room-hostile and skips the reset.
#[test]
fn archaedas_evade_reacquires_in_room() {
    let mut fx = setup(8, MIST_QUEST, 3, vec![]);
    let arch = summon_at(&mut fx.map, ARCH_ENTRY, (0.0, 0.0, 0.0));
    assert_eq!(script_of(&fx.map, arch), "archaedas");
    fx.map
        .relocate_unit(fx.player, Position::new(10.0, 0.0, 0.0, 0.0));
    assert!(fx.map.creature_script_enter_evade(arch), "re-acquired");
    assert_eq!(fx.map.unit_victim(arch), Some(fx.player));
}

/// D20: archaedas with no room-hostile runs the fail path.
#[test]
fn archaedas_evade_without_target_fails() {
    let mut fx = setup(9, MIST_QUEST, 3, vec![]);
    let arch = summon_at(&mut fx.map, ARCH_ENTRY, (0.0, 0.0, 0.0));
    fx.map
        .relocate_unit(fx.player, Position::new(500.0, 0.0, 0.0, 0.0));
    assert!(!fx.map.creature_script_enter_evade(arch), "no re-acquire");
    assert_eq!(fx.map.unit_victim(arch), None);
}

/// D20: a re-acquired evade keeps the creature in combat and off the
/// walk-home generator.
#[test]
fn reacquired_evade_skips_walk_home() {
    let mut fx = setup(10, MIST_QUEST, 3, vec![]);
    let arch = summon_at(&mut fx.map, ARCH_ENTRY, (0.0, 0.0, 0.0));
    fx.map
        .relocate_unit(fx.player, Position::new(10.0, 0.0, 0.0, 0.0));
    fx.map.enter_evade_mode(arch);
    assert_eq!(fx.map.unit_victim(arch), Some(fx.player));
    assert!(fx.map.ai_in_combat(arch), "back in combat");
    assert_ne!(
        fx.map.motion_type_of(arch),
        HOME_MOTION_TYPE,
        "no walk home after re-acquire"
    );
}

/// D20: minion prefers the nearest hostile, keeper re-acquires the
/// same way; both skip the reset when they do.
#[test]
fn minion_and_keeper_evade_reacquire() {
    let mut fx = setup(11, MIST_QUEST, 3, vec![]);
    let minion = summon_at(&mut fx.map, MINION_ENTRY, (0.0, 0.0, 0.0));
    let keeper = summon_at(&mut fx.map, KEEPER_ENTRY, (0.0, 0.0, 0.0));
    assert_eq!(script_of(&fx.map, minion), "minion");
    assert_eq!(script_of(&fx.map, keeper), "keeper");
    fx.map
        .relocate_unit(fx.player, Position::new(10.0, 0.0, 0.0, 0.0));
    assert!(fx.map.creature_script_enter_evade(minion));
    assert_eq!(fx.map.unit_victim(minion), Some(fx.player));
    assert!(fx.map.creature_script_enter_evade(keeper));
    assert_eq!(fx.map.unit_victim(keeper), Some(fx.player));
}

/// D20: minion with no hostile and no instance data runs the base.
#[test]
fn minion_evade_without_target_runs_base() {
    let mut fx = setup(12, MIST_QUEST, 3, vec![]);
    let minion = summon_at(&mut fx.map, MINION_ENTRY, (0.0, 0.0, 0.0));
    fx.map
        .relocate_unit(fx.player, Position::new(500.0, 0.0, 0.0, 0.0));
    assert!(!fx.map.creature_script_enter_evade(minion));
}

/// Tendris dies: the spirit is summoned at the killer
/// (`boss_tendris_warpwood.cpp:50`).
#[test]
fn tendris_just_died_summons_at_killer() {
    let mut fx = setup(13, MIST_QUEST, 3, vec![]);
    let tendris = summon_at(&mut fx.map, TENDRIS_ENTRY, (0.0, 0.0, 0.0));
    assert_eq!(script_of(&fx.map, tendris), "tendris");
    fx.map
        .relocate_unit(fx.player, Position::new(30.0, 4.0, 0.0, 1.0));
    fx.map.creature_script_just_died(tendris, Some(fx.player));
    let horse = fx
        .map
        .creatures
        .values()
        .find(|c| c.info.entry == HORSE_ENTRY)
        .expect("spirit summoned");
    let hp = horse.unit.world.position();
    assert!((hp.x - 30.0).abs() < 0.01 && (hp.y - 4.0).abs() < 0.01);
}

/// Hakkari dies: the spirit is summoned on the killer and attacks it
/// (`zulgurub_trash.cpp:242`).
#[test]
fn hakkari_just_died_attacks_killer() {
    let mut fx = setup(14, MIST_QUEST, 3, vec![]);
    let doctor = summon_at(&mut fx.map, HAKKARI_ENTRY, (0.0, 0.0, 0.0));
    assert_eq!(script_of(&fx.map, doctor), "hakkari");
    fx.map
        .relocate_unit(fx.player, Position::new(30.0, 4.0, 0.0, 0.0));
    fx.map.creature_script_just_died(doctor, Some(fx.player));
    let spirit = fx
        .map
        .creatures
        .values()
        .find(|c| c.info.entry == SPIRIT_ENTRY)
        .expect("spirit summoned");
    assert_eq!(fx.map.unit_victim(spirit.unit.guid()), Some(fx.player));
}

/// D26: the 7166 arm summons the shadow even with no invoker; without
/// one the rune destroy is skipped, not faked.
#[test]
fn engineer_7166_without_invoker_summons_only() {
    let runes = vec![inv_row(9_001, RUNE_ITEM, 8, 23)];
    let mut fx = setup(15, MIST_QUEST, 3, runes);
    let eng = summon_at(&mut fx.map, ENGINEER_ENTRY, (0.0, 0.0, 0.0));
    assert_eq!(script_of(&fx.map, eng), "engineer");
    fx.map.cultist_engineer_on_script_event(eng, 7166, None);
    assert!(
        fx.map
            .creatures
            .values()
            .any(|c| c.info.entry == SHADOW_ENTRY),
        "shadow summoned without invoker"
    );
    let left: u32 = fx.map.players.get(&fx.player).map_or(0, |e| {
        e.player
            .quest_destroy_candidates(RUNE_ITEM)
            .iter()
            .map(|(_, c)| c)
            .sum()
    });
    assert_eq!(left, 8, "runes untouched without invoker");
}

/// D26: with a player invoker the 7166 arm destroys 8 necrotic runes
/// (`scourge_invasion.cpp:831-844`).
#[test]
fn engineer_7166_with_invoker_destroys_runes() {
    let runes = vec![inv_row(9_001, RUNE_ITEM, 8, 23)];
    let mut fx = setup(16, MIST_QUEST, 3, runes);
    let eng = summon_at(&mut fx.map, ENGINEER_ENTRY, (0.0, 0.0, 0.0));
    fx.map
        .cultist_engineer_on_script_event(eng, 7166, Some(fx.player));
    let left: u32 = fx.map.players.get(&fx.player).map_or(0, |e| {
        e.player
            .quest_destroy_candidates(RUNE_ITEM)
            .iter()
            .map(|(_, c)| c)
            .sum()
    });
    assert_eq!(left, 0, "8 runes destroyed for the invoker");
}

/// D26 oracle order: a failed shadow summon burns no runes
/// (`scourge_invasion.cpp:836` gates the destroy).
#[test]
fn engineer_7166_failed_summon_keeps_runes() {
    let runes = vec![inv_row(9_001, RUNE_ITEM, 8, 23)];
    let mut fx = setup_with_shadow(17, MIST_QUEST, 3, runes, false);
    let eng = summon_at(&mut fx.map, ENGINEER_ENTRY, (0.0, 0.0, 0.0));
    fx.map
        .cultist_engineer_on_script_event(eng, 7166, Some(fx.player));
    assert!(
        !fx.map
            .creatures
            .values()
            .any(|c| c.info.entry == SHADOW_ENTRY),
        "no shadow without template"
    );
    let left: u32 = fx.map.players.get(&fx.player).map_or(0, |e| {
        e.player
            .quest_destroy_candidates(RUNE_ITEM)
            .iter()
            .map(|(_, c)| c)
            .sum()
    });
    assert_eq!(left, 8, "runes kept when the summon fails");
}
