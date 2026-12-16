//! Failing-first live regressions:
//! JEF-207 (Hammer of Justice rank 4 stun must land on a hostile dummy)
//! and JEF-209 (Fire Shield must land on the grouped ally, not the
//! caster). Same shape over the wire (`SPELL_GO` bound, no aura observed),
//! discriminated server-side here: 207 asserts the holder on a creature
//! victim, 209 asserts the holder on the grouped player victim.
//!
//! Env-gated like the other live suites (bench world+characters DBs,
//! `MANGOS_DBC_DIR`); read-only against the DBs (mana set in memory only).
//! Fixture casters are the campaign characters themselves (Camppaladin
//! `900018` for `HoJ`, Campwarlock `900023` + Campwarrior `900015` for Fire
//! Shield), relocated in-memory to the campaign arena; nothing persists.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mangos_db::DbActor;
use mangos_db::character_load::load_character;
use mangos_dbc::{DbcFile, FieldValue, formats};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player};
use mangos_guid::ObjectGuid;
use mangos_map::spells::{CastOptions, CastOutcome, CastTarget};
use mangos_map::{Map, MapConfig, WorldRng, WorldStores};
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_world_data::creature_template::{TemplateValidation, load_creature_templates};
use mangos_world_data::gameobject_template::{GameObjectValidation, load_gameobject_templates};
use mangos_world_data::item_prototype::load_item_prototypes_lite;
use mangos_world_data::load_report::LoadReport;
use mangos_world_data::player_info::{RaceClassDbc, RaceDbc, load_player_infos};
use mangos_world_data::spawn_support::{
    RespawnTimes, load_class_level_stats, load_creature_addons, load_display_info_addons,
    load_equipment_templates,
};
use mangos_world_data::spawns::{SpawnData, load_map_ids};
use mangos_world_data::spell_template::load_spell_templates;
use mangos_world_data::waypoints::load_waypoints;

const HOJ_R4: u32 = 10308; // MOD_STUN, explicit enemy target (JEF-207)
const FIRE_SHIELD_R1: u32 = 2947; // DAMAGE_SHIELD, explicit party target (JEF-209)
const CAMP_PALADIN: u32 = 900_018;
const CAMP_WARLOCK: u32 = 900_023;
const CAMP_WARRIOR: u32 = 900_015;
// Campaign arena (spell_campaign.py CASTER_POS), map 0.
const ARENA_X: f32 = -6295.0;
const ARENA_Y: f32 = 315.0;
const ARENA_Z: f32 = 377.5;

fn uint(row: &[FieldValue], idx: usize) -> u32 {
    match row.get(idx) {
        Some(FieldValue::UInt(v)) => *v,
        other => panic!("field {idx}: expected UInt, got {other:?}"),
    }
}

fn race_class_dbc(dir: &Path) -> RaceClassDbc {
    let mut dbc = RaceClassDbc::default();
    let bytes = std::fs::read(dir.join(formats::CHR_RACES.file)).expect("ChrRaces.dbc");
    let store = DbcFile::parse(&bytes, formats::CHR_RACES.fmt)
        .expect("parse")
        .produce(formats::CHR_RACES.fmt)
        .expect("produce");
    for row in store.rows() {
        dbc.races.insert(
            uint(row, 0),
            RaceDbc {
                faction_id: uint(row, 2),
                model_m: uint(row, 3),
                model_f: uint(row, 4),
                res_sickness_spell_id: uint(row, 9),
                team_id: uint(row, 5),
            },
        );
    }
    let bytes = std::fs::read(dir.join(formats::CHR_CLASSES.file)).expect("ChrClasses.dbc");
    let store = DbcFile::parse(&bytes, formats::CHR_CLASSES.fmt)
        .expect("parse")
        .produce(formats::CHR_CLASSES.fmt)
        .expect("produce");
    for row in store.rows() {
        dbc.classes.insert(uint(row, 0));
        dbc.class_power.insert(uint(row, 0), uint(row, 1));
    }
    dbc
}

fn live_options() -> (String, String, PathBuf) {
    (
        std::env::var("TEST_MYSQL_URL_WORLD").expect("TEST_MYSQL_URL_WORLD"),
        std::env::var("TEST_MYSQL_URL_CHARACTERS").expect("TEST_MYSQL_URL_CHARACTERS"),
        std::env::var_os("MANGOS_DBC_DIR")
            .expect("MANGOS_DBC_DIR")
            .into(),
    )
}

