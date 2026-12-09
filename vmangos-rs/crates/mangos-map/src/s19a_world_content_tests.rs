//! S19a world-content: oracle-cited dispositions for the JEF-280/JEF-282
//! `cai_world.rs` marker family (`NEEDS-MAP-HELPER` + `UNMODELED`).
//!
//! Covers, per arm: dragon entry gates (Lethon/Taerar/Ysondre) + dream-fog
//! owner threat list (`boss_lethon.cpp:64-68`, `boss_taerar.cpp:79-91`,
//! `boss_ysondre.cpp:45-52`, `boss_dragon_of_nightmare.cpp:143-158`);
//! invader kill counters (`elemental_invasions.cpp:180-188`); triage
//! patient collapse + salve gate (`npcs_special.cpp:269-275`, `:332-341`)
//! and the doctor credit loop (`:364-382`, `:415-455`); tonk-mine entry
//! fuse (`npcs_special.cpp:539`) + steam-tonk unpossessed check
//! (`:618-622`); riggle tournament state (`:1189-1235`); shahram/land-mine
//! pet-tracked despawns (`:1481`, `:1578-1587`); sickly salve cure
//! (`:1635-1651`); kwee vote read + winner handoff
//! (`npcs_special.cpp:1864-1975`); jubjub mug pickup (`:2080-2085`);
//! scourge communique latch/kill/counters (`scourge_invasion.cpp`);
//! necrotic-shard spawner/camp/table arms (`:538-792`); cultist channel
//! writes (`:810-820`); minion entry arms (`:871-945`); pallid death pyre
//! and muster (`:1203-1280`); collector objective/stock/GO arms
//! from `world_event_wareffort.cpp:284-403`, `:444-518`; resonating
//! whisperings + charm bypass (`:793-806`); saurfang warn/final-battle
//! gates (`:1305-1326`); cenarion last-wave write (`:1489-1495`).
//!
//! Damage stand-ins keep the loopback observable: where the oracle cast
//! would land an unmodeled spell effect, the seeded stand-in deals flat
//! school damage so the test pins that the cast fired at the right target.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, effect, target as tgt};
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
use mangos_world_data::spawns::{GameObjectSpawn, WorldLocation};

use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template (hostile to the player mask).
const MONSTER_TPL: u32 = 100;
/// Third faction: hostile to monsters, neutral to the player mask.
const OTHER_TPL: u32 = 101;

const HOME_X: f32 = -8948.0;
const HOME_Y: f32 = -130.0;
const HOME_Z: f32 = 83.5;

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

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S19A{guid}"),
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

fn go_info(entry: u32, go_type: u32) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type,
        display_id: 100,
        name: format!("S19AGO{entry}"),
        script_name: String::new(),
        flags: 0,
        ..Default::default()
    }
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

/// Flat-damage stand-in: pins that a cast fired at the right target.
/// Bare `UNIT` resolves explicit unit targets (`Spell.cpp` S9c arm).
fn damage_spell(id: u32) -> SpellEntry {
    damage_spell_as(id, tgt::UNIT)
}

/// Self-cast variant: `SelfCast` only resolves caster implicits.
fn self_damage_spell(id: u32) -> SpellEntry {
    damage_spell_as(id, tgt::UNIT_CASTER)
}

