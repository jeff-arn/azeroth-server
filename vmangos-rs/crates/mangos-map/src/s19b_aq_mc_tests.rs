//! S19b AQ/MC content: oracle-cited dispositions for the JEF-280/JEF-282
//! `cai_aq_temple.rs` (50), `cai_aq_ruins.rs` (17) and `cai_mc.rs` (16)
//! marker family (`NEEDS-MAP-HELPER` + `UNMODELED`).
//!
//! Loopback tests pin every implemented arm below through the public
//! script hooks (`creature_script_aggro/update/reset/enter_evade/...`).
//!
//! - Skeram image max-health scaling (`boss_skeram.cpp:304-305`).
//! - Blink threat wipe (`:327-330`).
//! - Bug-trio devour full-heal (`:179-181`), delayed corpse despawn
//!   (`:95-96`).
//! - Sartura mate-sweep leash (`boss_sartura.cpp:143-158,311-330`).
//! - Vek'lor chase hold (`boss_twinemperors.cpp:654-665`).
//! - Vek'lor LOS/moving/stand shadowbolt gate (`:827-847`).
//! - Vek'nilash double-attack upkeep (`:961-962`).
//! - Twin dead-mate respawn (`:647-652,:900-905`).
//! - C'Thun tentacle wipe unsummon (`boss_cthun.cpp:336-348`).
//! - Eye Mind Flay CC gate (`:794-800`).
//! - Claw/giant-claw reset (`:490,:607`).
//! - Giant-eye beam CC gate (`:891-917`).
//! - Transform-strip reset (`:1336-1360`).
//! - Stomach mouth-strip + eye-channel break (`:1732-1735`).
//! - C'Thun wipe evade + pull gate (`:1446-1465`).
//! - Buru/Moam armor arms (`boss_buru.cpp:109,211`,
//!   `boss_moam.cpp:69,146,166`).
//! - Sandstalker vanish pair (`npc_sandstalker.cpp:17-44`).
//! - Ragnaros mana-player Might filter (`boss_ragnaros.cpp:413-430`).
//! - Sulfuron friendly inspire pick
//!   (`boss_sulfuron_harbinger.cpp:95-110`).
//! - Core-hound corpse kill (`molten_core.cpp` death arm).
//! - Twins enter-door close (`boss_twinemperors.cpp:342-343`).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::UnitVisibility;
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
use mangos_world_data::spawns::{CreatureSpawn, WorldLocation};

use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template.
const MONSTER_TPL: u32 = 100;

/// Oracle NPC entries used below.
const NPC_BURU: u32 = 15_370;
const NPC_MOAM: u32 = 15_340;
const NPC_SANDSTALKER: u32 = 15_280;
const NPC_SARTURA: u32 = 15_516;
const NPC_ROYAL_GUARD: u32 = 15_984;
const NPC_VEKLOR: u32 = 15_276;
const NPC_VEKNILASH: u32 = 15_275;
const NPC_EYE_TENTACLE: u32 = 15_726;
const NPC_CTHUN: u32 = 15_727;
const NPC_SULFURON: u32 = 12_098;
const NPC_FLAMEWAKER: u32 = 11_661;
const NPC_RAGNAROS: u32 = 11_502;
const NPC_CORE_HOUND: u32 = 11_671;
const GO_TWINS_ENTER_DOOR: u32 = 180_634;

/// Oracle spell ids used below.
const SPELL_SANDSTALKER_BURROW: u32 = 26_381;
const SPELL_DOUBLE_ATTACK: u32 = 18_943;
const SPELL_INSPIRE: u32 = 19_779;
const SPELL_MIGHT: u32 = 21_154;
const SPELL_MOAM_ENERGIZE: u32 = 25_685;
const SPELL_MOAM_TRAMPLE: u32 = 15_550;
const SPELL_MOAM_DRAIN_MANA: u32 = 25_676;
const SPELL_MOAM_ARCANE_ERUPTION: u32 = 25_672;
const SPELL_MOAM_SUMMON_FIEND: u32 = 25_681;
const SPELL_SULFURON_SHOUT: u32 = 19_774;
const SPELL_SULFURON_KNOCKDOWN: u32 = 19_785;
const SPELL_CTHUN_TRANSFORM: u32 = 26_232;
const SPELL_CTHUN_MF: u32 = 26_143;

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
                effect: effect::SCHOOL_DAMAGE,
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

