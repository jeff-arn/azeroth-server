//! S19c kalimdor-zones/ZG-STV content: oracle-cited dispositions for the
//! JEF-280/JEF-282 `cai_kal_zones.rs` (45) and `cai_zg_stv.rs` (31)
//! marker family (`NEEDS-MAP-HELPER`).
//!
//! Loopback tests pin every implemented arm below through the public
//! script hooks (`creature_script_aggro/update/reset/just_died/...`).
//!
//! - Foulweald banner-burn Dest cast (`ashenvale.cpp:573-577`).
//! - Maws faction flip + bay-of-storms removal + world-text zone yell
//!   (`azshara.cpp:77-94,JustDied`).
//! - Solenor/artorius/seductress hunter gates
//!   (`silithus.cpp:305-311`, `winterspring.cpp` `Aggro`,
//!   `ungoro_crater.cpp:562-577`).
//! - Jaina aggro sound + teleport shed (`dustwallow_marsh.cpp`).
//! - Creeping-doom owner threat handoff (`silithus.cpp:484-492`).
//! - Larksbane crystal Delete (`silithus.cpp:866-871`).
//! - Anachronos abort delay, gate flips, army freeze, trigger-shed,
//!   fandral virtual item (`silithus.cpp` scene arms).
//! - Krug hunter-killer despawn (`silithus.cpp:2471-2472`).
//! - Precious/simone cross-AI start (`ungoro_crater.cpp:435-442`).
//! - Seductress victim kiss + bolt timers (`ungoro_crater.cpp`).
//! - Grenka summoned-loot clear (`thousand_needles.cpp:417`).
//! - Colossus hive-reward saved var (`silithus.cpp:594-619`).
//! - Unbagwa flag/faction restore (`stranglethorn_vale.cpp`).
//! - Arlokk doors + backstab opener
//!   (`boss_arlokk.cpp:JustReachedHome/JustDied,348-350`).
//! - Jindo threat copy (`boss_jindo.cpp:100`).
//! - Mandokir GM gate + decapitate range (`boss_mandokir.cpp:363-488`).
//! - Marli egg flips + spider sweep (`boss_marli.cpp:98-126`).
//! - Renataki ambush opener (`boss_renataki.cpp:89-91`).
//! - Axe-thrower disarmed gate (`zulgurub_trash.cpp:42-43`).
//! - Voodoo-pile mind-control flow (`zulgurub_trash.cpp:336-351`).
//! - Omen game-event stop (`boss_omen.cpp:19-20`).

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow};
use mangos_entities::player::{MaterializeInputs, Player, RestRates};
use mangos_entities::unit::UnitVisibility;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_scripts_engine::BroadcastText;
use mangos_spells::defines::{aura as aura_type, effect, target as tgt};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::game_events::{GameEventData, GameEvents};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::map_template::{MapEntry, MapStore, map_type};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::reputations::FactionTemplateEntry;
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};
use mangos_world_data::spawns::{CreatureSpawn, WorldLocation};

use crate::map::MapEvent;
use crate::state::TEMPFACTION_RESTORE_RESPAWN;
use crate::stores::WorldStores;
use crate::{Map, MapConfig, WorldRng};

/// Player-side faction template.
const PLAYER_TPL: u32 = 1;
/// Hostile creature faction template.
const MONSTER_TPL: u32 = 100;

/// Oracle NPC entries used below.
const NPC_FOULWEALD: u32 = 1_234;
const NPC_MAWS: u32 = 1_235;
const NPC_SOLENOR: u32 = 14_530;
const NPC_CLEANER: u32 = 14_503;
const NPC_ARTORIUS: u32 = 14_531;
const NPC_CREEPING_DOOM: u32 = 14_350;
const NPC_LARKSBANE: u32 = 15_000;
const NPC_ANACHRONOS: u32 = 15_381;
const NPC_KRUG: u32 = 14_000;
const NPC_HUNTER_KILLER: u32 = 15_620;
const NPC_PRECIOUS: u32 = 14_538;
const NPC_SEDUCTRESS: u32 = 14_537;
const NPC_JAINA: u32 = 4_962;
const NPC_JINDO: u32 = 11_385;
const NPC_COLOSSUS_ZORA: u32 = 15_740;
const NPC_GRENKA: u32 = 4_490;
const NPC_GRENKA_HARPY: u32 = 4_100;
const NPC_UNBAGWA: u32 = 9_800;
const NPC_GORILLA: u32 = 1_511;
const NPC_KONDA: u32 = 1_516;
const NPC_MOKK: u32 = 1_514;
const NPC_ARLOKK: u32 = 14_565;
const NPC_MANDOKIR: u32 = 11_382;
const NPC_MARLI: u32 = 14_559;
const NPC_SHADE_OF_JINDO: u32 = 14_986;
const NPC_SPAWN_OF_MARLI: u32 = 15_041;
const NPC_RENATAKI: u32 = 14_560;
const NPC_AXETHROWER: u32 = 11_340;
const NPC_VOODOO_PILE: u32 = 14_873;
const NPC_OMEN: u32 = 15_467;
const GO_AQ_BARRIER: u32 = 176_146;
const GO_AQ_ROOTS: u32 = 176_147;
const GO_AQ_RUNES: u32 = 176_148;
const GO_MERITHRA_WAKE: u32 = 180_604;
const NPC_ANACHRONOS_MERITHRA: u32 = 15_378;
const NPC_ANACHRONOS_CAELESTRASZ: u32 = 15_379;
const NPC_ANACHRONOS_ARYGOS: u32 = 15_380;
const NPC_ANACHRONOS_FANDRAL: u32 = 15_382;
const NPC_ANACHRONOS_TRIGGER: u32 = 15_454;
const NPC_ANACHRONOS_KALDOREI: u32 = 15_423;
const NPC_ANACHRONOS_WASP: u32 = 15_414;
const NPC_ANACHRONOS_DRONE: u32 = 15_421;
const NPC_ANACHRONOS_TANK: u32 = 15_422;
const NPC_ANACHRONOS_CONQUEROR: u32 = 15_424;
const ITEM_SCEPTER_OF_THE_SHATTERING: u32 = 20_738;
const SPELL_DECAPITATE: u32 = 24_315;