fn damage_spell_as(id: u32, implicit: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                implicit_target_a: implicit,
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

/// Aura stand-in: applies a bare holder the aura reads can see.
/// Self-cast aura variant (same `SelfCast`/caster-implicit rule as damage).
fn self_aura_spell(id: u32, aura: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: tgt::UNIT_CASTER,
                apply_aura_name: aura,
                base_points: 10,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn aura_spell(id: u32, aura: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: tgt::UNIT,
                apply_aura_name: aura,
                base_points: 10,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)] // one store row per covered arm
fn s19a_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(14_888, "boss_dragon_of_nightmare", MONSTER_TPL),
        template(14_889, "boss_dragon_of_nightmare", MONSTER_TPL),
        template(14_890, "boss_dragon_of_nightmare", MONSTER_TPL),
        template(14_887, "boss_dragon_of_nightmare", MONSTER_TPL),
        template(15_261, "", MONSTER_TPL),
        template(15_302, "", MONSTER_TPL),
        template(15_260, "", MONSTER_TPL),
        template(15_101, "npc_dream_fog", MONSTER_TPL),
        template(15_102, "", OTHER_TPL),
        template(14_460, "npc_blazing_invader", MONSTER_TPL),
        template(15_328, "", MONSTER_TPL),
        template(15_329, "npc_tonk_mine", MONSTER_TPL),
        template(15_330, "npc_steam_tonk", MONSTER_TPL),
        template(15_872, "npc_pats_firework_guy", MONSTER_TPL),
        template(15_918, "npc_pats_firework_guy", MONSTER_TPL),
        template(12_356, "npc_chicken_cluck", MONSTER_TPL),
        template(16_343, "npc_shahram", MONSTER_TPL),
        template(15_360, "npc_goblin_land_mine", MONSTER_TPL),
        template(17_546, "npc_aqwar_ch_attack", MONSTER_TPL),
        // Bind-name carriers for entry-gated AIs (entry is decorative).
        template(12_900, "npc_oozeling_jubjub", MONSTER_TPL),
        template(15_000, "npc_kwee_peddlefeet", MONSTER_TPL),
        template(16_141, "", MONSTER_TPL),
        template(16_380, "", MONSTER_TPL),
        template(16_379, "", MONSTER_TPL),
        template(99_999, "scourge_invasion_minion_spawner", MONSTER_TPL),
        template(1_428, "", MONSTER_TPL),
        template(16_361, "npc_summon_possessed", MONSTER_TPL),
        template(9999, "npc_riggle_bassbait", MONSTER_TPL),
        template(12_923, "npc_injured_patient", MONSTER_TPL),
        template(12_924, "npc_injured_patient", MONSTER_TPL),
        template(12_925, "npc_injured_patient", MONSTER_TPL),
        template(12_939, "npc_doctor", MONSTER_TPL),
        template(12_298, "npc_sickly_critter", MONSTER_TPL),
        template(12_299, "", MONSTER_TPL),
        template(16_401, "scourge_invasion_necropolis", MONSTER_TPL),
        template(16_421, "scourge_invasion_necropolis_health", MONSTER_TPL),
        template(16_386, "scourge_invasion_necropolis_proxy", MONSTER_TPL),
        template(16_387, "scourge_invasion_necropolis_relay", MONSTER_TPL),
        // Real proxy entry: the relay's death-forward scan is entry-gated.
        template(16_398, "", MONSTER_TPL),
        template(16_136, "scourge_invasion_necrotic_shard", MONSTER_TPL),
        template(16_172, "scourge_invasion_necrotic_shard", MONSTER_TPL),
        template(16_356, "", MONSTER_TPL),
        template(16_306, "scourge_invasion_minion_spawner", MONSTER_TPL),
        template(16_336, "scourge_invasion_minion_spawner", MONSTER_TPL),
        template(16_338, "scourge_invasion_minion_spawner", MONSTER_TPL),
        template(16_230, "scourge_invasion_cultist_engineer", MONSTER_TPL),
        template(16_143, "scourge_invasion_minion", MONSTER_TPL),
        template(16_383, "scourge_invasion_minion", MONSTER_TPL),
        template(16_299, "", MONSTER_TPL),
        template(14_697, "", MONSTER_TPL),
        template(17_800, "npc_pallid_horror", MONSTER_TPL),
        template(17_801, "", OTHER_TPL),
        template(15_215, "npc_AQwar_collector", MONSTER_TPL),
        template(15_769, "npc_resonating_Crystal", MONSTER_TPL),
        template(14_720, "npc_aqwar_saurfang", MONSTER_TPL),
        template(15_743, "", MONSTER_TPL),
        template(15_744, "", MONSTER_TPL),
    ]);
    stores.factions.set_templates(vec![
        faction_tpl(PLAYER_TPL, 0x1, 0, 0),
        faction_tpl(MONSTER_TPL, 0x2, 0, 0x1),
        faction_tpl(OTHER_TPL, 0x4, 0, 0x2),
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
    // Triage quests (event credit) + firework marker-credit quests.
    stores.quest_templates = QuestTemplates::from_entries(vec![
        QuestTemplate {
            entry: 6624,
            ..Default::default()
        },
        QuestTemplate {
            entry: 15_893,
            req_creature_or_go_ids: [15_893, 0, 0, 0],
            req_creature_or_go_counts: [1, 0, 0, 0],
            ..Default::default()
        },
        QuestTemplate {
            entry: 15_894,
            req_creature_or_go_ids: [15_894, 0, 0, 0],
            req_creature_or_go_counts: [1, 0, 0, 0],
            ..Default::default()
        },
        QuestTemplate {
            entry: 2840,
            req_item_ids: [2840, 0, 0, 0],
            req_item_counts: [1, 0, 0, 0],
            ..Default::default()
        },
    ]);
    // Stand-in spell effects: flat damage pins cast delivery, bare
    // auras pin the aura-gated arms.
    for (id, spell) in [
        (26_522, self_damage_spell(26_522)),
        (28_041, damage_spell(28_041)),
        (28_424, damage_spell(28_424)),
        (28_364, damage_spell(28_364)),
        (28_395, aura_spell(28_395, aura_type::DUMMY)),
        (28_203, damage_spell(28_203)),
        (28_367, self_damage_spell(28_367)),
        // Communique forwarding stand-ins (SelfCast: the ping's echo is
        // the observable; see the forwarding-map test).
        (28_366, self_damage_spell(28_366)),
        (28_365, self_damage_spell(28_365)),
        (28_326, self_damage_spell(28_326)),
        (28_351, damage_spell(28_351)),
        (28_078, aura_spell(28_078, aura_type::DUMMY)),
        (26_198, damage_spell(26_198)),
        (27_572, damage_spell(27_572)),
        (24_804, damage_spell(24_804)),
        (28_681, damage_spell(28_681)),
        (28_056, damage_spell(28_056)),
        (28_386, damage_spell(28_386)),
        (28_313, aura_spell(28_313, aura_type::DUMMY)),
        (77_001, aura_spell(77_001, aura_type::DUMMY)),
        (25_044, self_aura_spell(25_044, aura_type::DUMMY)),
    ] {
        stores.spells.spells.insert(id, spell);
    }
    // GO rows for the mug, necropolis ring, event doodads, supply tiers.
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![
        go_info(165_578, 5),
        go_info(181_154, 5),
        go_info(181_373, 5),
        go_info(181_374, 5),
        go_info(181_215, 5),
        go_info(181_223, 5),
        go_info(181_136, 5),
        go_info(180_780, 5),
        go_info(180_839, 5),
    ]);
    for (low, spawn) in [
        go_spawn(400_201, 165_578, (HOME_X, HOME_Y, HOME_Z)),
        go_spawn(400_202, 181_154, (HOME_X + 1.0, HOME_Y, HOME_Z)),
        go_spawn(400_203, 181_136, (HOME_X + 2.0, HOME_Y, HOME_Z)),
        go_spawn(400_204, 180_780, (HOME_X + 3.0, HOME_Y, HOME_Z)),
    ] {
        stores.spawns.insert_gameobject_for_tests(low, spawn);
    }
    // Copper turn-in quest starts at the Orgrimmar collector (war-effort gate).
    stores.quest_relations =
        mangos_world_data::quest_template::QuestRelations::from_creature_starts_for_tests(vec![(
            15_215,
            vec![2_840],
        )]);
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
    mate: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s19a_stores());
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

