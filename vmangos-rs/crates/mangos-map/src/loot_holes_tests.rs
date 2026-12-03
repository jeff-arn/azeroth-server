//! JEF-203 slice 5 loot-hole regressions (fork-parity
//! holes fixed in the safe direction).
//!
//! Fork pins (`vmangos/src`):
//! `Handlers/LootHandler.cpp:42-146`
//! (`HandleAutostoreLootItemOpcode` creature arm checks
//! `ok_loot`, distance, `LootItemInSlot`,
//! `AllowedForPlayer`, `is_blocked` and master loot —
//! but never re-checks the `SendLoot` permission
//! ladder, so a NONE-permission window holder who
//! guesses a plain unblocked slot takes it);
//! `Group/Group.cpp:910-957` (`CountRollVote` overwrites
//! the voter's entry and increments the totals on every
//! call, so a repeat vote from the same voter counts
//! twice and can resolve the roll early).
//!
//! Safe-direction fixes under test:
//! 1. creature autostore re-checks `loot_permission` and
//!    refuses NONE-permission takes with `DIDNT_KILL`;
//!    pickpocket windows (live + marked) and skinning
//!    windows (`loot_for_skin`, always OWNER-viewed)
//!    are exempt, matching the `SendLoot` view ladder.
//! 2. a repeat vote from a voter whose vote is already
//!    recorded is ignored entirely (no total increment,
//!    no echo, no early resolve).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_protocol::opcode_table::opcode_id;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::loot::{LootStore, LootStoreItem};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::stores::WorldStores;

/// Looted linen stand-in (stackable so the grant plans
/// a destination; uncommon so group rolls start at the
/// default threshold of 2).
const LINEN: u32 = 2589;
/// Body loot template id.
const BODY_LOOT: u32 = 9301;
/// Creature entry / spawn guid low.
const BEAST_ENTRY: u32 = 9207;
const BEAST_SPAWN: u32 = 4247;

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

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("Loothole{guid}"),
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
            world_phase_mask: 0,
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

fn hole_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores
        .item_prototypes
        .insert_for_tests(mangos_world_data::item_prototype::ItemPrototype {
            item_id: LINEN,
            stackable: 20,
            quality: 2,
            ..Default::default()
        });
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: BEAST_ENTRY,
        name: "Holebeast".into(),
        faction: 35,
        creature_type: 1,
        unit_class: 1,
        display_id: [49, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        loot_id: BODY_LOOT,
        ..Default::default()
    }]);
    stores.loot.creature = LootStore::from_fixtures_for_tests(
        vec![(
            BODY_LOOT,
            LootStoreItem {
                itemid: LINEN,
                chance: 100.0,
                mincount_or_ref: 1,
                group: 0,
                needs_quest: false,
                maxcount: 1,
                condition_id: 0,
            },
        )],
        true,
    );
    // Display addon row so `spawn_from_db` resolves
    // the template display (fork `InitEntry`).
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 49,
            bounding_radius: 0.5,
            combat_reach: 1.5,
            speed_walk: 2.5,
            speed_run: 7.0,
            gender: 0,
            display_id_other_gender: 0,
        }]);
    let mut spawn = CreatureSpawn::default();
    spawn.creature_id[0] = BEAST_ENTRY;
    spawn.spawntimesecsmin = 3600;
    spawn.spawntimesecsmax = 3600;
    spawn.position = WorldLocation {
        map_id: 0,
        x: -8948.0,
        y: -130.0,
        z: 83.5,
        o: 0.0,
    };
    stores.spawns = SpawnData::from_creatures_for_tests(vec![(BEAST_SPAWN, spawn)]);
    stores
}

struct Fixture {
    map: Map,
    owner: ObjectGuid,
    stranger: ObjectGuid,
    creature: ObjectGuid,
}

/// Two solo players plus one tapped, generated, dead
/// beast at the players' feet. `grouped` puts both
/// players in group 1 before the tap so the tap and
/// the allowed set are group-scoped.
fn setup(grouped: bool, seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(hole_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    let owner = materialize(7, &infos).unit.guid();
    let stranger = materialize(9, &infos).unit.guid();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    map.add_player(materialize(9, &infos), &respawns, 1_800_000_000, 0);
    if grouped {
        map.player_mut(owner).expect("owner").group_id = Some(1);
        map.player_mut(stranger).expect("stranger").group_id = Some(1);
    }
    let creature = map.spawn_creature(BEAST_SPAWN, &respawns).expect("spawn");
    map.tap_creature(creature, owner);
    map.generate_creature_loot(creature, Some(owner));
    map.creatures
        .get_mut(&creature)
        .expect("beast")
        .unit
        .death_state = DeathState::Dead;
    Fixture {
        map,
        owner,
        stranger,
        creature,
    }
}

fn packets_to(events: &[MapEvent], to: ObjectGuid, op: u16) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|e| match e {
            MapEvent::Packet { to: t, packet } if *t == to && packet.opcode() == op => {
                Some(packet.body().to_vec())
            }
            _ => None,
        })
        .collect()
}

