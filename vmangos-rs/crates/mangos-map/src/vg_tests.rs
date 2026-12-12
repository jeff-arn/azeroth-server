//! S4 (JEF-215): VG threat feed over live `mangos-threat` tables.
//!
//! A scripted grouped-combat session: three players deal damage
//! through the real spell-damage pipeline (damage threat is 1:1 in
//! `spells/damage.rs`), the engine selects the victim, and the VG
//! bodies are built from `vg_threat_snapshot` + `format_vg` — the
//! same path the world tick serves. A compact `Threat.lua`
//! `HandlePacket` oracle asserts the three bars, the tank flag, and
//! the pull-at timing; a second phase flips the victim and asserts
//! the flag follows; a far-away recipient pulls at 130.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_entities::unit::UnitBase;
use mangos_guid::ObjectGuid;
use mangos_protocol::update_field_table::offsets;
use mangos_protocol::wnl as codec;
use mangos_spells::defines::{dmg_class, effect};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::spells::{CastOptions, CastOutcome, CastTarget};
use crate::stores::WorldStores;

/// Creature template entry for the fight.
const HOGGER_ENTRY: u32 = 9401;
/// Instant unit-damage stand-in, 10 per hit before dither/armor.
const HIT_SPELL: u32 = 9402;
/// `TARGET_UNIT` implicit target.
const TARGET_UNIT: u32 = 25;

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
            name: format!("Combo{guid}"),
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