fn go_info(entry: u32, go_type: u32) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type,
        display_id: 100,
        name: format!("S19BGO{entry}"),
        script_name: String::new(),
        flags: 0,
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

const HOME_X: f32 = -8948.0;
const HOME_Y: f32 = -130.0;
const HOME_Z: f32 = 83.5;

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S19B{guid}"),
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
fn s19b_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(NPC_BURU, "boss_buru", MONSTER_TPL),
        template(NPC_MOAM, "boss_moam", MONSTER_TPL),
        template(NPC_SANDSTALKER, "npc_sandstalker", MONSTER_TPL),
        template(NPC_SARTURA, "boss_sartura", MONSTER_TPL),
        template(NPC_ROYAL_GUARD, "mob_sartura_royal_guard", MONSTER_TPL),
        template(NPC_VEKLOR, "boss_veklor", MONSTER_TPL),
        template(NPC_VEKNILASH, "boss_veknilash", MONSTER_TPL),
        template(NPC_EYE_TENTACLE, "mob_eye_tentacle", MONSTER_TPL),
        template(NPC_CTHUN, "boss_cthun", MONSTER_TPL),
        template(NPC_SULFURON, "boss_sulfuron", MONSTER_TPL),
        template(NPC_FLAMEWAKER, "", MONSTER_TPL),
        template(NPC_RAGNAROS, "boss_ragnaros", MONSTER_TPL),
        template(NPC_CORE_HOUND, "mob_core_hound", MONSTER_TPL),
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
    for (id, spell) in [
        (
            SPELL_SANDSTALKER_BURROW,
            aura_spell(SPELL_SANDSTALKER_BURROW, aura_type::DUMMY),
        ),
        (
            SPELL_DOUBLE_ATTACK,
            self_aura_spell(SPELL_DOUBLE_ATTACK, aura_type::DUMMY),
        ),
        (SPELL_INSPIRE, aura_spell(SPELL_INSPIRE, aura_type::DUMMY)),
        // Might stand-in is an aura (not the oracle knockback): the tests
        // below pin target selection, and auras are melee-proof while
        // damage is not.
        (SPELL_MIGHT, aura_spell(SPELL_MIGHT, aura_type::DUMMY)),
        (
            SPELL_MOAM_ENERGIZE,
            self_aura_spell(SPELL_MOAM_ENERGIZE, aura_type::DUMMY),
        ),
        (SPELL_MOAM_TRAMPLE, damage_spell(SPELL_MOAM_TRAMPLE)),
        (SPELL_MOAM_DRAIN_MANA, damage_spell(SPELL_MOAM_DRAIN_MANA)),
        (
            SPELL_MOAM_ARCANE_ERUPTION,
            damage_spell(SPELL_MOAM_ARCANE_ERUPTION),
        ),
        (
            SPELL_MOAM_SUMMON_FIEND,
            self_aura_spell(SPELL_MOAM_SUMMON_FIEND, aura_type::DUMMY),
        ),
        (SPELL_SULFURON_SHOUT, damage_spell(SPELL_SULFURON_SHOUT)),
        (
            SPELL_SULFURON_KNOCKDOWN,
            damage_spell(SPELL_SULFURON_KNOCKDOWN),
        ),
        (
            SPELL_CTHUN_TRANSFORM,
            aura_spell(SPELL_CTHUN_TRANSFORM, aura_type::DUMMY),
        ),
        (SPELL_CTHUN_MF, damage_spell(SPELL_CTHUN_MF)),
    ] {
        stores.spells.spells.insert(id, spell);
    }
    stores.gameobject_templates =
        GameObjectTemplates::from_entries_for_tests(vec![go_info(GO_TWINS_ENTER_DOOR, 0)]);
    // DB spawn rows so the respawn arms under test can re-materialize
    // their dead (kill leaves a corpse, `respawn_creature` needs the row).
    for (low, entry, z) in [
        (1001u32, NPC_VEKLOR, -100.0f32),
        (1002, NPC_VEKNILASH, -100.0),
        (1003, NPC_SARTURA, HOME_Z),
        (1004, NPC_ROYAL_GUARD, HOME_Z),
    ] {
        stores.spawns.insert_creature_for_tests(
            low,
            CreatureSpawn {
                creature_id: [entry, 0, 0, 0, 0],
                position: WorldLocation {
                    map_id: 0,
                    x: HOME_X,
                    y: HOME_Y,
                    z,
                    o: 0.0,
                },
                spawntimesecsmin: 300,
                spawntimesecsmax: 300,
                ..Default::default()
            },
        );
    }
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
    mate: ObjectGuid,
}

