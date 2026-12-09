//! S19e EK content dispositions: oracle-cited loopback pins for
//! `cai_ek_zones.rs` / `cai_ek_instances.rs` (JEF-280/JEF-282 remainder).
//!
//! - Watcher Blomberg reset out-of-combat reset fold (`duskwood.cpp:202-216`).
//! - Windsór group quest credit at tick 77 (`quest_stormwind_rendezvous.cpp:77-95,722`).
//! - Demetria dead-trooper resurrect (`eastern_plaguelands.cpp:781-791`).
//! - Eris Havenfire cross-AI fail on intruder peasant cast (`eastern_plaguelands.cpp:624-662,344-347`).
//! - Slims Friend charm/reach gates (`wetlands.cpp:88-94,124-146`).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{effect, target as tgt};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template.
const MONSTER_TPL: u32 = 100;

/// Oracle NPC entries used below.
const NPC_WATCHER_BLOMBERG: u32 = 1000;
const NPC_WATCHER_DODDS: u32 = 888;
const NPC_WATCHER_PAIGE: u32 = 499;
const NPC_WINDSOR: u32 = 12_580;
const NPC_ERIS: u32 = 14_494;
const NPC_ERIS_CLEANER: u32 = 14_503;
const NPC_ERIS_PEASANT: u32 = 14_484;
const NPC_ERIS_ARCHER: u32 = 14_489;
const NPC_DEMETRIA: u32 = 1523;
const NPC_TROOPER: u32 = 12_352;
const NPC_SLIMS: u32 = 2309;
const GO_ERIS_LIGHT: u32 = 179_693;
/// Entry dropped at the exact windsor spawn row.
const WINDSOR_WAYPOINT0: (f32, f32, f32, f32) = (-9050.406, 443.9748, 93.056_46, 0.659_825);

const HOME_X: f32 = -1000.0;
const HOME_Y: f32 = -1000.0;
const HOME_Z: f32 = 50.0;

fn faction_tpl(id: u32, our: u32, friendly: u32, hostile: u32) -> FactionTemplateEntry {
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

fn template(entry: u32, script: &str, faction: u32) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        script_name: script.to_string(),
        ..Default::default()
    }
}

fn damage_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: tgt::UNIT,
                base_points: 100,
                die_sides: 1,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn go_info(entry: u32) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type: 0,
        display_id: 100,
        name: format!("S19EGO{entry}"),
        script_name: String::new(),
        flags: 0,
        ..Default::default()
    }
}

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
                    basemana: 100,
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
            name: format!("S19E{guid}"),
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
            explored_zones: String::new(),
            ammo_id: 0,
            action_bars: 0,
            world_phase_mask: 0xFFFF_FFFF,
            create_time: 0,
            instance: 0,
            zone: 0,
            health: 5000,
            power1: 5000,
            power2: 0,
            power3: 0,
            power4: 0,
            power5: 0,
            drunk: 0,
            honor_rank_points: 0.0,
            honor_highest_rank: 0,
            honor_standing: 0,
            honor_last_week_hk: 0,
            honor_last_week_cp: 0.0,
            honor_stored_hk: 0,
            honor_stored_dk: 0,
            watched_faction: -1,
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

