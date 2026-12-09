//! Lookup/state/faction/flags + aura-query helper tests (S6):
//! typed same-map lookups, nearest-by-entry scans, temporary-faction
//! stage/clear/restore, corpse-delay staging, the mana-percent gate,
//! aura-stack reads, and the delayed-unsummon tick drain — all against
//! fixture stores, no DB or client data.
//!
//! Stand-ins reuse the S4 shapes: player template 1, monster template
//! 100 (hostile to the player template), creature entry 9001, GO
//! entry 181142 (the summoner shield).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::aura::AuraHolder;
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::power;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::pets::{PET_SAVE_AS_DELETED_MODE, PetState};
use crate::state::{CONTACT_DISTANCE, UNIT_FLAG_IMMUNE_TO_PLAYER};
use crate::stores::WorldStores;

/// Player template id under test.
const PLAYER_TPL: u32 = 1;
/// Monster template id: hostile to the player template.
const MONSTER_TPL: u32 = 100;
/// Hostile creature entry.
const MONSTER_ENTRY: u32 = 9001;
/// Summoner-shield GO entry (`scourge_invasion.h:263`).
const SHIELD_ENTRY: u32 = 181_142;
/// Summon display stand-in.
const DISPLAY_ID: u32 = 100;
/// Aura spell stand-in.
const AURA_SPELL: u32 = 28_132;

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

fn info(entry: u32, template: u32) -> CreatureInfo {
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
        ..Default::default()
    }
}

fn go_info(entry: u32) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type: 22,
        display_id: 6671,
        name: "Shield".into(),
        size: 1.0,
        ..Default::default()
    }
}

fn test_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates =
        CreatureTemplates::from_entries_for_tests(vec![info(MONSTER_ENTRY, MONSTER_TPL)]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: DISPLAY_ID,
            ..Default::default()
        }]);
    stores.factions.set_templates(vec![
        tpl(PLAYER_TPL, 0x1, 0, 0),
        tpl(MONSTER_TPL, 0x2, 0, 0x1),
    ]);
    stores.gameobject_templates =
        GameObjectTemplates::from_entries_for_tests(vec![go_info(SHIELD_ENTRY)]);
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

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Sstate{guid}"),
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
        quest_status: vec![],
        honor_cp: vec![],
        reputation: vec![],
        inventory: vec![],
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
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: None,
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(test_load(guid), &inputs).expect("materialize")
}

