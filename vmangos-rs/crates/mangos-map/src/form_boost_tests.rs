//! Form-passive boost parity slice (`HandleShapeshiftBoosts`):
//! entering a form applies the fork's table pair (Cat 3025,
//! Aqua 5421, Bear/DireBear 21178, ...), recasts known
//! form-gated passives, and strips the pair on unshift.
//!
//! Fork pins (`vmangos/src`): `Spells/SpellAuras.cpp`
//! `HandleShapeshiftBoosts`, `Spells/SpellEntry.h:1001-1009`
//! (`IsNeedCastSpellAtFormApply`),
//! `SharedDefines.h:1437-1454` (form enum),
//! `Spells/SpellDefines.h:784,872` (attribute bits).
//!
//! Failing-first for JEF-37: Cat entry must land 3025
//! (and the known form-gated stand-in) and unshift
//! must strip them again.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, effect};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{CastOptions, CastTarget};
use crate::stores::WorldStores;

/// Real Cat Form id (fork boost table target).
const CAT_FORM: u32 = 768;
/// Real Cat Form (Passive) id (fork boost table pair).
const CAT_PASSIVE: u32 = 3025;
/// Synthetic known form-gated passive (cat stance bit).
const NEEDCAST_PASSIVE: u32 = 9201;

fn test_infos() -> PlayerInfos {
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
            name: format!("Form{guid}"),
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

fn materialize(guid: u32, infos: &PlayerInfos) -> Player {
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

fn boost_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    // Cat Form stand-in: self shapeshift aura, form 1.
    stores.spells.spells.insert(
        CAT_FORM,
        SpellEntry {
            id: CAT_FORM,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_SHAPESHIFT,
                    misc_value: 1,
                    implicit_target_a: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Cat Form (Passive), real id: +AP and the
    // threat shifter the fork applies on Cat entry.
    stores.spells.spells.insert(
        CAT_PASSIVE,
        SpellEntry {
            id: CAT_PASSIVE,
            attributes: 0x40,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_ATTACK_POWER,
                    base_points: 39,
                    implicit_target_a: 1,
                    ..Default::default()
                },
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: 10,
                    misc_value: 127,
                    base_points: -30,
                    implicit_target_a: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Known form-gated passive (cat stance bit): the
    // need-cast loop must recast it on Cat entry.
    stores.spells.spells.insert(
        NEEDCAST_PASSIVE,
        SpellEntry {
            id: NEEDCAST_PASSIVE,
            attributes: 0x40,
            stances: 1,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_ATTACK_POWER,
                    base_points: 10,
                    implicit_target_a: 1,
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

fn form_of(map: &Map, guid: ObjectGuid) -> u8 {
    let raw = map.unit_value_u32(guid, offsets::UNIT_FIELD_BYTES_1);
    ((raw >> 16) & 0xFF) as u8
}

fn holder_ids(map: &Map, guid: ObjectGuid) -> Vec<u32> {
    map.aura_holders(guid).iter().map(|h| h.spell_id).collect()
}

fn cast_options() -> CastOptions {
    CastOptions {
        triggered: false,
        triggered_by_aura: false,
        skip_known: true,
        cast_item: None,
        custom_base_points: [None; 3],
        triggered_by_aura_spell: 0,
        triggered_by_spell: 0,
    }
}

#[test]
fn cat_entry_applies_table_pair_and_known_form_passive() {
    let infos = test_infos();
    let stores = Arc::new(boost_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let mut player = materialize(7, &infos);
    assert!(player.learn_spell(NEEDCAST_PASSIVE));
    let caster = player.unit.guid();
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(player, &respawns, 1_800_000_000, 0);
    let _ = map.drain_events();

    map.cast_spell(caster, CAT_FORM, CastTarget::SelfCast, cast_options());
    let _ = map.drain_events();

    assert_eq!(form_of(&map, caster), 1, "cat form byte must latch");
    let holders = holder_ids(&map, caster);
    assert!(
        holders.contains(&CAT_FORM),
        "form aura present: {holders:?}"
    );
    assert!(
        holders.contains(&CAT_PASSIVE),
        "fork table pair 3025 must apply: {holders:?}"
    );
    assert!(
        holders.contains(&NEEDCAST_PASSIVE),
        "known form-gated passive must recast: {holders:?}"
    );
}

#[test]
fn unshift_strips_table_pair() {
    let infos = test_infos();
    let stores = Arc::new(boost_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(9),
    );
    let mut player = materialize(7, &infos);
    assert!(player.learn_spell(NEEDCAST_PASSIVE));
    let caster = player.unit.guid();
    let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
    map.add_player(player, &respawns, 1_800_000_000, 0);
    let _ = map.drain_events();

    map.cast_spell(caster, CAT_FORM, CastTarget::SelfCast, cast_options());
    let _ = map.drain_events();
    assert_eq!(form_of(&map, caster), 1);

    map.remove_auras_due_to_spell(caster, CAT_FORM);
    let _ = map.drain_events();

    assert_eq!(form_of(&map, caster), 0, "unshift must clear the form byte");
    let holders = holder_ids(&map, caster);
    assert!(
        !holders.contains(&CAT_PASSIVE),
        "table pair 3025 must strip: {holders:?}"
    );
    assert!(
        !holders.contains(&NEEDCAST_PASSIVE),
        "form-gated passive must strip with the form: {holders:?}"
    );
}
