//! S13 pet transfer tests: the `m_temporaryUnsummonedPetNumber`
//! stash, the unsummon/resummon pair, the
//! `IsPetNeedBeTemporaryUnsummoned` gate, and the caller path
//! (`tonk` `OnInit`, mount/dismount, map-add, near-teleport, taxi
//! arrival, script mount commands). Oracle cites are per-test;
//! no DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_db::pet::PetRow;
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::effect;
use mangos_spells::entry::{DurationEntry, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::pet_data::PetStores;
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::RespawnTimes;

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::motion::UNIT_FLAG_TAXI_FLIGHT;
use crate::stores::WorldStores;

const HOME: (f32, f32, f32) = (-8_948.0, -130.0, 83.5);

const PET_HUNTER_ENTRY: u32 = 10_101;
const PET_DEMON_ENTRY: u32 = 10_102;
const PET_NUMBER_HUNTER: u32 = 7;
const PET_NUMBER_DEMON: u32 = 9;

const TEMP_SPELL: u32 = 9_001;
const PERM_SPELL: u32 = 9_002;
const TONK_SPELL: u32 = 24_934;

/// Hunter-capable template: beast + family + tameable
/// flag (`Pet::is_tameable`).
fn creature_info(entry: u32, creature_type: u32) -> CreatureInfo {
    let beast = creature_type == mangos_world_data::creature_template::CREATURE_TYPE_BEAST;
    CreatureInfo {
        entry,
        faction: 14,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        detection_range: 25.0,
        level_min: 60,
        level_max: 60,
        inhabit_type: 1,
        creature_type,
        pet_family: u32::from(beast),
        static_flags1: 0x10 * u32::from(beast),
        ..Default::default()
    }
}

fn s13_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        creature_info(PET_HUNTER_ENTRY, 1),
        creature_info(PET_DEMON_ENTRY, 3),
    ]);
    // Display 100 (both templates) needs an addon row or
    // the spawn fails with `NoDisplayAddon`.
    stores.display_addons =
        mangos_world_data::spawn_support::DisplayInfoAddons::from_creature_addons_for_tests(vec![
            mangos_world_data::spawn_support::CreatureDisplayInfoAddon {
                display_id: 100,
                ..Default::default()
            },
        ]);
    stores.pets = PetStores::default();
    // Temporary-summon stand-in: 30 s duration.
    stores.spells.tables.durations.insert(
        98,
        DurationEntry {
            duration: 30_000,
            duration_per_level: 0,
            max_duration: 30_000,
        },
    );
    stores.spells.spells.insert(
        TEMP_SPELL,
        SpellEntry {
            id: TEMP_SPELL,
            duration_index: 98,
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        PERM_SPELL,
        SpellEntry {
            id: PERM_SPELL,
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        TONK_SPELL,
        SpellEntry {
            id: TONK_SPELL,
            script_name: "spell_darkmoon_steam_tonk_control_console".to_string(),
            effects: [
                SpellEffectData {
                    effect: effect::DUMMY,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores
}

fn setup() -> Map {
    Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(s13_stores()),
        WorldRng::from_seed(13),
    )
}

fn setup_with_mount_unsummon(pet_unsummon_at_mount: bool) -> Map {
    Map::new(
        0,
        0,
        MapConfig {
            pet_unsummon_at_mount,
            ..Default::default()
        },
        Arc::new(s13_stores()),
        WorldRng::from_seed(13),
    )
}

fn create_info() -> PlayerCreateInfo {
    PlayerCreateInfo {
        map_id: 0,
        area_id: 14,
        position_x: HOME.0,
        position_y: HOME.1,
        position_z: HOME.2,
        orientation: 0.0,
        display_id_m: 51,
        display_id_f: 52,
    }
}

fn class_levels() -> Vec<PlayerClassLevelInfo> {
    vec![
        PlayerClassLevelInfo {
            basehealth: 100,
            basemana: 100
        };
        60
    ]
}

fn player_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([
            ((1, 1), create_info()),
            ((1, 3), create_info()),
            ((1, 9), create_info()),
        ]),
        HashMap::from([
            (1, class_levels()),
            (3, class_levels()),
            (9, class_levels()),
        ]),
        HashMap::from([
            ((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            ((1, 3), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            ((1, 9), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
        ]),
        vec![400; 61],
    )
}

fn pet_row(id: u32, entry: u32, pet_type: u32, created_by_spell: u32) -> PetRow {
    PetRow {
        id,
        entry,
        owner_guid: 0,
        level: 60,
        slot: 0,
        name: format!("S13Pet{id}"),
        created_by_spell,
        pet_type,
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn player_load(guid: u32, class: u8, pets: Vec<PetRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S13{guid}"),
            race: 1,
            class,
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
            position_x: HOME.0,
            position_y: HOME.1,
            position_z: HOME.2,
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
        pets,
    }
}

fn materialize_player(guid: u32, class: u8, infos: &PlayerInfos, pets: Vec<PetRow>) -> Player {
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
    Player::materialize(player_load(guid, class, pets), &inputs).expect("materialize")
}

fn hunter_row() -> PetRow {
    pet_row(PET_NUMBER_HUNTER, PET_HUNTER_ENTRY, 1, PERM_SPELL)
}

fn add_hunter_player(map: &mut Map, guid: u32, class: u8) -> ObjectGuid {
    let infos = player_infos();
    let p = materialize_player(guid, class, &infos, vec![hunter_row()]);
    map.add_player(p, &RespawnTimes::default(), 1_800_000_000, 0);
    ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, guid)
}

fn load_live_hunter(map: &mut Map, owner: ObjectGuid) -> ObjectGuid {
    map.load_current_pet(owner);
    map.pet_of(owner).expect("hunter pet loads as current")
}

/// Round trip (`Player.cpp:20654/20666`, `spell_special.cpp:49`,
/// `MovementHandler.cpp:269-278`): `tonk` `OnInit` stashes and
/// unsummons; the near-teleport resummon brings the same pet
/// back and clears the stash.
#[test]
fn tonk_unsummon_then_teleport_resummon_round_trip() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 71, 3);
    let pet = load_live_hunter(&mut map, owner);
    let spell = map
        .stores
        .spells
        .get(TONK_SPELL)
        .expect("tonk script entry")
        .clone();
    let mut pick = None;
    map.spell_script_on_init(owner, &spell, &mut pick);
    assert!(map.pet_of(owner).is_none(), "tonk stashes the live pet");
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number, PET_NUMBER_HUNTER,
        "stash holds the hunter pet number"
    );
    map.teleport_player_in_map(owner, Position::new(HOME.0 + 10.0, HOME.1, HOME.2, 0.0));
    let back = map.pet_of(owner).expect("teleport resummons");
    assert_eq!(
        map.pets[&back].pet_number, PET_NUMBER_HUNTER,
        "same pet number returns"
    );
    // A resummon materializes a fresh spawn (the oracle
    // `new Pet`s too); identity is the stashed number,
    // not the spawn guid.
    assert_ne!(pet, back, "resummon is a fresh spawn");
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number, 0,
        "stash clears"
    );
}

/// Config-true mount arm (`Player.cpp:18056/18103` with
/// `PetUnsummonAtMount`): permanent pets temp-unsummon on
/// mount and reload on dismount; the gate blocks resummon
/// while still mounted.
#[test]
fn config_mount_unsummon_dismount_resummon() {
    let mut map = setup_with_mount_unsummon(true);
    let owner = add_hunter_player(&mut map, 72, 3);
    load_live_hunter(&mut map, owner);
    // The aura refresh sets the display before the pet arm.
    map.unit_base_mut(owner)
        .expect("player")
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, 100);
    map.pet_mount_transition(owner, true);
    assert!(map.pet_of(owner).is_none(), "mount stashes the pet");
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number,
        PET_NUMBER_HUNTER
    );
    // Still mounted: the gate refuses the resummon.
    map.pet_mount_transition(owner, false);
    assert!(
        map.pet_of(owner).is_none(),
        "no resummon while the mount display holds"
    );
    // The aura refresh clears the display first on removal.
    map.unit_base_mut(owner)
        .expect("player")
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, 0);
    map.pet_mount_transition(owner, false);
    assert_eq!(
        map.pet_of(owner)
            .and_then(|p| map.pets.get(&p))
            .map(|st| st.pet_number),
        Some(PET_NUMBER_HUNTER),
        "dismount reloads the stashed pet"
    );
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number,
        0
    );
}