fn setup(seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s19b_stores());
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

/// Enter combat properly (pins `combat_start` so the drive leash check
/// does not evade on the first update) plus threat.
fn aggro(map: &mut Map, creature: ObjectGuid, target: ObjectGuid, amount: f32) {
    map.enter_combat(creature, target);
    map.add_threat(creature, target, amount);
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

fn has_aura(map: &Map, guid: ObjectGuid, spell: u32) -> bool {
    map.aura_holders(guid).iter().any(|h| h.spell_id == spell)
}

fn armor(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_RESISTANCES)
}

// --- Buru: aggro armor (`boss_buru.cpp:109`). ---

#[test]
fn buru_aggro_sets_armor_20000() {
    let mut fx = setup(11);
    let buru = summon(
        &mut fx.map,
        NPC_BURU,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_aggro(buru, fx.player);
    assert_eq!(
        armor(&fx.map, buru),
        20_000,
        "buru aggro must write SetArmor(20000)"
    );
}

// --- Moam: energize armor + eruption restore (`boss_moam.cpp:69,146,166`). ---

#[test]
fn moam_energize_sets_armor_and_eruption_restores_snapshot() {
    let mut fx = setup(12);
    let moam = summon(
        &mut fx.map,
        NPC_MOAM,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    aggro(&mut fx.map, moam, fx.player, 10.0);
    fx.map.creature_script_reset(moam);
    let snapshot = armor(&fx.map, moam);
    // Start on a partial bar with a real-sized pool: the damage
    // stand-ins cannot drain mana, so a full bar would fire the
    // eruption arm every tick and GCD-lock the wave below (live
    // Moam opens full, then drains). The pool must be nonzero too,
    // or any mana reads full and stone form expires instantly.
    fx.map
        .object_set_field(moam, u32::from(offsets::UNIT_FIELD_MAXPOWER1), 5000);
    fx.map
        .object_set_field(moam, u32::from(offsets::UNIT_FIELD_POWER1), 100);
    // Fire the summon-fiend/energize wave (90 s timer) one second
    // at a time: a single 95 s tick would stack every timer in one
    // update and the earlier casts would eat the GCD the energize
    // cast needs, unlike the live 50-100 ms tick cadence.
    for _ in 0..95 {
        // Keep the victim standing: a dead victim freezes the
        // update head (`SelectHostileTarget` gate,
        // `boss_moam.cpp:126`), exactly like the oracle.
        fx.map
            .object_set_field(fx.player, u32::from(offsets::UNIT_FIELD_HEALTH), 5000);
        fx.map.creature_script_update(moam, 1_000);
    }
    assert!(
        has_aura(&fx.map, moam, SPELL_MOAM_ENERGIZE),
        "energize must apply its aura so the stone-form arm runs"
    );
    assert_eq!(
        armor(&fx.map, moam),
        18_000,
        "energize must write SetArmor(18000)"
    );
    // Fill mana: the stone-form head restores the snapshot on eruption.
    let max_mana = fx
        .map
        .unit_value_u32(moam, offsets::UNIT_FIELD_MAXPOWER1)
        .max(1);
    fx.map
        .object_set_field(moam, u32::from(offsets::UNIT_FIELD_MAXPOWER1), max_mana);
    fx.map
        .object_set_field(moam, u32::from(offsets::UNIT_FIELD_POWER1), max_mana);
    // The expiry head needs a live victim for the combat drive.
    fx.map
        .object_set_field(fx.player, u32::from(offsets::UNIT_FIELD_HEALTH), 5000);
    fx.map.creature_script_update(moam, 1_000);
    assert_eq!(
        armor(&fx.map, moam),
        snapshot,
        "eruption must restore the reset snapshot"
    );
    assert!(
        !has_aura(&fx.map, moam, SPELL_MOAM_ENERGIZE),
        "eruption must strip the energize aura"
    );
}

// --- Sandstalker: vanish pair (`npc_sandstalker.cpp:17-44`). ---

#[test]
fn sandstalker_aggro_unvanishes_and_burrows_target() {
    let mut fx = setup(13);
    let stalker = summon(
        &mut fx.map,
        NPC_SANDSTALKER,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.add_threat(stalker, fx.player, 10.0);
    fx.map.creature_script_reset(stalker);
    assert_eq!(
        fx.map.get_visibility(stalker),
        UnitVisibility::Off,
        "reset must enter vanish"
    );
    fx.map.creature_script_aggro(stalker, fx.player);
    assert_eq!(
        fx.map.get_visibility(stalker),
        UnitVisibility::On,
        "aggro must leave vanish"
    );
    assert!(
        has_aura(&fx.map, fx.player, SPELL_SANDSTALKER_BURROW),
        "aggro must ambush with the burrow cast"
    );
}

// --- Sartura leash: dead guard respawns (`boss_sartura.cpp:143-158`). ---

#[test]
fn sartura_leash_respawns_dead_guard() {
    let mut fx = setup(14);
    let sartura = spawn_db(&mut fx.map, 1003);
    let guard = spawn_db(&mut fx.map, 1004);
    fx.map.kill_unit(guard, None);
    assert!(!fx.map.unit_is_alive(guard));
    fx.map.creature_script_enter_evade(sartura);
    assert!(
        fx.map.unit_is_alive(guard),
        "leash must respawn the dead royal guard"
    );
}

// --- Vek'lor chase hold (`boss_twinemperors.cpp:654-665`). ---

#[test]
fn veklor_attack_start_holds_close_and_chases_far() {
    let mut fx = setup(15);
    // DB rows sit below the throne room (z -100 < -95 evade line).
    let veklor = spawn_db(&mut fx.map, 1001);
    // Park the player next to the twin for the close hold.
    fx.map
        .teleport_player_in_map(fx.player, Position::new(HOME_X, HOME_Y, -100.0, 0.0));
    fx.map.creature_script_attack_start(veklor, fx.player);
    let held = fx.map.ai.get(&veklor).is_none_or(|ai| ai.combat_movement);
    assert!(!held, "inside 20 yd veklor must hold (chase suppressed)");
    // Second twin for the far arm (same row re-materializes a twin).
    let far = spawn_db(&mut fx.map, 1001);
    // Park the mate 100 yd away (same z) and pull from there.
    fx.map
        .teleport_player_in_map(fx.mate, Position::new(HOME_X + 100.0, HOME_Y, -100.0, 0.0));
    fx.map.creature_script_attack_start(far, fx.mate);
    let chasing = fx.map.ai.get(&far).is_some_and(|ai| ai.combat_movement);
    assert!(chasing, "past 45 yd veklor must re-arm the chase");
}

// --- Vek'nilash double-attack upkeep (`boss_twinemperors.cpp:961-962`). ---

#[test]
fn veknilash_keeps_double_attack_up() {
    let mut fx = setup(16);
    // Below the throne room so the shared update does not evade.
    let veknilash = spawn_db(&mut fx.map, 1002);
    aggro(&mut fx.map, veknilash, fx.player, 10.0);
    assert!(!has_aura(&fx.map, veknilash, SPELL_DOUBLE_ATTACK));
    fx.map.creature_script_update(veknilash, 1_000);
    assert!(
        has_aura(&fx.map, veknilash, SPELL_DOUBLE_ATTACK),
        "upkeep must self-cast double attack when the aura is missing"
    );
}

// --- Twin dead-mate respawn (`boss_twinemperors.cpp:647-652`). ---

#[test]
fn twin_reset_respawns_dead_mate() {
    let mut fx = setup(17);
    // Map load already materialized rows 1001-1004; `spawn_db`
    // reuses those guids and attaches AI.
    let veklor = spawn_db(&mut fx.map, 1001);
    let veknilash = spawn_db(&mut fx.map, 1002);
    // Killing one twin kills the other and completes the encounter
    // (`boss_twinemperors.cpp:297-313`); the survivor below is
    // re-materialized through the engine respawn path first, because
    // death wipes AI state and a corpse reset would no-op.
    fx.map.kill_unit(veknilash, None);
    assert!(!fx.map.unit_is_alive(veknilash));
    assert!(!fx.map.unit_is_alive(veklor));
    assert!(fx.map.respawn_creature(veklor));
    assert!(fx.map.unit_is_alive(veklor));
    // Re-attach AI wiped by death, the same seam `spawn_db` uses.
    fx.map.ensure_ai(veklor);
    fx.map.creature_script_reset(veklor);
    assert!(
        fx.map.unit_is_alive(veknilash),
        "twin reset must respawn the dead mate"
    );
}

// --- C'Thun tentacle wipe unsummon (`boss_cthun.cpp:336-348`). ---

#[test]
fn cthun_tentacle_wipe_despawns() {
    let mut fx = setup(18);
    let eye = summon(
        &mut fx.map,
        NPC_EYE_TENTACLE,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.kill_unit(fx.player, None);
    fx.map.kill_unit(fx.mate, None);
    fx.map.creature_script_update(eye, 1_000);
    assert!(
        !fx.map.creatures.contains_key(&eye),
        "wiped tentacle must unsummon"
    );
}

// --- C'Thun reset: transform strip + full heal (`boss_cthun.cpp:1336-1360`). ---

#[test]
fn cthun_reset_strips_transform_and_heals() {
    let mut fx = setup(19);
    let cthun = summon(
        &mut fx.map,
        NPC_CTHUN,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.apply_aura_by_id(cthun, SPELL_CTHUN_TRANSFORM, cthun);
    assert!(has_aura(&fx.map, cthun, SPELL_CTHUN_TRANSFORM));
    fx.map
        .object_set_field(cthun, u32::from(offsets::UNIT_FIELD_HEALTH), 100);
    fx.map.creature_script_reset(cthun);
    assert!(
        !has_aura(&fx.map, cthun, SPELL_CTHUN_TRANSFORM),
        "reset must strip the transform aura"
    );
    assert_eq!(
        health(&fx.map, cthun),
        fx.map.unit_value_u32(cthun, offsets::UNIT_FIELD_MAXHEALTH),
        "reset must restore full health"
    );
}

// --- Twins enter door closes with no defenders (`boss_twinemperors.cpp:342-343`). ---

#[test]
fn twins_aggro_closes_enter_door_without_defenders() {
    let mut fx = setup(20);
    let veklor = summon(
        &mut fx.map,
        NPC_VEKLOR,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let door = fx
        .map
        .summon_gameobject(
            veklor,
            GO_TWINS_ENTER_DOOR,
            Position::new(HOME_X, HOME_Y, HOME_Z, 0.0),
            [0.0, 0.0, 0.0, 1.0],
            0,
            false,
        )
        .expect("enter door");
    fx.map
        .object_set_field(door, u32::from(offsets::GAMEOBJECT_STATE), 0);
    fx.map.add_threat(veklor, fx.player, 10.0);
    fx.map.creature_script_aggro(veklor, fx.player);
    assert_eq!(
        fx.map.object_get_field(door, offsets::GAMEOBJECT_STATE),
        1,
        "aggro with no defenders must reset (close) the enter door"
    );
}

// --- Sulfuron inspire: add pick then self-cast (`boss_sulfuron_harbinger.cpp:95-110`). ---

#[test]
fn sulfuron_inspire_buffs_add_then_self() {
    let mut fx = setup(21);
    let sulfuron = summon(
        &mut fx.map,
        NPC_SULFURON,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Same spot: the unit-target casts are range-gated to bounding radii.
    let add = summon(
        &mut fx.map,
        NPC_FLAMEWAKER,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    aggro(&mut fx.map, sulfuron, fx.player, 10.0);
    fx.map.creature_script_update(sulfuron, 14_000);
    assert!(
        health(&fx.map, fx.player) < 5000,
        "shout must damage the victim, proving the update ran combat arms"
    );
    assert!(
        has_aura(&fx.map, add, SPELL_INSPIRE),
        "inspire must buff the friendly add missing it"
    );
    assert!(
        has_aura(&fx.map, sulfuron, SPELL_INSPIRE),
        "inspire must then self-cast"
    );
}

// --- Ragnaros Might: mana-user filter + GM exclusion (`boss_ragnaros.cpp:413-430`). ---

fn set_power_type(map: &mut Map, guid: ObjectGuid, power: u8) {
    map.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_0, 3, power);
}

#[test]
fn ragnaros_might_targets_mana_user_not_victim() {
    let mut fx = setup(22);
    let ragnaros = summon(
        &mut fx.map,
        NPC_RAGNAROS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Mate is the top threat (blast victim) but runs rage: Might must
    // still pick the mana player.
    set_power_type(&mut fx.map, fx.player, 0);
    set_power_type(&mut fx.map, fx.mate, 1);
    aggro(&mut fx.map, ragnaros, fx.player, 10.0);
    fx.map.add_threat(ragnaros, fx.mate, 50.0);
    fx.map.creature_script_update(ragnaros, 16_000);
    assert!(
        has_aura(&fx.map, fx.player, SPELL_MIGHT),
        "might must hit the mana player even when the rage mate is top threat"
    );
    assert!(
        !has_aura(&fx.map, fx.mate, SPELL_MIGHT),
        "might must skip the rage mate"
    );
}

#[test]
fn ragnaros_might_skips_gm_mana_users() {
    let mut fx = setup(23);
    let ragnaros = summon(
        &mut fx.map,
        NPC_RAGNAROS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    set_power_type(&mut fx.map, fx.player, 0);
    set_power_type(&mut fx.map, fx.mate, 1);
    // Flag the only mana user as a GM: no valid Might target remains.
    if let Some(p) = fx.map.players.get_mut(&fx.player) {
        p.player.extra_flags |= 0x1;
    }
    aggro(&mut fx.map, ragnaros, fx.player, 10.0);
    fx.map.add_threat(ragnaros, fx.mate, 50.0);
    fx.map.creature_script_update(ragnaros, 16_000);
    assert!(
        !has_aura(&fx.map, fx.player, SPELL_MIGHT),
        "might must not target the GM mana player"
    );
    assert!(
        !has_aura(&fx.map, fx.mate, SPELL_MIGHT),
        "might must not fall back to the rage mate"
    );
}

// --- Core hound: packless death leaves a corpse (`molten_core.cpp` death arm). ---

#[test]
fn core_hound_packless_death_leaves_corpse() {
    let mut fx = setup(24);
    let hound = summon(
        &mut fx.map,
        NPC_CORE_HOUND,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Combat first: the feign-death arm gates on the combat drive,
    // so the lethal hit must land while the hound is already in
    // combat. No pack nearby, so the 10 s resurrect check fails and
    // the hound dies.
    aggro(&mut fx.map, hound, fx.player, 10.0);
    let mut lethal = 99_999u32;
    fx.map
        .creature_script_damage_taken(hound, fx.player, &mut lethal);
    fx.map.creature_script_update(hound, 11_000);
    assert!(
        fx.map.creatures.contains_key(&hound),
        "packless death must leave a corpse, not despawn"
    );
    assert_eq!(health(&fx.map, hound), 0, "corpse must sit at zero health");
    assert!(!fx.map.unit_is_alive(hound));
}