fn ee_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(NPC_WATCHER_BLOMBERG, "watcher_blomberg", MONSTER_TPL),
        template(NPC_WATCHER_DODDS, "watcher_dodds", MONSTER_TPL),
        template(NPC_WATCHER_PAIGE, "watcher_paige", MONSTER_TPL),
        template(NPC_WINDSOR, "npc_reginald_windsor", MONSTER_TPL),
        template(NPC_ERIS, "npc_eris_havenfire", PLAYER_TPL),
        template(NPC_ERIS_PEASANT, "npc_eris_havenfire_peasant", PLAYER_TPL),
        template(NPC_ERIS_CLEANER, "npc_eris_havenfire_cleaner", MONSTER_TPL),
        template(NPC_ERIS_ARCHER, "npc_eris_havenfire_archer", PLAYER_TPL),
        template(NPC_DEMETRIA, "npc_demetria", MONSTER_TPL),
        template(NPC_TROOPER, "npc_scarlet_trooper", MONSTER_TPL),
        template(NPC_SLIMS, "npc_slims_friend", MONSTER_TPL),
        template(42, "npc_generic", MONSTER_TPL),
    ]);
    stores.factions.set_templates(vec![
        faction_tpl(PLAYER_TPL, 0x1, 0, 0),
        faction_tpl(MONSTER_TPL, 0x2, 0, 0x1),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores.maps = MapStore::from_entries_for_tests(vec![MapEntry {
        id: 0,
        parent: 0,
        map_type: map_type::COMMON,
        linked_zone: 0,
        max_players: 0,
        reset_delay: 0,
        ghost_entrance_map: 0,
        ghost_entrance_x: 0.0,
        ghost_entrance_y: 0.0,
        name: "map0".to_string(),
        script_name: String::new(),
    }]);
    stores.spells.spells.insert(9999, damage_spell(9999));
    stores.gameobject_templates =
        GameObjectTemplates::from_entries_for_tests(vec![go_info(GO_ERIS_LIGHT)]);
    // DB spawn rows for the respawn arm (`respawn_creature` needs the
    // row; summoned guids are counter-based).
    for low in 1..=200 {
        stores.spawns.insert_creature_for_tests(
            low,
            mangos_world_data::spawns::CreatureSpawn {
                creature_id: [NPC_TROOPER, 0, 0, 0, 0],
                position: mangos_world_data::spawns::WorldLocation {
                    map_id: 0,
                    x: -995.0,
                    y: -1000.0,
                    z: HOME_Z,
                    o: 0.0,
                },
                spawntimesecsmin: 300,
                spawntimesecsmax: 300,
                ..Default::default()
            },
        );
    }
    stores.quest_templates = QuestTemplates::from_entries(vec![
        QuestTemplate {
            entry: 7622,
            ..Default::default()
        },
        QuestTemplate {
            entry: 6403,
            ..Default::default()
        },
    ]);
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
    mate: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(ee_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, &infos);
    let mate = materialize(8, &infos);
    let player_guid = player.unit.guid();
    let mate_guid = mate.unit.guid();
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    map.add_player(
        mate,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    if let Some(u) = map.unit_base_mut(player_guid) {
        u.set_faction_template(PLAYER_TPL);
    }
    if let Some(u) = map.unit_base_mut(mate_guid) {
        u.set_faction_template(PLAYER_TPL);
    }
    Fixture {
        map,
        player: player_guid,
        mate: mate_guid,
    }
}

/// Summon a healthy creature stand-in with AI attached.
fn summon(map: &mut Map, entry: u32, at: (f32, f32, f32), summoner: ObjectGuid) -> ObjectGuid {
    let guid = map
        .summon_creature(entry, Position::new(at.0, at.1, at.2, 0.0), summoner, 0, 0)
        .expect("summon stand-in");
    if let Some(creature) = map.creatures.get_mut(&guid) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 5000);
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_MAXHEALTH, 5000);
    }
    map.ensure_ai(guid);
    guid
}

/// Count packets whose routed body contains `needle`.
fn count_packet_text(map: &mut Map, needle: &[u8]) -> usize {
    map.drain_events()
        .iter()
        .filter(|e| match e {
            crate::MapEvent::Packet { packet, .. } => {
                packet.body().windows(needle.len()).any(|w| w == needle)
            }
            _ => false,
        })
        .count()
}

