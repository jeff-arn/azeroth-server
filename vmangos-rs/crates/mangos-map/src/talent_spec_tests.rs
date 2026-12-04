//! S8 (JEF-219): spec snapshot/apply round-trip through the real
//! talent code.
//!
//! The stored build is a snapshot of live state, not a parallel
//! truth: `talent_build_points` reads the highest known rank per
//! talent, `apply_talent_build` replays it through `reset_talents`
//! (free arm) + `learn_spell_full` per rank spell, and a free reset
//! never touches money or the trainer price curve. These tests
//! drive that cycle on a real `Map` with a two-talent warrior tab.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::CharacterLoad;
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_spells::entry::{TalentEntry, TalentSpellPos};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

/// Test talents: two left-column ranks of one warrior tab.
const TALENT_A: u32 = 55;
const TALENT_B: u32 = 56;
const TAB: u32 = 7;
const RANK_A0: u32 = 701;
const RANK_A1: u32 = 702;
const RANK_B0: u32 = 703;

/// Warrior class mask bit (class 1): tab 7 is warrior-only here.
const WARRIOR_MASK: u32 = 0xFFFF_FFFF;

fn talent_entry(id: u32, row: u32, ranks: [u32; 5]) -> TalentEntry {
    TalentEntry {
        id,
        tab: TAB,
        row,
        col: 0,
        rank_spells: ranks,
        depends_on: 0,
        depends_on_rank: 0,
        depends_on_spell: 0,
    }
}

fn talent_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.spells.talents.insert(
        TALENT_A,
        talent_entry(TALENT_A, 0, [RANK_A0, RANK_A1, 0, 0, 0]),
    );
    stores
        .spells
        .talents
        .insert(TALENT_B, talent_entry(TALENT_B, 1, [RANK_B0, 0, 0, 0, 0]));
    stores.spells.talent_tabs.insert(TAB, WARRIOR_MASK);
    stores.spells.talent_spell_pos.insert(
        RANK_A0,
        TalentSpellPos {
            talent_id: TALENT_A,
            rank: 0,
        },
    );
    stores.spells.talent_spell_pos.insert(
        RANK_A1,
        TalentSpellPos {
            talent_id: TALENT_A,
            rank: 1,
        },
    );
    stores.spells.talent_spell_pos.insert(
        RANK_B0,
        TalentSpellPos {
            talent_id: TALENT_B,
            rank: 0,
        },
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
                area_id: 12,
                position_x: -8949.95,
                position_y: -132.493,
                position_z: 83.5312,
                orientation: 1.5,
                display_id_m: 49,
                display_id_f: 50,
            },
        )]),
        HashMap::from([(
            1,
            vec![
                PlayerClassLevelInfo {
                    basehealth: 20,
                    basemana: 0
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
        row: mangos_db::character_load::CharacterRow {
            guid,
            account: 42,
            name: format!("Spec{guid}"),
            race: 1,
            class: 1,
            gender: 0,
            level: 12,
            xp: 0,
            money: 100,
            skin: 1,
            face: 2,
            hair_style: 3,
            hair_color: 4,
            facial_hair: 5,
            bank_bag_slots: 0,
            character_flags: 0,
            position_x: -8949.95,
            position_y: -132.493,
            position_z: 83.5312,
            map: 0,
            orientation: 1.5,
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
            instance: 0,
            zone: 0,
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
            power1: 0,
            power2: 0,
            power3: 0,
            power4: 0,
            power5: 0,
            explored_zones: String::new(),
            ammo_id: 0,
            action_bars: 0,
            world_phase_mask: 1,
            create_time: 0,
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

struct Setup {
    map: Map,
    guid: ObjectGuid,
}

fn setup() -> Setup {
    let infos = test_infos();
    let stores = Arc::new(talent_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    let guid = materialize(7, &infos).unit.guid();
    map.init_talent_for_level(guid);
    Setup { map, guid }
}

/// A fresh level-12 warrior snapshots to the empty (unspent) spec.
#[test]
fn snapshot_empty_for_fresh_character() {
    let Setup { map, guid } = setup();
    assert_eq!(map.talent_build_points(guid), Vec::new());
}

/// Learn → snapshot → free reset → apply → snapshot: the build
/// survives the cycle exactly, and the free reset costs nothing
/// and leaves the trainer price curve alone.
#[test]
fn learn_snapshot_reset_apply_round_trip() {
    let Setup { mut map, guid } = setup();
    // Real learn path: two ranks of talent A (row 0) plus talent B
    // (row 1, gated on row-0 spend — satisfied by A).
    map.learn_talent(guid, TALENT_A, 0);
    map.learn_talent(guid, TALENT_A, 1);
    map.learn_talent(guid, TALENT_B, 0);
    // Costs: A rank1 = 2 of 3 free points (level 12). Talent B sits
    // in row 1, which needs 5 points spent in the tab, so the third
    // learn refuses and the snapshot holds A only.
    let snapshot = map.talent_build_points(guid);
    assert_eq!(snapshot, vec![(TALENT_A, 1)]);
    let used_before = map
        .players
        .get(&guid)
        .map_or(0, |entry| entry.player.used_talent_count);
    assert_eq!(used_before, 2);

    // Free reset through the existing path.
    assert!(map.reset_talents(guid, true));
    assert_eq!(map.talent_build_points(guid), Vec::new());
    let entry = map.players.get(&guid).expect("player");
    assert_eq!(entry.player.used_talent_count, 0);
    // Free means free: money untouched, multiplier/time untouched.
    assert_eq!(map.player_money(guid), 100);
    assert_eq!(entry.player.reset_talents_multiplier, 0);
    assert_eq!(entry.player.reset_talents_time, 0);

    // Apply the stored build back through the existing learn path.
    assert_eq!(map.apply_talent_build(guid, &snapshot), 1);
    assert_eq!(map.talent_build_points(guid), snapshot);
    // A second reset with nothing spent is a no-op refusal.
    assert!(map.reset_talents(guid, true));
    assert_eq!(map.talent_build_points(guid), Vec::new());
    assert!(!map.reset_talents(guid, true));
}

/// Unknown talents, out-of-range ranks, and empty rank slots are
/// skipped; an empty build just clears.
#[test]
fn apply_skips_bad_entries_and_empty_clears() {
    let Setup { mut map, guid } = setup();
    map.learn_talent(guid, TALENT_A, 0);
    assert_eq!(map.talent_build_points(guid), vec![(TALENT_A, 0)]);
    // Duplicate lower rank: the highest recorded rank applies.
    assert_eq!(
        map.apply_talent_build(guid, &[(TALENT_A, 0), (TALENT_A, 1)]),
        1
    );
    assert_eq!(map.talent_build_points(guid), vec![(TALENT_A, 1)]);
    // Unknown talent 999 and out-of-range rank 9 are skipped, never
    // guessed (the reset still cleared the live build first).
    assert_eq!(map.apply_talent_build(guid, &[(999, 0), (TALENT_A, 9)]), 0);
    assert_eq!(map.talent_build_points(guid), Vec::new());
    // Empty build clears to unspent.
    assert_eq!(map.apply_talent_build(guid, &[]), 0);
    assert_eq!(map.talent_build_points(guid), Vec::new());
}