#[allow(clippy::too_many_lines)] // one WorldStores literal, mirrors live_spells.rs
fn load_stores(world_url: &str) -> Arc<WorldStores> {
    let world = DbActor::spawn("test-world", world_url).expect("world");
    let stores = world
        .call(move |conn| {
            let (creature_templates, _) =
                load_creature_templates(conn, 10, &TemplateValidation::default())?;
            let (gameobject_templates, _) =
                load_gameobject_templates(conn, 10, &GameObjectValidation::default())?;
            let map_ids = load_map_ids(conn)?;
            let mut spawns = SpawnData::new();
            spawns.load_creatures(conn, 10, &creature_templates, Some(&map_ids), false)?;
            spawns.load_gameobjects(
                conn,
                10,
                &gameobject_templates,
                Some(&map_ids),
                None,
                false,
            )?;
            let (creature_addons, _) = load_creature_addons(conn, 10, None, None, None)?;
            let (equipment, _) = load_equipment_templates(conn, 10, None)?;
            let (cls, _) = load_class_level_stats(conn)?;
            let (display_addons, _) = load_display_info_addons(conn, 5875, None, None)?;
            let (player_infos, _) = load_player_infos(conn, 60, None, Some(&map_ids), None)?;
            let items = load_item_prototypes_lite(conn, 10)?;
            let mut report = LoadReport::default();
            let waypoints = load_waypoints(conn, &mut report)?;
            let mut spell_report = LoadReport::default();
            let spell_entries = load_spell_templates(conn, 5875, &mut spell_report)?;
            let proc_events = mangos_world_data::proc_events::load_spell_proc_events(conn, 5875)?;
            Ok(WorldStores {
                creature_templates,
                gameobject_templates,
                spawns,
                creature_addons,
                equipment,
                cls,
                display_addons,
                player_infos,
                items,
                item_prototypes: mangos_world_data::item_prototype::ItemPrototypes::default(),
                factions: mangos_world_data::reputations::load_factions(conn)?,
                reputation_kills: mangos_world_data::reputations::ReputationKillStores::default(),
                gossip: mangos_world_data::gossip_menus::GossipStores::default(),
                areas: mangos_world_data::areas::AreaStore::default(),
                exploration_base_xp: mangos_world_data::exploration::ExplorationBaseXp::default(),
                pets: mangos_world_data::pet_data::PetStores::default(),
                next_pet_number: std::sync::atomic::AtomicU32::new(1),
                next_item_guid: std::sync::atomic::AtomicU32::new(1),
                vendor_items: mangos_world_data::vendor_items::VendorItemStores::default(),
                durability: mangos_world_data::durability::DurabilityTables::default(),
                bank_bag_slot_prices: Vec::new(),
                stable_slot_prices: Vec::new(),
                trainer_spells: mangos_world_data::trainer_spells::TrainerStores::default(),
                taxi: mangos_world_data::taxi::TaxiStore::default(),
                script_waypoints: mangos_world_data::script_waypoints::ScriptWaypointStore::default(
                ),
                game_events: mangos_world_data::game_events::GameEvents::default(),
                loot: mangos_world_data::loot::LootStores::default(),
                locks: mangos_world_data::locks::LockStore::default(),
                fishing_base_skills: mangos_world_data::fishing::FishingBaseSkills::default(),
                world_map_areas: mangos_world_data::world_map_area::WorldMapAreas::default(),
                wmo_areas: mangos_world_data::wmo_area::WmoAreaStore::default(),
                spell_icons: mangos_world_data::spell_icons::SpellIcons::default(),
                creature_locales: std::collections::HashMap::new(),
                gameobject_locales: std::collections::HashMap::new(),
                item_locales: std::collections::HashMap::new(),
                weather_chances: mangos_world_data::weather::WeatherChanceStore::default(),
                waypoints,
                spells: mangos_spells::SpellStore {
                    spells: spell_entries,
                    skill_line_abilities: Vec::new(),
                    spell_chains: std::collections::HashMap::new(),
                    talents: std::collections::HashMap::new(),
                    talent_tabs: std::collections::HashMap::new(),
                    talent_spell_pos: std::collections::HashMap::new(),
                    proc_events,
                    cones: std::collections::HashMap::new(),
                    threats: std::collections::HashMap::new(),
                    spell_group_members: std::collections::HashMap::new(),
                    spell_group_membership: std::collections::HashMap::new(),
                    spell_group_stack: std::collections::HashMap::new(),
                    tables: mangos_spells::load_spell_dbc_tables(std::path::Path::new(
                        &std::env::var("MANGOS_DBC_DIR").expect("MANGOS_DBC_DIR"),
                    ))
                    .expect("spell dbc tables"),
                },
                spell_target_positions:
                    mangos_world_data::spell_target_position::SpellTargetPositions::default(),
                spell_script_targets:
                    mangos_world_data::spell_script_target::SpellScriptTargets::default(),
                creature_spells: mangos_world_data::creature_spells::CreatureSpellsMap::new(),
                scripts: mangos_scripts_engine::ScriptStores::default(),
                display_scales: HashMap::new(),
                model_data: HashMap::new(),
                shapeshift_forms: HashMap::new(),
                skills: mangos_world_data::skill_info::SkillDbc::default(),
                chat_channels: mangos_world_data::chat_channels::ChatChannelDbc::default(),
                auction_houses: mangos_world_data::auction_house::AuctionHouseDbc::default(),
                maps: mangos_world_data::map_template::MapStore::default(),
                safe_locs: mangos_world_data::battlegrounds::SafeLocStore::default(),
                battlegrounds: mangos_world_data::battlegrounds::BattlegroundTemplates::default(),
                battlemasters: mangos_world_data::battlegrounds::BattleMasters::default(),
                battle_event_indexes: mangos_world_data::battlegrounds::BattleEventIndexes::default(
                ),
                graveyard_links: mangos_world_data::battlegrounds::GraveyardLinks::default(),
                bg_entrances: mangos_world_data::battlegrounds::BattlegroundEntrances::default(),
                area_triggers: mangos_world_data::area_trigger::AreaTriggerStore::default(),
                quests: mangos_world_data::quest_template::QuestTemplatesLite::default(),
                quest_templates: mangos_world_data::quest_template::QuestTemplates::default(),
                quest_relations: mangos_world_data::quest_template::QuestRelations::default(),
                tavern_triggers: std::collections::HashSet::new(),
            })
        })
        .expect("stores");
    Arc::new(stores)
}