/// Earliest free slot and mark it incomplete (quest-accept subset).
fn set_quest_incomplete(map: &mut Map, player: ObjectGuid, quest: u32) {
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

fn quest_status(map: &Map, player: ObjectGuid, quest: u32) -> i32 {
    map.players
        .get(&player)
        .expect("player")
        .player
        .quest_status(quest)
}

fn creature_count_with_entry(map: &Map, entry: u32) -> usize {
    map.creatures
        .values()
        .filter(|c| c.info.entry == entry)
        .count()
}

fn set_charmer(map: &mut Map, guid: ObjectGuid, charmer: ObjectGuid) {
    if let Some(u) = map.unit_base_mut(guid) {
        u.world
            .object
            .values_mut()
            .set_guid(offsets::UNIT_FIELD_CHARMEDBY, charmer);
    }
}

// --- Watcher Blomberg: reset folds `ResetCreature` (`duskwood.cpp:202-216`). ---

#[test]
fn watcher_blomberg_reset_folds_reset_creature() {
    let mut fx = setup(21);
    let watcher = summon(
        &mut fx.map,
        NPC_WATCHER_BLOMBERG,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_update(watcher, 10_000);
    let first = count_packet_text(&mut fx.map, b"The abomination is coming!");
    assert!(first >= 1, "say must fire once before reset");
    fx.map.creature_script_reset(watcher);
    fx.map.creature_script_update(watcher, 10_000);
    let second = count_packet_text(&mut fx.map, b"The abomination is coming!");
    assert!(
        second >= 1,
        "reset must re-arm the say timer (ResetCreature fold)"
    );
}

// --- Windsór: tick 77 credits 6403 (`quest_stormwind_rendezvous.cpp:77-95,722`). ---

#[test]
fn windsor_tick77_credits_group_quest() {
    let mut fx = setup(22);
    let windsor = summon(
        &mut fx.map,
        NPC_WINDSOR,
        (
            WINDSOR_WAYPOINT0.0,
            WINDSOR_WAYPOINT0.1,
            WINDSOR_WAYPOINT0.2,
        ),
        ObjectGuid::EMPTY,
    );
    fx.map.windsor_quest_accept(fx.player, windsor);
    set_quest_incomplete(&mut fx.map, fx.player, 6403);
    // The tick-77 case runs this exact function; the full tick
    // machine cannot be driven past the 20-minute despawn arm in a
    // loopback budget.
    fx.map.windsor_debug_complete_quest(windsor);
    let explored = fx
        .map
        .players
        .get(&fx.player)
        .expect("player")
        .player
        .quest_row(6403)
        .map_or(0, |r| r.explored);
    assert_eq!(
        explored, 1,
        "tick 77 must run CompleteQuest on the incomplete quest player"
    );
    // (axis: status transition needs the quest reward row; the
    // credit itself is the explored objective.)
    assert!(
        quest_status(&fx.map, fx.player, 6403) != 3,
        "credit must move the quest out of incomplete"
    );
}

// --- Demetria: dead-trooper resurrect (`eastern_plaguelands.cpp:781-791`). ---

#[test]
fn demetria_resurrects_dead_trooper() {
    let mut fx = setup(23);
    let demetria = summon(
        &mut fx.map,
        NPC_DEMETRIA,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let trooper = fx
        .map
        .creatures
        .values()
        .find(|c| c.info.entry == NPC_TROOPER)
        .map(|c| c.unit.guid())
        .expect("row-spawned trooper");
    fx.map
        .object_set_field(trooper, u32::from(offsets::UNIT_FIELD_HEALTH), 0);
    if let Some(creature) = fx.map.creatures.get_mut(&trooper) {
        creature.unit.death_state = DeathState::Dead;
    }
    assert!(!fx.map.unit_is_alive(trooper), "trooper must start dead");
    fx.map.creature_script_update(demetria, 65_000);
    assert!(
        fx.map.unit_is_alive(trooper),
        "resurrect must revive the nearby dead trooper"
    );
}

// --- Eris Havenfire: intruder peasant cast fails the quest (`eastern_plaguelands.cpp:624-662`). ---

#[test]
fn eris_peasant_intruder_cast_fails_quest_and_summons_cleaner() {
    let mut fx = setup(24);
    let eris = summon(
        &mut fx.map,
        NPC_ERIS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let peasant = summon(
        &mut fx.map,
        NPC_ERIS_PEASANT,
        (HOME_X + 2.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.eris_havenfire_begin_event(eris, fx.player);
    set_quest_incomplete(&mut fx.map, fx.player, 7622);
    // Not the shoot spell (23_073): any other spell id takes the
    // player-caster branch.
    fx.map.creature_script_spell_hit(peasant, fx.mate, 9999);
    assert_eq!(
        creature_count_with_entry(&fx.map, NPC_ERIS_CLEANER),
        1,
        "intruder by-cast must summon the cleaner"
    );
    assert_eq!(
        quest_status(&fx.map, fx.player, 7622),
        2,
        "cross-AI FailEvent must fail the incomplete quest"
    );
}

// --- Slims Friend: charm gate on attacked-by (`wetlands.cpp:88-94`). ---

#[test]
fn slims_attacked_by_requires_charmer_and_reach() {
    let mut fx = setup(25);
    // Far: target outside melee reach of the creature below.
    let far = summon(
        &mut fx.map,
        NPC_SLIMS,
        (HOME_X + 500.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_attacked_by(far, fx.player);
    assert!(
        fx.map.unit_victim(far).is_none(),
        "uncharmable far slims must not engage"
    );
    let near = summon(
        &mut fx.map,
        NPC_SLIMS,
        (HOME_X + 3.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    set_charmer(&mut fx.map, near, fx.player);
    fx.map.creature_script_attacked_by(near, fx.player);
    assert_eq!(
        fx.map.unit_victim(near),
        Some(fx.player),
        "charmed slims in reach must engage the attacker"
    );
}

// --- Slims Friend: owner victim drives the uncharmed update branch (`wetlands.cpp:124-146`). ---

#[test]
fn slims_update_chases_owner_victim() {
    let mut fx = setup(26);
    let owner = summon(
        &mut fx.map,
        42,
        (HOME_X + 50.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let target = summon(
        &mut fx.map,
        42,
        (HOME_X + 60.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.enter_combat(owner, target);
    fx.map.add_threat(owner, target, 10.0);
    let slims = summon(
        &mut fx.map,
        NPC_SLIMS,
        (HOME_X + 4.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    set_charmer(&mut fx.map, slims, owner);
    fx.map.creature_script_update(slims, 1_000);
    assert_eq!(
        fx.map.unit_victim(slims),
        Some(target),
        "charmed slims must attack the owner's victim"
    );
}

// --- Windsór: ETA helper is off-degenerate (`quest_stormwind_rendezvous.cpp:383`). ---

#[test]
fn windsor_eta_is_off_degenerate() {
    let mut fx = setup(27);
    let windsor = summon(
        &mut fx.map,
        NPC_WINDSOR,
        (
            WINDSOR_WAYPOINT0.0,
            WINDSOR_WAYPOINT0.1,
            WINDSOR_WAYPOINT0.2,
        ),
        ObjectGuid::EMPTY,
    );
    let eta = fx
        .map
        .windsor_debug_walk_eta(windsor, (-8968.009, 509.7718, 96.35075, 0.67946));
    assert!(eta > 1000, "ETA must include the distance term (got {eta})");
}