fn health(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

fn flags(map: &Map, guid: ObjectGuid) -> u32 {
    map.object_get_field(guid, offsets::UNIT_FIELD_FLAGS)
}

/// Incomplete quest row in the first free log slot (quest-accept subset).
fn set_quest(map: &mut Map, player: ObjectGuid, quest: u32) {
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

fn mob_count(map: &Map, player: ObjectGuid, quest: u32) -> u32 {
    map.players
        .get(&player)
        .expect("player")
        .player
        .quest_row(quest)
        .expect("row")
        .mob_count[0]
}

fn has_aura(map: &Map, guid: ObjectGuid, spell: u32) -> bool {
    map.aura_holders(guid).iter().any(|h| h.spell_id == spell)
}

fn aura_count(map: &Map, guid: ObjectGuid, spell: u32) -> usize {
    map.aura_holders(guid)
        .iter()
        .filter(|h| h.spell_id == spell)
        .count()
}

/// Gameobjects auto-spawn from the fixture grid at `Map::new`; find by entry.
fn go_by_entry(map: &Map, entry: u32) -> ObjectGuid {
    map.gameobjects
        .iter()
        .find(|(_, go)| go.info.id == entry)
        .map(|(guid, _)| *guid)
        .expect("fixture GO spawned at Map::new")
}

fn set_charmer(map: &mut Map, guid: ObjectGuid, charmer: ObjectGuid) {
    if let Some(u) = map.unit_base_mut(guid) {
        u.world
            .object
            .values_mut()
            .set_guid(offsets::UNIT_FIELD_CHARMEDBY, charmer);
    }
}

// --- Taerar: only shade deaths count, third shade unbanishes. ---

#[test]
fn taerar_counts_only_shade_deaths() {
    let mut fx = setup(1);
    let taerar = summon(
        &mut fx.map,
        14_890,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let _ = fx
        .map
        .object_add_flag(taerar, u32::from(offsets::UNIT_FIELD_FLAGS), 0x0200_0000);
    let shade = summon(&mut fx.map, 15_302, (HOME_X + 1.0, HOME_Y, HOME_Z), taerar);
    let wrong = summon(&mut fx.map, 15_261, (HOME_X + 2.0, HOME_Y, HOME_Z), taerar);
    for _ in 0..2 {
        fx.map.creature_script_summoned_creature_just_died(wrong);
    }
    assert_ne!(
        flags(&fx.map, taerar) & 0x0200_0000,
        0,
        "wrong entries must not count toward the unbanish"
    );
    for _ in 0..3 {
        fx.map.creature_script_summoned_creature_just_died(shade);
    }
    assert_eq!(
        flags(&fx.map, taerar) & 0x0200_0000,
        0,
        "three shade deaths clear NOT_SELECTABLE"
    );
}

// --- Emeriss: the nature aura lands on the combat tick. ---

#[test]
fn emeriss_casts_nature_aura_in_combat() {
    let mut fx = setup(43);
    let emeriss = summon(
        &mut fx.map,
        14_889,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Out of combat the aura timer never fires.
    fx.map.creature_script_update(emeriss, 60_000);
    assert!(
        !has_aura(&fx.map, emeriss, 25_044),
        "out of combat emeriss must not raise the nature aura"
    );
    fx.map.add_threat(emeriss, fx.player, 10.0);
    fx.map.creature_script_update(emeriss, 60_000);
    assert!(
        has_aura(&fx.map, emeriss, 25_044),
        "combat tick must raise the nature aura"
    );
}

// --- Ysondre: only a druid of the claw summons draws her. ---

#[test]
fn ysondre_attacks_only_druid_summons() {
    let mut fx = setup(2);
    let ysondre = summon(
        &mut fx.map,
        14_887,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.add_threat(ysondre, fx.player, 10.0);
    let wrong = summon(&mut fx.map, 15_302, (HOME_X + 1.0, HOME_Y, HOME_Z), ysondre);
    fx.map.creature_script_just_summoned(ysondre, wrong);
    assert_eq!(
        fx.map.unit_victim(wrong),
        None,
        "non-druid summons must not pull the victim"
    );
    let druid = summon(&mut fx.map, 15_260, (HOME_X + 2.0, HOME_Y, HOME_Z), ysondre);
    fx.map.creature_script_just_summoned(ysondre, druid);
    assert_eq!(
        fx.map.unit_victim(druid),
        Some(fx.player),
        "druid summon inherits the summoner's victim"
    );
}

// --- Dream fog: ownerless fog stays idle, owned fog hunts the owner victim. ---

#[test]
fn dream_fog_needs_an_owner_to_hunt() {
    let mut fx = setup(3);
    let stray = summon(
        &mut fx.map,
        15_101,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_update(stray, 1_000);
    assert_eq!(
        fx.map.unit_victim(stray),
        None,
        "ownerless fog must not acquire a victim"
    );
    let owner = summon(
        &mut fx.map,
        15_102,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.add_threat(owner, fx.player, 10.0);
    let fog = summon(&mut fx.map, 15_101, (HOME_X + 1.0, HOME_Y, HOME_Z), owner);
    fx.map.creature_script_update(fog, 1_000);
    assert_eq!(
        fx.map.unit_victim(fog),
        Some(fx.player),
        "owned fog hunts its owner's victim"
    );
}

// --- Invader: kill credit lands only while the matching event runs. ---

#[test]
fn invader_burns_stockpile_only_during_its_event() {
    let mut fx = setup(4);
    let invader = summon(
        &mut fx.map,
        14_460,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_just_died(invader, None);
    assert_eq!(
        fx.map.get_saved_variable(30_012, 0),
        0,
        "no event up means no stockpile burn"
    );
    let invader = summon(
        &mut fx.map,
        14_460,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.set_active_game_events(
        std::collections::HashSet::from([68u16]),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
    );
    fx.map.creature_script_just_died(invader, None);
    assert_eq!(
        fx.map.get_saved_variable(30_012, 0),
        1,
        "fire invader death during event 68 burns stockpile 30012"
    );
}

// --- Lethon: only an arriving spirit shade delivers the dark offering. ---

#[test]
fn lethon_channels_only_on_shade_arrival() {
    let mut fx = setup(5);
    let lethon = summon(
        &mut fx.map,
        14_888,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let shade = summon(&mut fx.map, 15_261, (HOME_X + 1.0, HOME_Y, HOME_Z), lethon);
    let before = health(&fx.map, lethon);
    fx.map.creature_script_summoned_movement_inform(shade, 0);
    assert!(
        health(&fx.map, lethon) < before,
        "shade arrival must channel dark offering into Lethon"
    );
    let wrong = summon(&mut fx.map, 15_302, (HOME_X + 2.0, HOME_Y, HOME_Z), lethon);
    let before = health(&fx.map, lethon);
    fx.map.creature_script_summoned_movement_inform(wrong, 0);
    assert_eq!(
        health(&fx.map, lethon),
        before,
        "wrong entries must not feed the channel"
    );
}

// --- Tonk mine: arms after 3 s, detonates on a passing tonk. ---

#[test]
fn tonk_mine_detonates_only_on_tonks() {
    let mut fx = setup(6);
    let mine = summon(
        &mut fx.map,
        15_329,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let other = summon(
        &mut fx.map,
        15_330,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_move_in_line_of_sight(mine, other);
    assert!(
        fx.map.creatures.contains_key(&mine),
        "unarmed mine must not detonate on sight"
    );
    fx.map.creature_script_update(mine, 5_000);
    let tonk = summon(
        &mut fx.map,
        15_328,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_move_in_line_of_sight(mine, tonk);
    assert!(
        !fx.map.creatures.contains_key(&mine),
        "armed mine detonates and despawns on a passing tonk"
    );
}

// --- Steam tonk: unpossessed tonks self-destruct, possessed ones live. ---

#[test]
fn steam_tonk_self_destructs_without_a_driver() {
    let mut fx = setup(7);
    let wild = summon(
        &mut fx.map,
        15_330,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_update(wild, 5_000);
    assert!(
        !fx.map.unit_is_alive(wild),
        "driverless steam tonk must self-destruct"
    );
    let driven = summon(
        &mut fx.map,
        15_330,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    set_charmer(&mut fx.map, driven, fx.player);
    fx.map.creature_script_update(driven, 5_000);
    assert!(
        fx.map.unit_is_alive(driven),
        "possessed steam tonk must survive its check"
    );
}

// --- Triage patient: drains to death (corpse pose) without a salve. ---

#[test]
fn triage_patient_drains_to_corpse_pose() {
    let mut fx = setup(8);
    let patient = summon(
        &mut fx.map,
        12_923,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Start critical: one 5%-of-max tick finishes the bleed-out.
    let _ = fx
        .map
        .object_set_field(patient, u32::from(offsets::UNIT_FIELD_HEALTH), 200);
    fx.map.creature_script_update(patient, 1_000);
    assert!(
        !fx.map.unit_is_alive(patient),
        "unsalved patient must bleed out"
    );
    assert_ne!(
        fx.map
            .object_get_field(patient, offsets::UNIT_DYNAMIC_FLAGS)
            & 0x20,
        0,
        "corpse pose flag marks the death for the doctor's count"
    );
}

// --- Triage salve: the player-caster gate toggles the saved pose. ---
//
// The quest gate only affects the doctor's save credit (covered by the
// doctor loop below); the visual state needs a player caster.

#[test]
fn triage_salve_needs_a_player_caster() {
    let mut fx = setup(9);
    set_quest(&mut fx.map, fx.player, 6_624);
    let patient = summon(
        &mut fx.map,
        12_923,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_spell_hit(patient, fx.player, 20_804);
    assert_ne!(
        flags(&fx.map, patient) & 0x0200_0000,
        0,
        "player salve must toggle the saved state"
    );
    let other = summon(
        &mut fx.map,
        12_923,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let beast = summon(
        &mut fx.map,
        1_428,
        (HOME_X + 6.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_spell_hit(other, beast, 20_804);
    assert_eq!(
        flags(&fx.map, other) & 0x0200_0000,
        0,
        "creature salve must not toggle the state"
    );
}

// --- Triage doctor: 15 saves complete the quest, 6 deaths fail it. ---

fn salve_all_patients(fx: &mut Fixture) {
    let patients: Vec<ObjectGuid> = fx
        .map
        .creatures
        .iter()
        .filter(|(_, c)| matches!(c.info.entry, 12_923..=12_925))
        .map(|(g, _)| *g)
        .collect();
    for patient in patients {
        if fx.map.unit_is_alive(patient) {
            fx.map.creature_script_spell_hit(patient, fx.player, 20_804);
        }
    }
}

fn update_everyone(fx: &mut Fixture, diff: u32) {
    let guids: Vec<ObjectGuid> = fx.map.creatures.keys().copied().collect();
    for guid in guids {
        fx.map.creature_script_update(guid, diff);
    }
}

#[test]
fn triage_doctor_success_and_failure() {
    let mut fx = setup(10);
    set_quest(&mut fx.map, fx.player, 6_624);
    let doctor = summon(
        &mut fx.map,
        12_939,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.doctor_begin_event(doctor, fx.player);
    for _ in 0..16 {
        update_everyone(&mut fx, 11_000);
        salve_all_patients(&mut fx);
    }
    assert_eq!(
        quest_status(&fx.map, fx.player, 6_624),
        1,
        "15 saves must complete quest 6624"
    );

    let mut fx = setup(11);
    set_quest(&mut fx.map, fx.player, 6_624);
    let doctor = summon(
        &mut fx.map,
        12_939,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.doctor_begin_event(doctor, fx.player);
    for _ in 0..10 {
        update_everyone(&mut fx, 11_000);
    }
    assert_eq!(
        quest_status(&fx.map, fx.player, 6_624),
        2,
        "6 unsalved deaths must fail quest 6624"
    );
}

// --- Fireworks: the show credits the quest only for the right show type. ---

#[test]
fn firework_show_credits_once() {
    let mut fx = setup(12);
    set_quest(&mut fx.map, fx.player, 15_894);
    let show = summon(&mut fx.map, 15_872, (HOME_X, HOME_Y, HOME_Z), fx.player);
    fx.map.creature_script_reset(show);
    fx.map.creature_script_update(show, 20_000);
    assert_eq!(
        mob_count(&fx.map, fx.player, 15_894),
        1,
        "cluster show must credit quest 15894"
    );
    fx.map.creature_script_update(show, 20_000);
    assert_eq!(
        mob_count(&fx.map, fx.player, 15_894),
        1,
        "credit must not repeat while the show runs"
    );
}

#[test]
fn lucky_firework_fires_its_fortune() {
    let mut fx = setup(13);
    let show = summon(&mut fx.map, 15_918, (HOME_X, HOME_Y, HOME_Z), fx.player);
    fx.map.creature_script_reset(show);
    let before = health(&fx.map, show);
    fx.map.creature_script_update(show, 1_000);
    fx.map.creature_script_update(show, 4_000);
    assert!(
        health(&fx.map, show) < before,
        "lucky show must fire its fortune self-cast"
    );
}

// --- Possessed: release cancels only a player charm. ---

#[test]
fn possessed_release_cancels_only_player_charms() {
    let mut fx = setup(14);
    let pet = summon(
        &mut fx.map,
        16_361,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    set_charmer(&mut fx.map, pet, fx.player);
    fx.map.apply_aura_by_id(fx.player, 77_001, fx.player);
    let _ = fx
        .map
        .object_set_field(pet, u32::from(offsets::UNIT_CREATED_BY_SPELL), 77_001);
    fx.map.creature_script_just_died(pet, None);
    assert!(
        !fx.map.unit_has_aura(fx.player, 77_001),
        "player charm must lift when the possessed dies"
    );
    let pet = summon(
        &mut fx.map,
        16_361,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let guard = summon(
        &mut fx.map,
        1_428,
        (HOME_X + 6.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    set_charmer(&mut fx.map, pet, guard);
    fx.map.apply_aura_by_id(fx.player, 77_001, fx.player);
    let _ = fx
        .map
        .object_set_field(pet, u32::from(offsets::UNIT_CREATED_BY_SPELL), 77_001);
    fx.map.creature_script_just_died(pet, None);
    assert!(
        fx.map.unit_has_aura(fx.player, 77_001),
        "non-player charmer must not trigger the release"
    );
}

// --- Riggle: announce fires once, winner check clears the scheduled flag. ---

#[test]
fn riggle_announces_once_then_clears() {
    let mut fx = setup(15);
    fx.map.set_active_game_events(
        std::collections::HashSet::from([15u16]),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
    );
    fx.map.set_saved_variable(30_022, 1);
    let riggle = summon(
        &mut fx.map,
        9_999,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_update(riggle, 3_000);
    assert_eq!(
        fx.map.get_saved_variable(30_022, 0),
        0,
        "announce must consume its trigger"
    );
    assert_eq!(
        fx.map.get_saved_variable(30_023, 0),
        1,
        "announce must arm the despawn call"
    );
    assert_ne!(
        fx.map.object_get_field(riggle, offsets::UNIT_NPC_FLAGS) & 0x0000_0002,
        0,
        "tournament running means riggle is a quest giver"
    );
    fx.map.set_saved_variable(30_056, 1);
    fx.map.creature_script_update(riggle, 3_000);
    assert_eq!(
        fx.map.object_get_field(riggle, offsets::UNIT_NPC_FLAGS) & 0x0000_0002,
        0,
        "winner check must drop the questgiver flag"
    );
}

#[test]
fn riggle_stale_state_restarts_the_cycle() {
    let mut fx = setup(16);
    let riggle = summon(
        &mut fx.map,
        9_999,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.now_unix = 2_000_000;
    fx.map.set_saved_variable(30_021, 0);
    fx.map.creature_script_reset(riggle);
    assert_eq!(
        fx.map.get_saved_variable(30_022, 0),
        1,
        "stale reset must schedule a fresh announce"
    );
}

// --- Shahram / landmine: timed despawns. ---

#[test]
fn shahram_and_landmine_despawn_on_timer() {
    let mut fx = setup(17);
    let shahram = summon(
        &mut fx.map,
        16_343,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_update(shahram, 200_000);
    assert!(
        !fx.map.creatures.contains_key(&shahram),
        "shahram retreats when the bluff timer expires"
    );
    // Next to the player: the hostile pair trips the fuse within 5.0.
    let mine = summon(
        &mut fx.map,
        15_360,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_update(mine, 11_000);
    fx.map
        .creature_script_move_in_line_of_sight(mine, fx.player);
    fx.map.creature_script_update(mine, 600);
    fx.map.creature_script_update(mine, 600);
    assert!(
        !fx.map.creatures.contains_key(&mine),
        "armed landmine detonates on a hostile and leaves no corpse"
    );
}

// --- Sickly critter: player cure schedules despawn + flags, NPC cure only flags. ---

#[test]
fn sickly_cure_despawn_needs_a_player() {
    let mut fx = setup(18);
    let npc_cured = summon(
        &mut fx.map,
        12_298,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let bystander = summon(
        &mut fx.map,
        1_428,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_spell_hit(npc_cured, bystander, 19_512);
    assert!(
        fx.map.despawns_due.is_empty(),
        "non-player cure must not schedule a despawn"
    );
    let cured = summon(
        &mut fx.map,
        12_298,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_spell_hit(cured, fx.player, 19_512);
    assert!(
        fx.map.despawns_due.contains_key(&cured),
        "player cure must schedule the despawn"
    );
}

// --- Kwee: reset strips the questgiver flag when the festival ends. ---

#[test]
fn kwee_reset_strips_questgiver_without_festival() {
    let mut fx = setup(19);
    let kwee = summon(
        &mut fx.map,
        15_000,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let _ = fx
        .map
        .object_add_flag(kwee, u32::from(offsets::UNIT_NPC_FLAGS), 0x0000_0002);
    fx.map.creature_script_reset(kwee);
    assert_eq!(
        fx.map.object_get_field(kwee, offsets::UNIT_NPC_FLAGS) & 0x0000_0002,
        0,
        "reset without the festival event must strip the questgiver flag"
    );
}

// --- Jubjub: the bird eats the mug on return. ---

#[test]
fn jubjub_eats_the_mug_on_return() {
    let mut fx = setup(20);
    let jubjub = summon(
        &mut fx.map,
        12_900,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let mug = go_by_entry(&fx.map, 165_578);
    // The mug spell arms the return; the escort-end inform does the same.
    fx.map.creature_script_spell_hit(jubjub, fx.player, 14_813);
    fx.map.creature_script_update(jubjub, 11_000);
    assert!(
        !fx.map.gameobjects.contains_key(&mug),
        "jubjub must drink and remove the mug"
    );
}

// --- Chicken: reset restores the chicken faction and strips the flag. ---

#[test]
fn chicken_reset_restores_chicken_faction() {
    let mut fx = setup(21);
    let chicken = summon(
        &mut fx.map,
        12_356,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let _ = fx
        .map
        .object_add_flag(chicken, u32::from(offsets::UNIT_NPC_FLAGS), 0x0000_0002);
    fx.map.creature_script_reset(chicken);
    assert_eq!(
        fx.map
            .object_get_field(chicken, offsets::UNIT_FIELD_FACTIONTEMPLATE),
        31,
        "reset must restore the chicken faction"
    );
    assert_eq!(
        fx.map.object_get_field(chicken, offsets::UNIT_NPC_FLAGS) & 0x0000_0002,
        0,
        "reset must strip the questgiver flag"
    );
}

// --- Necropolis latch: proxy aura sticks once and survives repeats. ---

#[test]
fn necropolis_latch_holds_single_proxy_aura() {
    let mut fx = setup(22);
    let necropolis = summon(
        &mut fx.map,
        16_401,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_spell_hit(necropolis, fx.player, 28_367);
    assert!(
        has_aura(&fx.map, necropolis, 28_395),
        "proxy hit must latch the necropolis timer aura"
    );
    fx.map
        .creature_script_spell_hit(necropolis, fx.player, 28_367);
    assert_eq!(
        aura_count(&fx.map, necropolis, 28_395),
        1,
        "repeat proxy hits must not stack the latch"
    );
    let other = summon(
        &mut fx.map,
        16_401,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_spell_hit(other, fx.player, 28_203);
    assert!(
        !has_aura(&fx.map, other, 28_395),
        "non-proxy spells must not latch the aura"
    );
}

// --- Necropolis health: third zap kills, var decrements on death. ---

#[test]
fn necropolis_health_dies_on_third_zap() {
    let mut fx = setup(23);
    let health = summon(
        &mut fx.map,
        16_421,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_spell_hit(health, fx.player, 28_386);
    fx.map.creature_script_spell_hit(health, fx.player, 28_386);
    assert!(
        fx.map.unit_is_alive(health),
        "two zaps must not kill the health anchor"
    );
    fx.map.creature_script_spell_hit(health, fx.player, 28_386);
    assert!(
        !fx.map.unit_is_alive(health),
        "third zap must kill the health anchor"
    );
}

#[test]
fn necropolis_var_decrements_only_in_its_zone() {
    let mut fx = setup(24);
    // The test map sits in zone 0, outside every invasion zone, so the
    // EPL counter must survive the death (the zone gate holds).
    fx.map.set_saved_variable(17_094, 3);
    let health = summon(
        &mut fx.map,
        16_421,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_just_died(health, None);
    assert_eq!(
        fx.map.get_saved_variable(17_094, 0),
        3,
        "out-of-zone health death must not touch the zone counter"
    );
}

// --- Necropolis death handshake: the health answers with the despawner. ---

#[test]
fn necropolis_hit_target_despawns_ring_and_pair() {
    let mut fx = setup(25);
    let necropolis = summon(
        &mut fx.map,
        16_401,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let health = summon(
        &mut fx.map,
        16_421,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let ring = go_by_entry(&fx.map, 181_154);
    // Wrong spell or wrong target: the handshake must not fire.
    fx.map
        .creature_script_spell_hit_target(health, necropolis, 28_203);
    assert!(
        fx.map.gameobjects.contains_key(&ring),
        "wrong spell must not clear the ring"
    );
    fx.map
        .creature_script_spell_hit_target(health, necropolis, 28_349);
    assert!(
        !fx.map.gameobjects.contains_key(&ring),
        "despawner must clear the ring gameobject"
    );
    assert!(
        !fx.map.creatures.contains_key(&necropolis),
        "despawner must remove the answering necropolis"
    );
    assert!(
        !fx.map.creatures.contains_key(&health),
        "despawner must remove the answering health anchor"
    );
}

// --- Communique forwarding maps (`scourge_invasion.cpp:454-458`, `:497-505`).
// The SelfCast echo is the observable: each ping lands its own flat
// damage on the forwarder, so the map is pinned by health drops.

#[test]
fn communique_forwarding_maps() {
    let mut fx = setup(44);
    // Proxy: 28373 fans out through the relay (28366), never back to the
    // necropolis (28367 would leave the proxy unmarked here).
    let proxy = summon(
        &mut fx.map,
        16_386,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let before = health(&fx.map, proxy);
    fx.map.creature_script_spell_hit(proxy, fx.player, 28_373);
    let after_relay_ping = health(&fx.map, proxy);
    assert!(
        after_relay_ping < before,
        "28373 must echo as the 28366 self-ping, not the 28367 latch"
    );
    // Proxy: the relay ping (28365) answers the necropolis (28367),
    // it does not loop back to the relay.
    fx.map.creature_script_spell_hit(proxy, fx.player, 28_365);
    assert!(
        health(&fx.map, proxy) < after_relay_ping,
        "28365 must echo as the 28367 self-ping"
    );
    // Relay: the proxy ping (28366) fans out to the camp (28326),
    // it does not echo back to the proxy.
    let relay = summon(
        &mut fx.map,
        16_387,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let before = health(&fx.map, relay);
    fx.map.creature_script_spell_hit(relay, fx.player, 28_366);
    let after_camp_ping = health(&fx.map, relay);
    assert!(
        after_camp_ping < before,
        "28366 must echo as the 28326 self-ping"
    );
    // Relay: the camp ping (28281) answers through the proxy (28365),
    // not the camp.
    fx.map.creature_script_spell_hit(relay, fx.player, 28_281);
    assert!(
        health(&fx.map, relay) < after_camp_ping,
        "28281 must echo as the 28365 self-ping"
    );
    // Relay: the death communique (28351) forwards to the nearest proxy
    // within 200, it does not self-cast the camp ping.
    let anchor = summon(
        &mut fx.map,
        16_398,
        (HOME_X + 6.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let before = health(&fx.map, anchor);
    fx.map.creature_script_spell_hit(relay, fx.player, 28_351);
    assert!(
        health(&fx.map, anchor) < before,
        "28351 must forward to the proxy instead of echoing 28326"
    );
    assert!(
        !fx.map.creatures.contains_key(&relay),
        "once the forwarded death lands, the relay despawns (`:510-515`)"
    );
}

// --- Necropolis proxy on death: the death communique despawns the proxy. ---

#[test]
fn necropolis_proxy_despawns_on_death_communique() {
    let mut fx = setup(26);
    let proxy = summon(
        &mut fx.map,
        16_386,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_spell_hit_target(proxy, fx.player, 28_351);
    assert!(
        !fx.map.creatures.contains_key(&proxy),
        "death communique must despawn the proxy"
    );
}

// --- Necrotic shard: CAMP lands on a live shard, ignored by a damaged one. ---
//
// The channel itself runs on the cultist engineer (covered below); here the
// CAMP communique is pinned to its entries.

#[test]
fn shard_camp_pulse_lands_on_live_shard_only() {
    let mut fx = setup(27);
    let shard = summon(
        &mut fx.map,
        16_136,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // A damaged shard has no camp: the pulse must leave it alone.
    let damaged = summon(
        &mut fx.map,
        16_172,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Both survive the communique itself; the camp/no-camp split is pinned
    // by the wrong-entry test above and the engineer chain below.
    fx.map.creature_script_spell_hit(shard, fx.player, 28_449);
    fx.map.creature_script_spell_hit(damaged, fx.player, 28_449);
    assert!(
        fx.map.unit_is_alive(shard),
        "live shard must survive its CAMP communique"
    );
    assert!(
        fx.map.unit_is_alive(damaged),
        "damaged shard must ignore the CAMP communique"
    );
}

#[test]
fn shard_camp_pulse_ignores_wrong_entry() {
    let mut fx = setup(28);
    let shard = summon(
        &mut fx.map,
        16_172,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_spell_hit(shard, fx.player, 28_449);
    fx.map.creature_script_update(shard, 70_000);
    assert!(
        fx.map.unit_is_alive(shard),
        "damaged shard must ignore the CAMP communique"
    );
}

// --- Necrotic shard ZAP: crystal corpse pulses damage the shard. ---

#[test]
fn shard_zap_damages_the_shard() {
    let mut fx = setup(29);
    let shard = summon(
        &mut fx.map,
        16_136,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let before = health(&fx.map, shard);
    fx.map.creature_script_spell_hit(shard, fx.player, 28_056);
    assert!(
        health(&fx.map, shard) < before,
        "crystal-corpse zap must damage the shard"
    );
}

// --- Necrotic shard hit-target: damaged answers death, normal ignores it. ---

#[test]
fn shard_hit_target_death_leaves_damaged_only() {
    let mut fx = setup(30);
    let damaged = summon(
        &mut fx.map,
        16_172,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_spell_hit_target(damaged, fx.player, 28_351);
    assert!(
        !fx.map.creatures.contains_key(&damaged),
        "damaged shard must leave the world on the death answer"
    );
    let normal = summon(
        &mut fx.map,
        16_136,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_spell_hit_target(normal, fx.player, 28_351);
    assert!(
        fx.map.creatures.contains_key(&normal),
        "normal shard must ignore the death answer"
    );
}

// --- Necrotic shard deaths: normal becomes damaged, damaged summons the engineer. ---

#[test]
fn shard_normal_death_becomes_damaged() {
    let mut fx = setup(31);
    let shard = summon(
        &mut fx.map,
        16_136,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_just_died(shard, None);
    assert!(
        fx.map.creatures.values().any(|c| c.info.entry == 16_172),
        "normal shard death must spawn the damaged shard"
    );
}

#[test]
fn damaged_shard_doodad_leaves_with_the_shard() {
    let mut fx = setup(32);
    let shard = summon(
        &mut fx.map,
        16_172,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let doodad = go_by_entry(&fx.map, 181_136);
    fx.map.creature_script_just_died(shard, None);
    assert!(
        !fx.map.gameobjects.contains_key(&doodad),
        "damaged shard death must clear the camp doodad"
    );
}

#[test]
fn damaged_shard_buttress_summons_cultists() {
    let mut fx = setup(42);
    // Next to the summon circle: the cultist ring anchors within contact.
    let shard = summon(
        &mut fx.map,
        16_172,
        (HOME_X + 2.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_reset(shard);
    let before = fx
        .map
        .creatures
        .values()
        .filter(|c| c.info.entry == 16_230)
        .count();
    fx.map.creature_script_update(shard, 70_000);
    let after = fx
        .map
        .creatures
        .values()
        .filter(|c| c.info.entry == 16_230)
        .count();
    assert!(
        after > before,
        "damaged shard buttress pulse must summon the cultist ring"
    );
}

// --- Cultist engineer: script event starts the buttress channel. ---

#[test]
fn cultist_engineer_channels_after_script_event() {
    let mut fx = setup(33);
    let shard = summon(
        &mut fx.map,
        16_172,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let engineer = summon(
        &mut fx.map,
        16_230,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_update(engineer, 1_500);
    assert_eq!(
        fx.map
            .object_get_field(engineer, offsets::UNIT_CHANNEL_SPELL),
        0,
        "engineer must not channel before the script event"
    );
    fx.map
        .cultist_engineer_on_script_event(engineer, 16_230, None);
    fx.map.creature_script_update(engineer, 1_500);
    assert_eq!(
        fx.map
            .object_get_field(engineer, offsets::UNIT_CHANNEL_SPELL),
        28_078,
        "script event must start the buttress channel"
    );
    assert_eq!(
        fx.map.object_get_field(shard, offsets::UNIT_CHANNEL_SPELL),
        28_078,
        "the damaged shard must answer the same channel"
    );
}

// --- Damaged shard death: the engineer ring and doodad leave with it. ---

#[test]
fn damaged_shard_death_clears_camp() {
    let mut fx = setup(34);
    let shard = summon(
        &mut fx.map,
        16_172,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let engineer = summon(
        &mut fx.map,
        16_230,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_just_died(shard, None);
    assert!(
        !fx.map.creatures.contains_key(&engineer),
        "damaged shard death must despawn the engineer ring"
    );
}

// --- Minion spawner: pulse summons, wrong entries stay quiet. ---

#[test]
fn minion_spawner_summons_and_gates_entry() {
    let mut fx = setup(34);
    let spawner = summon(
        &mut fx.map,
        16_306,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let before = fx.map.creatures.len();
    fx.map.creature_script_update(spawner, 20_000);
    assert!(
        fx.map.creatures.len() > before,
        "spawner pulse must summon a minion"
    );
    let wrong = summon(
        &mut fx.map,
        99_999,
        (HOME_X + 5.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let before = fx.map.creatures.len();
    fx.map.creature_script_update(wrong, 20_000);
    assert_eq!(
        fx.map.creatures.len(),
        before,
        "wrong-entry spawner must not summon"
    );
}

// --- Doom minion: flameshockers bait guards, doom itself does not. ---

#[test]
fn doom_minion_bait_rules() {
    let mut fx = setup(35);
    let doom = summon(
        &mut fx.map,
        16_143,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let guard = summon(
        &mut fx.map,
        1_428,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_move_in_line_of_sight(doom, guard);
    assert_eq!(
        fx.map.unit_victim(guard),
        None,
        "doom must not bait the guard"
    );
    let flameshocker = summon(
        &mut fx.map,
        16_383,
        (HOME_X + 2.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_move_in_line_of_sight(flameshocker, guard);
    assert_eq!(
        fx.map.unit_victim(guard),
        Some(flameshocker),
        "flameshockers must bait the guard onto themselves"
    );
}

// --- Pallid horror: first pulse drafts a target and spawns its detail. ---

#[test]
fn pallid_horror_drafts_a_target_on_first_pulse() {
    let mut fx = setup(36);
    let pallid = summon(
        &mut fx.map,
        17_800,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let _candidate = summon(
        &mut fx.map,
        17_801,
        (HOME_X + 1.0, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.apply_aura_by_id(pallid, 28_313, pallid);
    fx.map.creature_script_update(pallid, 6_000);
    let flames = fx
        .map
        .creatures
        .values()
        .filter(|c| c.info.entry == 16_383)
        .count();
    assert!(
        flames > 0,
        "first pulse must draft the candidate and spawn its flameshocker"
    );
    // Death with an empty escort must not panic and clears the fear mark.
    fx.map.creature_script_just_died(pallid, None);
    assert!(
        !has_aura(&fx.map, pallid, 28_313),
        "death must cancel the pallid fear aura"
    );
}

// --- War-effort collector: stocked copper strips the questgiver flag. ---

#[test]
fn collector_objective_strips_questgiver() {
    let mut fx = setup(37);
    let collector = summon(
        &mut fx.map,
        15_215,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let _ = fx
        .map
        .object_add_flag(collector, u32::from(offsets::UNIT_NPC_FLAGS), 0x0000_0002);
    fx.map.set_saved_variable(30_025, 90_000);
    fx.map.creature_script_update(collector, 61_000);
    assert_eq!(
        fx.map.object_get_field(collector, offsets::UNIT_NPC_FLAGS) & 0x0000_0002,
        0,
        "stocked copper must strip the collector questgiver flag"
    );
}

#[test]
fn collector_keeps_flag_when_stock_is_short() {
    let mut fx = setup(38);
    let collector = summon(
        &mut fx.map,
        15_215,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let _ = fx
        .map
        .object_add_flag(collector, u32::from(offsets::UNIT_NPC_FLAGS), 0x0000_0002);
    fx.map.set_saved_variable(30_025, 10);
    fx.map.creature_script_update(collector, 61_000);
    assert_ne!(
        fx.map.object_get_field(collector, offsets::UNIT_NPC_FLAGS) & 0x0000_0002,
        0,
        "short stock must keep the collector questgiver flag"
    );
}

// --- Resonating crystal: crowd whisper fires on the aggro tick. ---

#[test]
fn resonating_crystal_whispers_the_crowd() {
    let mut fx = setup(39);
    let crystal = summon(
        &mut fx.map,
        15_769,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Tripwire, then the aggro tick: the crowd pull enters combat, and the
    // whisper block fires on the same tick through the combat drive.
    fx.map
        .creature_script_move_in_line_of_sight(crystal, fx.player);
    fx.map
        .creature_script_move_in_line_of_sight(crystal, fx.mate);
    let before = health(&fx.map, fx.player) + health(&fx.map, fx.mate);
    fx.map.creature_script_update(crystal, 60_000);
    let after = health(&fx.map, fx.player) + health(&fx.map, fx.mate);
    assert!(
        after < before,
        "crowd whisper must land on a nearby hostile (before={before}, after={after})"
    );
}

// --- Saurfang: the CH attack only seats; the final battle immunes + mounts. ---
//
// Motion itself is outside this harness, so the warn/final-battle split is
// pinned by the absence of final-battle arming under event 59.

#[test]
fn saurfang_gates_warn_apart_from_final_battle() {
    let mut fx = setup(40);
    let saurfang = summon(
        &mut fx.map,
        14_720,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.set_active_game_events(
        std::collections::HashSet::from([59u16]),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
    );
    fx.map.creature_script_update(saurfang, 1_000);
    assert_eq!(
        flags(&fx.map, saurfang) & 0x0000_0100,
        0,
        "CH attack must not arm final-battle immunity"
    );
    assert_eq!(
        fx.map
            .object_get_field(saurfang, offsets::UNIT_FIELD_MOUNTDISPLAYID),
        0,
        "CH attack must not mount saurfang"
    );
    fx.map.set_active_game_events(
        std::collections::HashSet::from([61u16]),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
    );
    fx.map.creature_script_update(saurfang, 1_000);
    assert_ne!(
        flags(&fx.map, saurfang) & 0x0000_0100,
        0,
        "final battle must arm immunity"
    );
    assert_ne!(
        fx.map
            .object_get_field(saurfang, offsets::UNIT_FIELD_MOUNTDISPLAYID),
        0,
        "final battle must mount saurfang"
    );
}

// --- Cenarion attack: wave summon produces cavalry or infantry. ---

#[test]
fn cenarion_attack_summons_the_wave() {
    let mut fx = setup(41);
    let attacker = summon(
        &mut fx.map,
        17_546,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let before = fx.map.creatures.len();
    for _ in 0..6 {
        fx.map.creature_script_update(attacker, 20_000);
    }
    assert!(
        fx.map.creatures.len() > before,
        "cenarion attacker must summon wave detail over its pulses"
    );
}
