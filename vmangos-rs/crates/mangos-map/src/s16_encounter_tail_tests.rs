//! S16 encounter-tail: oracle-cited conversions for the JEF-282
//! encounter-family remainder.
//!
//! Covers: D38 (6,16) B-union + mode-6/45 explicit-target chain
//! jumps (`Spell.cpp:585-596`, `:2318-2419`, `:2949-3005`), the
//! Gothik teleport pacify gate (`Creature.h:537-543`,
//! `boss_gothik.cpp:431-524`), D31 temporary-faction flag consumers
//! (`Creature.cpp:3372/3378`, `Unit.cpp:4839`,
//! `HomeMovementGenerator.cpp:82`), the Krug death-completes-event
//! arm (`silithus.cpp:2546-2551`), per-dungeon instance save/load
//! wiring (`InstanceData::SaveToDB`), war-effort goal reads
//! (`world_event_wareffort.h`), and the AV entry-gated arms.
//!
//! Permanent deviations recorded in code comments, not rework:
//! Jindo aggro-index (online-counter quirk), KT `enablePositiveSpells`
//! (no charm-AI consumer), AV reinforcement entry table (no BG
//! reinforcement-level state), AV escort/quest-menu/vendor arms
//! (framework/menu seams).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, effect, power, school, target as tgt};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::ItemPrototypes;
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::quest_template::{QuestTemplate, QuestTemplates};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::map::MapEvent;
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::state::{
    TEMPFACTION_RESTORE_COMBAT_STOP, TEMPFACTION_RESTORE_REACH_HOME, TEMPFACTION_RESTORE_RESPAWN,
};
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Creature template for summoned stand-ins.
const VICTIM_ENTRY: u32 = 96_020;
/// Gothik entry (`naxxramas.h:55`, `NPC_GOTHIK`); the script binds
/// by `boss_gothik` name, not by entry.
const GOTH_ENTRY: u32 = 16_060;
/// Ground-phase teleport spells (`cai_naxx.rs`, `boss_gothik.cpp:505`).
const GOTH_TP_LEFT: u32 = 28_025;
const GOTH_TP_RIGHT: u32 = 28_026;
/// Quest id for the AV trigger-credit test (requires `VICTIM_ENTRY`).
const TRIGGER_QUEST: u32 = 921_001;
/// 0.7-falloff chain heal for the falloff pin.
const FALLOFF45_SPELL: u32 = 92_105;
/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template (hostile to the player mask).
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
/// Landmine-layer entries (AV re-arm test).
const LAYER_A2: u32 = 13_356;

/// (6,16) union stand-in: explicit enemy + dest-area B.
const UNION_SPELL: u32 = 92_101;
/// Mode-6 chain stand-in.
const CHAIN6_SPELL: u32 = 92_102;
/// Mode-45 chain-heal stand-in.
const CHAIN45_SPELL: u32 = 92_103;
/// Power-cost stand-in for the triggered-by-aura gate.
const COST_SPELL: u32 = 92_104;
/// Commander grip stand-in (entry-gated aura test).
const GRIP_SPELL: u32 = 21_172;
/// Commander entry stand-in (RANDOLPH).
const COMMANDER_ENTRY: u32 = 13_139;

fn test_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([
            (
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
            ),
            (
                (1, 2),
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
            ),
        ]),
        HashMap::from([
            (
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            ),
            (
                2,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 100,
                        basemana: 100
                    };
                    60
                ],
            ),
        ]),
        HashMap::from([
            ((1, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
            ((1, 2), vec![PlayerLevelInfo { stats: [20; 5] }; 60]),
        ]),
        vec![400; 61],
    )
}

#[allow(clippy::too_many_lines)]
fn test_load(guid: u32, class: u8) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S16{guid}"),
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

fn materialize(guid: u32, class: u8, infos: &PlayerInfos, protos: &ItemPrototypes) -> Player {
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
        item_prototypes: Some(protos),
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(test_load(guid, class), &inputs).expect("materialize")
}

fn map_entry(id: u32, map_type: u32, script_name: &str) -> MapEntry {
    MapEntry {
        id,
        parent: 0,
        map_type,
        linked_zone: 0,
        max_players: 0,
        reset_delay: 0,
        ghost_entrance_map: 0,
        ghost_entrance_x: 0.0,
        ghost_entrance_y: 0.0,
        name: format!("map{id}"),
        script_name: script_name.to_string(),
    }
}