/// Oracle gameobject entries used below.
const GO_KARANG_BANNER: u32 = 178_205;
const GO_BAY_OF_STORMS: u32 = 180_670;
const GO_GLYPHED_CRYSTAL: u32 = 180_514;
const GO_ARLOKK_FORCE_FIELD: u32 = 180_497;
const GO_MARLI_EGG: u32 = 179_985;

/// Oracle spell ids used below.
const SPELL_BANNER_BURN: u32 = 20_786;
const SPELL_KISS: u32 = 23_205;
const SPELL_CHAIN_LIGHTNING: u32 = 23_206;
const SPELL_JAINA_TELEPORT: u32 = 20_682;
const SPELL_AMBUSH_RENATAKI: u32 = 24_337;
const SPELL_BACKSTAB_ARLOKK: u32 = 15_582;
const SPELL_AXE_FLURRY: u32 = 24_018;
const SPELL_WILL_OF_HAKKAR: u32 = 24_178;
const SPELL_OMEN_MOONLIGHT: u32 = 26_392;

/// Broadcast-text rows used below.
const TEXT_MAWS_EMOTE: i32 = 11_160;
const TEXT_SAY: i32 = 8_398;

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

fn go_info(entry: u32, go_type: u32) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type,
        display_id: 100,
        name: format!("S19CGO{entry}"),
        script_name: String::new(),
        flags: 0,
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

const HOME_X: f32 = -8948.0;
const HOME_Y: f32 = -130.0;
const HOME_Z: f32 = 83.5;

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

fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S19C{guid}"),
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
fn s19c_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        template(NPC_FOULWEALD, "npc_enraged_foulweald", MONSTER_TPL),
        template(NPC_MAWS, "mob_maws", MONSTER_TPL),
        template(NPC_SOLENOR, "npc_solenor", MONSTER_TPL),
        template(NPC_CLEANER, "", MONSTER_TPL),
        template(NPC_ARTORIUS, "npc_artorius", MONSTER_TPL),
        template(NPC_CREEPING_DOOM, "npc_creeping_doom", MONSTER_TPL),
        template(NPC_LARKSBANE, "npc_Geologist_Larksbane", MONSTER_TPL),
        template(NPC_ANACHRONOS, "npc_anachronos_the_ancient", MONSTER_TPL),
        template(NPC_ANACHRONOS_MERITHRA, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_CAELESTRASZ, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_ARYGOS, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_FANDRAL, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_TRIGGER, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_KALDOREI, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_WASP, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_DRONE, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_TANK, "", MONSTER_TPL),
        template(NPC_ANACHRONOS_CONQUEROR, "", MONSTER_TPL),
        template(NPC_KRUG, "npc_Krug_SkullSplit", MONSTER_TPL),
        template(NPC_HUNTER_KILLER, "mob_HiveRegal_HunterKiller", MONSTER_TPL),
        template(NPC_PRECIOUS, "npc_precious_the_devourer", MONSTER_TPL),
        template(NPC_SEDUCTRESS, "npc_simone_seductress", MONSTER_TPL),
        template(NPC_JAINA, "npc_lady_jaina_proudmoore", MONSTER_TPL),
        template(NPC_JINDO, "boss_jindo", MONSTER_TPL),
        template(NPC_COLOSSUS_ZORA, "npc_colossus", MONSTER_TPL),
        template(NPC_GRENKA, "npc_grenka_bloodscreech", MONSTER_TPL),
        template(NPC_GRENKA_HARPY, "", MONSTER_TPL),
        template(NPC_UNBAGWA, "npc_witch_doctor_unbagwa", MONSTER_TPL),
        template(NPC_GORILLA, "", MONSTER_TPL),
        template(NPC_KONDA, "", MONSTER_TPL),
        template(NPC_MOKK, "", MONSTER_TPL),
        template(NPC_ARLOKK, "boss_arlokk", MONSTER_TPL),
        template(NPC_MANDOKIR, "boss_mandokir", MONSTER_TPL),
        template(NPC_MARLI, "boss_marli", MONSTER_TPL),
        template(NPC_SHADE_OF_JINDO, "mob_shade_of_jindo", MONSTER_TPL),
        template(NPC_SPAWN_OF_MARLI, "", MONSTER_TPL),
        template(NPC_RENATAKI, "boss_renataki", MONSTER_TPL),
        template(NPC_AXETHROWER, "npc_gurubashi_axethrower", MONSTER_TPL),
        template(NPC_VOODOO_PILE, "npc_jinxed_voodoo_pile", MONSTER_TPL),
        template(NPC_OMEN, "boss_omen", MONSTER_TPL),
    ]);
    stores.factions.set_templates(vec![
        faction_tpl(PLAYER_TPL, 0x1, 0, 0),
        faction_tpl(MONSTER_TPL, 0x2, 0, 0x1),
        faction_tpl(14, 0x4, 0, 0x1),
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    // Omen minions event (43): staged so the remove-from-world
    // stop half has a real row to clear.
    stores.game_events = GameEvents::from_fixtures_for_tests(
        vec![(
            43u16,
            GameEventData {
                length_min: 1,
                ..Default::default()
            },
        )],
        vec![],
        vec![],
    );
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
        (SPELL_BANNER_BURN, damage_spell(SPELL_BANNER_BURN)),
        (SPELL_KISS, aura_spell(SPELL_KISS, aura_type::DUMMY)),
        (
            SPELL_CHAIN_LIGHTNING,
            aura_spell(SPELL_CHAIN_LIGHTNING, aura_type::DUMMY),
        ),
        (
            SPELL_JAINA_TELEPORT,
            self_aura_spell(SPELL_JAINA_TELEPORT, aura_type::DUMMY),
        ),
        (
            SPELL_AMBUSH_RENATAKI,
            aura_spell(SPELL_AMBUSH_RENATAKI, aura_type::DUMMY),
        ),
        (
            SPELL_BACKSTAB_ARLOKK,
            aura_spell(SPELL_BACKSTAB_ARLOKK, aura_type::DUMMY),
        ),
        (SPELL_AXE_FLURRY, damage_spell(SPELL_AXE_FLURRY)),
        (
            SPELL_WILL_OF_HAKKAR,
            aura_spell(SPELL_WILL_OF_HAKKAR, aura_type::DUMMY),
        ),
        (
            SPELL_OMEN_MOONLIGHT,
            self_aura_spell(SPELL_OMEN_MOONLIGHT, aura_type::DUMMY),
        ),
        (SPELL_DECAPITATE, damage_spell(SPELL_DECAPITATE)),
    ] {
        stores.spells.spells.insert(id, spell);
    }
    stores.scripts.broadcast_texts.insert(
        TEXT_MAWS_EMOTE as u32,
        BroadcastText {
            entry: TEXT_MAWS_EMOTE as u32,
            male_text: "The beast returns".to_string(),
            female_text: "The beast returns".to_string(),
            chat_type: 0,
            sound_id: 0,
            language_id: 0,
            emote_ids: [0; 3],
            emote_delays: [0; 3],
        },
    );
    stores.scripts.broadcast_texts.insert(
        TEXT_SAY as u32,
        BroadcastText {
            entry: TEXT_SAY as u32,
            male_text: "Banner!".to_string(),
            female_text: "Banner!".to_string(),
            chat_type: 0,
            sound_id: 0,
            language_id: 0,
            emote_ids: [0; 3],
            emote_delays: [0; 3],
        },
    );
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(vec![
        go_info(GO_KARANG_BANNER, 0),
        go_info(GO_BAY_OF_STORMS, 0),
        go_info(GO_GLYPHED_CRYSTAL, 0),
        go_info(GO_ARLOKK_FORCE_FIELD, 0),
        go_info(GO_MARLI_EGG, 0),
        go_info(GO_AQ_BARRIER, 0),
        go_info(GO_AQ_ROOTS, 0),
        go_info(GO_AQ_RUNES, 0),
        go_info(GO_MERITHRA_WAKE, 0),
    ]);
    for (low, entry, z) in [
        (2001u32, NPC_ANACHRONOS, HOME_Z),
        (2002, NPC_KRUG, HOME_Z),
        (2003, NPC_UNBAGWA, HOME_Z),
        (2004, NPC_MARLI, HOME_Z),
        (2005, NPC_MANDOKIR, HOME_Z),
        (2006, NPC_ARLOKK, HOME_Z),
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
    let stores = Arc::new(s19c_stores());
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

/// Set a player's class byte (`UNIT_FIELD_BYTES_0` byte 1), the same
/// byte the oracle `GetClass` returns.
fn set_player_class(map: &mut Map, player: ObjectGuid, class: u8) {
    map.unit_set_byte(player, offsets::UNIT_FIELD_BYTES_0, 1, class);
}

fn packet_to(map: &Map, to: ObjectGuid) -> bool {
    map.events
        .iter()
        .any(|e| matches!(e, MapEvent::Packet { to: dest, .. } if *dest == to))
}

// --- Foulweald banner burn: Dest cast + say (`ashenvale.cpp:573-577`). ---

#[test]
fn foulweald_banner_burn_casts_at_banner() {
    let mut fx = setup(1);
    let foulweald = summon(
        &mut fx.map,
        NPC_FOULWEALD,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let banner = fx
        .map
        .summon_gameobject(
            foulweald,
            GO_KARANG_BANNER,
            Position::new(HOME_X + 1.0, HOME_Y, HOME_Z, 0.0),
            [0.0, 0.0, 0.0, 1.0],
            0,
            false,
        )
        .expect("banner");
    fx.map.creature_script_movement_inform(foulweald, 2);
    // The say below the cast emits a chat packet to the nearby player.
    assert!(
        packet_to(&fx.map, fx.player),
        "banner-burn arm must emit the say packet"
    );
    assert!(
        fx.map.gameobjects.contains_key(&banner),
        "the banner itself is untouched"
    );
}

// --- Maws faction flip + bay removal + zone-yell (`azshara.cpp`). ---

#[test]
fn maws_movement_fourteen_flips_faction() {
    let mut fx = setup(2);
    let maws = summon(
        &mut fx.map,
        NPC_MAWS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_movement_inform(maws, 14);
    assert_eq!(
        fx.map.unit_faction_template_id(maws),
        14,
        "point 14 sets the monster faction"
    );
    assert_eq!(
        fx.map.temp_faction_flags_of(maws),
        TEMPFACTION_RESTORE_RESPAWN,
        "restore-respawn is staged"
    );
}

#[test]
fn maws_just_died_clears_bay_and_yells() {
    let mut fx = setup(3);
    let maws = summon(
        &mut fx.map,
        NPC_MAWS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let bay = fx
        .map
        .summon_gameobject(
            maws,
            GO_BAY_OF_STORMS,
            Position::new(HOME_X, HOME_Y, HOME_Z, 0.0),
            [0.0, 0.0, 0.0, 1.0],
            0,
            false,
        )
        .expect("bay");
    fx.map.creature_script_just_died(maws, None);
    assert!(
        !fx.map.gameobjects.contains_key(&bay),
        "bay of storms is removed"
    );
    assert!(
        packet_to(&fx.map, fx.player),
        "the beast-returns emote must zone-yell"
    );
}

// --- Solenor/artorius/seductress hunter gates. ---

#[test]
fn solenor_hunter_accepted_non_hunter_despawned() {
    let mut fx = setup(4);
    set_player_class(&mut fx.map, fx.player, 3);
    let solenor = summon(
        &mut fx.map,
        NPC_SOLENOR,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_aggro(solenor, fx.player);
    assert!(
        fx.map.creatures.contains_key(&solenor),
        "hunter aggro must not despawn"
    );
    let other = summon(
        &mut fx.map,
        NPC_SOLENOR,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // `mate` keeps the default class (1): not a hunter.
    fx.map.creature_script_aggro(other, fx.mate);
    assert!(
        !fx.map.creatures.contains_key(&other),
        "non-hunter aggro must despawn"
    );
}

#[test]
fn artorius_hunter_gate() {
    let mut fx = setup(5);
    set_player_class(&mut fx.map, fx.player, 3);
    let artorius = summon(
        &mut fx.map,
        NPC_ARTORIUS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_aggro(artorius, fx.player);
    assert!(
        fx.map.creatures.contains_key(&artorius),
        "hunter aggro must not despawn"
    );
    let other = summon(
        &mut fx.map,
        NPC_ARTORIUS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_aggro(other, fx.mate);
    assert!(
        !fx.map.creatures.contains_key(&other),
        "non-hunter aggro must despawn"
    );
}

#[test]
fn seductress_hunter_gate_and_victim_kiss() {
    let mut fx = setup(6);
    set_player_class(&mut fx.map, fx.player, 3);
    let seductress = summon(
        &mut fx.map,
        NPC_SEDUCTRESS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_aggro(seductress, fx.player);
    assert!(
        fx.map.creatures.contains_key(&seductress),
        "hunter aggro must not despawn"
    );
    aggro(&mut fx.map, seductress, fx.player, 10.0);
    fx.map.creature_script_update(seductress, 100);
    assert!(
        fx.map.bot_has_aura(fx.player, SPELL_KISS),
        "the kiss must land on the victim"
    );
    // Bolt timer urand(8000, 12000): drive past it.
    fx.map.creature_script_update(seductress, 13_000);
    assert!(
        fx.map.bot_has_aura(fx.player, SPELL_CHAIN_LIGHTNING),
        "the bolt must land on the victim"
    );
    // Non-hunter aggro despawns the other demon.
    let other = summon(
        &mut fx.map,
        NPC_SEDUCTRESS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_aggro(other, fx.mate);
    assert!(
        !fx.map.creatures.contains_key(&other),
        "non-hunter aggro must despawn"
    );
}

// --- Jaina aggro sound + teleport shed (`dustwallow_marsh.cpp`). ---

#[test]
fn jaina_enter_combat_plays_sound() {
    let mut fx = setup(7);
    let jaina = summon(
        &mut fx.map,
        NPC_JAINA,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_aggro(jaina, fx.player);
    assert!(
        packet_to(&fx.map, fx.player),
        "aggro must emit the sound packet"
    );
}

#[test]
fn jaina_teleport_sheds_far_victim_threat() {
    let mut fx = setup(8);
    // Jaina spawns far from (-4018.1, -4525.24), so the shed fires.
    let jaina = summon(
        &mut fx.map,
        NPC_JAINA,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    aggro(&mut fx.map, jaina, fx.player, 100.0);
    fx.map.creature_script_update(jaina, 20_000);
    assert!(
        fx.map.threat_on(jaina, fx.player) <= 0.0,
        "far teleport must zero the old victim threat"
    );
}

// --- Creeping-doom owner threat handoff (`silithus.cpp:484-492`). ---

#[test]
fn creeping_doom_hands_threat_to_owner() {
    let mut fx = setup(9);
    let solenor = summon(
        &mut fx.map,
        NPC_SOLENOR,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // The real 23589 cast path stages the link via the spell
    // summon effect -> `summon_creature`, same as this helper.
    let doom = summon(
        &mut fx.map,
        NPC_CREEPING_DOOM,
        (HOME_X, HOME_Y, HOME_Z),
        solenor,
    );
    let mut damage = 10u32;
    fx.map
        .creature_script_damage_taken(doom, fx.mate, &mut damage);
    assert!(
        fx.map.threat_on(solenor, fx.mate) > 0.0,
        "the owner must gain threat on the attacker"
    );
}

// --- Larksbane crystal Delete (`silithus.cpp:866-871`). ---

#[test]
fn larksbane_action_27_despawns_crystals() {
    let mut fx = setup(10);
    let larksbane = summon(
        &mut fx.map,
        NPC_LARKSBANE,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.larksbane_quest_completed(larksbane);
    fx.map.creature_script_update(larksbane, 5_000);
    let crystals: Vec<ObjectGuid> = fx
        .map
        .gameobjects
        .iter()
        .filter(|(_, g)| g.info.id == GO_GLYPHED_CRYSTAL)
        .map(|(g, _)| *g)
        .collect();
    assert_eq!(crystals.len(), 3, "quest completion summons three crystals");
    // Drive the scene past action 27: per-action timers run up to
    // 12 s, so 5 s ticks advance less than one action each
    // (actions 1-27 need ~240 s of scene time).
    for _ in 0..100 {
        fx.map.creature_script_update(larksbane, 5_000);
    }
    assert!(
        !fx.map
            .gameobjects
            .iter()
            .any(|(_, g)| g.info.id == GO_GLYPHED_CRYSTAL),
        "action 27 must despawn the tracked crystals"
    );
}

// --- Anachronos full scene (`silithus.cpp` event machine). ---
//
// Drives all 55 stages via `anachronos_begin_scene` + update ticks:
// dragons summon (0), warriors summon (11), time-stop freeze (15),
// wake use (19), army unsummon (30), gate close (35) + re-open (43),
// fandral scepter (38), fly-off end (54).

#[test]
#[allow(clippy::too_many_lines)] // Scene-drive assertions.
fn anachronos_scene_drives_gates_army_and_scepter() {
    let mut fx = setup(30);
    let anachronos = spawn_db(&mut fx.map, 2001);
    // Gates start open (ACTIVE = 0) so CLOSE is observable; the wake
    // starts READY so the stage-19 use is observable.
    for (entry, init) in [
        (GO_AQ_BARRIER, 0),
        (GO_AQ_ROOTS, 0),
        (GO_AQ_RUNES, 0),
        (GO_MERITHRA_WAKE, 1),
    ] {
        let go = fx
            .map
            .summon_gameobject(
                anachronos,
                entry,
                Position::new(HOME_X + 1.0, HOME_Y, HOME_Z, 0.0),
                [0.0, 0.0, 0.0, 1.0],
                0,
                false,
            )
            .expect("scene go");
        fx.map
            .object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), init);
    }
    fx.map.anachronos_begin_scene(fx.player, anachronos);
    let state = |map: &Map, entry: u32| {
        map.gameobjects
            .iter()
            .find(|(_, g)| g.info.id == entry)
            .map(|(g, _)| map.object_get_field(*g, offsets::GAMEOBJECT_STATE))
    };
    // Drive to just past the stage-35 CLOSE: the gates must read
    // READY (`GO_STATE_READY` = 1). The scan cap keeps the test
    // bounded if the machine ever stalls.
    for _ in 0..100 {
        fx.map.creature_script_update(anachronos, 5_000);
        if [GO_AQ_BARRIER, GO_AQ_ROOTS, GO_AQ_RUNES]
            .iter()
            .all(|e| state(&fx.map, *e) == Some(1))
        {
            break;
        }
    }
    for entry in [GO_AQ_BARRIER, GO_AQ_ROOTS, GO_AQ_RUNES] {
        assert_eq!(
            state(&fx.map, entry),
            Some(1),
            "the scene must close gate {entry}"
        );
    }
    // Drive the machine to its end (stage 54).
    for _ in 0..160 {
        fx.map.creature_script_update(anachronos, 5_000);
    }
    // Stage-19 wake use writes ACTIVE (`GO_STATE_ACTIVE` = 0);
    // stage 43 re-opens the gates, so they end ACTIVE too.
    for entry in [GO_AQ_BARRIER, GO_AQ_ROOTS, GO_AQ_RUNES, GO_MERITHRA_WAKE] {
        assert_eq!(
            state(&fx.map, entry),
            Some(0),
            "the scene must leave gate {entry} open"
        );
    }
    // The stage-30 unsummon kills the summoned army in place
    // (`disappear_and_die` leaves corpses): every warrior must be
    // dead, and the stage-15 time-stop freeze flags
    // (`SPAWNING | NOT_SELECTABLE`) must still be set.
    let warriors: Vec<ObjectGuid> = fx
        .map
        .creatures
        .iter()
        .filter(|(_, c)| {
            matches!(
                c.info.entry,
                NPC_ANACHRONOS_KALDOREI
                    | NPC_ANACHRONOS_WASP
                    | NPC_ANACHRONOS_DRONE
                    | NPC_ANACHRONOS_TANK
                    | NPC_ANACHRONOS_CONQUEROR
            )
        })
        .map(|(g, _)| *g)
        .collect();
    assert_eq!(warriors.len(), 41, "the scene must summon the army");
    for w in &warriors {
        assert_eq!(health(&fx.map, *w), 0, "the unsummon must kill the army");
        let flags = fx.map.object_get_field(*w, offsets::UNIT_FIELD_FLAGS);
        assert_eq!(
            flags & (0x02 | 0x0200_0000),
            0x02 | 0x0200_0000,
            "the time-stop must freeze the army"
        );
    }
    // Fandral shows the scepter (stage-38 virtual-item write; the
    // stage-37 trigger morph shares the entry, so match any).
    assert!(
        fx.map
            .creatures
            .iter()
            .any(|(_, c)| { c.info.entry == NPC_ANACHRONOS_FANDRAL })
            && fx
                .map
                .creatures
                .iter()
                .filter(|(_, c)| c.info.entry == NPC_ANACHRONOS_FANDRAL)
                .any(|(g, _)| {
                    fx.map
                        .object_get_field(*g, offsets::UNIT_VIRTUAL_ITEM_SLOT_DISPLAY)
                        == ITEM_SCEPTER_OF_THE_SHATTERING
                }),
        "fandral must show the scepter"
    );
    // The stage-54 fly-off ends the scene with a staged despawn.
    assert!(
        fx.map.despawns_due.contains_key(&anachronos),
        "the fly-off must stage the despawn"
    );
}

// --- Krug hunter-killer despawn (`silithus.cpp:2471-2472`). ---

#[test]
fn krug_reset_event_despawns_hunter_killer() {
    let mut fx = setup(11);
    let krug = spawn_db(&mut fx.map, 2002);
    fx.map.krug_start_event(krug, fx.player);
    let hk_alive = fx
        .map
        .creatures
        .iter()
        .any(|(_, c)| c.info.entry == NPC_HUNTER_KILLER);
    assert!(hk_alive, "start_event must summon the hunter-killer");
    fx.map.creature_script_just_died(krug, None);
    assert!(
        !fx.map
            .creatures
            .iter()
            .any(|(_, c)| c.info.entry == NPC_HUNTER_KILLER),
        "the hunter-killer must despawn on reset"
    );
}

// --- Precious/simone cross-AI start (`ungoro_crater.cpp:435-442`). ---

#[test]
fn precious_aggro_starts_simone_on_who() {
    let mut fx = setup(12);
    set_player_class(&mut fx.map, fx.player, 3);
    let simone = summon(
        &mut fx.map,
        NPC_SEDUCTRESS,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Home arrival re-summons Precious with both cross-links set
    // (`ungoro_crater.cpp:528-560`).
    fx.map.creature_script_just_reached_home(simone);
    let precious = fx
        .map
        .creatures
        .iter()
        .find(|(_, c)| c.info.entry == NPC_PRECIOUS)
        .map(|(g, _)| *g)
        .expect("re-summoned precious");
    fx.map.creature_script_aggro(precious, fx.player);
    assert_eq!(
        fx.map.unit_victim(simone),
        Some(fx.player),
        "precious aggro must start simone on the attacker"
    );
}

// --- Anachronos abort: invisibility + gate close + delayed despawn. ---

#[test]
fn anachronos_just_died_aborts_scene() {
    let mut fx = setup(13);
    let anachronos = spawn_db(&mut fx.map, 2001);
    let barrier = fx
        .map
        .summon_gameobject(
            anachronos,
            GO_AQ_BARRIER,
            Position::new(HOME_X + 1.0, HOME_Y, HOME_Z, 0.0),
            [0.0, 0.0, 0.0, 1.0],
            0,
            false,
        )
        .expect("barrier");
    // Flip the barrier open (ACTIVE = 0) first so the abort CLOSE is
    // observable (`GO_STATE_READY` = 1, `content.rs:292-294`).
    fx.map
        .object_set_field(barrier, u32::from(offsets::GAMEOBJECT_STATE), 0);
    fx.map.creature_script_just_died(anachronos, None);
    assert_eq!(
        fx.map.object_get_field(barrier, offsets::GAMEOBJECT_STATE),
        1,
        "abort must close the gates (READY)"
    );
    assert_eq!(
        fx.map.get_visibility(anachronos),
        UnitVisibility::Off,
        "abort must hide anachronos"
    );
    assert!(
        fx.map.despawns_due.contains_key(&anachronos),
        "abort must stage the delayed despawn"
    );
}

// --- Colossus hive-reward saved variable (`silithus.cpp:594-619`). ---

#[test]
fn colossus_just_died_folds_hive_reward() {
    let mut fx = setup(14);
    let colossus = summon(
        &mut fx.map,
        NPC_COLOSSUS_ZORA,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_just_died(colossus, None);
    assert_eq!(
        fx.map.get_saved_variable(30_055, 0),
        0x02,
        "zora must set the zora reward bit"
    );
}

// --- Grenka summoned-loot clear (`thousand_needles.cpp:417`). ---

#[test]
fn grenka_summoned_death_clears_loot() {
    use crate::loot::LootState;
    let mut fx = setup(15);
    let grenka = summon(
        &mut fx.map,
        NPC_GRENKA,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let harpy = summon(
        &mut fx.map,
        NPC_GRENKA_HARPY,
        (HOME_X, HOME_Y, HOME_Z),
        grenka,
    );
    fx.map.loots.insert(
        harpy,
        LootState {
            personal: false,
            items: vec![],
            quest_items: vec![],
            gold: 100,
            unlooted_count: 1,
            team: 0,
            round_robin_player: 0,
            players_looting: std::collections::HashSet::new(),
            allowed_looters: vec![],
            has_ffa_quest_items: false,
            loot_id: 0,
            body_processed: false,
            loot_for_skin: false,
            rolls: vec![],
            player_quest_items: HashMap::new(),
            player_ffa_items: HashMap::new(),
            player_cond_items: HashMap::new(),
        },
    );
    fx.map.creature_script_summoned_creature_just_died(harpy);
    assert!(
        !fx.map.loots.contains_key(&harpy),
        "the summoned harpy must drop no loot"
    );
}

// --- Unbagwa flag/faction restore (`stranglethorn_vale.cpp`). ---

#[test]
fn unbagwa_wipe_resets_flag_and_faction() {
    let mut fx = setup(16);
    let unbagwa = spawn_db(&mut fx.map, 2003);
    fx.map.unbagwa_start_event(unbagwa);
    assert_eq!(
        fx.map.unit_faction_template_id(unbagwa),
        113,
        "start must stage the escort faction"
    );
    fx.map.creature_script_update(unbagwa, 11_000);
    let wave: Vec<ObjectGuid> = fx
        .map
        .creatures
        .iter()
        .filter(|(_, c)| c.info.entry == NPC_GORILLA)
        .map(|(g, _)| *g)
        .collect();
    assert_eq!(wave.len(), 3, "wave 1 must spawn three attackers");
    for g in wave {
        fx.map.creature_script_summoned_creature_despawn(unbagwa, g);
    }
    let npc_flags = fx.map.object_get_field(unbagwa, offsets::UNIT_NPC_FLAGS);
    assert_ne!(
        npc_flags & 0x02,
        0,
        "wiped escort must restore the questgiver flag"
    );
    assert_eq!(
        fx.map.unit_faction_template_id(unbagwa),
        MONSTER_TPL,
        "wiped escort must clear back to the template faction"
    );
}

#[test]
fn unbagwa_final_wave_kills_reset_escort() {
    let mut fx = setup(17);
    let unbagwa = spawn_db(&mut fx.map, 2003);
    fx.map.unbagwa_start_event(unbagwa);
    // Drive waves 1-3 (3 + 5 + 6 attackers), killing each wave via
    // the just-died hook; wave 4 (count 0, wave_count 4 > 3) must
    // reset the escort.
    for _ in 0..3 {
        fx.map.creature_script_update(unbagwa, 11_000);
        let wave: Vec<ObjectGuid> = fx
            .map
            .creatures
            .iter()
            .filter(|(_, c)| {
                c.info.entry == NPC_GORILLA || c.info.entry == NPC_KONDA || c.info.entry == NPC_MOKK
            })
            .map(|(g, _)| *g)
            .collect();
        for g in wave {
            fx.map.kill_unit(g, None);
            fx.map.creature_script_summoned_creature_just_died(g);
        }
    }
    fx.map.creature_script_update(unbagwa, 11_000);
    let npc_flags = fx.map.object_get_field(unbagwa, offsets::UNIT_NPC_FLAGS);
    assert_ne!(
        npc_flags & 0x02,
        0,
        "final-wave wipe must restore the questgiver flag"
    );
}

// --- Arlokk doors + backstab opener
// (`boss_arlokk.cpp:JustReachedHome/JustDied,348-350`). ---

#[test]
fn arlokk_home_reset_closes_force_field() {
    let mut fx = setup(18);
    let arlokk = summon(
        &mut fx.map,
        NPC_ARLOKK,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let door = fx
        .map
        .summon_gameobject(
            arlokk,
            GO_ARLOKK_FORCE_FIELD,
            Position::new(HOME_X + 1.0, HOME_Y, HOME_Z, 0.0),
            [0.0, 0.0, 0.0, 1.0],
            0,
            false,
        )
        .expect("door");
    fx.map
        .object_set_field(door, u32::from(offsets::GAMEOBJECT_STATE), 0);
    fx.map.creature_script_just_reached_home(arlokk);
    assert_eq!(
        fx.map.object_get_field(door, offsets::GAMEOBJECT_STATE),
        1,
        "reach-home must reset the force field (READY)"
    );
}

#[test]
fn arlokk_just_died_closes_force_field() {
    let mut fx = setup(28);
    let arlokk = summon(
        &mut fx.map,
        NPC_ARLOKK,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let door = fx
        .map
        .summon_gameobject(
            arlokk,
            GO_ARLOKK_FORCE_FIELD,
            Position::new(HOME_X + 1.0, HOME_Y, HOME_Z, 0.0),
            [0.0, 0.0, 0.0, 1.0],
            0,
            false,
        )
        .expect("door");
    fx.map
        .object_set_field(door, u32::from(offsets::GAMEOBJECT_STATE), 0);
    fx.map.creature_script_just_died(arlokk, None);
    assert_eq!(
        fx.map.object_get_field(door, offsets::GAMEOBJECT_STATE),
        1,
        "just-died must reset the force field (READY)"
    );
}

#[test]
fn arlokk_vanish_break_casts_backstab() {
    let mut fx = setup(19);
    let arlokk = summon(
        &mut fx.map,
        NPC_ARLOKK,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    aggro(&mut fx.map, arlokk, fx.player, 10.0);
    // Vanish timer (35 s) then the 6 s visible window.
    fx.map.creature_script_update(arlokk, 36_000);
    fx.map.creature_script_update(arlokk, 7_000);
    assert!(
        fx.map.bot_has_aura(fx.player, SPELL_BACKSTAB_ARLOKK),
        "the vanish break must land backstab on the target"
    );
}

// --- Jindo threat copy (`boss_jindo.cpp:100`). ---

#[test]
fn jindo_just_summoned_copies_threat_to_shade() {
    let mut fx = setup(20);
    let jindo = summon(
        &mut fx.map,
        NPC_JINDO,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    aggro(&mut fx.map, jindo, fx.player, 50.0);
    let shade = summon(
        &mut fx.map,
        NPC_SHADE_OF_JINDO,
        (HOME_X, HOME_Y, HOME_Z),
        jindo,
    );
    fx.map.creature_script_just_summoned(jindo, shade);
    assert!(
        fx.map.threat_on(shade, fx.player) > 0.0,
        "the shade must inherit jindo threat"
    );
}

// --- Mandokir GM gate + decapitate range
// (`boss_mandokir.cpp:363-488`). ---

#[test]
fn mandokir_move_only_aggros_real_players() {
    let mut fx = setup(21);
    let mandokir = spawn_db(&mut fx.map, 2005);
    fx.map.creature_script_reset(mandokir);
    let grunt = summon(
        &mut fx.map,
        NPC_AXETHROWER,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map
        .creature_script_move_in_line_of_sight(mandokir, grunt);
    assert_eq!(
        fx.map.unit_victim(mandokir),
        None,
        "a creature must not trip the grunt aggro"
    );
    fx.map
        .creature_script_move_in_line_of_sight(mandokir, fx.player);
    assert_eq!(
        fx.map.unit_victim(mandokir),
        Some(fx.player),
        "a real player must trip the grunt aggro"
    );
    // A game master must not.
    fx.map
        .players
        .get_mut(&fx.mate)
        .expect("mate")
        .player
        .extra_flags |= 0x0001;
    let mandokir2 = summon(
        &mut fx.map,
        NPC_MANDOKIR,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_reset(mandokir2);
    fx.map
        .creature_script_move_in_line_of_sight(mandokir2, fx.mate);
    assert_eq!(
        fx.map.unit_victim(mandokir2),
        None,
        "a game master must not trip the grunt aggro"
    );
}

#[test]
fn mandokir_decapitate_casts_in_range() {
    let mut fx = setup(22);
    let mandokir = spawn_db(&mut fx.map, 2005);
    aggro(&mut fx.map, mandokir, fx.player, 10.0);
    fx.map
        .creature_script_spell_hit_target(mandokir, fx.player, 24_314);
    fx.map.add_threat(mandokir, fx.player, 50.0);
    fx.map.creature_script_update(mandokir, 1_000);
    assert!(
        health(&fx.map, fx.player) < 5000,
        "the in-range decapitate must land as a cast"
    );
    assert!(
        fx.map.unit_is_alive(fx.player),
        "the cast path must not kill outright"
    );
}

// --- Marli egg flips + spider sweep (`boss_marli.cpp:98-126`). ---

#[test]
fn marli_reset_flips_eggs_and_sweeps_spiders() {
    let mut fx = setup(23);
    let marli = spawn_db(&mut fx.map, 2004);
    let egg = fx
        .map
        .summon_gameobject(
            marli,
            GO_MARLI_EGG,
            Position::new(HOME_X + 1.0, HOME_Y, HOME_Z, 0.0),
            [0.0, 0.0, 0.0, 1.0],
            0,
            false,
        )
        .expect("egg");
    fx.map
        .object_set_field(egg, u32::from(offsets::GAMEOBJECT_STATE), 0);
    let spider = summon(
        &mut fx.map,
        NPC_SPAWN_OF_MARLI,
        (HOME_X, HOME_Y, HOME_Z),
        marli,
    );
    fx.map.creature_script_reset(marli);
    assert_eq!(
        fx.map.object_get_field(egg, offsets::GAMEOBJECT_STATE),
        1,
        "reset must flip eggs back to READY"
    );
    assert!(
        !fx.map.creatures.contains_key(&spider),
        "reset must unsummon the temp spiders"
    );
}

#[test]
fn marli_aggro_hatches_eggs_into_spiders() {
    let mut fx = setup(29);
    let marli = summon(
        &mut fx.map,
        NPC_MARLI,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // Fresh summons read READY; the aggro hatch flips up to four.
    for _ in 0..6 {
        fx.map
            .summon_gameobject(
                marli,
                GO_MARLI_EGG,
                Position::new(HOME_X + 1.0, HOME_Y, HOME_Z, 0.0),
                [0.0, 0.0, 0.0, 1.0],
                0,
                false,
            )
            .expect("egg");
    }
    fx.map.creature_script_aggro(marli, fx.player);
    let spiders = fx
        .map
        .creatures
        .values()
        .filter(|c| c.info.entry == NPC_SPAWN_OF_MARLI)
        .count();
    assert_eq!(spiders, 4, "aggro hatch must spawn four spiders");
    let active_eggs = fx
        .map
        .gameobjects
        .iter()
        .filter(|(_, g)| g.info.id == GO_MARLI_EGG)
        .filter(|(guid, _)| fx.map.object_get_field(**guid, offsets::GAMEOBJECT_STATE) == 0)
        .count();
    assert_eq!(active_eggs, 4, "aggro hatch must flip four eggs to ACTIVE");
    // The 20-30 s spawn timer consumes the remaining eggs.
    aggro(&mut fx.map, marli, fx.player, 10.0);
    fx.map.creature_script_update(marli, 31_000);
    let spiders = fx
        .map
        .creatures
        .values()
        .filter(|c| c.info.entry == NPC_SPAWN_OF_MARLI)
        .count();
    assert_eq!(spiders, 6, "the spawn timer must hatch the rest");
}

// --- Renataki ambush opener (`boss_renataki.cpp:89-91`). ---

#[test]
fn renataki_visible_break_casts_ambush() {
    let mut fx = setup(24);
    let renataki = summon(
        &mut fx.map,
        NPC_RENATAKI,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_reset(renataki);
    aggro(&mut fx.map, renataki, fx.player, 10.0);
    // Vanish fires at 28-32 s (`invisible_timer`), the visible
    // break 20 s after (`visible_timer`).
    fx.map.creature_script_update(renataki, 100);
    fx.map.creature_script_update(renataki, 33_000);
    fx.map.creature_script_update(renataki, 21_000);
    assert!(
        fx.map.bot_has_aura(fx.player, SPELL_AMBUSH_RENATAKI),
        "the visible break must land ambush on the target"
    );
}

// --- Axe-thrower disarmed gate (`zulgurub_trash.cpp:42-43`). ---

#[test]
fn axethrower_flurry_blocked_while_disarmed() {
    let mut fx = setup(25);
    let thrower = summon(
        &mut fx.map,
        NPC_AXETHROWER,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    let flags = fx.map.object_get_field(thrower, offsets::UNIT_FIELD_FLAGS);
    fx.map.object_set_field(
        thrower,
        u32::from(offsets::UNIT_FIELD_FLAGS),
        flags | 0x0020_0000,
    );
    aggro(&mut fx.map, thrower, fx.player, 10.0);
    fx.map.creature_script_update(thrower, 20_000);
    assert!(
        !fx.map.bot_has_aura(fx.player, SPELL_AXE_FLURRY),
        "a disarmed thrower must not flurry"
    );
    let flags = fx.map.object_get_field(thrower, offsets::UNIT_FIELD_FLAGS);
    fx.map.object_set_field(
        thrower,
        u32::from(offsets::UNIT_FIELD_FLAGS),
        flags & !0x0020_0000,
    );
    fx.map.creature_script_update(thrower, 20_000);
    assert!(
        fx.map.bot_has_aura(fx.player, SPELL_AXE_FLURRY) || health(&fx.map, fx.player) < 5000,
        "an armed thrower must flurry"
    );
}

// --- Voodoo-pile mind-control flow (`zulgurub_trash.cpp:336-351`). ---

#[test]
fn voodoo_pile_charms_then_dies() {
    let mut fx = setup(26);
    let pile = summon(
        &mut fx.map,
        NPC_VOODOO_PILE,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    fx.map.creature_script_update(pile, 1_000);
    assert!(
        fx.map.bot_has_aura(fx.player, SPELL_WILL_OF_HAKKAR)
            || fx.map.bot_has_aura(fx.mate, SPELL_WILL_OF_HAKKAR),
        "the pile must mind-control the nearest player"
    );
    let before = fx.map.creatures.contains_key(&pile);
    fx.map.creature_script_update(pile, 1_000);
    assert!(
        before && !fx.map.unit_is_alive(pile),
        "the mind-controlled pile must die on the next tick"
    );
}

// --- Omen game-event stop (`boss_omen.cpp:19-20`). ---
//
// `omen_on_remove_from_world` has no dispatcher yet, so the stop is
// pinned by direct loopback call: with the event active, the oracle
// arm stops it.

#[test]
fn omen_event_stop_clears_active_event() {
    let mut fx = setup(27);
    let omen = summon(
        &mut fx.map,
        NPC_OMEN,
        (HOME_X, HOME_Y, HOME_Z),
        ObjectGuid::EMPTY,
    );
    // The event-43 row is staged in `s19c_stores`.
    fx.map.apply_script_game_event(43, true);
    assert!(
        fx.map.game_event_active(43),
        "the minions event must start active"
    );
    // NO-DISPATCHER-YET: pinned by direct loopback call.
    fx.map.omen_on_remove_from_world(omen);
    assert!(
        !fx.map.game_event_active(43),
        "the stop half must clear the event"
    );
}
