//! S19e instance-state loopback pins for B-states (`content/cai_states.rs`).
//!
//! Every test drives an implemented arm through a public or `pub(crate)`
//! hook (`instance_set_data`, `instance_update`, `instance_on_*`, or a
//! `pub` helper) and asserts the oracle-visible effect. Recorded
//! deviations and JEF-290 follow-ups carry no tests.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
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
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use mangos_world_data::spawns::{CreatureSpawn, GameObjectSpawn, WorldLocation};

use crate::content::InstanceState;
/// `LOCKED` GO flag (`instance_gnomeregan.cpp:186`; mirrors
/// `GNO_GO_FLAG_LOCKED` in `cai_states.rs`, private to that lane).
const GNO_GO_FLAG_LOCKED: u32 = 0x02;
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Encounter states (the oracle `EncounterState` enum).
const IN_PROGRESS: u32 = 1;
const FAIL: u32 = 2;
const DONE: u32 = 3;

/// Oracle NPC / GO / spell / event ids used below.
const SM_NPC_COMMANDER_MOGRAINE: u32 = 3_976;
const SM_NPC_INQUISITOR_WHITEMANE: u32 = 3_977;
const SM_NPC_HIGHLORD_MOGRAINE: u32 = 16_062;
const SM_SPELL_AB_EFFECT: u32 = 28_441;
const SM_SPELL_MOGRAINE_COMETH_DND: u32 = 28_688;
const SM_TYPE_MOGRAINE: u32 = 1;
const SM_STAGE_NOT_STARTED: u32 = 0;
const SM_STAGE_DIED_ONCE: u32 = 2;
const SM_FACTION_FRIENDLY: u32 = 35;
const SM_MODEL_HIGHLORD_MOGRAINE: u32 = 16_180;

const AQ20_TYPE_KURINNAXX: u32 = 0;
const AQ20_TYPE_ANDOROV: u32 = 1;
const AQ20_NPC_RAJAXX: u32 = 15_341;
const AQ20_NPC_NEEDLER: u32 = 15_344;
const AQ20_NPC_WARRIOR: u32 = 15_387;
const AQ20_NPC_CAPTAIN_QEEZ: u32 = 15_391;
const AQ20_NPC_ELITE: u32 = 15_473;
const AQ20_NPC_ANDOROV: u32 = 15_471;
const AQ20_FOUR_DAYS: u32 = 345_600;
const AQ20_FIFTEEN_MIN: u32 = 900;
const AQ20_GO_DOOR: u32 = 176_149;
const AQ20_GO_CRYSTAL: u32 = 180_619;

const MC_TYPE_MAJORDOMO: u32 = 8;
const MC_RUNE_MAJORDOMO: u32 = 179_703;

const ZG_TYPE_RANDOM_BOSS: u32 = 10;
const ZG_BOSS_GRILEK: u32 = 15_082;
const ZG_NPC_SKITTERER: u32 = 14_880;

const BRS_NPC_REND: u32 = 10_429;
const BRS_NPC_HANDLER: u32 = 10_742;
const BRS_NPC_NEFARIUS: u32 = 10_162;

const BRD_TYPE_LYCEUM: u32 = 4;
const BRD_TYPE_FLAMELASH: u32 = 43;
const BRD_DATA_THELDREN: u32 = 30;
const BRD_NPC_MAGMUS: u32 = 9_938;
const BRD_NPC_ANVILRAGE: u32 = 8_901;
const BRD_NPC_FLAMELASH: u32 = 9_156;
const BRD_NPC_SPIRIT: u32 = 9_178;
const BRD_NPC_THELDREN: u32 = 16_059;
const BRD_GO_SPOILS: u32 = 181_074;
const BRD_GO_RUNEA01: u32 = 170_578;

const DM_TYPE_CRISTAL: u32 = 1;
const DM_NPC_IMMOL_THAR: u32 = 11_496;
const DM_NPC_GARDIEN: u32 = 11_466;

const BWL_TYPE_RAZORGORE: u32 = 0;
const BWL_TYPE_LASHLAYER: u32 = 2;
const BWL_TYPE_SCEPTER_RUN: u32 = 9;
const BWL_SCEPTER_FAIL: u32 = 1;
const BWL_SCEPTER_WIN: u32 = 2;
const BWL_NPC_RAZORGORE: u32 = 12_435;
const BWL_NPC_GREEN_WHELP: u32 = 14_023;
const BWL_NPC_ORB_TRIGGER: u32 = 14_453;
const BWL_GO_EGG: u32 = 177_807;

const NAX_TYPE_FOUR_HORSEMEN: u32 = 8;
const NAX_NPC_MOGRAINE: u32 = 16_062;
const NAX_GO_CHEST: u32 = 181_366;

const AQ40_TYPE_OURO: u32 = 8;
const AQ40_NPC_OURO_SPAWNER: u32 = 15_957;

const RFD_TYPE_TUTEN_KASH: u32 = 0;
const RFD_EXTINGUISH: u32 = 2;
const RFD_GO_CUP: u32 = 151_952;

