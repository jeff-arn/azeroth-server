//! S19e Kalindor D-kal-dire dispositions (`cai_kal_instances.rs`,
//! `cai_dire_maul_feralas.rs`, JEF-280/JEF-282 remainder).
//!
//! Loopback pins for the implemented arms below through the public
//! script hooks (`creature_script_just_died/update`). Recorded
//! deviations, the oracle-dead comment, and the routed follow-up carry
//! no pin by construction (see the per-site comments).
//!
//! - Noxxion `DeMorph` native-display restore
//!   (`boss_noxxion.cpp:50`).
//! - Weegli pyramid-fall full-heal flip-once (`zulfarrak.cpp:291-306`).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::content::{InstanceState, ZF_EVENT_PYRAMID, ZF_PYRAMID_KILLED_ALL_TROLLS};
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template.
const MONSTER_TPL: u32 = 100;

const NPC_NOXXION: u32 = 9803;
const NPC_WEEGLI: u32 = 5391;
const NPC_TWIGGY: u32 = 6248;
const NPC_CHALLENGER: u32 = 6240;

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
                effect: mangos_spells::defines::effect::SCHOOL_DAMAGE,
                implicit_target_a: mangos_spells::defines::target::UNIT,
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
            honor_last_week_hk: 0,
            honor_last_week_cp: 0.0,
            honor_stored_hk: 0,
            honor_stored_dk: 0,
            honor_standing: 0,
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

fn s19e_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(NPC_NOXXION, "boss_noxxion", MONSTER_TPL),
        template(NPC_WEEGLI, "npc_weegli_blastfuse", MONSTER_TPL),
        template(NPC_TWIGGY, "npc_twiggy_flathead", MONSTER_TPL),
        template(NPC_CHALLENGER, "npc_affray_challenger", MONSTER_TPL),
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
    for id in [8858u32, 6660] {
        stores.spells.spells.insert(id, damage_spell(id));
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

fn set_health(map: &mut Map, guid: ObjectGuid, hp: u32) {
    if let Some(creature) = map.creatures.get_mut(&guid) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_HEALTH, hp);
    }
}

/// Noxxion `JustDied`: `DeMorph` restores the native display while
/// faction and the not-selectable flag reset (`boss_noxxion.cpp:50-53`).
#[test]
fn noxxion_just_died_demorph_restores_native_display() {
    let mut fx = setup(1);
    let guid = summon(
        &mut fx.map,
        NPC_NOXXION,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    // Stage the invisible phase: display 11686, faction 35, flag set.
    let _ = fx.map.unit_set_display_id(guid, 11686);
    if let Some(creature) = fx.map.creatures.get_mut(&guid) {
        creature
            .unit
            .world
            .object
            .values_mut()
            .set_u32(offsets::UNIT_FIELD_NATIVEDISPLAYID, 11172);
    }
    let _ = fx
        .map
        .object_set_field(guid, u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE), 35);
    let _ = fx
        .map
        .object_set_field(guid, u32::from(offsets::UNIT_FIELD_FLAGS), 0x0200_0000);
    fx.map.creature_script_just_died(guid, None);
    assert_eq!(
        fx.map.object_get_field(guid, offsets::UNIT_FIELD_DISPLAYID),
        11172,
        "DeMorph restores the native display"
    );
    assert_eq!(
        fx.map
            .object_get_field(guid, offsets::UNIT_FIELD_FACTIONTEMPLATE),
        MONSTER_TPL,
        "faction resets to the template faction"
    );
    assert_eq!(
        fx.map.object_get_field(guid, offsets::UNIT_FIELD_FLAGS),
        0,
        "not-selectable flag clears"
    );
}

/// Weegli pyramid-fall heal: full-heal fires exactly once on the flip
/// (`zulfarrak.cpp:291-306`); the latch then holds.
#[test]
fn weegli_regen_flip_full_heals_self_once() {
    let mut fx = setup(2);
    fx.map.instance = InstanceState::for_script("instance_zulfarrak");
    assert!(
        fx.map
            .zf_set_data(ZF_EVENT_PYRAMID, ZF_PYRAMID_KILLED_ALL_TROLLS)
    );
    let guid = summon(&mut fx.map, NPC_WEEGLI, (HOME_X, HOME_Y, HOME_Z), fx.player);
    set_health(&mut fx.map, guid, 100);
    fx.map.enter_combat(guid, fx.player);
    fx.map.add_threat(guid, fx.player, 1.0);
    let _ = fx.map.creature_script_update(guid, 0);
    assert_eq!(
        health(&fx.map, guid),
        5000,
        "pyramid fall full-heals self on the flip"
    );
    set_health(&mut fx.map, guid, 100);
    let _ = fx.map.creature_script_update(guid, 0);
    assert_eq!(
        health(&fx.map, guid),
        100,
        "the regen latch holds: no second heal"
    );
}

/// Twiggy step 0 spawns the six affray challengers (`the_barrens.cpp:308`,
/// S19e (i)).
#[test]
fn twiggy_step_zero_spawns_six_challengers() {
    let mut fx = setup(3);
    let guid = summon(&mut fx.map, NPC_TWIGGY, (HOME_X, HOME_Y, HOME_Z), fx.player);
    if let Some(s) = fx.map.twiggy_state_mut(guid) {
        s.event_in_progress = true;
        s.step = 0;
    }
    let _ = fx.map.creature_script_update(guid, 0);
    let challengers = fx
        .map
        .creatures
        .values()
        .filter(|c| c.info.entry == NPC_CHALLENGER)
        .count();
    assert_eq!(
        challengers, 6,
        "step 0 `SetChallengers` summons all six challengers"
    );
    let stored = fx.map.twiggy_challengers(guid);
    assert!(
        stored.iter().all(|g| !g.is_empty()),
        "step 0 records all six challenger guids"
    );
}
