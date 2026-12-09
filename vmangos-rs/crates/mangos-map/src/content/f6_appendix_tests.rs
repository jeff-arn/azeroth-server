//! F6 (JEF-290 S19e appendix) loopback pins: one covering test per
//! dispatcher lane wired in this slice. Every test drives the public
//! `Map` seam end-to-end (dispatcher + funnel) and asserts the oracle
//! behavior, plus a no-misfire control where the dispatcher fans out.

use std::sync::Arc;

use mangos_entities::aura::AuraHolder;
use mangos_entities::unit::DeathState;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::gameobject_template::{GameObjectInfo, GameObjectTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use super::*;
use crate::stores::WorldStores;
use crate::{MapConfig, WorldRng};

// ---- shared fixture ----

const HOME: (f32, f32, f32) = (-1000.0, -1000.0, 50.0);

fn template(entry: u32, script: &str) -> CreatureInfo {
    CreatureInfo {
        entry,
        display_id: [100, 0, 0, 0],
        display_probability: [100, 0, 0, 0],
        display_total_probability: 100,
        script_name: script.to_string(),
        ..Default::default()
    }
}

fn go_template(entry: u32, script: &str) -> GameObjectInfo {
    GameObjectInfo {
        id: entry,
        go_type: 5,
        display_id: 100,
        name: format!("F6GO{entry}"),
        script_name: script.to_string(),
        flags: 0,
        ..Default::default()
    }
}

fn f6_stores(entries: &[(u32, &str)], gos: &[(u32, &str)]) -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(
        entries.iter().map(|(e, s)| template(*e, s)).collect(),
    );
    stores.gameobject_templates = GameObjectTemplates::from_entries_for_tests(
        gos.iter().map(|(e, s)| go_template(*e, s)).collect(),
    );
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores
}

fn f6_map(entries: &[(u32, &str)], gos: &[(u32, &str)], seed: u64) -> Map {
    Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::new(f6_stores(entries, gos)),
        WorldRng::from_seed(seed),
    )
}

fn summon_at(map: &mut Map, entry: u32, x: f32) -> ObjectGuid {
    map.summon_creature(
        entry,
        Position::new(x, HOME.1, HOME.2, 0.0),
        ObjectGuid::EMPTY,
        0,
        0,
    )
    .expect("summon fixture creature")
}

// ---- aura-removed (Alzzin; `instance_dire_maul.cpp:1772`) ----

/// Thorns aura holder on Alzzin, removed through the funnel.
const ALZZIN_ENTRY: u32 = 11_454;
const ALZZIN_SPELL_THORNS: u32 = 22_128;

#[test]
fn aura_removed_funnel_rearms_thorns() {
    let mut map = f6_map(&[(ALZZIN_ENTRY, "boss_alzzin_the_wildshaper")], &[], 1);
    let alzzin = summon_at(&mut map, ALZZIN_ENTRY, HOME.0);
    map.ensure_ai(alzzin);
    // Arm the flag off (as if Thorns were just cast), then remove the
    // aura through the single removal funnel.
    if let Some(s) = map.alzzin_the_wildshaper_state_mut(alzzin) {
        s.cast_thorns = false;
    }
    map.creatures
        .get_mut(&alzzin)
        .expect("alzzin")
        .unit
        .auras
        .push(AuraHolder::new(
            ALZZIN_SPELL_THORNS,
            alzzin,
            60,
            30_000,
            false,
            true,
        ));
    assert!(map.unit_has_aura(alzzin, ALZZIN_SPELL_THORNS));
    map.remove_auras_due_to_spell(alzzin, ALZZIN_SPELL_THORNS);
    assert!(
        !map.unit_has_aura(alzzin, ALZZIN_SPELL_THORNS),
        "funnel must remove the holder"
    );
    assert!(
        map.alzzin_the_wildshaper_state_mut(alzzin)
            .is_some_and(|s| s.cast_thorns),
        "Thorns removal must re-arm the recast"
    );
}