/// Hole 1: a NONE-permission window holder (solo
/// non-tapper) opens the corpse — the fork-parity view
/// is empty but the window guid is recorded — then
/// guesses plain slot 0. The safe-direction take
/// refuses with `DIDNT_KILL` and the slot stays
/// unlooted.
#[test]
fn none_permission_autostore_take_denied() {
    let mut fx = setup(false, 11);
    // Sanity: the stranger really has no permission on
    // this corpse (solo tapper, solo viewer).
    assert_eq!(
        fx.map.loot_permission(fx.stranger, fx.creature),
        crate::loot::LootPermission::None,
        "stranger permission"
    );
    // The stranger opens the corpse like a client would
    // (records the window guid, serves the empty view).
    fx.map.handle_loot(fx.stranger, fx.creature);
    assert_eq!(
        fx.map.player_loot_guid.get(&fx.stranger),
        Some(&fx.creature),
        "window holder recorded"
    );
    let _ = fx.map.drain_events();

    fx.map.handle_autostore_loot_item(fx.stranger, 0);
    let events = fx.map.drain_events();
    let mut expected = fx.creature.raw().to_le_bytes().to_vec();
    expected.extend_from_slice(&[0, 0]); // loot type 0 + DIDNT_KILL
    let errors = packets_to(&events, fx.stranger, opcode_id::SMSG_LOOT_RESPONSE);
    assert!(
        errors.contains(&expected),
        "NONE-permission take refused with DIDNT_KILL, got {errors:?}"
    );
    let removed = packets_to(&events, fx.stranger, opcode_id::SMSG_LOOT_REMOVED);
    assert!(removed.is_empty(), "no loot-removed notify");
    let state = fx.map.loots.get(&fx.creature).expect("corpse loot");
    assert!(!state.items[0].is_looted, "slot stays unlooted");
}

/// Guard: the owner (tapper) take still succeeds, so
/// the permission re-check does not over-block the
/// legitimate path.
#[test]
fn owner_autostore_take_still_granted() {
    let mut fx = setup(false, 12);
    fx.map.handle_loot(fx.owner, fx.creature);
    let _ = fx.map.drain_events();
    fx.map.handle_autostore_loot_item(fx.owner, 0);
    let events = fx.map.drain_events();
    let removed = packets_to(&events, fx.owner, opcode_id::SMSG_LOOT_REMOVED);
    assert_eq!(removed.len(), 1, "owner loot-removed notify");
    assert_eq!(removed[0], vec![0], "slot 0");
    let state = fx.map.loots.get(&fx.creature).expect("corpse loot");
    assert!(state.items[0].is_looted, "owner take marks the slot");
}

/// Hole 2: a repeat vote from the same voter must not
/// count twice. After owner-need + owner-need the
/// totals still show a single need and the roll stays
/// pending; only the stranger's distinct greed vote
/// completes it.
#[test]
fn duplicate_roll_vote_ignored() {
    let mut fx = setup(true, 13);
    fx.map.handle_loot(fx.owner, fx.creature);
    let _ = fx.map.drain_events();
    {
        let state = fx.map.loots.get(&fx.creature).expect("corpse loot");
        assert_eq!(state.rolls.len(), 1, "group roll started");
        assert_eq!(state.rolls[0].votes.len(), 2, "both members vote");
    }
    fx.map.handle_loot_roll(fx.owner, fx.creature, 0, 1);
    {
        let state = fx.map.loots.get(&fx.creature).expect("corpse loot");
        assert_eq!(state.rolls[0].total_need, 1, "first need counts");
    }
    // Repeat vote from the same voter: ignored, no
    // echo-driven completion.
    fx.map.handle_loot_roll(fx.owner, fx.creature, 0, 1);
    {
        let state = fx.map.loots.get(&fx.creature).expect("corpse loot");
        assert_eq!(state.rolls.len(), 1, "roll still pending");
        assert_eq!(state.rolls[0].total_need, 1, "repeat need ignored");
        assert_eq!(state.rolls[0].total_greed, 0, "no greed yet");
        assert_eq!(
            state.rolls[0].votes.get(&fx.owner.counter()),
            Some(&1),
            "vote stays need"
        );
    }
    // The distinct second voter's greed completes the
    // roll with a need winner.
    fx.map.handle_loot_roll(fx.stranger, fx.creature, 0, 2);
    let state = fx.map.loots.get(&fx.creature).expect("corpse loot");
    assert!(state.rolls.is_empty(), "distinct votes resolve");
    assert!(state.items[0].is_looted, "need winner granted");
}
