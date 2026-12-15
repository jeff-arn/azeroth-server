//! Maintained spell-crit store refresh paths: materialize seeds the
//! store oracle-true, intellect changes move it through
//! `refresh_derived_stats`, level-ups recompute it at the new level,
//! and the equip refresh keeps it live.
#![allow(clippy::float_cmp)]

use std::collections::HashMap;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::{STAT_INTELLECT, StatModKind};
use mangos_protocol::update_field_table::offsets;
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};

const NOW: u64 = 1_700_000_000;

fn infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 8),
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
            8,
            vec![
                PlayerClassLevelInfo {
                    basehealth: 20,
                    basemana: 100,
                };
                60
            ],
        )]),
        HashMap::from([((1, 8), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

fn row(level: u8) -> CharacterRow {
    CharacterRow {
        guid: 3,
        account: 42,
        name: "Jaina".into(),
        race: 1,
        class: 8,
        gender: 1,
        level,
        xp: 350,
        money: 0,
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
        logout_time: NOW,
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
        power3: 100,
        power4: 0,
        power5: 0,
        explored_zones: String::new(),
        ammo_id: 0,
        action_bars: 0,
        world_phase_mask: 1,
        create_time: 0,
        instance: 0,
        zone: 0,
    }
}

fn materialize(level: u8) -> Player {
    let infos = infos();
    let load = CharacterLoad {
        row: row(level),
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
    };
    let inputs = MaterializeInputs {
        infos: &infos,
        race: None,
        power_type: 0,
        display_scale: 1.0,
        model: None,
        saved_map_known: true,
        saved_map_is_instance: false,
        max_money: MAX_MONEY_AMOUNT,
        now_unix: NOW,
        rest_rates: RestRates::default(),
        skills: None,
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(load, &inputs).expect("materialize")
}

fn mage_want(intellect: f32, level: f32) -> f32 {
    (3.70f32 + intellect / (14.77 + 0.65 * level)).max(0.0)
}

#[test]
fn materialize_seeds_store_oracle_true() {
    let player = materialize(1);
    assert_eq!(player.unit.spell_crit_chance[0], 0.0);
    let want = mage_want(20.0, 1.0);
    for (i, slot) in player.unit.spell_crit_chance.iter().enumerate().skip(1) {
        assert!(
            (slot - want).abs() < 1e-5,
            "school {i} must seed {want}, got {slot}"
        );
    }
}

#[test]
fn refresh_moves_store_on_int_change() {
    let mut player = materialize(1);
    // Production INT-change shape: aura register write, then the
    // derived-stat refresh (the dispatch's post-step).
    player
        .unit
        .handle_stat_modifier(STAT_INTELLECT, StatModKind::TotalValue, 80.0, true);
    player.refresh_derived_stats();
    let v = player.unit.world.object.values();
    assert_eq!(v.get_u32(offsets::UNIT_FIELD_STAT0 + 3), 100);
    let want = mage_want(100.0, 1.0);
    assert!(
        (player.unit.spell_crit_chance[1] - want).abs() < 1e-5,
        "INT 100 must read {want}, got {}",
        player.unit.spell_crit_chance[1]
    );
}

#[test]
fn level_up_recomputes_store() {
    let infos = infos();
    let mut player = materialize(1);
    // 350 + 100 XP dings L2 at the 400 threshold.
    let outcome = player
        .give_xp(100, false, &infos, None, None)
        .expect("xp granted");
    assert_eq!(outcome.level_ups.len(), 1);
    assert_eq!(player.unit.level(), 2);
    // Same INT 20, new level ratio.
    let want = mage_want(20.0, 2.0);
    assert!(
        (player.unit.spell_crit_chance[1] - want).abs() < 1e-5,
        "L2 store must read {want}, got {}",
        player.unit.spell_crit_chance[1]
    );
}

#[test]
fn equip_refresh_keeps_store_live() {
    let mut player = materialize(1);
    let before = player.unit.spell_crit_chance;
    player.refresh_equipped_bonuses(None);
    assert_eq!(
        player.unit.spell_crit_chance, before,
        "equip refresh must preserve the live store"
    );
}