#[test]
fn aura_removed_ignores_other_spells() {
    let mut map = f6_map(&[(ALZZIN_ENTRY, "boss_alzzin_the_wildshaper")], &[], 2);
    let alzzin = summon_at(&mut map, ALZZIN_ENTRY, HOME.0);
    map.ensure_ai(alzzin);
    if let Some(s) = map.alzzin_the_wildshaper_state_mut(alzzin) {
        s.cast_thorns = false;
    }
    map.creatures
        .get_mut(&alzzin)
        .expect("alzzin")
        .unit
        .auras
        .push(AuraHolder::new(1_337, alzzin, 60, 30_000, false, true));
    map.remove_auras_due_to_spell(alzzin, 1_337);
    assert!(
        map.alzzin_the_wildshaper_state_mut(alzzin)
            .is_some_and(|s| !s.cast_thorns),
        "other auras must not re-arm Thorns"
    );
}

// ---- corpse-update (Windsor; `quest_stormwind_rendezvous.cpp:131`) ----

const WINDSOR_ENTRY: u32 = 11_001;
const WINDSOR_BOLVAR: u32 = 1748;
const WINDSOR_ANDUIN: u32 = 1747;
const WINDSOR_ONYXIA: u32 = 12_756;
const WINDSOR_KATRANA: u32 = 1749;
const WINDSOR_MARCUS: u32 = 466;