#[allow(clippy::too_many_lines)] // fixture assembly
#[allow(clippy::cast_possible_wrap)] // test entry ids are small
fn s16_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.spells.tables.radii.insert(1, 30.0);
    stores.spells.tables.radii.insert(2, 5.0);
    stores.spells.tables.durations.insert(
        1,
        mangos_spells::entry::DurationEntry {
            duration: 30_000,
            duration_per_level: 0,
            max_duration: 30_000,
        },
    );
    let template = |entry: u32, script: &str| CreatureInfo {
        entry,
        faction: MONSTER_TPL,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        script_name: script.to_string(),
        ..Default::default()
    };
    stores.quest_templates = QuestTemplates::from_entries(vec![QuestTemplate {
        entry: TRIGGER_QUEST,
        method: 2,
        req_creature_or_go_ids: [VICTIM_ENTRY as i32, 0, 0, 0],
        req_creature_or_go_counts: [1, 0, 0, 0],
        ..Default::default()
    }]);
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(VICTIM_ENTRY, ""),
        template(GOTH_ENTRY, "boss_gothik"),
        template(COMMANDER_ENTRY, "AV_commander"),
        template(WRONG_COMMANDER_ENTRY, "AV_commander"),
        template(MALGOR_ENTRY, "AV_dismount"),
        template(WRONG_DISMOUNT_ENTRY, "AV_dismount"),
        template(LAYER_A2, "AV_landmine"),
        template(LAYER_H2, "AV_landmine"),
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
    stores.maps = MapStore::from_entries_for_tests(vec![
        map_entry(0, map_type::COMMON, ""),
        map_entry(33, map_type::INSTANCE, "instance_shadowfang_keep"),
        map_entry(36, map_type::INSTANCE, "instance_deadmines"),
    ]);
    stores.spells.spells.insert(
        UNION_SPELL,
        SpellEntry {
            id: UNION_SPELL,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: tgt::UNIT_ENEMY,
                    implicit_target_b: tgt::ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC,
                    base_points: 100,
                    die_sides: 1,
                    radius_index: 2,
                    chain_target: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        CHAIN6_SPELL,
        SpellEntry {
            id: CHAIN6_SPELL,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: tgt::UNIT_ENEMY,
                    base_points: 100,
                    die_sides: 1,
                    chain_target: 3,
                    dmg_multiplier: 1.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        CHAIN45_SPELL,
        SpellEntry {
            id: CHAIN45_SPELL,
            school: school::HOLY,
            effects: [
                SpellEffectData {
                    effect: effect::HEAL,
                    implicit_target_a: tgt::UNIT_FRIEND_CHAIN_HEAL,
                    base_points: 100,
                    die_sides: 1,
                    chain_target: 3,
                    dmg_multiplier: 1.0,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // 0.7-falloff twin of CHAIN45 for the falloff pin.
    stores.spells.spells.insert(
        FALLOFF45_SPELL,
        SpellEntry {
            id: FALLOFF45_SPELL,
            school: school::HOLY,
            // Ignore-LOS: the test map loads no geometry tiles,
            // so the jump LOS check would block every jump.
            attributes_ex2: 0x4,
            effects: [
                SpellEffectData {
                    effect: effect::HEAL,
                    implicit_target_a: tgt::UNIT_FRIEND_CHAIN_HEAL,
                    base_points: 100,
                    die_sides: 1,
                    chain_target: 3,
                    dmg_multiplier: 0.7,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // DUMMY self-casts standing in for Gothik's teleports: the
    // bundle runs on cast start, so only a successful `Started`
    // outcome matters, not the payload.
    for tp in [GOTH_TP_LEFT, GOTH_TP_RIGHT] {
        stores.spells.spells.insert(
            tp,
            SpellEntry {
                id: tp,
                school: school::NORMAL,
                effects: [
                    SpellEffectData {
                        effect: effect::DUMMY,
                        implicit_target_a: tgt::UNIT_CASTER,
                        ..Default::default()
                    },
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
    }
    stores.spells.spells.insert(
        COST_SPELL,
        SpellEntry {
            id: COST_SPELL,
            dmg_class: 1,
            school: school::NORMAL,
            power_type: power::MANA,
            mana_cost: 100,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: tgt::UNIT_ENEMY,
                    base_points: 10,
                    die_sides: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    stores.spells.spells.insert(
        GRIP_SPELL,
        SpellEntry {
            id: GRIP_SPELL,
            school: school::NORMAL,
            duration_index: 1,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: tgt::UNIT_CASTER,
                    misc_value: 0,
                    apply_aura_name: aura_type::DUMMY,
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

struct Fixture {
    map: Map,
    caster: ObjectGuid,
    victim: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s16_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let player = materialize(7, 1, &infos, &stores.item_prototypes);
    let caster = player.unit.guid();
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    if let Some(u) = map.unit_base_mut(caster) {
        u.set_faction_template(PLAYER_TPL);
    }
    let pos = map
        .unit_position(map.players.keys().next().copied().expect("caster"))
        .expect("caster positioned");
    let victim = map
        .summon_creature(VICTIM_ENTRY, pos, ObjectGuid::EMPTY, 0, 0)
        .expect("summon victim");
    if let Some(creature) = map.creatures.get_mut(&victim) {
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
    Fixture {
        map,
        caster,
        victim,
    }
}

fn summon_at(map: &mut Map, x: f32) -> ObjectGuid {
    let guid = map
        .summon_creature(
            VICTIM_ENTRY,
            Position::new(x, -130.0, 83.5, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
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
    guid
}

fn mana(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_power(guid, power::MANA)
}

// ---------------------------------------------------------------------------
// D38: (6,16) B-union + mode-6/45 explicit-target chain jumps.
// ---------------------------------------------------------------------------

#[test]
fn mode6_b_union_fills_dest_area() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(61);
    // Radius 5 around the explicit victim: near (2yd) joins,
    // far (48yd) stays out.
    let near = summon_at(&mut map, -8946.0);
    let far = summon_at(&mut map, -8900.0);
    let spell = map.stores.spells.spells[&UNION_SPELL].clone();
    let victims = map.collect_targets(caster, &spell, CastTarget::Unit(victim));
    assert_eq!(victims.first(), Some(&victim), "explicit target leads");
    assert_eq!(victims.len(), 2, "union adds the dest-area enemy");
    assert!(victims.contains(&near) && !victims.contains(&far));
}

#[test]
fn mode6_chain_jumps_extend_explicit_target() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(62);
    let near = summon_at(&mut map, -8946.0);
    let mid = summon_at(&mut map, -8938.0);
    let _far = summon_at(&mut map, -8900.0);
    let spell = map.stores.spells.spells[&CHAIN6_SPELL].clone();
    let victims = map.collect_targets(caster, &spell, CastTarget::Unit(victim));
    assert_eq!(
        victims.len(),
        3,
        "explicit target plus two jumps within ten yards"
    );
    assert_eq!(victims[0], victim, "chain starts at the explicit target");
    assert!(victims.contains(&near) && victims.contains(&mid));
}

#[test]
fn mode45_chain_heal_skips_full_health() {
    let Fixture {
        mut map, caster, ..
    } = setup(63);
    // Second and third players: wounded explicit target at the
    // caster spot, full-health bystander five yards out.
    let infos = test_infos();
    let stores = map.stores.clone();
    let wounded = {
        let player = materialize(8, 1, &infos, &stores.item_prototypes);
        let guid = player.unit.guid();
        map.add_player(
            player,
            &mangos_world_data::spawn_support::RespawnTimes::default(),
            1_800_000_000,
            60_000,
        );
        guid
    };
    let full = {
        let player = materialize(9, 1, &infos, &stores.item_prototypes);
        let guid = player.unit.guid();
        map.add_player(
            player,
            &mangos_world_data::spawn_support::RespawnTimes::default(),
            1_800_000_000,
            60_000,
        );
        guid
    };
    // Wound the explicit target and the caster; the bystander
    // stays full.
    assert!(map.object_set_field(wounded, u32::from(offsets::UNIT_FIELD_HEALTH), 100));
    assert!(map.object_set_field(caster, u32::from(offsets::UNIT_FIELD_HEALTH), 100));
    let spell = map.stores.spells.spells[&CHAIN45_SPELL].clone();
    let victims = map.collect_targets(caster, &spell, CastTarget::Unit(wounded));
    assert_eq!(victims.first(), Some(&wounded), "chain starts explicit");
    assert!(
        victims.contains(&caster),
        "wounded caster takes the first jump"
    );
    assert!(!victims.contains(&full), "full-health bystander is skipped");
}

// ---------------------------------------------------------------------------
// D30: triggered-by-aura attribution skips the power take.
// ---------------------------------------------------------------------------

#[test]
fn triggered_by_aura_skips_power_cost() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(64);
    let before = mana(&map, caster);
    assert!(before >= 100, "caster can afford the stand-in");
    let _ = map.cast_spell(
        caster,
        COST_SPELL,
        CastTarget::Unit(victim),
        CastOptions {
            triggered: true,
            skip_known: true,
            custom_base_points: [None, None, None],
            ..Default::default()
        },
    );
    let spent = before - mana(&map, caster);
    assert_eq!(spent, 100, "plain triggered cast pays the cost");
    let _ = map.cast_spell(
        caster,
        COST_SPELL,
        CastTarget::Unit(victim),
        CastOptions {
            triggered: true,
            triggered_by_aura: true,
            triggered_by_aura_spell: COST_SPELL,
            skip_known: true,
            custom_base_points: [None, None, None],
            ..Default::default()
        },
    );
    assert_eq!(mana(&map, caster), before - 100, "aura cast skips the take");
}

// ---------------------------------------------------------------------------
// Teleport pacify bundle: `SetTempPacified` gate.
// ---------------------------------------------------------------------------

#[test]
fn temp_pacify_blocks_attack_ready_until_expiry() {
    const REACT_AGGRESSIVE: u8 = 2;
    let Fixture {
        mut map,
        caster: _,
        victim,
        ..
    } = setup(65);
    // Summoned stand-ins idle defensive; the pacify gate needs
    // an otherwise-ready attacker.
    map.unit_set_react_state(victim, REACT_AGGRESSIVE);
    assert!(map.creature_attack_ready(victim));
    let start = map.now_ms;
    map.set_temp_pacified(victim, 1200);
    assert!(
        !map.creature_attack_ready(victim),
        "pacified creature cannot initiate"
    );
    // A shorter timer never shortens the hold (max semantics).
    map.now_ms = start + 600;
    map.set_temp_pacified(victim, 100);
    assert!(!map.creature_attack_ready(victim));
    map.now_ms = start + 1201;
    assert!(
        map.creature_attack_ready(victim),
        "expiry restores initiation"
    );
    // Zero state reads unpacified.
    assert!(!map.is_temp_pacified(victim));
}

// ---------------------------------------------------------------------------
// D31: temporary-faction flag consumers.
// ---------------------------------------------------------------------------

#[test]
fn temp_faction_restores_on_combat_stop() {
    let Fixture {
        mut map,
        caster: _,
        victim,
        ..
    } = setup(66);
    let before = map.unit_faction_template_id(victim);
    map.set_faction_temporary(victim, PLAYER_TPL, TEMPFACTION_RESTORE_COMBAT_STOP);
    assert_eq!(map.unit_faction_template_id(victim), PLAYER_TPL);
    map.combat_stop(victim, false);
    assert_eq!(
        map.unit_faction_template_id(victim),
        before,
        "combat stop restores the staged faction"
    );
    assert_eq!(map.temp_faction_flags_of(victim), 0);
}

#[test]
fn temp_faction_restores_on_evade() {
    let Fixture {
        mut map,
        caster: _,
        victim,
        ..
    } = setup(67);
    let before = map.unit_faction_template_id(victim);
    map.set_faction_temporary(victim, PLAYER_TPL, TEMPFACTION_RESTORE_COMBAT_STOP);
    map.enter_evade_mode(victim);
    assert_eq!(
        map.unit_faction_template_id(victim),
        before,
        "evade (CombatStop path) restores the staged faction"
    );
}

#[test]
fn temp_faction_restores_on_home_arrival() {
    use crate::map::MapEvent;
    let Fixture {
        mut map,
        caster: _,
        victim,
        ..
    } = setup(68);
    let before = map.unit_faction_template_id(victim);
    map.set_faction_temporary(victim, PLAYER_TPL, TEMPFACTION_RESTORE_REACH_HOME);
    map.events.push(MapEvent::JustReachedHome { guid: victim });
    map.update_ai(1);
    assert_eq!(
        map.unit_faction_template_id(victim),
        before,
        "reach-home restores the staged faction"
    );
    assert_eq!(map.temp_faction_flags_of(victim), 0);
}

#[test]
fn temp_faction_restores_on_respawn() {
    let Fixture {
        mut map,
        caster: _,
        victim,
        ..
    } = setup(69);
    let before = map.unit_faction_template_id(victim);
    map.set_faction_temporary(victim, PLAYER_TPL, TEMPFACTION_RESTORE_RESPAWN);
    map.respawns_due.insert(victim, map.now_unix);
    map.update_respawns();
    assert_eq!(
        map.unit_faction_template_id(victim),
        before,
        "respawn clears the stale staged record"
    );
    assert_eq!(map.temp_faction_flags_of(victim), 0);
}

// ---------------------------------------------------------------------------
// D50: Krug hunter-killer death completes the event.
// ---------------------------------------------------------------------------

/// Krug stand-in entry (script-bound like the oracle script row).
const KRUG_ENTRY: u32 = 96_021;
/// Hunter-killer stand-in entry.
const HUNTER_KILLER_ENTRY: u32 = 15_620;

fn krug_stores() -> WorldStores {
    let mut stores = s16_stores();
    let mut entries: Vec<CreatureInfo> = stores
        .creature_templates
        .iter()
        .map(|(_, info)| info.clone())
        .collect();
    for (entry, script) in [
        (KRUG_ENTRY, "npc_Krug_SkullSplit"),
        (HUNTER_KILLER_ENTRY, ""),
    ] {
        entries.push(CreatureInfo {
            entry,
            faction: MONSTER_TPL,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            script_name: script.to_string(),
            ..Default::default()
        });
    }
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(entries);
    stores
}

#[test]
fn krug_hunter_kill_completes_event() {
    let infos = test_infos();
    let stores = Arc::new(krug_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig {
            proc_delay_ms: 0,
            ..MapConfig::default()
        },
        Arc::clone(&stores),
        WorldRng::from_seed(70),
    );
    let player = materialize(7, 1, &infos, &stores.item_prototypes);
    map.add_player(
        player,
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    let player_guid = map.players.keys().next().copied().expect("player");
    let krug = map
        .summon_creature(
            KRUG_ENTRY,
            Position::new(-8948.0, -130.0, 83.5, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon krug");
    map.ensure_ai(krug);
    assert_eq!(
        map.krug_event_status(krug),
        0,
        "event starts not-started (oracle EVENT_NOT_STARTED)"
    );
    // Drive the gossip start: arms the event and summons the
    // hunter-killer (the quest-flag write stays a quest remainder).
    map.krug_start_event(krug, player_guid);
    assert_eq!(map.krug_event_status(krug), 1, "start arms the event");
    let hunter = map
        .summons
        .iter()
        .find_map(|(g, st)| (st.summoner == krug).then_some(*g))
        .expect("start summons the hunter-killer");
    // Hunter-killer death completes the event — no kill-credit
    // arm exists in the oracle (`silithus.cpp:2546-2551`).
    map.creature_script_summoned_creature_just_died(hunter);
    assert_eq!(
        map.krug_event_status(krug),
        2,
        "hunter-killer death completes the event (EVENT_COMPLETE)"
    );
    assert_eq!(
        map.creature_respawn_delay(krug),
        460,
        "completion stages the 460s respawn delay"
    );
    // An unrelated summon death does not disturb completion.
    let other = map
        .summon_creature(
            HUNTER_KILLER_ENTRY,
            Position::new(-8900.0, -130.0, 83.5, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon bystander");
    map.creature_script_summoned_creature_just_died(other);
    assert_eq!(map.krug_event_status(krug), 2);
}

// ---------------------------------------------------------------------------
// S14 narrowing: per-dungeon instance save/load wiring.
// ---------------------------------------------------------------------------

fn sfk_map() -> Map {
    let stores = Arc::new(s16_stores());
    Map::new(
        33,
        5,
        MapConfig {
            proc_delay_ms: 0,
            ..MapConfig::default()
        },
        Arc::clone(&stores),
        WorldRng::from_seed(71),
    )
}

#[test]
fn instance_save_prefers_encounter_string() {
    let mut map = sfk_map();
    assert!(
        map.instance_save().is_some(),
        "shadowfang keep has a Save arm"
    );
    map.save_instance_data();
    let saved = map
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            crate::map::MapEvent::SaveInstanceData { data, .. } => Some(data),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(saved.len(), 1);
    assert!(
        !saved[0].split_whitespace().any(|t| t == "32" || t == "64"),
        "encounter format, not the S14 triples blob: {saved:?}"
    );
}

#[test]
fn instance_seed_loads_encounter_string() {
    let mut map = sfk_map();
    map.seed_instance_data_blob("1 0 2 0 3 0");
    // `IN_PROGRESS` (1) scrubs to `NOT_STARTED` like the oracle Load.
    let loaded = map.instance_save().expect("save arm reflects loaded state");
    assert_eq!(loaded, "0 0 2 0 3 0");
}

#[test]
fn instance_seed_keeps_generic_blob() {
    // Deadmines has no Save arm: the S14 blob path stays.
    let stores = Arc::new(s16_stores());
    let mut map = Map::new(
        36,
        5,
        MapConfig {
            proc_delay_ms: 0,
            ..MapConfig::default()
        },
        Arc::clone(&stores),
        WorldRng::from_seed(72),
    );
    assert!(map.instance_save().is_none());
    map.seed_instance_data_blob("32 7 5 64 9 11");
    map.save_instance_data();
    let saved = map
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            crate::map::MapEvent::SaveInstanceData { data, .. } => Some(data),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0].split_whitespace().collect::<Vec<_>>(),
        ["32", "7", "5", "64", "9", "11"]
    );
}

// ---------------------------------------------------------------------------
// War effort: goal-table reads.
// ---------------------------------------------------------------------------

#[test]
fn war_effort_objective_reached_reads_team_stock() {
    let Fixture {
        mut map, caster, ..
    } = setup(73);
    // Alliance copper goal is 800,000; faction rows ride the
    // item id itself as the stock var.
    map.set_saved_variable(1251, 799_999);
    assert!(!map.war_effort_objective_reached(caster, 1251));
    map.set_saved_variable(1251, 800_000);
    assert!(map.war_effort_objective_reached(caster, 1251));
    // Shared runecloth rides the alliance team var (30028).
    map.set_saved_variable(4304, 80_000);
    assert!(!map.war_effort_objective_reached(caster, 4304));
    map.set_saved_variable(30028, 80_000);
    assert!(map.war_effort_objective_reached(caster, 4304));
    // Unknown resources read not-reached.
    assert!(!map.war_effort_objective_reached(caster, 424_242));
}

// ---------------------------------------------------------------------------
// AV entry-gated arms + linked aggro + landmine re-arm + trigger credit.
// ---------------------------------------------------------------------------

/// Wrong-entry stand-ins carrying the same script binding (the gate,
/// not the script, must decide).
const WRONG_COMMANDER_ENTRY: u32 = 96_021;
const MALGOR_ENTRY: u32 = 13_152;
const WRONG_DISMOUNT_ENTRY: u32 = 96_022;
const LAYER_H2: u32 = 13_357;

fn av_summoned(map: &mut Map, entry: u32) -> ObjectGuid {
    let guid = map
        .summon_creature(
            entry,
            Position::new(-8948.0, -130.0, 83.5, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon av stand-in");
    map.ensure_ai(guid);
    guid
}

#[test]
fn av_commander_aura_gated_on_entry() {
    let Fixture { mut map, .. } = setup(74);
    let commander = av_summoned(&mut map, COMMANDER_ENTRY);
    let wrong = av_summoned(&mut map, WRONG_COMMANDER_ENTRY);
    map.av_commander_update(commander, 60_000);
    map.av_commander_update(wrong, 60_000);
    // Casts complete on ticks; poll until the aura lands.
    let mut now = map.now_ms;
    for _ in 0..40 {
        now += 50;
        map.tick(50, now, 1_800_000_000);
        let _ = map.drain_events();
        if map.unit_has_aura(commander, GRIP_SPELL) {
            break;
        }
    }
    assert!(
        map.unit_has_aura(commander, GRIP_SPELL),
        "commander entry takes the aura of command"
    );
    assert!(
        !map.unit_has_aura(wrong, GRIP_SPELL),
        "the gate is the entry, not the script binding"
    );
}

#[test]
fn av_dismount_aura_gated_on_entry() {
    let Fixture { mut map, .. } = setup(75);
    let malgor = av_summoned(&mut map, MALGOR_ENTRY);
    let wrong = av_summoned(&mut map, WRONG_DISMOUNT_ENTRY);
    map.av_dismount_update(malgor, 60_000);
    map.av_dismount_update(wrong, 60_000);
    // Casts complete on ticks; poll until the aura lands.
    let mut now = map.now_ms;
    for _ in 0..40 {
        now += 50;
        map.tick(50, now, 1_800_000_000);
        let _ = map.drain_events();
        if map.unit_has_aura(malgor, GRIP_SPELL) {
            break;
        }
    }
    assert!(
        map.unit_has_aura(malgor, GRIP_SPELL),
        "MALGOR takes the dismount aura"
    );
    assert!(
        !map.unit_has_aura(wrong, GRIP_SPELL),
        "non-MALGOR/MORTIMER entries keep no aura"
    );
}

#[test]
fn av_landmine_rearm_sets_bg_event() {
    use crate::battlegrounds::{BgInit, BgState};
    use mangos_world_data::battlegrounds::WorldSafeLoc;
    let Fixture { mut map, .. } = setup(76);
    let safe = WorldSafeLoc {
        id: 0,
        map_id: 30,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        orientation: 0.0,
    };
    map.bg = Some(Box::new(BgState::new(
        BgInit {
            bg_type_id: 1,
            bracket_id: 0,
            client_instance_id: 1,
            name: "av-test".to_string(),
            level_min: 0,
            level_max: 0,
            min_players_per_team: 0,
            max_players_per_team: 40,
            player_skin_ref_loot_id: 0,
            alliance_win_spell: 0,
            alliance_lose_spell: 0,
            horde_win_spell: 0,
            horde_lose_spell: 0,
            alliance_start: safe,
            horde_start: safe,
        },
        1_800_000_000,
    )));
    let layer_a2 = av_summoned(&mut map, LAYER_A2);
    let horde_layer = av_summoned(&mut map, LAYER_H2);
    map.av_mine_npc_just_respawned(layer_a2);
    map.av_mine_npc_just_respawned(horde_layer);
    let bg = map.bg.as_ref().expect("bg set");
    // `BattleGroundAV.h:285-286`.
    assert_eq!(bg.active_events.get(&101), Some(&0));
    assert_eq!(bg.active_events.get(&100), Some(&0));
}

#[test]
fn av_linked_mobs_inherit_threat() {
    const REACT_AGGRESSIVE: u8 = 2;
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(77);
    let linked = summon_at(&mut map, -8940.0);
    map.unit_set_react_state(linked, REACT_AGGRESSIVE);
    map.add_threat(victim, caster, 100.0);
    assert!(map.unit_victim(linked).is_none());
    map.av_aggro_linked_mobs_if_needed(victim, &[VICTIM_ENTRY]);
    assert_eq!(
        map.unit_victim(linked),
        Some(caster),
        "linked out-of-combat mobs attack the threat list"
    );
}

/// Quest-accept subset (`AreaExploredOrEventHappens` / `FailQuest`
/// only act on slotted quests), mirroring the S10 helper: the
/// trigger-credit test needs a real incomplete row.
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

fn mob_count(map: &Map, player: ObjectGuid, quest: u32) -> u32 {
    map.players
        .get(&player)
        .expect("player")
        .player
        .quest_row(quest)
        .expect("row")
        .mob_count[0]
}

fn kill_packets(events: &[MapEvent], to: ObjectGuid) -> Vec<(u32, u32, u32, u32, u64)> {
    events
        .iter()
        .filter_map(|e| match e {
            MapEvent::Packet { to: dest, packet }
                if *dest == to && packet.opcode() == opcode_id::SMSG_QUESTUPDATE_ADD_KILL =>
            {
                let body = packet.body();
                if body.len() >= 24 {
                    let u =
                        |o: usize| u32::from_le_bytes(body[o..o + 4].try_into().unwrap_or([0; 4]));
                    let g = u64::from_le_bytes(body[16..24].try_into().unwrap_or([0; 8]));
                    Some((u(0), u(4), u(8), u(12), g))
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

#[test]
fn av_trigger_quest_only_credits_players() {
    let Fixture {
        mut map,
        caster,
        victim,
        ..
    } = setup(78);
    set_quest(&mut map, caster, TRIGGER_QUEST);
    // A non-player in range takes nothing and panics nothing.
    let spot = summon_at(&mut map, -8947.0);
    let _ = map.drain_events();
    map.av_trigger_quest_move_in_line_of_sight(victim, spot);
    assert_eq!(mob_count(&map, caster, TRIGGER_QUEST), 0);
    assert!(
        kill_packets(&map.drain_events(), caster).is_empty(),
        "non-player who credits nothing"
    );
    // A player in range runs the single-recipient credit body.
    map.av_trigger_quest_move_in_line_of_sight(victim, caster);
    assert_eq!(mob_count(&map, caster, TRIGGER_QUEST), 1);
    let kills = kill_packets(&map.drain_events(), caster);
    assert_eq!(kills.len(), 1, "one kill-credit packet");
    assert_eq!(
        (kills[0].0, kills[0].1, kills[0].2, kills[0].3),
        (TRIGGER_QUEST, VICTIM_ENTRY, 1, 1)
    );
    // Out of range (>10yd): no further credit.
    map.relocate_unit(caster, Position::new(-8948.0 + 500.0, -130.0, 83.5, 0.0));
    map.av_trigger_quest_move_in_line_of_sight(victim, caster);
    assert_eq!(mob_count(&map, caster, TRIGGER_QUEST), 1);
    assert!(
        kill_packets(&map.drain_events(), caster).is_empty(),
        "out-of-range who credits nothing"
    );
}

// ---------------------------------------------------------------------------
// Gothik ground-phase teleport bundle execution.
// ---------------------------------------------------------------------------

/// The teleport bundle (`boss_gothik.cpp:505-524`, `cai_naxx.rs`
/// ground phase) executes on cast start: `ClearTarget` +
/// `StopMoving` + motion `Clear` + 1200ms pacify.
///
/// The `#[cfg(test)]` seam skips the speech/balcony drive; combat
/// setup (threat + victim) rides the generic attack path.
#[test]
fn gothik_ground_teleport_bundle_clears_victim_and_pacifies() {
    const REACT_AGGRESSIVE: u8 = 2;
    let Fixture {
        mut map, caster, ..
    } = setup(79);
    let gothik = map
        .summon_creature(
            GOTH_ENTRY,
            Position::new(-8948.0, -130.0, 83.5, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon gothik");
    map.ensure_ai(gothik);
    map.unit_set_react_state(gothik, REACT_AGGRESSIVE);
    map.add_threat(gothik, caster, 100.0);
    map.attack_start(gothik, caster);
    assert_eq!(map.unit_victim(gothik), Some(caster));
    // Ground phase, teleport due (speech/balcony skipped by seam).
    map.gothik_force_ground_teleport_due(gothik);
    let _ = map.creature_script_update(gothik, 2000);
    // Bundle effects: victim cleared, Gothik pacified, teleport
    // timer rearmed (a later teleport, not an immediate re-fire).
    assert_eq!(
        map.unit_victim(gothik),
        None,
        "teleport bundle clears the target"
    );
    assert!(
        !map.creature_attack_ready(gothik),
        "teleport bundle pacifies for 1200ms"
    );
}

// ---------------------------------------------------------------------------
// Chain-heal falloff pin: 0.7 per jump, nearest-wins order.
// ---------------------------------------------------------------------------

/// Full-health caster stays out of the chain; the wounded
/// explicit target leads, then the nearer wounded, then the
/// farther one — and the heals scale by 0.7 per jump index
/// (`Spell.cpp:2015-2019`). Ranges absorb the stochastic
/// dither (`ditheru` floors value + [0,1)); the seed pins the
/// run deterministic. `collect_targets` pins the order without
/// RNG; the executed heals pin the ratios.
#[test]
fn mode45_chain_heal_falloff_07_nearest_wins() {
    let Fixture {
        mut map, caster, ..
    } = setup(80);
    let infos = test_infos();
    let stores = map.stores.clone();
    // Wounded players: explicit at the caster spot, near +3yd,
    // far +8yd. The caster stays full so it never joins.
    let spawn = |map: &mut Map, guid: u32, x: f32| {
        let player = materialize(guid, 1, &infos, &stores.item_prototypes);
        let guid = player.unit.guid();
        map.add_player(
            player,
            &mangos_world_data::spawn_support::RespawnTimes::default(),
            1_800_000_000,
            60_000,
        );
        map.relocate_unit(guid, Position::new(x, -130.0, 83.5, 0.0));
        // Health 10 of 120 leaves full headroom for the ~100 heal.
        assert!(map.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), 10));
        guid
    };
    let explicit = spawn(&mut map, 10, -8948.0);
    let near = spawn(&mut map, 11, -8948.0 + 3.0);
    let far = spawn(&mut map, 12, -8948.0 + 8.0);
    let spell = map.stores.spells.spells[&FALLOFF45_SPELL].clone();
    let victims = map.collect_targets(caster, &spell, CastTarget::Unit(explicit));
    assert_eq!(
        victims,
        vec![explicit, near, far],
        "chain runs explicit, then nearest"
    );
    // Execute: heals land 100 / ~70 / ~49 by jump index.
    let outcome = map.cast_spell(
        caster,
        FALLOFF45_SPELL,
        CastTarget::Unit(explicit),
        CastOptions {
            skip_known: true,
            ..Default::default()
        },
    );
    assert_eq!(outcome, CastOutcome::Started);
    let mut now = map.now_ms;
    for _ in 0..40 {
        now += 50;
        map.tick(50, now, 1_800_000_000);
        let _ = map.drain_events();
        if map.unit_value_u32(explicit, offsets::UNIT_FIELD_HEALTH) > 100 {
            break;
        }
    }
    let gain = |g| map.unit_value_u32(g, offsets::UNIT_FIELD_HEALTH) - 10;
    let (g0, g1, g2) = (gain(explicit), gain(near), gain(far));
    assert!((99..=102).contains(&g0), "jump 0 heals ~100, got {g0}");
    assert!((69..=72).contains(&g1), "jump 1 heals ~70, got {g1}");
    assert!((48..=51).contains(&g2), "jump 2 heals ~49, got {g2}");
    assert!(g1 < g0 && g2 < g1, "falloff strictly decreases");
}