fn materialize_guid(chars_url: &str, stores: &WorldStores, guid: u32) -> Player {
    let chars = DbActor::spawn("test-chars", chars_url).expect("chars");
    let load = chars
        .call(move |conn| load_character(conn, guid))
        .expect("load")
        .unwrap_or_else(|| panic!("fixture {guid} missing"));
    let dir: PathBuf = std::env::var_os("MANGOS_DBC_DIR")
        .expect("MANGOS_DBC_DIR")
        .into();
    let dbc = race_class_dbc(&dir);
    let inputs = MaterializeInputs {
        infos: &stores.player_infos,
        race: dbc.races.get(&1),
        power_type: 1,
        display_scale: 1.0,
        model: None,
        saved_map_known: true,
        saved_map_is_instance: false,
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: mangos_entities::player::RestRates::default(),
        skills: None,
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(load, &inputs).expect("materialize")
}

fn campaign_cast() -> CastOptions {
    // Real-cast shape (non-triggered, like the campaign wire casts),
    // minus the spellbook gate (fixtures do not know every rank).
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

fn move_to_arena(map: &mut Map, guid: ObjectGuid, dx: f32, dy: f32, respawns: &RespawnTimes) {
    let mut info = map
        .player_mut(guid)
        .expect("player")
        .unit
        .world
        .movement_info;
    info.pos = Position::new(ARENA_X + dx, ARENA_Y + dy, ARENA_Z, 0.0);
    map.relocate_from_client(guid, info, respawns);
    let _ = map.drain_events();
}

fn holder_ids(map: &Map, guid: ObjectGuid) -> Vec<u32> {
    map.aura_holders(guid).iter().map(|h| h.spell_id).collect()
}

/// JEF-207: Hammer of Justice rank 4 (explicit enemy target) must leave
/// its stun holder on the hostile dummy. Campaign shape: real
/// (non-triggered) cast, three attempts with the 60 s category cooldown
/// ticked out between them (a 4% equal-level miss is 1/15625 across
/// three, so a triple absence is a deterministic apply gap, not a roll).
#[test]
#[ignore = "requires bench world+characters DBs, MANGOS_DBC_DIR"]
fn hoj_r4_stun_lands_on_hostile_dummy() {
    let (world_url, chars_url, _) = live_options();
    let stores = load_stores(&world_url);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(11),
    );
    let respawns = RespawnTimes::default();
    let paladin = materialize_guid(&chars_url, &stores, CAMP_PALADIN);
    let caster = paladin.unit.guid();
    map.add_player(paladin, &respawns, 1_800_000_000, 1000);
    move_to_arena(&mut map, caster, 0.0, 0.0, &respawns);

    let mut now_ms = 1000u32;
    let mut tick = |map: &mut Map, n: u32| {
        for _ in 0..n {
            now_ms += 50;
            map.tick(50, now_ms, 1_800_000_000);
        }
    };
    // Let the visibility scan settle on the arena after the relocate.
    tick(&mut map, 20);
    let _ = map.drain_events();

    // Nearest live campaign dummy (705/707), mirroring the harness pool.
    let caster_pos = map.player(caster).expect("caster").unit.world.position();
    let dummy = {
        let visible = map.visible_to(caster).cloned().expect("visible");
        let mut best: Option<(ObjectGuid, f32)> = None;
        for g in &visible {
            let Some(c) = map.creature(*g) else { continue };
            // HoJ deals no damage, so the 100 hp campaign dummies qualify;
            // only the dead are skipped.
            if !matches!(c.info.entry, 705 | 707) || c.unit.health() == 0 {
                continue;
            }
            let p = c.unit.world.position();
            let d = ((p.x - caster_pos.x).powi(2) + (p.y - caster_pos.y).powi(2)).sqrt();
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((*g, d));
            }
        }
        if best.is_none() {
            let entries: Vec<u32> = visible
                .iter()
                .filter_map(|g| map.creature(*g).map(|c| c.info.entry))
                .collect();
            println!("DUMMY-SEARCH visible={} entries={entries:?}", visible.len());
        }
        best.map(|(g, _)| g).expect("a live 705/707 dummy")
    };
    // Equal-level hit rolls (live_spells Rend precedent): the stun is
    // binary magic, so a level gap would turn landing into a dice roll.
    let caster_level = map.player(caster).expect("caster").unit.level();
    map.creature_mut(dummy)
        .expect("dummy")
        .unit
        .values()
        .set_u32(offsets::UNIT_FIELD_LEVEL, caster_level);

    let mut outcome = CastOutcome::Failed(0);
    let mut latched = false;
    for attempt in 1..=3 {
        map.player_mut(caster)
            .expect("caster")
            .unit
            .set_power(0, 5000);
        outcome = map.cast_spell(caster, HOJ_R4, CastTarget::Unit(dummy), campaign_cast());
        // Stun lasts 6 s; poll past it the way the harness latches in
        // 8 s slices, so a late apply still verifies.
        for _ in 0..160 {
            tick(&mut map, 1);
            if holder_ids(&map, dummy).contains(&HOJ_R4) {
                latched = true;
                break;
            }
        }
        let _ = map.drain_events();
        println!(
            "HOJ attempt {attempt}: outcome={outcome:?} holders={:?}",
            holder_ids(&map, dummy)
        );
        if latched {
            break;
        }
        // Tick out the 60 s category cooldown before the next attempt.
        tick(&mut map, 1300);
    }
    assert_eq!(outcome, CastOutcome::Started, "HoJ cast must start");
    assert!(
        latched,
        "JEF-207: HoJ r4 stun holder missing on the dummy after 3 attempts"
    );
}