/// Default config keeps the old disable/enable halves
/// (`PetUnsummonAtMount=false`, `World.cpp:801`).
#[test]
fn default_mount_disables_and_dismount_enables() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 73, 3);
    let pet = load_live_hunter(&mut map, owner);
    map.pet_mount_transition(owner, true);
    assert_eq!(map.pet_of(owner), Some(pet), "pet stays materialized");
    assert!(
        !map.pets[&pet].enabled,
        "mount disables instead of unsummoning"
    );
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number, 0,
        "no stash on the disable path"
    );
    map.pet_mount_transition(owner, false);
    assert!(map.pets[&pet].enabled, "dismount re-enables");
}

/// `IsPetNeedBeTemporaryUnsummoned` (`Player.cpp:20685`):
/// taxi-flying and dead owners refuse the resummon; the
/// stash survives for a later site.
#[test]
fn gate_blocks_resummon_while_flying_or_dead() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 74, 3);
    load_live_hunter(&mut map, owner);
    map.unsummon_pet_temporary_if_any(owner);
    assert!(map.pet_of(owner).is_none());
    // Taxi flag on: no resummon.
    map.unit_base_mut(owner)
        .expect("player")
        .world
        .object
        .values_mut()
        .set_flag(offsets::UNIT_FIELD_FLAGS, UNIT_FLAG_TAXI_FLIGHT);
    assert!(map.is_pet_need_be_temporary_unsummoned(owner));
    map.resummon_pet_temporary_unsummoned_if_any(owner);
    assert!(map.pet_of(owner).is_none(), "flying blocks resummon");
    // Flag off, owner dead: still no resummon.
    map.unit_base_mut(owner)
        .expect("player")
        .world
        .object
        .values_mut()
        .remove_flag(offsets::UNIT_FIELD_FLAGS, UNIT_FLAG_TAXI_FLIGHT);
    map.players
        .get_mut(&owner)
        .expect("player")
        .player
        .unit
        .death_state = DeathState::Corpse;
    assert!(map.is_pet_need_be_temporary_unsummoned(owner));
    map.resummon_pet_temporary_unsummoned_if_any(owner);
    assert!(map.pet_of(owner).is_none(), "death blocks resummon");
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number, PET_NUMBER_HUNTER,
        "stash survives refused resummons"
    );
    // Alive again: the pet returns.
    map.players
        .get_mut(&owner)
        .expect("player")
        .player
        .unit
        .death_state = DeathState::Alive;
    assert!(!map.is_pet_need_be_temporary_unsummoned(owner));
    map.resummon_pet_temporary_unsummoned_if_any(owner);
    assert_eq!(
        map.pet_of(owner)
            .and_then(|p| map.pets.get(&p))
            .map(|st| st.pet_number),
        Some(PET_NUMBER_HUNTER)
    );
}