fn windsor_corpse_fixture(seed: u64) -> (Map, ObjectGuid, ObjectGuid, ObjectGuid, ObjectGuid) {
    let mut map = f6_map(
        &[
            (WINDSOR_ENTRY, "npc_reginald_windsor"),
            (WINDSOR_BOLVAR, ""),
            (WINDSOR_ANDUIN, ""),
            (WINDSOR_ONYXIA, ""),
            (WINDSOR_KATRANA, ""),
            (WINDSOR_MARCUS, "npc_squire_rowe"),
        ],
        &[],
        seed,
    );
    let windsor = summon_at(&mut map, WINDSOR_ENTRY, HOME.0);
    map.ensure_ai(windsor);
    let bolvar = summon_at(&mut map, WINDSOR_BOLVAR, HOME.0 + 10.0);
    let anduin = summon_at(&mut map, WINDSOR_ANDUIN, HOME.0 + 20.0);
    // Onyxia faces home 2.0; the finale must turn her to it.
    let onyxia = map
        .summon_creature(
            WINDSOR_ONYXIA,
            Position::new(HOME.0 + 30.0, HOME.1, HOME.2, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon onyxia");
    if let Some(c) = map.creatures.get_mut(&onyxia) {
        c.home_position.o = 2.0;
    }
    // Stage the corpse tick: dead body with a long decay timer.
    if let Some(c) = map.creatures.get_mut(&windsor) {
        c.unit.death_state = DeathState::Corpse;
        c.corpse_decay_timer = 60_000;
    }
    // Arm the finale (the escort would set these).
    if let Some(s) = map.windsor_state_mut(windsor) {
        s.phase_finale = true;
        s.final_timer_ms = 0;
    }
    (map, windsor, bolvar, anduin, onyxia)
}

#[test]
fn corpse_update_finale_faces_and_morphs() {
    let (mut map, windsor, bolvar, anduin, onyxia) = windsor_corpse_fixture(3);
    map.creature_script_corpse_update(windsor, 1_000);
    // Bolvar/Anduin face their own spawn orientation (the loop reads
    // KATRANA, not Onyxia; Onyxia is only morphed below).
    for npc in [bolvar, anduin] {
        let (o, home_o) = {
            let c = map.creatures.get(&npc).expect("npc");
            (
                map.unit_position(npc).expect("positioned").o,
                c.home_position.o,
            )
        };
        assert!(
            (o - home_o).abs() < 1e-6,
            "finale must face {npc:?} home ({home_o}), got {o}"
        );
    }
    assert_eq!(
        map.object_entry(onyxia),
        Some(WINDSOR_KATRANA),
        "finale must morph Onyxia back to Katrana"
    );
}

#[test]
fn corpse_decay_routes_windsor_without_finale() {
    let (mut map, windsor, _, _, _) = windsor_corpse_fixture(4);
    if let Some(s) = map.windsor_state_mut(windsor) {
        s.phase_finale = false;
    }
    map.update_corpse_decay(1_000);
    // Early return per the oracle (`if (!PhaseFinale) return`), decay
    // still proceeds on the same pass.
    let c = map.creatures.get(&windsor).expect("windsor corpse");
    assert_eq!(c.unit.death_state, DeathState::Corpse);
    assert_eq!(c.corpse_decay_timer, 59_000);
}

// ---- corpse-removed (Timmy; `boss_timmy_the_cruel.cpp:63`) ----

const TIMMY_ENTRY: u32 = 11_002;
const PLAIN_ENTRY: u32 = 11_003;

#[test]
fn corpse_removed_despawns_timmy() {
    let mut map = f6_map(
        &[(TIMMY_ENTRY, "boss_timmy_the_cruel"), (PLAIN_ENTRY, "")],
        &[],
        5,
    );
    let timmy = summon_at(&mut map, TIMMY_ENTRY, HOME.0);
    map.ensure_ai(timmy);
    let plain = summon_at(&mut map, PLAIN_ENTRY, HOME.0 + 10.0);
    for guid in [timmy, plain] {
        if let Some(c) = map.creatures.get_mut(&guid) {
            c.unit.death_state = DeathState::Corpse;
            c.corpse_decay_timer = 0;
        }
    }
    map.update_corpse_decay(1_000);
    assert!(
        !map.creatures.contains_key(&timmy),
        "Timmy's corpse must despawn now and never respawn"
    );
    assert_eq!(
        map.creatures.get(&plain).map(|c| c.unit.death_state),
        Some(DeathState::Dead),
        "ordinary corpses still promote to Dead"
    );
}

// ---- receive-emote (spectral + rat; `stratholme.cpp:232,368`) ----

const SPECTRAL_ENTRY: u32 = 10_454;
const RAT_ENTRY: u32 = 10_455;
// TEXTEMOTE enum id (`stratholme.cpp:232` dance arm).
const TEXT_EMOTE_DANCE: u32 = 34;

#[test]
fn receive_emote_dance_evades_spectral() {
    let mut map = f6_map(
        &[
            (SPECTRAL_ENTRY, "mobs_spectral_ghostly_citizen"),
            (RAT_ENTRY, "mobs_rat_pestifere"),
        ],
        &[],
        6,
    );
    let spectral = summon_at(&mut map, SPECTRAL_ENTRY, HOME.0);
    map.ensure_ai(spectral);
    let audience = summon_at(&mut map, RAT_ENTRY, HOME.0 + 2.0);
    map.ensure_ai(audience);
    // In combat: the dance emote must evade + stop combat.
    map.attack_start(spectral, audience);
    assert!(map.ai_in_combat(spectral));
    map.player_text_emote(audience, TEXT_EMOTE_DANCE, 0, spectral);
    assert!(
        map.spectral_state_mut(spectral)
            .is_some_and(|s| s.has_evaded_once),
        "dance in combat must evade the spectral"
    );
    assert!(!map.ai_in_combat(spectral), "evade must drop combat");
}

#[test]
fn receive_emote_counts_rat_id() {
    let mut map = f6_map(&[(RAT_ENTRY, "mobs_rat_pestifere")], &[], 7);
    let rat = summon_at(&mut map, RAT_ENTRY, HOME.0);
    map.ensure_ai(rat);
    // `id_rat = emote - 999` (6) with an immediate staging teleport
    // (`stratholme.cpp:368-395`).
    map.creature_script_receive_emote(rat, ObjectGuid::EMPTY, 1005);
    assert_eq!(
        map.rat_state_mut(rat).map(|s| s.id_rat),
        Some(6),
        "id emote must set the rat counter"
    );
    let at = map.unit_position(rat).expect("rat positioned");
    assert!(
        (at.x - 3633.7).abs() < 1e-3 && (at.y + 3345.3).abs() < 1e-3,
        "id 6 must stage the rat at (3633.7, -3345.3), got ({}, {})",
        at.x,
        at.y
    );
}

#[test]
fn receive_emote_ignores_unscripted() {
    let mut map = f6_map(&[(PLAIN_ENTRY, "")], &[], 8);
    let plain = summon_at(&mut map, PLAIN_ENTRY, HOME.0);
    // No AI attached: the dispatcher must stay silent, not crash.
    map.creature_script_receive_emote(plain, ObjectGuid::EMPTY, TEXT_EMOTE_DANCE);
    map.player_text_emote(plain, TEXT_EMOTE_DANCE, 0, plain);
}

// ---- caravan mule (`eastern_plaguelands.cpp:1852-1908`) ----

const MULE_ENTRY: u32 = 10_998;
const ATTACKER_ENTRY: u32 = 10_999;

#[test]
fn caravan_mule_registers_and_defends() {
    let mut map = f6_map(
        &[(MULE_ENTRY, "npc_caravan_mule"), (ATTACKER_ENTRY, "")],
        &[],
        9,
    );
    let mule = summon_at(&mut map, MULE_ENTRY, HOME.0);
    assert!(
        matches!(
            map.ai.get(&mule).and_then(|ai| ai.script.as_ref()),
            Some(CreatureScriptAi::CaravanMule)
        ),
        "for_script must attach the CaravanMule variant"
    );
    map.creature_script_reset(mule);
    assert_eq!(map.react_state_of(mule), REACT_PASSIVE);
    let attacker = summon_at(&mut map, ATTACKER_ENTRY, HOME.0 + 3.0);
    let mut damage = 10u32;
    map.creature_script_damage_taken(mule, attacker, &mut damage);
    assert_eq!(map.react_state_of(mule), REACT_AGGRESSIVE);
    assert!(map.creature_script_attack_start(mule, attacker));
}

// ---- urok mound link (`boss_urok.cpp:24-208`) ----

const UROK_ENFORCER_ENTRY: u32 = 10_600;
const UROK_MAGUS_ENTRY: u32 = 10_603;
const UROK_GO: u32 = 177_250;

#[test]
fn urok_mound_latch_round_trip() {
    let mut map = f6_map(
        &[
            (UROK_ENFORCER_ENTRY, "npc_urok_enforcer"),
            (UROK_MAGUS_ENTRY, "npc_urok_ogre_magus"),
            (PLAIN_ENTRY, ""),
        ],
        &[],
        10,
    );
    let enforcer = summon_at(&mut map, UROK_ENFORCER_ENTRY, HOME.0);
    map.ensure_ai(enforcer);
    let magus = summon_at(&mut map, UROK_MAGUS_ENTRY, HOME.0 + 5.0);
    map.ensure_ai(magus);
    let plain = summon_at(&mut map, PLAIN_ENTRY, HOME.0 + 10.0);
    let mound = ObjectGuid::with_entry(mangos_guid::HighGuid::GAMEOBJECT, UROK_GO, 1);
    map.urok_set_underling_mound(enforcer, mound);
    map.urok_set_underling_mound(magus, mound);
    assert_eq!(map.urok_underling_mound(enforcer), Some(mound));
    assert_eq!(map.urok_underling_mound(magus), Some(mound));
    assert_eq!(map.urok_underling_mound(plain), None);
    // The creature-side arms resolve the link but forward nothing (the
    // GO hook rides the summons-table dispatch): no panic, no spawn.
    let before = map.creatures.len();
    map.creature_script_just_died(enforcer, None);
    map.creature_script_just_died(magus, None);
    assert_eq!(map.creatures.len(), before);
}

// ---- silver-hand killer credit (`boss_order_of_silver_hand.cpp:103-111`) ----

// Aelmar the Vanquisher -> TYPE_SH_AELMAR (25).
// All five Silver Hand bosses: killing the last one flips the derived
// TYPE_SH_QUEST gate, exercising the player-killer credit branch.
const SILVER_HAND_ENTRIES: [u32; 5] = [17_910, 17_911, 17_912, 17_913, 17_914];

#[test]
fn silver_hand_just_died_sets_type_without_killer_credit() {
    let entries: Vec<(u32, &str)> = SILVER_HAND_ENTRIES
        .iter()
        .map(|e| (*e, "boss_silver_hand_bosses"))
        .collect();
    let mut map = f6_map(&entries, &[], 11);
    map.instance = InstanceState::for_script("instance_stratholme");
    // Fabricated player guid: passes `is_player`; with no player record
    // the credit itself is a graceful no-op (`credit_creature_or_go`).
    let killer = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, 1);
    assert!(killer.is_player());
    let mut bosses = Vec::new();
    let mut x = HOME.0;
    for entry in SILVER_HAND_ENTRIES {
        bosses.push(summon_at(&mut map, entry, x));
        x += 10.0;
    }
    for boss in &bosses {
        map.ensure_ai(*boss);
    }
    // Non-player killer first: type set, no credit branch.
    let beast = ObjectGuid::with_entry(mangos_guid::HighGuid::UNIT, 7, 7);
    map.creature_script_just_died(bosses[0], Some(beast));
    assert_eq!(map.strat_get_data(20), Some(0));
    // Player killer for the rest: the fifth flips the derived quest gate
    // and runs the 17915 credit branch (no-op without a player record).
    for boss in &bosses[1..] {
        map.creature_script_just_died(*boss, Some(killer));
    }
    // All five type slots written (the derived quest gate flips only
    // when every slot is set).
    assert_eq!(map.strat_get_data(20), Some(1));
}

// ---- magrami corpse tick (`desolace.cpp:436`; F6 sweep, same seam) ----

const MAGRAMI_ENTRY: u32 = 10_997;

#[test]
fn corpse_update_rearms_magrami_delay() {
    let mut map = f6_map(&[(MAGRAMI_ENTRY, "npc_magrami_spetre")], &[], 18);
    let spectre = summon_at(&mut map, MAGRAMI_ENTRY, HOME.0);
    map.ensure_ai(spectre);
    // Due immediately (default 20s < tick): the arm re-arms 150s.
    map.creature_script_corpse_update(spectre, 30_000);
    assert_eq!(
        map.magrami_spectre_state_mut(spectre)
            .map(|s| s.corpse_timer_ms),
        Some(150_000),
        "corpse tick must re-arm the spectre delay"
    );
}

// ---- plucky beckon (`ReceiveEmote`; F6 sweep, same seam) ----

const PLUCKY_ENTRY: u32 = 10_996;

#[test]
fn receive_emote_beckons_plucky() {
    let mut map = f6_map(&[(PLUCKY_ENTRY, "npc_plucky_johnson")], &[], 19);
    let plucky = summon_at(&mut map, PLUCKY_ENTRY, HOME.0);
    map.ensure_ai(plucky);
    // Beckon (7) with no gossip flag: faction 35 + gossip flag.
    map.creature_script_receive_emote(plucky, ObjectGuid::EMPTY, 7);
    assert_eq!(
        map.object_get_field(plucky, offsets::UNIT_FIELD_FACTIONTEMPLATE),
        35
    );
    assert_ne!(
        map.object_get_field(plucky, offsets::UNIT_NPC_FLAGS) & 0x01,
        0,
        "beckon must raise the gossip flag"
    );
}

// ---- dashel summoned-died (`stormwind_city.cpp`, S19e) ----

const DASHEL_ENTRY: u32 = 4968;
const THUG_ENTRY: u32 = 4969;

#[test]
fn dashel_summoned_died_clears_slot() {
    let mut map = f6_map(
        &[(DASHEL_ENTRY, "npc_dashel_stonefist"), (THUG_ENTRY, "")],
        &[],
        12,
    );
    let dashel = summon_at(&mut map, DASHEL_ENTRY, HOME.0);
    map.ensure_ai(dashel);
    // Summoned with Dashel as summoner (the record the dispatcher reads).
    let thug = map
        .summon_creature(
            THUG_ENTRY,
            Position::new(HOME.0 + 2.0, HOME.1, HOME.2, 0.0),
            dashel,
            7,
            0,
        )
        .expect("summon thug");
    if let Some(s) = map.dashel_state_mut(dashel) {
        s.thugs[1] = thug;
    }
    map.creature_script_summoned_creature_just_died(thug);
    assert!(
        map.dashel_state_mut(dashel)
            .is_some_and(|s| s.thugs.iter().all(|t| t.is_empty())),
        "dead thug must clear its slot"
    );
}

// ---- Nefarius gossip (`boss_victor_nefarius.cpp:587-591`) ----

const BWL_NEFARIUS_ENTRY: u32 = 10_162;

#[test]
fn nefarius_gossip_sets_event_flag() {
    let mut map = f6_map(&[(BWL_NEFARIUS_ENTRY, "boss_victor_nefarius")], &[], 13);
    map.instance = InstanceState::for_script("instance_blackwing_lair");
    let nefarius = summon_at(&mut map, BWL_NEFARIUS_ENTRY, HOME.0);
    map.ensure_ai(nefarius);
    assert!(
        map.victor_nefarius_state_mut(nefarius)
            .is_some_and(|s| !s.nefa_event_start),
        "flag starts clear"
    );
    map.bwl_set_data(6_045, 1);
    assert!(
        map.victor_nefarius_state_mut(nefarius)
            .is_some_and(|s| s.nefa_event_start),
        "gossip option must set NefaEventStart"
    );
}

// ---- rune hello (`instance_molten_core.cpp:722-834`) ----

const MC_RUNE_ENTRY: u32 = 176_951;
const MC_FIRE_ANIM_ENTRY: u32 = 178_187;

#[test]
fn rune_hello_arms_only_done_boss() {
    let mut map = f6_map(&[], &[(MC_RUNE_ENTRY, ""), (MC_FIRE_ANIM_ENTRY, "")], 14);
    map.instance = InstanceState::for_script("instance_molten_core");
    let mut map = f6_map(
        &[(PLAIN_ENTRY, "")],
        &[(MC_RUNE_ENTRY, ""), (MC_FIRE_ANIM_ENTRY, "")],
        14,
    );
    map.instance = InstanceState::for_script("instance_molten_core");
    let user = summon_at(&mut map, PLAIN_ENTRY, HOME.0 + 50.0);
    let rune = map
        .summon_gameobject(
            user,
            MC_RUNE_ENTRY,
            Position::new(HOME.0, HOME.1, HOME.2, 0.0),
            [0.0; 4],
            0,
            false,
        )
        .expect("summon rune");
    // Boss not DONE: handled, rune stays unarmed.
    assert!(map.go_ai_on_use(user, rune));
    assert_eq!(map.mc_get_data(16), Some(0));
    // Boss DONE: rune arms, fire anim cleaned.
    assert!(map.mc_set_data(0, 3));
    let fire = map
        .summon_gameobject(
            user,
            MC_FIRE_ANIM_ENTRY,
            Position::new(HOME.0 + 2.0, HOME.1, HOME.2, 0.0),
            [0.0; 4],
            0,
            false,
        )
        .expect("summon fire anim");
    assert!(map.go_ai_on_use(user, rune));
    assert_eq!(map.mc_get_data(16), Some(3));
    assert!(
        !map.gameobjects.contains_key(&fire),
        "armed rune must delete its fire anim"
    );
}

// ---- redpath BeginEvent (`eastern_plaguelands.cpp:1679-1680`) ----

const REDPATH_ENTRY: u32 = 10_936;

#[test]
fn redpath_begin_event_arms_escort() {
    let mut map = f6_map(&[(REDPATH_ENTRY, "npc_joseph_redpath")], &[], 15);
    let redpath = summon_at(&mut map, REDPATH_ENTRY, HOME.0);
    map.ensure_ai(redpath);
    map.joseph_redpath_begin_event(redpath);
    let armed = map
        .joseph_redpath_state_mut(redpath)
        .map(|s| (s.event_started, s.event_timer_ms, s.event_step));
    assert_eq!(
        armed,
        Some((true, 30_000, 0)),
        "BeginEvent must arm the reunion walk"
    );
}

// ---- BRS stadium dialogue (F6 runner; `instance_blackrock_spire.cpp`) ----

const BRS_NEFARIUS_ENTRY: u32 = 10_162;
const BRS_REND_ENTRY: u32 = 10_429;

#[test]
fn brs_dialogue_handler_step_faces_rend() {
    let mut map = f6_map(&[(BRS_NEFARIUS_ENTRY, ""), (BRS_REND_ENTRY, "")], &[], 16);
    map.instance = InstanceState::for_script("instance_blackrock_spire");
    let _nefarius = summon_at(&mut map, BRS_NEFARIUS_ENTRY, HOME.0);
    let rend = map
        .summon_creature(
            BRS_REND_ENTRY,
            Position::new(HOME.0 + 5.0, HOME.1, HOME.2, 0.0),
            ObjectGuid::EMPTY,
            0,
            0,
        )
        .expect("summon rend");
    // INTRO_1 -> INTRO_2 -> HANDLER: the handler step faces Rend to
    // `aStadiumLocs[5].o` (1.61, `instance_blackrock_spire.cpp:469`).
    // Spectator summons need no templates here (missing entries summon
    // nothing).
    map.brs_start_next_dialogue(5635);
    map.brs_dialogue_update(7_000);
    map.brs_dialogue_update(5_000);
    let o = map.unit_position(rend).expect("rend positioned").o;
    assert!(
        (o - 1.61).abs() < 1e-3,
        "handler step must face Rend to 1.61, got {o}"
    );
}

// ---- AQ40 intro dialogue via the area-trigger dispatch ----

const AQ40_EYE_ENTRY: u32 = 15_963;
const AQ40_VEKLOR_ENTRY: u32 = 15_276;
const AQ40_VEKNILASH_ENTRY: u32 = 15_275;

#[test]
fn area_trigger_starts_twins_intro() {
    let mut map = f6_map(
        &[
            (AQ40_EYE_ENTRY, ""),
            (AQ40_VEKLOR_ENTRY, ""),
            (AQ40_VEKNILASH_ENTRY, ""),
        ],
        &[],
        17,
    );
    map.instance = InstanceState::for_script("instance_temple_of_ahnqiraj");
    let eye = summon_at(&mut map, AQ40_EYE_ENTRY, HOME.0);
    let _vik = summon_at(&mut map, AQ40_VEKLOR_ENTRY, HOME.0 + 5.0);
    let _vn = summon_at(&mut map, AQ40_VEKNILASH_ENTRY, HOME.0 + 10.0);
    let anyone = summon_at(&mut map, AQ40_VEKLOR_ENTRY, HOME.0 + 100.0);
    // Full chain: area-trigger dispatch -> temple handler -> intro Start.
    assert!(!map.aq40_twins_dialogue_started_or_done());
    map.area_trigger_script(anyone, 4047, "at_temple_ahnqiraj");
    assert!(map.aq40_twins_dialogue_started_or_done());
    // EMOTE_EYE_INTRO (2s) -> EVENT_EYE_TURN_AROUND: the eye turns.
    map.aq40_update(2_000);
    let o = map.unit_position(eye).expect("eye positioned").o;
    assert!(
        (o - 1.57).abs() < 1e-3,
        "intro turn step must face the eye to 1.57, got {o}"
    );
}