struct Fixture {
    map: Map,
    monster: ObjectGuid,
    player: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(test_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let monster = map
        .summon_creature(
            MONSTER_ENTRY,
            Position::new(0.0, 0.0, 0.0, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon monster");
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    let player = map.players.keys().next().copied().expect("player added");
    if let Some(u) = map.unit_base_mut(player) {
        u.set_faction_template(PLAYER_TPL);
    }
    Fixture {
        map,
        monster,
        player,
    }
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

/// Typed lookups resolve same-map guids and reject wrong-kind and
/// unknown guids (`Map::GetPlayer`/`GetUnit`, `Map.cpp:2619-2672`).
#[test]
fn lookups_are_kind_guarded() {
    let fx = setup(11);
    assert_eq!(fx.map.lookup_player(fx.player), Some(fx.player));
    assert_eq!(fx.map.lookup_player(fx.monster), None);
    assert_eq!(fx.map.lookup_player(ObjectGuid::EMPTY), None);
    assert_eq!(fx.map.lookup_unit(fx.player), Some(fx.player));
    assert_eq!(fx.map.lookup_unit(fx.monster), Some(fx.monster));
    assert_eq!(fx.map.lookup_unit(ObjectGuid::EMPTY), None);
    assert_eq!(fx.map.lookup_creature(fx.monster), Some(fx.monster));
    assert_eq!(fx.map.lookup_creature(fx.player), None);
}

/// Nearest-by-entry scans pick the closest in-radius match
/// (`FindNearestCreature`/`FindNearestGameObject` shape).
#[test]
fn nearest_by_entry_picks_closest_in_radius() {
    let mut fx = setup(12);
    let near = summon_at(&mut fx.map, MONSTER_ENTRY, (5.0, 0.0, 0.0));
    let far = summon_at(&mut fx.map, MONSTER_ENTRY, (40.0, 0.0, 0.0));
    let center = Position::new(0.0, 0.0, 0.0, 0.0);
    assert_eq!(
        fx.map
            .nearest_creature_by_entry(MONSTER_ENTRY, center, 100.0),
        Some(fx.monster)
    );
    let _ = (near, far);
    let go_near = fx
        .map
        .create_dynamic_gameobject(SHIELD_ENTRY, Position::new(0.4, 0.0, 0.0, 0.0), [0.0; 4])
        .expect("shield near");
    let go_far = fx
        .map
        .create_dynamic_gameobject(SHIELD_ENTRY, Position::new(50.0, 0.0, 0.0, 0.0), [0.0; 4])
        .expect("shield far");
    let _ = go_far;
    assert_eq!(
        fx.map
            .nearest_gameobject_by_entry(SHIELD_ENTRY, center, CONTACT_DISTANCE),
        Some(go_near)
    );
    assert_eq!(
        fx.map
            .nearest_gameobject_by_entry(SHIELD_ENTRY + 1, center, 100.0),
        None
    );
    assert_eq!(
        fx.map
            .nearest_gameobject_by_entry(SHIELD_ENTRY, center, CONTACT_DISTANCE),
        Some(go_near),
        "spawned shield still resolves through the nearest-GO lookup"
    );
}

/// Temporary faction stages flags + template, and clearing restores
/// the template faction (`Creature.cpp:3372-3390`).
#[test]
fn faction_temporary_stage_clear_restore() {
    let mut fx = setup(13);
    assert_eq!(fx.map.unit_faction_template_id(fx.monster), MONSTER_TPL);
    fx.map.set_faction_temporary(fx.monster, PLAYER_TPL, 1);
    assert_eq!(fx.map.unit_faction_template_id(fx.monster), PLAYER_TPL);
    fx.map.clear_temporary_faction(fx.monster);
    assert_eq!(fx.map.unit_faction_template_id(fx.monster), MONSTER_TPL);
    fx.map.set_faction_template_id(fx.monster, PLAYER_TPL);
    assert_eq!(fx.map.unit_faction_template_id(fx.monster), PLAYER_TPL);
    fx.map.restore_faction(fx.monster);
    assert_eq!(
        fx.map.unit_faction_template_id(fx.monster),
        MONSTER_TPL,
        "creature restore follows the template-faction arm"
    );
}

/// Player restore replays the recorded original; with no recorded
/// original it keeps the current template (deviation: the oracle
/// resolves the race faction, unavailable on `Map`).
#[test]
fn restore_faction_player_uses_recorded_original() {
    let mut fx = setup(14);
    fx.map.set_faction_template_id(fx.player, MONSTER_TPL);
    fx.map.set_faction_temporary(fx.player, PLAYER_TPL, 0);
    assert_eq!(fx.map.unit_faction_template_id(fx.player), PLAYER_TPL);
    fx.map.restore_faction(fx.player);
    assert_eq!(fx.map.unit_faction_template_id(fx.player), MONSTER_TPL);
    fx.map.set_faction_template_id(fx.player, MONSTER_TPL);
    fx.map.restore_faction(fx.player);
    assert_eq!(
        fx.map.unit_faction_template_id(fx.player),
        MONSTER_TPL,
        "unrecorded player restore is a no-op, not a zero write"
    );
}

/// Corpse-delay staging writes the field the kill path seeds the
/// decay timer from (`Creature.h:154`, `damage.rs`).
#[test]
fn corpse_delay_stages_field() {
    let mut fx = setup(15);
    fx.map.set_corpse_delay(fx.monster, 10);
    assert_eq!(
        fx.map.creatures.get(&fx.monster).map(|c| c.corpse_delay),
        Some(10)
    );
}

/// The mana-percent gate reads full as 100, half as 50, and guards
/// zero max to 100 (`silithus.cpp:961`, `Unit.h:413`).
#[test]
fn mana_percent_gate_shape() {
    let mut fx = setup(16);
    let _ = fx
        .map
        .object_set_field(fx.monster, u32::from(offsets::UNIT_FIELD_MAXPOWER1), 200);
    fx.map.unit_set_power(fx.monster, power::MANA, 200);
    assert!((fx.map.unit_mana_percent(fx.monster) - 100.0).abs() < f32::EPSILON);
    fx.map.unit_set_power(fx.monster, power::MANA, 100);
    assert!((fx.map.unit_mana_percent(fx.monster) - 50.0).abs() < f32::EPSILON);
    let _ = fx
        .map
        .object_set_field(fx.monster, u32::from(offsets::UNIT_FIELD_MAXPOWER1), 0);
    assert!(
        (fx.map.unit_mana_percent(fx.monster) - 100.0).abs() < f32::EPSILON,
        "zero max guards to full, matching GetPowerPercent"
    );
}

/// Aura-stack reads take the max across holders of one spell, 0 when
/// absent; presence rides the shared `HasAura` scan.
#[test]
fn aura_stack_reads_max_holder() {
    let mut fx = setup(17);
    assert_eq!(fx.map.unit_aura_stack_count(fx.monster, AURA_SPELL), 0);
    assert!(!fx.map.unit_has_aura_spell(fx.monster, AURA_SPELL));
    for stack in [2, 3] {
        let mut holder = AuraHolder::new(AURA_SPELL, fx.player, 60, -1, false, false);
        holder.stack = stack;
        fx.map
            .unit_base_mut(fx.monster)
            .expect("monster base")
            .auras
            .push(holder);
    }
    assert!(fx.map.unit_has_aura_spell(fx.monster, AURA_SPELL));
    assert_eq!(fx.map.unit_aura_stack_count(fx.monster, AURA_SPELL), 3);
}

/// Clearing with no recorded original falls back to the template
/// faction; charmed units (pet-map members) keep the staged
/// template and record (`Creature.cpp:3378` guard).
#[test]
fn clear_temporary_fallback_and_charm_guard() {
    let mut fx = setup(21);
    fx.map.set_faction_template_id(fx.monster, PLAYER_TPL);
    fx.map.clear_temporary_faction(fx.monster);
    assert_eq!(fx.map.unit_faction_template_id(fx.monster), MONSTER_TPL);
    let pet = summon_at(&mut fx.map, MONSTER_ENTRY, (3.0, 0.0, 0.0));
    stage_pet(&mut fx.map, pet, fx.monster);
    fx.map.set_faction_temporary(pet, PLAYER_TPL, 1);
    fx.map.clear_temporary_faction(pet);
    assert_eq!(fx.map.unit_faction_template_id(pet), PLAYER_TPL);
    // The staged template survives the charm guard, and the restore
    // routes back through the same guard, so it stays put as well.
    fx.map.restore_faction(pet);
    assert_eq!(fx.map.unit_faction_template_id(pet), PLAYER_TPL);
}

/// The flag const matches the targetability read arm: setting it
/// through the shared flag word is the engineer shadow half.
#[test]
fn immune_flag_const_matches_targetability_arm() {
    let mut fx = setup(18);
    assert!(fx.map.object_add_flag(
        fx.monster,
        u32::from(offsets::UNIT_FIELD_FLAGS),
        UNIT_FLAG_IMMUNE_TO_PLAYER
    ));
    assert!(
        fx.map.unit_value_u32(fx.monster, offsets::UNIT_FIELD_FLAGS) & UNIT_FLAG_IMMUNE_TO_PLAYER
            != 0
    );
    assert!(fx.map.object_remove_flag(
        fx.monster,
        u32::from(offsets::UNIT_FIELD_FLAGS),
        UNIT_FLAG_IMMUNE_TO_PLAYER
    ));
    assert_eq!(
        fx.map.unit_value_u32(fx.monster, offsets::UNIT_FIELD_FLAGS) & UNIT_FLAG_IMMUNE_TO_PLAYER,
        0
    );
}

fn stage_pet(map: &mut Map, body: ObjectGuid, owner: ObjectGuid) {
    map.pets.insert(
        body,
        PetState {
            owner,
            pet_number: 7,
            pet_type: 0,
            created_by_spell: 0,
            react_state: 0,
            command_state: 0,
            commanded_victim: None,
            action_bar: [(0, 0); 10],
            spells: Vec::new(),
            teach_spells: Vec::new(),
            loyalty_points: 0,
            training_points: 0,
            reset_talents_cost: 0,
            reset_talents_time: 0,
            enabled: true,
        },
    );
}

/// Delayed unsummon stages (map-ms, mode) and the tick drain
/// unsummons due pets (`Pet::DelayedUnsummon`, `Pet.cpp:1118`).
#[test]
fn delayed_unsummon_stages_and_drains() {
    let mut fx = setup(19);
    let pet = summon_at(&mut fx.map, MONSTER_ENTRY, (3.0, 0.0, 0.0));
    stage_pet(&mut fx.map, pet, fx.monster);
    fx.map
        .delayed_unsummon_pet(pet, 5_000, PET_SAVE_AS_DELETED_MODE);
    assert!(fx.map.creatures.contains_key(&pet));
    fx.map.now_ms += 4_999;
    fx.map.process_pet_unsummons_due();
    assert!(fx.map.creatures.contains_key(&pet), "not yet due at 4999ms");
    fx.map.now_ms += 1;
    fx.map.process_pet_unsummons_due();
    assert!(
        !fx.map.creatures.contains_key(&pet),
        "due at 5000ms unsummons with no respawn"
    );
    assert!(
        !fx.map.respawns_due.contains_key(&pet),
        "deleted-mode unsummon schedules no respawn"
    );
}

/// Delayed unsummon ignores non-pets and unknown guids; zero delay
/// on an unknown guid is a safe no-op.
#[test]
fn delayed_unsummon_rejects_non_pets() {
    let mut fx = setup(20);
    fx.map
        .delayed_unsummon_pet(fx.monster, 5_000, PET_SAVE_AS_DELETED_MODE);
    assert!(fx.map.pet_unsummons_due.is_empty());
    fx.map
        .delayed_unsummon_pet(ObjectGuid::EMPTY, 0, PET_SAVE_AS_DELETED_MODE);
    assert!(fx.map.pet_unsummons_due.is_empty());
}

/// `KillPlayersInStomach` (`instance_temple_of_ahnqiraj.cpp:649`): every
/// listed player dies and leaves the list; the helper reports the drain.
/// (God-mode carve-out unmodeled per the helper docs.)
#[test]
fn kill_players_in_stomach_kills_listed_players() {
    let mut fx = setup(22);
    fx.map.instance = crate::content::InstanceState::for_script("instance_temple_of_ahnqiraj");
    assert!(fx.map.unit_is_alive(fx.player));
    fx.map.aq40_add_player_to_stomach(fx.player);
    assert!(fx.map.aq40_player_in_stomach(fx.player));
    assert!(fx.map.aq40_kill_players_in_stomach());
    assert!(
        !fx.map.unit_is_alive(fx.player),
        "stomach-listed player dies"
    );
    assert!(
        !fx.map.aq40_player_in_stomach(fx.player),
        "drained list drops the player"
    );
}