/// Temporary summons (`IsTemporarySummoned`, `Pet.h:154`)
/// unsummon without stashing: the number is never offered
/// to a later resummon. A duration-spell fresh summon is
/// the live-temporary-pet path (current-loads of
/// duration pets already refuse upstream).
#[test]
fn temporary_spell_pet_unsummons_without_stash() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 75, 3);
    let temp = map
        .summon_pet_effect(owner, TEMP_SPELL, PET_DEMON_ENTRY, 60)
        .expect("duration-spell summon materializes");
    assert_eq!(map.pet_of(owner), Some(temp), "temp pet is live");
    map.unsummon_pet_temporary_if_any(owner);
    assert!(map.pet_of(owner).is_none(), "still unsummoned");
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number, 0,
        "temporary summon leaves no stash"
    );
}

/// First stash wins (`Player.cpp:20654` guards the write
/// with an empty-slot check), but the live pet still
/// unsummons as current.
#[test]
fn first_stash_wins_but_live_pet_still_unsummons() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 76, 3);
    load_live_hunter(&mut map, owner);
    map.players
        .get_mut(&owner)
        .expect("player")
        .player
        .temporary_unsummoned_pet_number = 4242;
    map.unsummon_pet_temporary_if_any(owner);
    assert!(map.pet_of(owner).is_none());
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number, 4242,
        "existing stash is not overwritten"
    );
}

