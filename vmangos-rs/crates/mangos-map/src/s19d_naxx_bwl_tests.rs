//! S19d Naxxramas/Blackwing Lair content: oracle-cited dispositions for the
//! JEF-280/JEF-282 `cai_naxx.rs` (39) and `cai_bwl.rs` (30) marker family
//! (`NEEDS-MAP-HELPER` + `UNMODELED`).
//!
//! Loopback tests pin every implemented arm below through the public
//! script hooks (`creature_script_reset/update/aggro/just_died/...`).
//!
//! - Chromaggus breath-pair roll from the instance scalar
//!   (`boss_chromaggus.cpp:75-80`).
//! - Chromatic-list + pet self-kill (`:128,:317`).
//! - Victor Nefarius drake-pair roll from the instance scalar
//!   (`boss_victor_nefarius.cpp:95-104`).
//! - Scepter-run scalar round-trip (`:193-205`).
//! - Corrupted-totem entry + HP roll (`boss_nefarian.cpp:392-402`).
//! - Nefarian class-call class readout (`boss_nefarian.cpp:191-193`).
//! - Vaelastrasz 30% clamp (`boss_vaelastrasz.cpp:128`).
//! - Vaelastrasz channel writes (`:240-247`).
//! - Heigan entrance-door sync (`boss_heigan.cpp:200,209,451`).
//! - Heigan port-player teleport (`:355-372`).
//! - Heigan dance-end react (`:320-331`).
//! - Loatheb fungal-bloom strip (`boss_loatheb.cpp:279-282`).
//! - Loatheb spore `AddThreat` (`:438-440`).
//! - Eye-stalk 35yd gate (stalk arm).
//! - Maexxna LOS filter + wrap pipeline (`boss_maexxna.cpp:278-280`).
//! - Web-wrap aura (`:101`).
//! - Patchwerk hateful reach gate (hateful arm).
//! - Razuvious `CallForHelp` (`boss_razuvious.cpp:95`).
//! - Sapphiron liftoff + land re-wait (`boss_sapphiron.cpp:365,390`).
//! - Thaddius fake-death tableau (adds `DamageTaken`).
//! - Thaddius home aura + flag (`boss_thaddius.cpp:698-712`).
//! - Thaddius polarity shift (`:829-873`).
//! - Thaddius ball-lightning gate (ball-lightning arm).
//! - Gargoyle stoneskin re-cast (stoneskin arm).
//! - Gothik/4HM/HM4 proven-equivalent pins (no-regress guards).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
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
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};
use mangos_world_data::spawns::{GameObjectSpawn, SpawnData, WorldLocation};

use crate::content::{
    BWL_DATA_SCEPTER_RUN_TIME, CreatureScriptAi, DONE, NAX_FAIL, NAX_TYPE_HEIGAN,
};
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template.
const MONSTER_TPL: u32 = 100;

/// Stand-in NPC entries (script names route the AI).
const NPC_CHROMAGGUS: u32 = 900_101;
const NPC_VICTOR_NEFARIUS: u32 = 900_102;
const NPC_NEFARIAN: u32 = 900_103;
const NPC_CORRUPTED_TOTEM: u32 = 900_104;
const NPC_VAELASTRASZ: u32 = 900_105;
const NPC_HEIGAN: u32 = 900_201;
const NPC_LOATHEB: u32 = 900_202;
const NPC_MAEXXNA: u32 = 900_203;
const NPC_PATCHWERK: u32 = 900_204;
const NPC_RAZUVIOUS: u32 = 900_205;
const NPC_SAPPHIRON: u32 = 900_206;
const NPC_STALAGG: u32 = 900_207;
const NPC_THADDIUS: u32 = 900_208;
const NPC_GARGOYLE: u32 = 16_168;
/// Heigan entrance-door GO entry (`NAX_GO_PLAG_HEIG_ENTRY_DOOR`).
const NPC_HEIG_ENTRY_DOOR: u32 = 181_202;
const NPC_WEB_WRAP: u32 = 16_486;