/// JEF-209: Fire Shield rank 1 (explicit party target) must leave its
/// holder on the grouped ally — never on the caster. The pushes the
/// explicit unit target when it shares the caster's group
/// (`TARGET_UNIT_PARTY`); the pre-fix arm collects the
/// caster only, so the aura lands on the wrong unit.
#[test]
#[ignore = "requires bench world+characters DBs, MANGOS_DBC_DIR"]
fn fire_shield_lands_on_grouped_ally() {
    let (world_url, chars_url, _) = live_options();
    let stores = load_stores(&world_url);
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(11),
    );
    let respawns = RespawnTimes::default();
    let warlock = materialize_guid(&chars_url, &stores, CAMP_WARLOCK);
    let caster = warlock.unit.guid();
    map.add_player(warlock, &respawns, 1_800_000_000, 1000);
    let warrior = materialize_guid(&chars_url, &stores, CAMP_WARRIOR);
    let ally = warrior.unit.guid();
    map.add_player(warrior, &respawns, 1_800_000_000, 1050);
    move_to_arena(&mut map, caster, 0.0, 0.0, &respawns);
    move_to_arena(&mut map, ally, 5.0, 0.0, &respawns);
    map.player_mut(caster).expect("caster").group_id = Some(7);
    map.player_mut(ally).expect("ally").group_id = Some(7);

    let mut now_ms = 1000u32;
    let mut tick = |map: &mut Map, n: u32| {
        for _ in 0..n {
            now_ms += 50;
            map.tick(50, now_ms, 1_800_000_000);
        }
    };

    map.player_mut(caster)
        .expect("caster")
        .unit
        .set_power(0, 5000);
    let outcome = map.cast_spell(
        caster,
        FIRE_SHIELD_R1,
        CastTarget::Unit(ally),
        campaign_cast(),
    );
    for _ in 0..80 {
        tick(&mut map, 1);
        if holder_ids(&map, ally).contains(&FIRE_SHIELD_R1) {
            break;
        }
    }
    let _ = map.drain_events();
    println!(
        "FIRESHIELD outcome={outcome:?} ally_holders={:?} caster_holders={:?}",
        holder_ids(&map, ally),
        holder_ids(&map, caster)
    );
    assert_eq!(outcome, CastOutcome::Started, "Fire Shield cast must start");
    assert!(
        holder_ids(&map, ally).contains(&FIRE_SHIELD_R1),
        "JEF-209: Fire Shield holder missing on the grouped ally"
    );
}