/// A stash with no row clears anyway (`Player.cpp:20666`
/// zeroes the slot even when the load fails).
#[test]
fn resummon_clears_missing_stash() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 77, 3);
    map.players
        .get_mut(&owner)
        .expect("player")
        .player
        .temporary_unsummoned_pet_number = 4243;
    map.resummon_pet_temporary_unsummoned_if_any(owner);
    assert!(map.pet_of(owner).is_none());
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number, 0,
        "failed load still clears"
    );
}

/// Current-load while the gate holds stashes and refuses
/// (`Pet.cpp:197`); clearing the gate loads normally.
#[test]
fn current_load_gates_and_defers_to_resummon() {
    let mut map = setup_with_mount_unsummon(true);
    let owner = add_hunter_player(&mut map, 78, 3);
    map.unit_base_mut(owner)
        .expect("player")
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, 100);
    map.load_current_pet(owner);
    assert!(map.pet_of(owner).is_none(), "mounted current-load refuses");
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number, PET_NUMBER_HUNTER,
        "number stashes for the resummon site"
    );
    map.unit_base_mut(owner)
        .expect("player")
        .world
        .object
        .values_mut()
        .set_u32(offsets::UNIT_FIELD_MOUNTDISPLAYID, 0);
    map.load_current_pet(owner);
    assert_eq!(
        map.pet_of(owner)
            .and_then(|p| map.pets.get(&p))
            .map(|st| st.pet_number),
        Some(PET_NUMBER_HUNTER),
        "unmounted current-load proceeds"
    );
}

/// Saving as current while a *different* pet sits stashed
/// (`Pet::Unsummon`, `Pet.cpp:1024`): the mode downgrades
/// uniformly for every pet type — no hunter skip on this
/// path (the `:433` skip belongs to the direct-save path).
#[test]
fn save_guards_protect_stashed_current_row() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 79, 3);
    let pet = load_live_hunter(&mut map, owner);
    map.players
        .get_mut(&owner)
        .expect("player")
        .player
        .temporary_unsummoned_pet_number = 4244;
    // Hunter: the save still runs but downgraded, and the
    // despawn still runs.
    map.unsummon_pet(pet, mangos_entities::PET_SAVE_AS_CURRENT);
    assert!(map.pet_of(owner).is_none());
    let hunter_slot = map
        .events
        .iter()
        .find_map(|e| match e {
            crate::map::MapEvent::SavePet { row, .. } => Some(row.slot),
            _ => None,
        })
        .expect("downgraded hunter save exists");
    assert_eq!(
        hunter_slot,
        mangos_entities::PET_SAVE_NOT_IN_SLOT,
        "hunter downgrades instead of clobbering"
    );

    // Summon type with the same dominated slot downgrades.
    let infos = player_infos();
    let mut row = pet_row(PET_NUMBER_DEMON, PET_DEMON_ENTRY, 0, PERM_SPELL);
    row.slot = mangos_entities::PET_SAVE_AS_CURRENT;
    let p = materialize_player(80, 1, &infos, vec![row]);
    map.add_player(p, &RespawnTimes::default(), 1_800_000_000, 0);
    let other = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, 80);
    map.load_current_pet(other);
    let demon = map.pet_of(other).expect("summon pet loads");
    map.players
        .get_mut(&other)
        .expect("player")
        .player
        .temporary_unsummoned_pet_number = 4245;
    map.unsummon_pet(demon, mangos_entities::PET_SAVE_AS_CURRENT);
    // Second save event: the hunter leg saved first.
    let downgraded = map
        .events
        .iter()
        .filter_map(|e| match e {
            crate::map::MapEvent::SavePet { row, .. } => Some(row.slot),
            _ => None,
        })
        .nth(1)
        .expect("downgraded save exists");
    assert_eq!(
        downgraded,
        mangos_entities::PET_SAVE_NOT_IN_SLOT,
        "summon type downgrades instead of clobbering"
    );
}