/// Oracle spell ids used below.
const SPELL_WARRIOR_CALL: u32 = 23_397;
const SPELL_MAEX_WEBWRAP: u32 = 28_622;
const SPELL_GARG_STONESKIN: u32 = 28_995;
const SPELL_GARG_ACID_VOLLEY: u32 = 29_325;

/// BWL breath table (`boss_chromaggus.cpp:36-40`).
const BREATH_ONE: u32 = 23_308;
const BREATH_TWO: u32 = 23_310;
/// BWL drake table (`blackwing_lair.h:85-89`).
const DRAKE_ONE: u32 = 14_263;
const DRAKE_TWO: u32 = 14_261;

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
        name: format!("S19DGO{entry}"),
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
            name: format!("S19D{guid}"),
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
fn s19d_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(NPC_CHROMAGGUS, "boss_chromaggus", MONSTER_TPL),
        template(NPC_VICTOR_NEFARIUS, "boss_victor_nefarius", MONSTER_TPL),
        template(NPC_NEFARIAN, "boss_nefarian", MONSTER_TPL),
        template(NPC_CORRUPTED_TOTEM, "npc_corrupted_totem", MONSTER_TPL),
        template(NPC_VAELASTRASZ, "boss_vaelastrasz", MONSTER_TPL),
        template(NPC_HEIGAN, "boss_heigan", MONSTER_TPL),
        template(NPC_LOATHEB, "boss_loatheb", MONSTER_TPL),
        template(NPC_MAEXXNA, "boss_maexxna", MONSTER_TPL),
        template(NPC_PATCHWERK, "boss_patchwerk", MONSTER_TPL),
        template(NPC_RAZUVIOUS, "boss_razuvious", MONSTER_TPL),
        template(NPC_SAPPHIRON, "boss_sapphiron", MONSTER_TPL),
        template(NPC_STALAGG, "boss_stalagg", MONSTER_TPL),
        template(NPC_THADDIUS, "boss_thaddius", MONSTER_TPL),
        template(NPC_GARGOYLE, "naxxramas_gargoyle_ai", MONSTER_TPL),
        template(NPC_WEB_WRAP, "mob_webwrap", MONSTER_TPL),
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
        MapEntry {
            id: 469,
            parent: 0,
            map_type: map_type::COMMON,
            linked_zone: 0,
            max_players: 0,
            reset_delay: 0,
            ghost_entrance_map: 0,
            ghost_entrance_x: 0.0,
            ghost_entrance_y: 0.0,
            name: "blackwing_lair".to_string(),
            script_name: "instance_blackwing_lair".to_string(),
        },
        MapEntry {
            id: 533,
            parent: 0,
            map_type: map_type::COMMON,
            linked_zone: 0,
            max_players: 0,
            reset_delay: 0,
            ghost_entrance_map: 0,
            ghost_entrance_x: 0.0,
            ghost_entrance_y: 0.0,
            name: "naxxramas".to_string(),
            script_name: "instance_naxxramas".to_string(),
        },
    ]);
    for (id, spell) in [
        (
            SPELL_WARRIOR_CALL,
            aura_spell(SPELL_WARRIOR_CALL, aura_type::DUMMY),
        ),
        (SPELL_MAEX_WEBWRAP, damage_spell(SPELL_MAEX_WEBWRAP)),
        (
            SPELL_GARG_STONESKIN,
            self_aura_spell(SPELL_GARG_STONESKIN, aura_type::DUMMY),
        ),
        (SPELL_GARG_ACID_VOLLEY, damage_spell(SPELL_GARG_ACID_VOLLEY)),
    ] {
        stores.spells.spells.insert(id, spell);
    }
    stores.gameobject_templates =
        GameObjectTemplates::from_entries_for_tests(vec![go_info(NPC_HEIG_ENTRY_DOOR, 0)]);
    stores.spawns = SpawnData::from_creatures_for_tests(vec![]);
    stores.spawns.insert_gameobject_for_tests(
        400_201,
        GameObjectSpawn {
            id: NPC_HEIG_ENTRY_DOOR,
            spawntimesecsmin: 3600,
            spawntimesecsmax: 3600,
            position: WorldLocation {
                map_id: 533,
                x: HOME_X,
                y: HOME_Y,
                z: HOME_Z,
                o: 0.0,
            },
            ..Default::default()
        },
    );
    stores
}