fn vg_stores() -> WorldStores {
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
    stores.spells.spells.insert(
        HIT_SPELL,
        SpellEntry {
            id: HIT_SPELL,
            dmg_class: dmg_class::MAGIC,
            effects: [
                SpellEffectData {
                    effect: effect::SCHOOL_DAMAGE,
                    implicit_target_a: TARGET_UNIT,
                    base_points: 10,
                    dmg_multiplier: 1.0,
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

struct Fight {
    map: Map,
    tank: ObjectGuid,
    second: ObjectGuid,
    third: ObjectGuid,
    hogger: ObjectGuid,
}

/// Three players around one creature, creature HP buffed so the
/// scripted hits never kill it.
fn setup() -> Fight {
    let infos = test_infos();
    let stores = Arc::new(vg_stores());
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
    map.add_player(materialize(9, &infos), &respawns, 1_800_000_000, 0);
    let tank = materialize(7, &infos).unit.guid();
    let second = materialize(8, &infos).unit.guid();
    let third = materialize(9, &infos).unit.guid();
    let pos = map.unit_position(tank).expect("tank positioned");
    let hogger = map
        .summon_creature(HOGGER_ENTRY, pos, tank, 0, 0)
        .expect("summon hogger");
    if let Some(unit) = map.unit_base_mut(hogger) {
        unit.set_max_health(100_000);
        unit.set_health(100_000);
    }
    let _ = map.drain_events();
    Fight {
        map,
        tank,
        second,
        third,
        hogger,
    }
}

fn cast_hits(map: &mut Map, caster: ObjectGuid, target: ObjectGuid, count: u32) {
    for _ in 0..count {
        let outcome = map.cast_spell(caster, HIT_SPELL, CastTarget::Unit(target), cast_options());
        assert_eq!(outcome, CastOutcome::Started);
    }
}

fn tick(map: &mut Map, count: u32) {
    let mut now_ms = map.now_ms;
    for _ in 0..count {
        now_ms += 50;
        map.tick(50, now_ms, 1_800_000_000);
        let _ = map.drain_events();
    }
}

/// Compact `Threat.lua HandlePacket` oracle: returns the three bars
/// `(bar1 name/pct, bar2 name/pct, room)` plus the parsed S record,
/// or `None` when the client would hide the window.
#[allow(clippy::type_complexity)] // test oracle mirrors the wire shape
fn client_bars(
    body: &str,
    me: &str,
) -> Option<((String, u32), (String, u32), u32, (u32, u32, u32))> {
    if body == codec::VG_HIDE || body.is_empty() {
        return None;
    }
    let recs: Vec<&str> = body.split(';').collect();
    let mut entries: Vec<(String, u32, bool)> = Vec::new();
    let (mut rank, mut mine, mut pull_at): (u32, u32, u32) = (0, 0, 110);
    for rec in &recs[1..] {
        let f: Vec<&str> = rec.split(',').collect();
        if f[0] == "S" {
            rank = f.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            mine = f.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);
            pull_at = f.get(3).and_then(|v| v.parse().ok()).unwrap_or(110);
        } else if !f[0].is_empty() {
            entries.push((
                f[0].to_string(),
                f.get(1).and_then(|v| v.parse().ok()).unwrap_or(0),
                f.get(2) == Some(&"1"),
            ));
        }
    }
    let top = entries.first()?;
    let second = if top.0 == me {
        entries.get(1)?.clone()
    } else {
        (me.to_string(), mine, false)
    };
    let room = if top.0 == me {
        0
    } else {
        pull_at.saturating_sub(mine)
    };
    Some((
        (top.0.clone(), top.1),
        (second.0.clone(), second.1),
        room,
        (rank, mine, pull_at),
    ))
}

/// Body for one recipient straight from the live snapshot, exactly
/// the shape the world tick serves.
fn body_for(map: &Map, creature: ObjectGuid, recipient: ObjectGuid) -> String {
    let snap = map.vg_threat_snapshot(creature).expect("combat snapshot");
    let rows: Vec<codec::VgRow> = snap
        .entries
        .iter()
        .map(|row| codec::VgRow {
            name: row.name.clone(),
            threat: row.threat,
            is_self: row.target == recipient,
            is_victim: Some(row.target) == snap.victim,
        })
        .collect();
    let self_in_melee = snap
        .entries
        .iter()
        .find(|row| row.target == recipient)
        .map_or_else(|| map.vg_in_melee(creature, recipient), |row| row.in_melee);
    codec::format_vg(&snap.creature_name, &rows, self_in_melee)
}

#[test]
fn grouped_combat_tracks_real_threat_with_tank_flag_and_pull_at() {
    let Fight {
        mut map,
        tank,
        second,
        third,
        hogger,
    } = setup();
    // Distinct threat through the real damage pipeline (1:1):
    // tank ~100, second ~60, third ~20.
    cast_hits(&mut map, tank, hogger, 10);
    cast_hits(&mut map, second, hogger, 6);
    cast_hits(&mut map, third, hogger, 2);
    // Let the engine select the victim (real `get_hostile_target`).
    tick(&mut map, 4);

    let snap = map.vg_threat_snapshot(hogger).expect("snapshot");
    assert_eq!(snap.creature_name, "Hogger");
    assert!(snap.in_combat);
    assert_eq!(snap.entries.len(), 3);
    assert_eq!(snap.victim, Some(tank), "top threat holds aggro");
    // Manager order is threat-descending after the tick's sort.
    let mut ordered = snap.entries.clone();
    ordered.sort_by(|a, b| {
        b.threat
            .partial_cmp(&a.threat)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    assert_eq!(snap.entries[0].target, ordered[0].target);
    assert_eq!(snap.entries[0].target, tank);

    // The recipient with the least threat sees three bars: the tank
    // at 100 with the tank flag, themselves, and the room to pull.
    let body = body_for(&map, hogger, third);
    let ((bar1_name, bar1_pct), (bar2_name, bar2_pct), room, (rank, mine, pull_at)) =
        client_bars(&body, "Combo9").expect("window shows");
    assert_eq!((bar1_name.as_str(), bar1_pct), ("Combo7", 100));
    assert_eq!((bar2_name.as_str(), bar2_pct), ("Combo9", mine));
    assert_eq!(rank, 3);
    // Every pct is the rounded share of the live top threat —
    // the bars track the real table, dither included.
    let top = snap.entries[0].threat;
    for row in &snap.entries {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let want = (100.0 * row.threat / top).round() as u32;
        assert!(
            body.contains(&format!("{},{}", row.name, want.min(100))),
            "row tracks live threat: {body}"
        );
    }
    // Tank flag sits on the victim row only.
    let tank_rows = body
        .split(';')
        .filter(|rec| rec.ends_with(",1"))
        .collect::<Vec<_>>();
    assert_eq!(tank_rows.len(), 1, "exactly one tank flag: {body}");
    assert!(tank_rows[0].starts_with("Combo7,"));
    // All in melee range: pull at 110, room is 110 minus mine.
    assert_eq!(pull_at, 110);
    assert_eq!(room, 110 - mine);
    // The tank's own window: rank 1, self on top, no room.
    let tank_body = body_for(&map, hogger, tank);
    let ((top_name, _), _, tank_room, (tank_rank, tank_mine, _)) =
        client_bars(&tank_body, "Combo7").expect("tank window shows");
    assert_eq!(top_name, "Combo7");
    assert_eq!((tank_rank, tank_mine, tank_room), (1, 100, 0));

    // Pull-at timing: walk the third player 60 yards out (no tick,
    // so no evade/leash interferes) — the same recipient now pulls
    // at 130 while the tank stays at 110.
    if let Some(player) = map.player_mut(third) {
        player.unit.world.position.x += 60.0;
    }
    assert!(!map.vg_in_melee(hogger, third));
    assert!(map.vg_in_melee(hogger, tank));
    let far_body = body_for(&map, hogger, third);
    let (_, _, far_room, (_, far_mine, far_pull)) =
        client_bars(&far_body, "Combo9").expect("far window shows");
    assert_eq!(far_pull, 130);
    assert_eq!(far_room, 130 - far_mine);
    let near_body = body_for(&map, hogger, tank);
    assert!(near_body.contains(",110"), "tank still melee: {near_body}");
}

#[test]
fn victim_change_moves_the_tank_flag() {
    let Fight {
        mut map,
        tank,
        second,
        hogger,
        ..
    } = setup();
    cast_hits(&mut map, tank, hogger, 5);
    tick(&mut map, 4);
    assert_eq!(
        map.vg_threat_snapshot(hogger).and_then(|snap| snap.victim),
        Some(tank)
    );
    // The second player overtakes past 110% of the tank: the engine
    // switches the victim and the flag follows.
    cast_hits(&mut map, second, hogger, 12);
    tick(&mut map, 4);
    let snap = map.vg_threat_snapshot(hogger).expect("snapshot");
    assert_eq!(snap.victim, Some(second), "overtake flips aggro");
    assert_eq!(
        map.vg_combat_overview()
            .iter()
            .find(|(creature, _)| *creature == hogger)
            .and_then(|(_, victim)| *victim),
        Some(second)
    );
    let body = body_for(&map, hogger, tank);
    let tank_rows = body
        .split(';')
        .filter(|rec| rec.ends_with(",1"))
        .collect::<Vec<_>>();
    assert_eq!(tank_rows.len(), 1, "exactly one tank flag: {body}");
    assert!(
        tank_rows[0].starts_with("Combo8,"),
        "flag on Combo8: {body}"
    );
    // The dethroned tank's own window now shows room to pull.
    let ((top_name, _), _, room, (rank, _, pull_at)) =
        client_bars(&body, "Combo7").expect("window shows");
    assert_eq!(top_name, "Combo8");
    assert_eq!((rank, pull_at), (2, 110));
    assert_eq!(room, 110 - client_bars(&body, "Combo7").expect("shown").3.1);
}

#[test]
fn hide_body_hides_every_window() {
    assert!(client_bars(codec::VG_HIDE, "Combo7").is_none());
    assert!(client_bars("", "Combo7").is_none());
}

/// JEF-288: arena-dummy retaliation — a Basic aggressive creature
/// answers landed spell damage with melee through the full chain:
/// damage-hook combat entry + threat, per-tick victim selection,
/// attack-start (melee victim), then swings until the puller dies
/// (the deathwatch analog). Guards the triage concern that the
/// dummy "never retaliates after landed pull damage".
#[test]
fn basic_creature_retaliates_after_spell_pull() {
    let Fight {
        mut map,
        tank,
        hogger,
        ..
    } = setup();
    // Lethal-but-fair swings (the 10-HP death-mage analog): one
    // landed swing one-shots, so the test stays short; the pull
    // itself must not kill (100k pool).
    if let Some(u) = map.unit_base_mut(hogger) {
        u.world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 50.0);
        u.world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 50.0);
    }
    if let Some(u) = map.unit_base_mut(tank) {
        u.set_health(10);
    }
    // Pull through the real spell pipeline (10 hits, 100 threat).
    cast_hits(&mut map, tank, hogger, 10);
    // Damage-hook layer: combat entry + threat, synchronously.
    assert!(map.ai_in_combat(hogger), "pull engages combat");
    assert!(map.threat_on(hogger, tank) > 0.0, "pull adds threat");
    assert_ne!(
        map.unit_value_u32(hogger, offsets::UNIT_FIELD_FLAGS) & 0x0008_0000,
        0,
        "UNIT_FLAG_IN_COMBAT set on entry"
    );
    // Per-tick layers: victim selection + attack-start. One tick:
    // selection and attack-start run in the creature loop before
    // the same tick's melee loop can land the killing swing.
    tick(&mut map, 1);
    let snap = map.vg_threat_snapshot(hogger).expect("snapshot");
    assert_eq!(snap.victim, Some(tank), "victim selected");
    // The 10-HP puller may already be dead to the first landed swing
    // in this same tick: a live puller holds the retaliator's melee
    // victim, while a dead one force-stops it (oracle `SetDeathState`
    // runs `CombatStop`, i.e. `RemoveAllAttackers` — no corpse latch).
    if map.unit_is_alive(tank) {
        assert_eq!(
            map.unit_base(hogger).and_then(|u| u.melee_victim),
            Some(tank),
            "attack-start sets melee victim"
        );
    } else {
        assert_eq!(
            map.unit_base(hogger).and_then(|u| u.melee_victim),
            None,
            "death force-stops the killer's victim"
        );
    }
    // Swing-delivery layer: the 10-HP puller dies to retaliation.
    // Bound covers long miss/dodge streaks; a live puller here
    // means swings never fired (the JEF-288 symptom).
    let mut dead = false;
    for _ in 0..50 {
        tick(&mut map, 40);
        if !map.unit_is_alive(tank) {
            dead = true;
            break;
        }
    }
    assert!(dead, "retaliation kills the puller");
}

/// JEF-288 follow-up: re-pull on an already-engaged creature (the
/// triage state — the death pull landed on a wolf the earlier
/// fireball case had already damaged and engaged). Engagement,
/// victim selection, and swings must survive the second pull.
#[test]
fn basic_creature_retaliation_survives_repull() {
    let Fight {
        mut map,
        tank,
        hogger,
        ..
    } = setup();
    // Gentle swings: several land before the 100-HP puller dies,
    // so the test observes sustained retaliation, not one lucky hit.
    if let Some(u) = map.unit_base_mut(hogger) {
        u.world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_MINDAMAGE, 10.0);
        u.world
            .object
            .values_mut()
            .set_f32(offsets::UNIT_FIELD_MAXDAMAGE, 10.0);
    }
    // First pull: engages and starts retaliation.
    cast_hits(&mut map, tank, hogger, 5);
    assert!(map.ai_in_combat(hogger), "first pull engages combat");
    tick(&mut map, 41);
    assert_eq!(
        map.vg_threat_snapshot(hogger).expect("snapshot").victim,
        Some(tank),
        "victim selected after first pull"
    );
    let hp_after_first = map.unit_base(tank).map_or(0, UnitBase::health);
    // Second pull on the engaged creature (triage state).
    cast_hits(&mut map, tank, hogger, 5);
    assert!(map.ai_in_combat(hogger), "re-pull keeps combat");
    assert_eq!(
        map.vg_threat_snapshot(hogger).expect("snapshot").victim,
        Some(tank),
        "victim survives re-pull"
    );
    // Swings keep landing until the puller dies.
    let mut dead = false;
    for _ in 0..100 {
        tick(&mut map, 40);
        if !map.unit_is_alive(tank) {
            dead = true;
            break;
        }
    }
    assert!(dead, "retaliation continues after re-pull");
    assert!(
        map.unit_base(tank).map_or(0, UnitBase::health) < hp_after_first,
        "second engagement deals damage"
    );
}