/// `Pet::IsPermanentPetFor` (`Pet.cpp:2165`): hunter pets
/// always; warlock demons (and nothing else) among
/// summons.
#[test]
fn permanent_pet_classification() {
    let mut map = setup();
    let hunter_owner = add_hunter_player(&mut map, 81, 3);
    let hunter = load_live_hunter(&mut map, hunter_owner);
    assert!(map.is_permanent_pet_for(hunter_owner, hunter));

    let infos = player_infos();
    let mut row = pet_row(PET_NUMBER_DEMON, PET_DEMON_ENTRY, 0, PERM_SPELL);
    row.slot = mangos_entities::PET_SAVE_AS_CURRENT;
    let p = materialize_player(82, 9, &infos, vec![row]);
    map.add_player(p, &RespawnTimes::default(), 1_800_000_000, 0);
    let warlock = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, 82);
    map.load_current_pet(warlock);
    let demon = map.pet_of(warlock).expect("warlock demon loads");
    assert!(
        map.is_permanent_pet_for(warlock, demon),
        "warlock demon is permanent"
    );

    let mut row = pet_row(11, PET_DEMON_ENTRY, 0, PERM_SPELL);
    row.slot = mangos_entities::PET_SAVE_AS_CURRENT;
    let p = materialize_player(83, 1, &infos, vec![row]);
    map.add_player(p, &RespawnTimes::default(), 1_800_000_000, 0);
    let warrior = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, 83);
    map.load_current_pet(warrior);
    let imp = map.pet_of(warrior).expect("warrior summon loads");
    assert!(
        !map.is_permanent_pet_for(warrior, imp),
        "non-warlock summon is not permanent"
    );
}

/// Taxi arrival (`WaypointMovementGenerator.cpp:356`
/// `player.Unmount()`): a temp-unsummoned pet reloads at
/// the final stop.
#[test]
fn taxi_arrival_resummons() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 84, 3);
    load_live_hunter(&mut map, owner);
    map.unsummon_pet_temporary_if_any(owner);
    assert!(map.pet_of(owner).is_none());
    map.taxi_flight_finalize(owner, &[], 0, false);
    assert_eq!(
        map.pet_of(owner)
            .and_then(|p| map.pets.get(&p))
            .map(|st| st.pet_number),
        Some(PET_NUMBER_HUNTER),
        "final taxi stop reloads the pet"
    );
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number,
        0
    );
}

/// Script mount commands (`ScriptCommands.cpp:909/911`):
/// unconditional temp-unsummon on mount, enable-or-resummon
/// on dismount.
#[test]
fn script_mount_commands_transfer() {
    let mut map = setup();
    let owner = add_hunter_player(&mut map, 85, 3);
    load_live_hunter(&mut map, owner);
    map.unit_mount(owner, 100);
    assert!(map.pet_of(owner).is_none(), "script mount stashes");
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number,
        PET_NUMBER_HUNTER
    );
    map.unit_unmount(owner);
    assert_eq!(
        map.pet_of(owner)
            .and_then(|p| map.pets.get(&p))
            .map(|st| st.pet_number),
        Some(PET_NUMBER_HUNTER),
        "script dismount reloads"
    );
    assert_eq!(
        map.players[&owner].player.temporary_unsummoned_pet_number,
        0
    );
}