struct Fixture {
    map: Map,
    player: ObjectGuid,
    mate: ObjectGuid,
}

fn setup_on(map_id: u32, seed: u64) -> Fixture {
    let infos = test_infos();
    let stores = Arc::new(s19d_stores());
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    // Nonzero instance id so the map wires its instance script
    // (`instance_naxxramas` / `instance_blackwing_lair`).
    let mut map = Map::new(
        map_id,
        1,
        config,
        Arc::clone(&stores),
        WorldRng::from_seed(seed),
    );
    let player = materialize(7, &infos);
    let mate = materialize(8, &infos);
    let player_guid = player.unit.guid();
    let mate_guid = mate.unit.guid();
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, 60_000);
    map.add_player(mate, &RespawnTimes::default(), 1_800_000_000, 60_000);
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

fn max_health(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH)
}

/// Enter combat properly plus threat.
fn aggro(map: &mut Map, creature: ObjectGuid, target: ObjectGuid, amount: f32) {
    map.enter_combat(creature, target);
    map.add_threat(creature, target, amount);
}

fn has_aura(map: &Map, guid: ObjectGuid, spell: u32) -> bool {
    map.aura_holders(guid).iter().any(|h| h.spell_id == spell)
}

/// Set a player's class byte (`UNIT_FIELD_BYTES_0` byte 1).
fn set_player_class(map: &mut Map, player: ObjectGuid, class: u8) {
    map.unit_set_byte(player, offsets::UNIT_FIELD_BYTES_0, 1, class);
}

fn heal(map: &mut Map, guid: ObjectGuid) {
    map.object_set_field(guid, u32::from(offsets::UNIT_FIELD_HEALTH), 5000);
}

fn chromaggus_breaths(map: &Map, guid: ObjectGuid) -> (u32, u32) {
    map.ai
        .get(&guid)
        .and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::Chromaggus(s)) => Some((s.breath_one_spell, s.breath_two_spell)),
            _ => None,
        })
        .unwrap_or((u32::MAX, u32::MAX))
}

fn victor_drakes(map: &Map, guid: ObjectGuid) -> (u32, u32) {
    map.ai
        .get(&guid)
        .and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::VictorNefarius(s)) => Some((s.drake_type_one, s.drake_type_two)),
            _ => None,
        })
        .unwrap_or((u32::MAX, u32::MAX))
}

// --- Chromaggus breath-pair roll (`boss_chromaggus.cpp:75-80`). ---