const GNO_TYPE_THERMAPLUGG: u32 = 1;
const GNO_GO_FINAL_DOOR: u32 = 142_207;

const STRAT_TYPE_BARON_RUN: u32 = 0;
const STRAT_TYPE_BARON: u32 = 5;
const STRAT_TYPE_RAMSTEIN: u32 = 4;
const STRAT_NPC_MINDLESS: u32 = 11_030;
const STRAT_ULTIMATUM: u32 = 27_861;
const STRAT_TYPE_UNFORGIVEN: u32 = 10;
const STRAT_UNFORGIVEN_SPOT: [f32; 3] = [3_712.607, -3_429.338, 131.001];

const HOME_X: f32 = 100.0;
const HOME_Y: f32 = 200.0;
const HOME_Z: f32 = 10.0;

fn template(entry: u32, faction: u32) -> CreatureInfo {
    CreatureInfo {
        entry,
        faction,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }
}

/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template.
const MONSTER_TPL: u32 = 100;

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

fn go_info(entry: u32, go_type: u32) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type,
        display_id: 100,
        name: format!("S19EGO{entry}"),
        script_name: String::new(),
        flags: 0,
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

fn damage_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: mangos_spells::defines::effect::SCHOOL_DAMAGE,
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

#[allow(clippy::too_many_lines)]
fn s19e_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(
        [
            SM_NPC_COMMANDER_MOGRAINE,
            SM_NPC_COMMANDER_MOGRAINE,
            SM_NPC_INQUISITOR_WHITEMANE,
            SM_NPC_HIGHLORD_MOGRAINE,
            AQ20_NPC_RAJAXX,
            AQ20_NPC_NEEDLER,
            AQ20_NPC_WARRIOR,
            AQ20_NPC_CAPTAIN_QEEZ,
            AQ20_NPC_ELITE,
            AQ20_NPC_ANDOROV,
            ZG_NPC_SKITTERER,
            BRS_NPC_REND,
            BRS_NPC_HANDLER,
            BRD_NPC_MAGMUS,
            BRD_NPC_ANVILRAGE,
            BRD_NPC_FLAMELASH,
            BRD_NPC_SPIRIT,
            BRD_NPC_THELDREN,
            DM_NPC_IMMOL_THAR,
            DM_NPC_GARDIEN,
            BWL_NPC_RAZORGORE,
            BWL_NPC_GREEN_WHELP,
            BWL_NPC_ORB_TRIGGER,
            NAX_NPC_MOGRAINE,
            AQ40_NPC_OURO_SPAWNER,
            STRAT_NPC_MINDLESS,
            BRS_NPC_REND,
            BRS_NPC_HANDLER,
            BRS_NPC_NEFARIUS,
            BRD_NPC_MAGMUS,
            BRD_NPC_ANVILRAGE,
            BRD_NPC_FLAMELASH,
            BRD_NPC_SPIRIT,
            BRD_NPC_THELDREN,
        ]
        .into_iter()
        .map(|entry| template(entry, MONSTER_TPL))
        .collect(),
    );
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
    for (id, spell) in [
        (
            SM_SPELL_MOGRAINE_COMETH_DND,
            damage_spell(SM_SPELL_MOGRAINE_COMETH_DND),
        ),
        (
            STRAT_ULTIMATUM,
            aura_spell(STRAT_ULTIMATUM, aura_type::DUMMY),
        ),
    ] {
        stores.spells.spells.insert(id, spell);
    }
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![
        go_info(AQ20_GO_DOOR, 0),
        go_info(AQ20_GO_CRYSTAL, 3),
        go_info(MC_RUNE_MAJORDOMO, 3),
        go_info(BRD_GO_SPOILS, 3),
        go_info(BRD_GO_RUNEA01, 3),
        go_info(BWL_GO_EGG, 3),
        go_info(NAX_GO_CHEST, 3),
        go_info(RFD_GO_CUP, 3),
        go_info(GNO_GO_FINAL_DOOR, 0),
    ]);
    // DB spawn rows so the respawn arms under test can re-materialize
    // their dead.
    for (low, entry) in [
        (2001u32, SM_NPC_COMMANDER_MOGRAINE),
        (2002, SM_NPC_INQUISITOR_WHITEMANE),
        (2003, AQ20_NPC_ANDOROV),
        (2004, AQ20_NPC_ELITE),
        (2005, AQ20_NPC_NEEDLER),
        (2006, DM_NPC_IMMOL_THAR),
        (2007, DM_NPC_GARDIEN),
        (2008, BWL_NPC_RAZORGORE),
        (2009, AQ40_NPC_OURO_SPAWNER),
        (2010, NAX_NPC_MOGRAINE),
        (2011, BWL_NPC_GREEN_WHELP),
        (2012, BWL_NPC_ORB_TRIGGER),
        (2013, STRAT_NPC_MINDLESS),
        (2014, BRS_NPC_REND),
        (2015, BRS_NPC_NEFARIUS),
        (2016, BRD_NPC_MAGMUS),
        (2017, BRD_NPC_ANVILRAGE),
        (2018, BRD_NPC_FLAMELASH),
        (2019, BRD_NPC_THELDREN),
        (2020, AQ20_NPC_CAPTAIN_QEEZ),
    ] {
        stores.spawns.insert_creature_for_tests(
            low,
            CreatureSpawn {
                creature_id: [entry, 0, 0, 0, 0],
                position: WorldLocation {
                    map_id: 0,
                    x: HOME_X,
                    y: HOME_Y,
                    z: HOME_Z,
                    o: 0.0,
                },
                spawntimesecsmin: 300,
                spawntimesecsmax: 300,
                ..Default::default()
            },
        );
    }
    // GO spawn rows for the respawn-door tests.
    for (low, entry) in [
        (3001u32, MC_RUNE_MAJORDOMO),
        (3002, BRD_GO_SPOILS),
        (3003, BRD_GO_RUNEA01),
        (3004, NAX_GO_CHEST),
        (3005, RFD_GO_CUP),
        (3006, GNO_GO_FINAL_DOOR),
    ] {
        stores.spawns.insert_gameobject_for_tests(
            low,
            GameObjectSpawn {
                id: entry,
                position: WorldLocation {
                    map_id: 0,
                    x: HOME_X,
                    y: HOME_Y,
                    z: HOME_Z,
                    o: 0.0,
                },
                rotation0: 0.0,
                rotation1: 0.0,
                rotation2: 0.0,
                rotation3: 1.0,
                spawntimesecsmin: 300,
                spawntimesecsmax: 300,
                animprogress: 0,
                go_state: 0,
                spawn_flags: 0,
                visibility_mod: 1.0,
                game_event: 0,
                instanciated_continent_instance_id: 0,
            },
        );
    }
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s19e_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, &infos);
    let player_guid = player.unit.guid();
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    if let Some(u) = map.unit_base_mut(player_guid) {
        u.set_faction_template(PLAYER_TPL);
    }
    Fixture {
        map,
        player: player_guid,
    }
}

