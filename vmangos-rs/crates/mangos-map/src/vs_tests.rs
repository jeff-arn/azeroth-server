//! S6 (JEF-217): VS nameplate debuff timers over the real aura store.
//!
//! A scripted combat session: the caster applies live `DoTs` through
//! `apply_aura_by_id` (the real `apply_spell_aura` path: duration
//! math, holder build, refresh, countdown, expiry), and the VS
//! snapshots the service would push are asserted against a
//! `Plates.lua` `HandlePacket`/`updateDebuffs` oracle — the debuff
//! icon counts down in sync with actual expiry across refreshes,
//! multiple auras share one unit table, and exclusions (other
//! casters, positive/permanent/icon-less auras, unknown units) stay
//! silent.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_protocol::wnl as codec;
use mangos_spells::defines::{aura as aura_type, effect, target};
use mangos_spells::entry::{DurationEntry, SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::stores::WorldStores;

/// Creature template entry for the fight.
const HOGGER_ENTRY: u32 = 9401;
/// Test `DoTs`: Shadow Word: Pain shape (18 s), Corruption shape
/// (12 s), and a short 2 s `DoT` for the expiry sync.
const SWP_SPELL: u32 = 9001;
const CORRUPTION_SPELL: u32 = 9002;
const SHORT_SPELL: u32 = 9003;
/// Positive `HoT` shape (must never time).
const HOT_SPELL: u32 = 9004;
/// Permanent harmful aura shape (must never time).
const PERM_SPELL: u32 = 9005;
/// Harmful aura whose icon id is absent from `SpellIcon.dbc`
/// (must never time: the client cannot key it).
const NOICON_SPELL: u32 = 9006;

const SWP_ICON: u32 = 136;
const CORRUPTION_ICON: u32 = 172;
const SHORT_ICON: u32 = 138;
const HOT_ICON: u32 = 139;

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
            name: format!("Vs{guid}"),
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

fn dot_effect() -> SpellEffectData {
    SpellEffectData {
        effect: effect::APPLY_AURA,
        apply_aura_name: aura_type::PERIODIC_DAMAGE,
        implicit_target_a: target::UNIT_ENEMY,
        amplitude: 60_000,
        base_points: 1,
        ..Default::default()
    }
}

fn dot_spell(id: u32, duration_index: u32, icon: u32) -> SpellEntry {
    SpellEntry {
        id,
        duration_index,
        spell_icon_id: icon,
        effects: [
            dot_effect(),
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn vs_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: HOGGER_ENTRY,
        name: "Hogger".to_string(),
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        ..Default::default()
    }]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores
        .spells
        .spells
        .insert(SWP_SPELL, dot_spell(SWP_SPELL, 1, SWP_ICON));
    stores.spells.spells.insert(
        CORRUPTION_SPELL,
        dot_spell(CORRUPTION_SPELL, 2, CORRUPTION_ICON),
    );
    stores
        .spells
        .spells
        .insert(SHORT_SPELL, dot_spell(SHORT_SPELL, 3, SHORT_ICON));
    stores.spells.spells.insert(
        HOT_SPELL,
        SpellEntry {
            id: HOT_SPELL,
            duration_index: 1,
            spell_icon_id: HOT_ICON,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::PERIODIC_HEAL,
                    implicit_target_a: target::UNIT_FRIEND,
                    amplitude: 60_000,
                    base_points: 1,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Permanent harmful aura: real -1 duration row, so the holder
    // clock is -1 and the snapshot must skip it (JEF-548 ruling:
    // the old row-absent premise is false under the ctor clamp —
    // a missing row reads 0 and now clamps to a timed 300/300).
    stores
        .spells
        .spells
        .insert(PERM_SPELL, dot_spell(PERM_SPELL, 4, CORRUPTION_ICON));
    // Icon-less harmful aura: icon id absent from `SpellIcons`.
    stores
        .spells
        .spells
        .insert(NOICON_SPELL, dot_spell(NOICON_SPELL, 1, 999_999));
    for (index, ms) in [(1u32, 18_000i32), (2, 12_000), (3, 2_000)] {
        stores.spells.tables.durations.insert(
            index,
            DurationEntry {
                duration: ms,
                duration_per_level: 0,
                max_duration: ms,
            },
        );
    }
    stores.spells.tables.durations.insert(
        4,
        DurationEntry {
            duration: -1,
            duration_per_level: 0,
            max_duration: -1,
        },
    );
    stores.spell_icons = mangos_world_data::spell_icons::SpellIcons::from_entries_for_tests([
        (
            SWP_ICON,
            "Interface\\Icons\\Spell_Shadow_ShadowWordPain".to_string(),
        ),
        (
            CORRUPTION_ICON,
            "Interface\\Icons\\Spell_Shadow_CurseOfSargeras".to_string(),
        ),
        (
            SHORT_ICON,
            "Interface\\Icons\\Spell_Nature_CorrosiveBreath".to_string(),
        ),
        (HOT_ICON, "Interface\\Icons\\Spell_Holy_Renew".to_string()),
    ]);
    stores
}

struct Fight {
    map: Map,
    caster: ObjectGuid,
    other: ObjectGuid,
    hogger: ObjectGuid,
}

/// Caster + bystander around one creature, creature HP buffed so the
/// scripted hits never kill it.
fn setup() -> Fight {
    let infos = test_infos();
    let stores = Arc::new(vs_stores());
    let mut map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(7),
    );
    let respawns = RespawnTimes::default();
    map.add_player(materialize(7, &infos), &respawns, 1_800_000_000, 0);
    map.add_player(materialize(8, &infos), &respawns, 1_800_000_000, 0);
    let caster = materialize(7, &infos).unit.guid();
    let other = materialize(8, &infos).unit.guid();
    let pos = map.unit_position(caster).expect("caster positioned");
    let hogger = map
        .summon_creature(HOGGER_ENTRY, pos, caster, 0, 0)
        .expect("summon hogger");
    if let Some(unit) = map.unit_base_mut(hogger) {
        unit.set_max_health(100_000);
        unit.set_health(100_000);
    }
    let _ = map.drain_events();
    let _ = map.take_vs_dirty();
    Fight {
        map,
        caster,
        other,
        hogger,
    }
}

/// Advance the map clock `count` 50 ms ticks (the real holder
/// countdown runs in `update_auras`).
fn tick(map: &mut Map, count: u32) {
    let mut now_ms = map.now_ms;
    for _ in 0..count {
        now_ms += 50;
        map.tick(50, now_ms, 1_800_000_000);
        let _ = map.drain_events();
    }
}

/// `Plates.lua` `HandlePacket` oracle: unit name plus its per-unit
/// timer table (`icon lowercased -> GetTime() deadline`).
fn client_timers(body: &str, now: f64) -> (String, Vec<(String, f64)>) {
    let recs: Vec<&str> = body.split(';').collect();
    let unit = recs.first().copied().unwrap_or("").to_string();
    let mut timers = Vec::new();
    for rec in &recs[1..] {
        let f: Vec<&str> = rec.split(',').collect();
        let ms: Option<f64> = f.get(1).and_then(|v| v.parse().ok());
        if let (Some(icon), Some(ms)) = (f.first(), ms)
            && !icon.is_empty()
        {
            timers.push((icon.to_lowercase(), now + ms / 1000.0));
        }
    }
    (unit, timers)
}

/// `updateDebuffs` oracle: the plate's texture path keys the unit
/// table by lower-cased base name; only future deadlines render.
fn client_lookup(timers: &[(String, f64)], texture_path: &str, now: f64) -> Option<f64> {
    let base = texture_path
        .rsplit('\\')
        .next()
        .unwrap_or(texture_path)
        .to_lowercase();
    timers
        .iter()
        .find(|(icon, _)| *icon == base)
        .map(|(_, exp)| *exp)
        .filter(|exp| *exp > now)
}

/// Scripted session (S6/JEF-217 acceptance): a nameplate debuff icon
/// counts down in sync with actual expiry across refreshes.
#[test]
fn vs_icon_counts_down_in_sync_with_expiry_across_refreshes() {
    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();

    // Apply: the full 18 s lands on the wire keyed by icon base name.
    map.apply_aura_by_id(caster, SWP_SPELL, hogger);
    assert_eq!(map.take_vs_dirty(), vec![hogger]);
    // Drain semantics: nothing new without a change.
    assert!(map.take_vs_dirty().is_empty());
    let snapshot = map
        .vs_snapshot_for(hogger, caster)
        .expect("live harmful aura");
    assert_eq!(snapshot.unit_name, "Hogger");
    assert_eq!(snapshot.entries.len(), 1);
    assert_eq!(snapshot.entries[0].icon, "Spell_Shadow_ShadowWordPain");
    assert_eq!(snapshot.entries[0].remain_ms, 18_000);

    // 5 s pass on the map clock: the holder — and therefore the next
    // snapshot — counts down with it.
    tick(&mut map, 100);
    let snapshot = map.vs_snapshot_for(hogger, caster).expect("still live");
    assert_eq!(snapshot.entries[0].remain_ms, 13_000);
    // The client deadline from this body lands exactly on the real
    // holder expiry (both derive from the same `duration_ms`).
    let body = codec::format_vs(
        &snapshot.unit_name,
        &[codec::VsRecord {
            icon: snapshot.entries[0].icon.clone(),
            remain_ms: snapshot.entries[0].remain_ms,
        }],
    );
    let (unit, timers) = client_timers(&body, 5.0);
    assert_eq!(unit, "Hogger");
    let shown = client_lookup(
        &timers,
        "Interface\\Icons\\Spell_Shadow_ShadowWordPain",
        5.0,
    )
    .expect("renders");
    assert!((shown - 18.0).abs() < 1e-9);

    // Refresh (recast): the holder clock resets to full and the
    // service is dirtied again, so the countdown restarts.
    map.apply_aura_by_id(caster, SWP_SPELL, hogger);
    assert_eq!(map.take_vs_dirty(), vec![hogger]);
    let snapshot = map.vs_snapshot_for(hogger, caster).expect("refreshed");
    assert_eq!(snapshot.entries[0].remain_ms, 18_000);

    // Run the full refreshed duration: the holder expires on the map
    // clock and the snapshot goes silent — no packet, and the stale
    // client entry stops rendering past its deadline.
    tick(&mut map, 360);
    assert!(map.aura_holders(hogger).is_empty(), "holder expired");
    assert!(map.vs_snapshot_for(hogger, caster).is_none());
    assert_eq!(map.take_vs_dirty(), vec![hogger]);
    // The receipt-time table (deadline 18.0 s) stops rendering past
    // its deadline even though the client keeps the stale entry.
    assert!(
        client_lookup(
            &timers,
            "Interface\\Icons\\Spell_Shadow_ShadowWordPain",
            5.0 + 18.0 + 0.06
        )
        .is_none(),
        "stale entry stops rendering past the deadline"
    );
}

/// Multiple auras on one victim share the unit table; the short `DoT`
/// expiring drops only its own record while the long one keeps
/// counting down.
#[test]
fn vs_multiple_auras_share_one_unit_table() {
    let Fight {
        mut map,
        caster,
        hogger,
        ..
    } = setup();
    map.apply_aura_by_id(caster, SWP_SPELL, hogger);
    map.apply_aura_by_id(caster, SHORT_SPELL, hogger);
    let snapshot = map.vs_snapshot_for(hogger, caster).expect("two live auras");
    assert_eq!(snapshot.entries.len(), 2);
    let body = codec::format_vs(
        &snapshot.unit_name,
        &snapshot
            .entries
            .iter()
            .map(|entry| codec::VsRecord {
                icon: entry.icon.clone(),
                remain_ms: entry.remain_ms,
            })
            .collect::<Vec<_>>(),
    );
    let (unit, timers) = client_timers(&body, 0.0);
    assert_eq!((unit.as_str(), timers.len()), ("Hogger", 2));
    assert!(
        client_lookup(
            &timers,
            "Interface\\Icons\\Spell_Shadow_ShadowWordPain",
            0.0
        )
        .is_some()
    );
    // The 2 s DoT expires; SW:P keeps its own countdown.
    tick(&mut map, 40);
    let snapshot = map
        .vs_snapshot_for(hogger, caster)
        .expect("SW:P still live");
    assert_eq!(snapshot.entries.len(), 1);
    assert_eq!(snapshot.entries[0].icon, "Spell_Shadow_ShadowWordPain");
    assert_eq!(snapshot.entries[0].remain_ms, 16_000);
}

/// Exclusions: another caster's auras, positive auras, permanent
/// auras, icon-less spells, and unknown victims never time for this
/// recipient — plates without timers stay unchanged.
#[test]
fn vs_excludes_everything_but_own_harmful_timed_auras() {
    let Fight {
        mut map,
        caster,
        other,
        hogger,
    } = setup();

    // Nobody's aura: unknown victim and unauraed victim stay silent.
    assert!(
        map.vs_snapshot_for(ObjectGuid::from_raw(0xF130_0042), caster)
            .is_none()
    );
    assert!(map.vs_snapshot_for(hogger, caster).is_none());
    assert!(map.vs_caster_lows(hogger).is_empty());

    // Only the other caster's DoT: this recipient gets nothing, the
    // other gets a timer.
    map.apply_aura_by_id(other, SWP_SPELL, hogger);
    assert!(map.vs_snapshot_for(hogger, caster).is_none());
    assert_eq!(map.vs_caster_lows(hogger), vec![other.counter()]);
    assert!(map.vs_snapshot_for(hogger, other).is_some());

    // Positive, permanent, and icon-less auras never time even for
    // their own caster.
    map.apply_aura_by_id(caster, HOT_SPELL, hogger);
    map.apply_aura_by_id(caster, PERM_SPELL, hogger);
    map.apply_aura_by_id(caster, NOICON_SPELL, hogger);
    assert!(map.vs_snapshot_for(hogger, caster).is_none());
    // The bystander's SW:P is the only timer on the victim.
    assert_eq!(map.vs_caster_lows(hogger), vec![other.counter()]);

    // Player victims key by player name.
    map.apply_aura_by_id(caster, SWP_SPELL, other);
    let snapshot = map
        .vs_snapshot_for(other, caster)
        .expect("player victim snapshot");
    assert_eq!(snapshot.unit_name, "Vs8");
    assert_eq!(snapshot.entries[0].icon, "Spell_Shadow_ShadowWordPain");
}