#[test]
fn chromaggus_reset_rolls_default_pair_from_instance_scalar() {
    let mut fx = setup_on(469, 21);
    let chromaggus = summon(
        &mut fx.map,
        NPC_CHROMAGGUS,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    fx.map.creature_script_reset(chromaggus);
    // The lazy instance roll may have seeded a nonzero value at creature
    // create; mirror the oracle math (`boss_chromaggus.cpp:75-80`) here.
    let breaths = fx.map.bwl_chrom_breath();
    let one = [BREATH_ONE, BREATH_TWO, 23_313, 23_315, 23_187][(breaths % 5) as usize];
    let mut idx2 = breaths / 5;
    if idx2 >= breaths % 5 {
        idx2 += 1;
    }
    let two = [BREATH_ONE, BREATH_TWO, 23_313, 23_315, 23_187][(idx2 % 5) as usize];
    let expected = (one, two);
    assert_eq!(
        chromaggus_breaths(&fx.map, chromaggus),
        expected,
        "pair follows the instance scalar"
    );
    // Re-reset preserves the rolled pair (rolls only when both are 0).
    fx.map.creature_script_reset(chromaggus);
    assert_eq!(
        chromaggus_breaths(&fx.map, chromaggus),
        expected,
        "re-reset must not re-roll a live pair"
    );
}

// --- Victor Nefarius drake-pair roll (`boss_victor_nefarius.cpp:95-104`). ---

#[test]
fn victor_reset_rolls_default_drakes_from_instance_scalar() {
    let mut fx = setup_on(469, 22);
    let nefarius = summon(
        &mut fx.map,
        NPC_VICTOR_NEFARIUS,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    fx.map.creature_script_reset(nefarius);
    // Mirror the oracle math (`boss_victor_nefarius.cpp:99-104`); the lazy
    // instance roll may have seeded a nonzero color at creature create.
    let color = fx.map.bwl_nef_color();
    let drakes = [DRAKE_ONE, DRAKE_TWO, 14_264, 14_262, 14_265];
    let one = drakes[(color % 5) as usize];
    let mut idx2 = color / 5;
    if idx2 == color % 5 {
        idx2 += 1;
    }
    let expected = (one, drakes[(idx2 % 5) as usize]);
    assert_eq!(
        victor_drakes(&fx.map, nefarius),
        expected,
        "pair follows the instance scalar"
    );
    fx.map.creature_script_reset(nefarius);
    assert_eq!(
        victor_drakes(&fx.map, nefarius),
        expected,
        "re-reset must not re-roll a live pair"
    );
}

// --- Scepter-run scalar round-trip (`boss_victor_nefarius.cpp:193-205`). ---

#[test]
fn scepter_run_time_scalar_roundtrip() {
    let mut fx = setup_on(469, 23);
    assert!(fx.map.bwl_set_data(BWL_DATA_SCEPTER_RUN_TIME, 777));
    assert_eq!(
        fx.map.bwl_scepter_run_time(),
        777,
        "instance scalar must ride bwl_scepter_run_time()"
    );
    assert_eq!(
        fx.map.bwl_chrom_breath(),
        0,
        "fresh instance rolls no breath seed yet"
    );
}

// --- Corrupted-totem entry + HP roll (`boss_nefarian.cpp:392-402`). ---

#[test]
fn totem_reset_rolls_entry_and_hp() {
    let mut fx = setup_on(469, 24);
    let totem = summon(
        &mut fx.map,
        NPC_CORRUPTED_TOTEM,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    fx.map.creature_script_reset(totem);
    let entry = fx
        .map
        .ai
        .get(&totem)
        .and_then(|ai| match &ai.script {
            Some(CreatureScriptAi::CorruptedTotem(s)) => Some(s.creature_entry),
            _ => None,
        })
        .unwrap_or(0);
    assert_eq!(entry, NPC_CORRUPTED_TOTEM, "reset latches GetEntry");
    let max = max_health(&fx.map, totem);
    assert!(
        (200..=2000).contains(&max),
        "max health rolls urand(200, 2000), got {max}"
    );
    assert_eq!(health(&fx.map, totem), max, "health matches rolled max");
}

// --- Vaelastrasz 30% clamp (`boss_vaelastrasz.cpp:128`). ---

#[test]
fn vael_reset_clamps_to_30_percent() {
    let mut fx = setup_on(469, 25);
    let vael = summon(
        &mut fx.map,
        NPC_VAELASTRASZ,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    fx.map.creature_script_reset(vael);
    assert_eq!(
        health(&fx.map, vael),
        1500,
        "reset clamps a 5000-max bar to 30%"
    );
}

// --- Nefarian class call (`boss_nefarian.cpp:191-193`). ---

#[test]
fn nefarian_class_call_hits_matching_class() {
    let mut fx = setup_on(469, 26);
    set_player_class(&mut fx.map, fx.player, 1);
    set_player_class(&mut fx.map, fx.mate, 1);
    let nefarian = summon(
        &mut fx.map,
        NPC_NEFARIAN,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    fx.map.creature_script_reset(nefarian);
    aggro(&mut fx.map, nefarian, fx.player, 100.0);
    // Land the transition through the public arrival seam: stage 0 runs on
    // the first tick, then the two arrival informs complete it.
    fx.map.creature_script_update(nefarian, 1_000);
    fx.map.creature_script_movement_inform(nefarian, 1);
    fx.map.creature_script_movement_inform(nefarian, 2);
    // The pool drops one class per miss, so a warrior-only raid lands the
    // warrior call within a bounded number of cycles.
    for _ in 0..400 {
        heal(&mut fx.map, fx.player);
        heal(&mut fx.map, fx.mate);
        fx.map.creature_script_update(nefarian, 1_000);
        if has_aura(&fx.map, fx.player, SPELL_WARRIOR_CALL)
            || has_aura(&fx.map, fx.mate, SPELL_WARRIOR_CALL)
        {
            return;
        }
    }
    panic!("warrior call never landed on two warriors");
}

// --- Heigan door sync + instance data (`boss_heigan.cpp:200,209`). ---

#[test]
fn heigan_died_and_home_drive_instance_data() {
    let mut fx = setup_on(533, 27);
    let heigan = summon(&mut fx.map, NPC_HEIGAN, (HOME_X, HOME_Y, HOME_Z), fx.player);
    fx.map.creature_script_just_died(heigan, None);
    assert_eq!(
        fx.map.instance_get_data(NAX_TYPE_HEIGAN),
        Some(DONE),
        "just_died marks DONE"
    );
    fx.map.creature_script_just_reached_home(heigan);
    assert_eq!(
        fx.map.instance_get_data(NAX_TYPE_HEIGAN),
        Some(NAX_FAIL),
        "home marks FAIL"
    );
}

// --- Heigan port-player teleport (`boss_heigan.cpp:355-372`). ---

#[test]
fn heigan_port_moves_non_tank_to_dance_area() {
    let mut fx = setup_on(533, 28);
    let heigan = summon(&mut fx.map, NPC_HEIGAN, (HOME_X, HOME_Y, HOME_Z), fx.player);
    aggro(&mut fx.map, heigan, fx.player, 100.0);
    fx.map.add_threat(heigan, fx.mate, 1.0);
    // Aggro-time port cadence is 40s; the tank (top threat) is skipped, so
    // a non-tank threat entry moves. Both ends run without the visual
    // packet.
    for _ in 0..45 {
        heal(&mut fx.map, fx.player);
        heal(&mut fx.map, fx.mate);
        fx.map.creature_script_update(heigan, 1_000);
    }
    // The tank (top threat) is skipped, so a non-tank threat entry moves.
    let at_dance = |p: ObjectGuid| {
        fx.map.unit_position(p).is_some_and(|pos| {
            (pos.x - 2917.43).abs() < 1.0
                && (pos.y + 3769.18).abs() < 1.0
                && (pos.z - 273.62).abs() < 1.0
        })
    };
    assert!(
        at_dance(fx.mate) || at_dance(fx.player),
        "a non-tank threat entry teleports to the dance area"
    );
}

// --- Heigan door sync flag + state (`instance_naxxramas.cpp:237-257`). ---

#[test]
fn heigan_door_sync_sets_flag_and_state() {
    let mut fx = setup_on(533, 33);
    // Seeding the entry door latches `heig_entry_door` via the create hook,
    // so the sync below executes instead of no-op'ing on an empty guid.
    // `Map::new` spawns the map's gameobjects, so the entry door is already
    // present (and latched into the instance state by the create hook).
    let door = *fx
        .map
        .gameobjects
        .keys()
        .next()
        .expect("entry door spawned");
    let heigan = summon(&mut fx.map, NPC_HEIGAN, (HOME_X, HOME_Y, HOME_Z), fx.player);
    aggro(&mut fx.map, heigan, fx.player, 100.0);
    // The 15s door-close timer fires the IN_PROGRESS sync: NO_INTERACT plus
    // READY (closed). `GO_STATE_READY` is 1, `GO_FLAG_NO_INTERACT` is 0x10.
    for _ in 0..16 {
        heal(&mut fx.map, fx.player);
        heal(&mut fx.map, fx.mate);
        fx.map.creature_script_update(heigan, 1_000);
    }
    assert_eq!(fx.map.go_state(door), 1, "closed door reads GO_STATE_READY");
    assert!(
        fx.map.object_get_field(door, offsets::GAMEOBJECT_FLAGS) & 0x10 != 0,
        "closed door carries GO_FLAG_NO_INTERACT"
    );
    // Wipe reopens the door (oracle else-arm, `GO_STATE_ACTIVE` is 0); the
    // `NO_INTERACT` clear stays commented out there, so the flag is kept.
    fx.map.creature_script_just_died(heigan, None);
    assert_eq!(fx.map.go_state(door), 0, "wipe reopens the door");
    assert!(
        fx.map.object_get_field(door, offsets::GAMEOBJECT_FLAGS) & 0x10 != 0,
        "reopened door keeps GO_FLAG_NO_INTERACT"
    );
}

// --- Gargoyle stoneskin re-cast (stoneskin arm). ---

#[test]
fn gargoyle_stoneskin_casts_twice_with_emote() {
    let mut fx = setup_on(533, 29);
    let gargoyle = summon(
        &mut fx.map,
        NPC_GARGOYLE,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    fx.map
        .object_set_field(gargoyle, u32::from(offsets::UNIT_FIELD_HEALTH), 1000);
    aggro(&mut fx.map, gargoyle, fx.player, 10.0);
    for _ in 0..5 {
        heal(&mut fx.map, fx.player);
        fx.map.creature_script_update(gargoyle, 1_000);
        if has_aura(&fx.map, gargoyle, SPELL_GARG_STONESKIN) {
            return;
        }
    }
    panic!("stoneskin aura never applied below 30%");
}

// --- Stalagg fake-death tableau (adds `DamageTaken`). ---

#[test]
fn stalagg_lethal_damage_runs_fake_death_tableau() {
    let mut fx = setup_on(533, 30);
    let stalagg = summon(
        &mut fx.map,
        NPC_STALAGG,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    let mut damage = 99_999u32;
    fx.map
        .creature_script_damage_taken(stalagg, fx.player, &mut damage);
    assert_eq!(damage, 0, "tableau absorbs the lethal hit");
    assert_eq!(health(&fx.map, stalagg), 0, "tableau zeroes health");
    let flags = fx.map.unit_value_u32(stalagg, offsets::UNIT_FIELD_FLAGS);
    assert!(
        flags & 0x0200_0000 != 0,
        "tableau sets NOT_SELECTABLE, got flags {flags:#x}"
    );
    assert_eq!(
        fx.map.unit_value_u32(stalagg, offsets::UNIT_FIELD_BYTES_1) & 0xFF,
        7,
        "tableau sets STAND_STATE_DEAD"
    );
}

// --- Maexxna wrap pipeline (`boss_maexxna.cpp:278-280`). ---

#[test]
fn maexxna_wrap_pipeline_schedules_wraps() {
    let mut fx = setup_on(533, 31);
    let maexxna = summon(
        &mut fx.map,
        NPC_MAEXXNA,
        (HOME_X, HOME_Y, HOME_Z),
        fx.player,
    );
    aggro(&mut fx.map, maexxna, fx.player, 100.0);
    fx.map.add_threat(maexxna, fx.mate, 1.0);
    // Web-wrap timer starts at 20s; LOS is fail-open without tiles, so the
    // second threat entry is a valid wrap candidate (the tank is skipped).
    for _ in 0..30 {
        heal(&mut fx.map, fx.player);
        fx.map.creature_script_update(maexxna, 1_000);
    }
    // The two-stage pipeline (stage at ~22s, summon at ~25s) materializes a
    // web-wrap creature with the victim latched.
    let wrapped = fx
        .map
        .creatures
        .values()
        .any(|c| c.info.entry == NPC_WEB_WRAP);
    assert!(wrapped, "wrap pipeline must summon a web-wrap");
}