/// Materialize a DB-spawned creature (respawn-capable, unlike temp
/// summons) with AI attached.
fn spawn_db(map: &mut Map, low: u32) -> ObjectGuid {
    let guid = map
        .spawn_creature(
            low,
            &mangos_world_data::spawn_support::RespawnTimes::default(),
        )
        .expect("db spawn stand-in");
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

fn kill(map: &mut Map, guid: ObjectGuid) {
    // True death: zero health AND the death state the `is_alive` gate
    // reads (health-only zeroes leave `respawn_creature` a no-op).
    if let Some(creature) = map.creatures.get_mut(&guid) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, 0);
        creature.unit.death_state = DeathState::Dead;
    }
}

fn health(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

fn has_aura(map: &Map, guid: ObjectGuid, spell: u32) -> bool {
    map.aura_holders(guid).iter().any(|h| h.spell_id == spell)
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

fn spawn_go(map: &mut Map, low: u32) -> ObjectGuid {
    if let Some(guid) = map.spawn_gameobject(
        low,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
    ) {
        return guid;
    }
    // `Map::new` already materialized every DB row, and a duplicate low
    // is a no-op respawn: reuse the boot-spawned gameobject.
    let entry = map
        .stores
        .spawns
        .gameobject(low)
        .map(|row| row.id)
        .expect("go row");
    map.gameobjects
        .iter()
        .find_map(|(guid, go)| (go.info.id == entry).then_some(*guid))
        .expect("boot-spawned gameobject")
}

// --- Scarlet Monastery: Whitemane reset (`instance_scarlet_monastery.cpp:234-240`). ---

#[test]
fn sm_whitemane_resets_on_mograine_reset() {
    let mut fx = setup(1);
    fx.map.instance = InstanceState::for_script("instance_scarlet_monastery");
    let mograine = spawn_db(&mut fx.map, 2001);
    let whitemane = spawn_db(&mut fx.map, 2002);
    fx.map.instance_on_creature_create(mograine);
    fx.map.instance_on_creature_create(whitemane);
    assert!(
        fx.map
            .instance_set_data(SM_TYPE_MOGRAINE, SM_STAGE_DIED_ONCE)
    );
    assert!(
        fx.map
            .instance_set_data(SM_TYPE_MOGRAINE, SM_STAGE_NOT_STARTED)
    );
    // Whitemane was reset through despawn + DB respawn, so she is back
    // in-world at full health instead of stuck mid-revive.
    assert!(fx.map.creatures.contains_key(&whitemane));
    assert!(health(&fx.map, whitemane) > 0);
}

// --- Scarlet Monastery: apparition summon + facing
// (`instance_scarlet_monastery.cpp:407-445`). ---

#[test]
fn sm_apparition_summon_faces_and_displays() {
    let mut fx = setup(2);
    fx.map.instance = InstanceState::for_script("instance_scarlet_monastery");
    let mograine = spawn_db(&mut fx.map, 2001);
    fx.map.instance_on_creature_create(mograine);
    // Mograine must stand in the cathedral for the 100-yard Highlord
    // lookup below.
    fx.map
        .relocate_unit(mograine, Position::new(1_100.0, 1_398.0, 30.0, 0.0));
    fx.map
        .instance_on_creature_spell_hit(fx.player, mograine, SM_SPELL_AB_EFFECT);
    fx.map.instance_update(25);
    // Entry 16062 is shared with the boot-spawned Naxx Mograine row,
    // so select the summon by its Highlord display.
    let highlord = fx
        .map
        .creatures
        .iter()
        .find_map(|(guid, c)| {
            (c.info.entry == SM_NPC_HIGHLORD_MOGRAINE
                && fx.map.unit_value_u32(*guid, offsets::UNIT_FIELD_DISPLAYID)
                    == SM_MODEL_HIGHLORD_MOGRAINE)
                .then_some(*guid)
        })
        .expect("summoned highlord");
    assert_eq!(
        fx.map
            .unit_value_u32(highlord, offsets::UNIT_FIELD_DISPLAYID),
        SM_MODEL_HIGHLORD_MOGRAINE,
        "summon takes the Highlord display"
    );
    assert_eq!(
        fx.map
            .unit_value_u32(highlord, offsets::UNIT_FIELD_FACTIONTEMPLATE),
        SM_FACTION_FRIENDLY,
        "summon rides the friendly faction"
    );
    assert!(
        (fx.map
            .object_get_float_value(highlord, offsets::OBJECT_FIELD_SCALE_X)
            - 2.0)
            .abs()
            < f32::EPSILON,
        "summon scales to 2.0"
    );
    // TALK2 orients the Highlord at Mograine.
    fx.map.instance_update(49_000);
    let (hx, hy) = fx
        .map
        .object_position(highlord)
        .map(|p| (p.x, p.y))
        .expect("highlord position");
    let (mx, my) = fx
        .map
        .object_position(mograine)
        .map(|p| (p.x, p.y))
        .expect("mograine position");
    let want = (my - hy).atan2(mx - hx);
    let got = fx
        .map
        .object_position(highlord)
        .map(|p| p.o)
        .expect("highlord facing");
    assert!(
        (got - want).abs() < 0.01,
        "highlord faces mograine after TALK2"
    );
    // STAND rises Mograine facing the Highlord.
    fx.map.instance_update(4_000);
    let (hx, hy) = fx
        .map
        .object_position(highlord)
        .map(|p| (p.x, p.y))
        .expect("highlord position");
    let (mx, my) = fx
        .map
        .object_position(mograine)
        .map(|p| (p.x, p.y))
        .expect("mograine position");
    let want = (hy - my).atan2(hx - mx);
    let got = fx
        .map
        .object_position(mograine)
        .map(|p| p.o)
        .expect("mograine facing");
    assert!(
        (got - want).abs() < 0.01,
        "mograine faces the highlord on STAND"
    );
}

// --- AQ20: dead Andorov respawns on captain aggro
// (`instance_ruins_of_ahnqiraj.cpp:151-158`). ---

#[test]
fn aq20_captain_combat_respawns_andorov() {
    let mut fx = setup(3);
    fx.map.instance = InstanceState::for_script("instance_ruins_of_ahnqiraj");
    let andorov = spawn_db(&mut fx.map, 2003);
    // Qeez is a captain (the combat arm matches captains, not elites).
    let qeez = spawn_db(&mut fx.map, 2020);
    fx.map.instance_on_creature_create(andorov);
    fx.map.instance_on_creature_create(qeez);
    kill(&mut fx.map, andorov);
    fx.map.enter_combat(qeez, fx.player);
    fx.map.instance_on_creature_enter_combat(qeez);
    assert!(
        health(&fx.map, andorov) > 0,
        "andorov respawns for the fight"
    );
    assert_eq!(
        fx.map.instance_get_data(AQ20_TYPE_ANDOROV),
        Some(IN_PROGRESS),
        "the gladiator event starts"
    );
}

// --- AQ20: elite respawn timing
// (`instance_ruins_of_ahnqiraj.cpp:301-305`). ---

#[test]
fn aq20_elite_death_sets_respawn_delay() {
    let mut fx = setup(4);
    fx.map.instance = InstanceState::for_script("instance_ruins_of_ahnqiraj");
    let elite = spawn_db(&mut fx.map, 2004);
    kill(&mut fx.map, elite);
    fx.map.instance_on_creature_death(elite);
    assert_eq!(
        fx.map.creature_respawn_delay(elite),
        AQ20_FOUR_DAYS,
        "elites default to the four-day delay"
    );
    assert!(fx.map.instance_set_data(AQ20_TYPE_KURINNAXX, DONE));
    kill(&mut fx.map, elite);
    fx.map.instance_on_creature_death(elite);
    assert_eq!(
        fx.map.creature_respawn_delay(elite),
        AQ20_FIFTEEN_MIN,
        "kurinnaxx-down elites return in fifteen minutes"
    );
}

// --- AQ20: needler delayed forced-despawn
// (`instance_ruins_of_ahnqiraj.cpp:292-295`). ---

#[test]
fn aq20_needler_death_schedules_delayed_despawn() {
    let mut fx = setup(5);
    fx.map.instance = InstanceState::for_script("instance_ruins_of_ahnqiraj");
    let needler = spawn_db(&mut fx.map, 2005);
    kill(&mut fx.map, needler);
    fx.map.instance_on_creature_death(needler);
    let staged = fx.map.despawns_due.get(&needler).copied();
    let (_, respawn) = staged.expect("forced despawn is staged");
    assert_eq!(respawn, AQ20_FOUR_DAYS, "corpse returns in four days");
}

// --- AQ20: crystal spawns keep two live
// (`instance_ruins_of_ahnqiraj.cpp:662-739`). ---

#[test]
fn aq20_spawn_new_crystals_keeps_two_live() {
    let mut fx = setup(6);
    fx.map.instance = InstanceState::for_script("instance_ruins_of_ahnqiraj");
    fx.map.aq20_spawn_new_crystals(None);
    let crystals: Vec<ObjectGuid> = fx
        .map
        .gameobjects
        .keys()
        .copied()
        .filter(|g| fx.map.object_entry(*g) == Some(AQ20_GO_CRYSTAL))
        .collect();
    assert_eq!(crystals.len(), 2, "aggro seeds two crystals");
    // The boss script consumes the used crystal (despawn) before the
    // instance rotates in its replacement.
    fx.map.despawn_gameobject_now(crystals[0]);
    fx.map.aq20_spawn_new_crystals(Some(crystals[0]));
    let crystals: Vec<ObjectGuid> = fx
        .map
        .gameobjects
        .keys()
        .copied()
        .filter(|g| fx.map.object_entry(*g) == Some(AQ20_GO_CRYSTAL))
        .collect();
    // The used crystal despawns in the boss script; the instance spawns
    // its replacement, so exactly two live ones remain.
    assert_eq!(crystals.len(), 2, "use rotates in one replacement");
}

// --- AQ20: AQ door summons while a boss is in combat
// (`instance_ruins_of_ahnqiraj.cpp:467`). ---

#[test]
fn aq20_door_summons_while_boss_in_combat() {
    let mut fx = setup(7);
    fx.map.instance = InstanceState::for_script("instance_ruins_of_ahnqiraj");
    assert!(fx.map.instance_set_data(AQ20_TYPE_ANDOROV, IN_PROGRESS));
    fx.map.instance_update(1_000);
    assert!(
        fx.map
            .gameobjects
            .keys()
            .any(|g| fx.map.object_entry(*g) == Some(AQ20_GO_DOOR)),
        "the AQ door seals while a boss is in combat"
    );
}

// --- Molten Core: Majordomo cache respawns on DONE
// (`instance_molten_core.cpp:446`). ---

#[test]
fn mc_majordomo_done_respawns_cache() {
    let mut fx = setup(8);
    fx.map.instance = InstanceState::for_script("instance_molten_core");
    let cache = spawn_go(&mut fx.map, 3001);
    fx.map.instance_on_object_create(cache);
    // Soft-takedown (S12 precedent): see the spoils test above. The
    // oracle re-arms to HOUR (`instance_molten_core.cpp:446`).
    fx.map.set_gameobject_respawn_time(cache, 60);
    assert!(fx.map.instance_set_data(MC_TYPE_MAJORDOMO, DONE));
    assert_eq!(
        fx.map.gameobjects[&cache].respawn_delay_time,
        i32::from_ne_bytes(3_600u32.to_ne_bytes()),
        "the firelord cache re-arms to the hourly reward window"
    );
}

// --- Zul'Gurub: edge-boss re-roll reads the active event
// (`instance_zulgurub.cpp:209-219`). ---

#[test]
fn zg_random_boss_reroll_reads_active_event() {
    let mut fx = setup(9);
    fx.map.instance = InstanceState::for_script("instance_zulgurub");
    fx.map.active_game_events.insert(29);
    assert!(fx.map.instance_set_data(ZG_TYPE_RANDOM_BOSS, 0));
    assert_eq!(
        fx.map.instance_get_data(ZG_TYPE_RANDOM_BOSS),
        Some(ZG_BOSS_GRILEK),
        "grilek re-rolls while its event is active"
    );
}

// --- Blackrock Spire: Rend faces the balcony on the handler step
// (`instance_blackrock_spire.cpp:469`). ---

#[test]
fn brs_handler_step_faces_rend_to_balcony() {
    let mut fx = setup(10);
    fx.map.instance = InstanceState::for_script("instance_blackrock_spire");
    let rend = spawn_db(&mut fx.map, 2014);
    let nefarius = spawn_db(&mut fx.map, 2015);
    fx.map.instance_on_creature_create(rend);
    fx.map.instance_on_creature_create(nefarius);
    fx.map
        .brs_just_did_dialogue_step(BRS_NPC_HANDLER.cast_signed());
    let facing = fx
        .map
        .object_position(rend)
        .map(|p| p.o)
        .expect("rend facing");
    assert!(facing.abs() > 0.01, "rend turns toward the balcony vector");
}

// --- Blackrock Depths: Lyceum DONE delays the Anvilrage grid
// (`instance_blackrock_depths.cpp:827-833`). ---

#[test]
fn brd_lyceum_done_delays_anvilrage_grid() {
    let mut fx = setup(11);
    fx.map.instance = InstanceState::for_script("instance_blackrock_depths");
    let magmus = spawn_db(&mut fx.map, 2016);
    let anvil = spawn_db(&mut fx.map, 2017);
    fx.map.instance_on_creature_create(magmus);
    fx.map.instance_on_creature_create(anvil);
    assert!(fx.map.instance_set_data(BRD_TYPE_LYCEUM, DONE));
    assert_eq!(
        fx.map.creature_respawn_delay(anvil),
        4 * 86_400,
        "the anvilrage grid waits four days"
    );
}

// --- Blackrock Depths: Theldren DONE respawns the arena spoils
// (`instance_blackrock_depths.cpp:918-926`). ---

#[test]
fn brd_theldren_done_respawns_spoils() {
    let mut fx = setup(12);
    fx.map.instance = InstanceState::for_script("instance_blackrock_depths");
    let spoils = spawn_go(&mut fx.map, 3002);
    fx.map.instance_on_object_create(spoils);
    // Soft-takedown (S12 precedent): a hard despawn removes the row, and
    // `DoRespawnGameObject` only re-arms present rows.
    fx.map.set_gameobject_respawn_time(spoils, 3_600);
    assert!(fx.map.instance_set_data(BRD_DATA_THELDREN, DONE));
    assert_eq!(
        fx.map.gameobjects[&spoils].respawn_delay_time,
        i32::from_ne_bytes(60u32.to_ne_bytes()),
        "the arena spoils re-arm to sixty seconds for the victors"
    );
}

// --- Blackrock Depths: burning spirits follow Flamelash
// (`instance_blackrock_depths.cpp:1257`). ---

#[test]
fn brd_burning_spirit_follows_flamelash() {
    let mut fx = setup(13);
    fx.map.instance = InstanceState::for_script("instance_blackrock_depths");
    let flamelash = spawn_db(&mut fx.map, 2018);
    fx.map.instance_on_creature_create(flamelash);
    let rune = spawn_go(&mut fx.map, 3003);
    fx.map.instance_on_object_create(rune);
    assert!(fx.map.instance_set_data(BRD_TYPE_FLAMELASH, IN_PROGRESS));
    // The oracle gate is strict (`timer < diff`): the first 5 s tick
    // only zeroes the timers, the second fires them.
    fx.map.instance_update(5_000);
    fx.map.instance_update(5_000);
    let spirit = fx
        .map
        .find_creature_by_entry(BRD_NPC_SPIRIT)
        .expect("summoned spirit");
    assert_eq!(
        fx.map.follow_target_of(spirit),
        Some(flamelash),
        "the spirit follows flamelash"
    );
}

// --- Dire Maul: garden gardien attacks Immol'Thar
// (`instance_dire_maul.cpp:282`). ---

#[test]
fn dm_gardien_attacks_immolthar_on_crystal_done() {
    let mut fx = setup(14);
    fx.map.instance = InstanceState::for_script("instance_dire_maul");
    let immolthar = spawn_db(&mut fx.map, 2006);
    let gardien = spawn_db(&mut fx.map, 2007);
    fx.map.instance_on_creature_create(immolthar);
    fx.map.instance_on_creature_create(gardien);
    assert!(fx.map.instance_set_data(DM_TYPE_CRISTAL, DONE));
    assert!(
        fx.map.ai_in_combat(gardien),
        "the gardien engages immolthar"
    );
}

// --- Blackwing Lair: Razorgore FAIL re-summons the eggs
// (`instance_blackwing_lair.cpp:858-876`). ---

#[test]
fn bwl_razorgore_fail_resummons_eggs() {
    let mut fx = setup(15);
    fx.map.instance = InstanceState::for_script("instance_blackwing_lair");
    let razorgore = spawn_db(&mut fx.map, 2008);
    fx.map.instance_on_creature_create(razorgore);
    assert!(fx.map.instance_set_data(BWL_TYPE_RAZORGORE, FAIL));
    let eggs = fx
        .map
        .gameobjects
        .keys()
        .filter(|g| fx.map.object_entry(**g) == Some(BWL_GO_EGG))
        .count();
    assert_eq!(eggs, 30, "the egg ring is restored");
}

// --- Blackwing Lair: duplicate orb triggers despawn
// (`instance_blackwing_lair.cpp:310`). ---

#[test]
fn bwl_orb_duplicate_despawns() {
    let mut fx = setup(16);
    fx.map.instance = InstanceState::for_script("instance_blackwing_lair");
    let first = spawn_db(&mut fx.map, 2012);
    fx.map.instance_on_creature_create(first);
    // A second DB row would overwrite the first (same low guid), so the
    // duplicate arrives as a temp summon with the same entry.
    let second = summon(
        &mut fx.map,
        BWL_NPC_ORB_TRIGGER,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.instance_on_creature_create(second);
    assert!(
        fx.map.creatures.contains_key(&first),
        "the first trigger stays"
    );
    assert!(
        !fx.map.creatures.contains_key(&second),
        "the respawn duplicate despawns"
    );
}

// --- Blackwing Lair: whelps hide + stage a delayed despawn on
// Lashlayer IN_PROGRESS (`instance_blackwing_lair.cpp:348-354`). ---

#[test]
fn bwl_whelp_in_progress_stages_delayed_despawn() {
    let mut fx = setup(17);
    fx.map.instance = InstanceState::for_script("instance_blackwing_lair");
    assert!(fx.map.instance_set_data(BWL_TYPE_LASHLAYER, IN_PROGRESS));
    let whelp = spawn_db(&mut fx.map, 2011);
    fx.map.instance_on_creature_create(whelp);
    assert!(
        fx.map.despawns_due.contains_key(&whelp),
        "the whelp stages its forced despawn"
    );
}

// --- Blackwing Lair: scepter WIN needs the asking player
// (`instance_blackwing_lair.cpp:798-826`). ---

#[test]
fn bwl_scepter_win_reads_false_without_player() {
    let mut fx = setup(18);
    fx.map.instance = InstanceState::for_script("instance_blackwing_lair");
    assert!(fx.map.instance_set_data(BWL_TYPE_SCEPTER_RUN, DONE));
    assert!(
        !fx.map.instance_check_condition(0, BWL_SCEPTER_WIN),
        "win needs the champion's own query"
    );
    assert!(
        !fx.map.instance_check_condition(0, BWL_SCEPTER_FAIL),
        "fail is not done"
    );
}

// --- Blackwing Lair: scalar slots stay out of GetData64
// (recorded deviation). ---

#[test]
fn bwl_scalar_slots_read_none() {
    let mut fx = setup(19);
    fx.map.instance = InstanceState::for_script("instance_blackwing_lair");
    assert_eq!(fx.map.instance_get_data64(13), None);
    assert_eq!(fx.map.instance_get_data64(14), None);
    assert_eq!(fx.map.instance_get_data64(15), None);
}

// --- Naxxramas: dead horsemen respawn on create while the fight runs
// (`instance_naxxramas.cpp:409-415`). ---

#[test]
fn naxx_horseman_create_respawns_dead() {
    let mut fx = setup(20);
    fx.map.instance = InstanceState::for_script("instance_naxxramas");
    let thane = spawn_db(&mut fx.map, 2010);
    kill(&mut fx.map, thane);
    fx.map.instance_on_creature_create(thane);
    assert!(health(&fx.map, thane) > 0, "the thane rides again");
}

// --- Naxxramas: Four Horsemen FAIL re-raises the dead
// (`instance_naxxramas.cpp:866-872`). ---

#[test]
fn naxx_four_horsemen_fail_respawns_dead() {
    let mut fx = setup(21);
    fx.map.instance = InstanceState::for_script("instance_naxxramas");
    let thane = spawn_db(&mut fx.map, 2010);
    kill(&mut fx.map, thane);
    assert!(fx.map.instance_set_data(NAX_TYPE_FOUR_HORSEMEN, FAIL));
    assert!(health(&fx.map, thane) > 0, "the thane rides again");
}

// --- Naxxramas: horsemen chest respawns on DONE
// (`instance_naxxramas.cpp:876`). ---

#[test]
fn naxx_horsemen_done_respawns_chest() {
    let mut fx = setup(22);
    fx.map.instance = InstanceState::for_script("instance_naxxramas");
    let chest = spawn_go(&mut fx.map, 3004);
    fx.map.instance_on_object_create(chest);
    // Soft-takedown (S12 precedent): see the spoils test above.
    fx.map.set_gameobject_respawn_time(chest, 3_600);
    assert!(fx.map.instance_set_data(NAX_TYPE_FOUR_HORSEMEN, DONE));
    assert_eq!(
        fx.map.gameobjects[&chest].respawn_delay_time,
        i32::from_ne_bytes(60u32.to_ne_bytes()),
        "the horsemen chest re-arms to sixty seconds for the victors"
    );
}

// --- Ahn'Qiraj: Ouro FAIL respawns the spawner
// (`instance_temple_of_ahnqiraj.cpp:359-362`). ---

#[test]
fn aq40_ouro_fail_respawns_spawner() {
    let mut fx = setup(23);
    fx.map.instance = InstanceState::for_script("instance_temple_of_ahnqiraj");
    let spawner = spawn_db(&mut fx.map, 2009);
    fx.map.instance_on_creature_create(spawner);
    kill(&mut fx.map, spawner);
    assert!(fx.map.instance_set_data(AQ40_TYPE_OURO, FAIL));
    assert!(health(&fx.map, spawner) > 0, "the spawner returns");
}

// --- Razorfen Downs: Tuten'kash DONE persists the encounter
// (`instance_razorfen_downs.cpp:177`). ---

#[test]
fn rfd_tuten_kash_done_saves() {
    let mut fx = setup(24);
    fx.map.instance = InstanceState::for_script("instance_razorfen_downs");
    assert!(fx.map.instance_set_data(RFD_TYPE_TUTEN_KASH, DONE));
    assert_eq!(
        fx.map.instance_save(),
        Some("3".to_string()),
        "the encounter persists for reloads"
    );
}

// --- Razorfen Downs: extinguishing deactivates both cup fires
// (`instance_razorfen_downs.cpp:182-185`). ---

#[test]
fn rfd_extinguish_deactivates_cup_fires() {
    let mut fx = setup(25);
    fx.map.instance = InstanceState::for_script("instance_razorfen_downs");
    // Dynamic cup: the `JUST_DEACTIVATED` flag path only applies to
    // non-DB gameobjects (DB rows schedule through their respawn delay).
    let cup1 = fx
        .map
        .create_dynamic_gameobject(
            RFD_GO_CUP,
            Position::new(HOME_X, HOME_Y, HOME_Z, 0.0),
            [0.0; 4],
        )
        .expect("dynamic cup fire");
    fx.map.instance_on_object_create(cup1);
    assert!(fx.map.instance_set_data(RFD_EXTINGUISH, 0));
    assert!(
        fx.map
            .go_runtime
            .get(&cup1)
            .is_some_and(|r| r.just_deactivated),
        "the cup fire goes dark"
    );
}

// --- Gnomeregan: Thermaplugg IN_PROGRESS locks the final door
// (`instance_gnomeregan.cpp:176-186`). ---

#[test]
fn gno_thermaplugg_locks_final_door() {
    let mut fx = setup(26);
    fx.map.instance = InstanceState::for_script("instance_gnomeregan");
    let door = spawn_go(&mut fx.map, 3006);
    fx.map.instance_on_object_create(door);
    // `GO_ACTIVATED` (2): the door the reset arm answers.
    fx.map.go_runtime.entry(door).or_default().loot_state = 2;
    assert!(fx.map.instance_set_data(GNO_TYPE_THERMAPLUGG, IN_PROGRESS));
    // The DB-door half schedules through its respawn delay (no flag),
    // so pin the lock the arm writes.
    let flags = fx.map.object_get_field(
        door,
        mangos_protocol::update_field_table::offsets::GAMEOBJECT_FLAGS,
    );
    assert!(
        flags & GNO_GO_FLAG_LOCKED != 0,
        "the final door locks while thermaplugg is in progress"
    );
}

// --- Stratholme: Baron DONE strips ultimatums and closes the run
// (`instance_stratholme.cpp:517-542`). ---

#[test]
fn strat_baron_done_strips_ultimatums() {
    let mut fx = setup(27);
    fx.map.instance = InstanceState::for_script("instance_stratholme");
    fx.map
        .apply_aura_by_id(fx.player, STRAT_ULTIMATUM, fx.player);
    assert!(has_aura(&fx.map, fx.player, STRAT_ULTIMATUM));
    assert!(fx.map.instance_set_data(STRAT_TYPE_BARON_RUN, IN_PROGRESS));
    assert!(fx.map.instance_set_data(STRAT_TYPE_BARON, DONE));
    assert!(
        !has_aura(&fx.map, fx.player, STRAT_ULTIMATUM),
        "the ultimatum lifts when baron falls"
    );
    assert_eq!(
        fx.map.instance_get_data(STRAT_TYPE_BARON_RUN),
        Some(DONE),
        "the baron run closes"
    );
}

// --- Stratholme: the slaughter spawns mindless undead with a home
// (`instance_stratholme.cpp:481-484`). ---

#[test]
fn strat_mindless_take_random_home() {
    let mut fx = setup(28);
    fx.map.instance = InstanceState::for_script("instance_stratholme");
    let before = fx.map.creatures.len();
    // The oracle fields the slaughter on Ramstein's death
    // (`instance_stratholme.cpp:470-495`), not on Baron DONE.
    assert!(fx.map.instance_set_data(STRAT_TYPE_RAMSTEIN, DONE));
    assert_eq!(
        fx.map.creatures.len(),
        before + 34,
        "the slaughter fields thirty-four undead"
    );
    // The boot-spawned mindless row shares the entry: pick a slaughter
    // spawn by its circle home.
    let home = fx
        .map
        .creatures
        .values()
        .filter(|c| c.info.entry == STRAT_NPC_MINDLESS)
        .map(|c| c.home_position)
        .find(|p| (p.x - 4_012.0).abs() < 1.0)
        .expect("a mindless undead");
    assert!(
        (home.x - 4_012.0).abs() < 0.01 && (home.y + 3_418.92).abs() < 0.01,
        "the wander homes on the slaughter circle"
    );
}

// --- Stratholme: a living player trips the Unforgiven ambush
// (`instance_stratholme.cpp:728-747`). ---

#[test]
fn strat_unforgiven_triggers_on_living_player() {
    let mut fx = setup(29);
    fx.map.instance = InstanceState::for_script("instance_stratholme");
    fx.map.relocate_unit(
        fx.player,
        Position::new(
            STRAT_UNFORGIVEN_SPOT[0],
            STRAT_UNFORGIVEN_SPOT[1],
            STRAT_UNFORGIVEN_SPOT[2],
            0.0,
        ),
    );
    fx.map.instance_update(1_000);
    assert_eq!(
        fx.map.instance_get_data(STRAT_TYPE_UNFORGIVEN),
        Some(DONE),
        "the ambush fires under the trigger spot"
    );
}
