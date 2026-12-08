//! S9d spell-script seam tests: aura/check-cast/effect
//! dispatch arms whose lane seams landed after the arms
//! were written (pet-independent check-cast gates,
//! trap proc raise, cannibalize emote, mount strip,
//! polymorph display, golemagg search, web pull) plus
//! the `OnCheckProc` empty-table pin. No DB, no client.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow, InventoryRow, ItemInstanceRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder, AuraScriptState};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::{aura as aura_type, cast_result, effect};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::item_prototype::ItemPrototype;
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons, RespawnTimes};

use crate::WorldRng;
use crate::map::{Map, MapConfig, MapEvent};
use crate::spells::{AuraRemoveMode, CastTarget, PeriodicTick};
use crate::stores::WorldStores;

const RAT_ENTRY: u32 = 13_016;
const RAGER_ENTRY: u32 = 11_672;
const HEALTHSTONE_SPELL: u32 = 5_699;
const HEALTHSTONE_ITEM: u32 = 5_509;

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

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn test_load(guid: u32, inventory: Vec<InventoryRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S9d{guid}"),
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
        inventory,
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

fn materialize(guid: u32, infos: &PlayerInfos, inventory: Vec<InventoryRow>) -> Player {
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
    Player::materialize(test_load(guid, inventory), &inputs).expect("materialize")
}

fn s9d_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
        CreatureInfo {
            entry: RAT_ENTRY,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        },
        CreatureInfo {
            entry: RAGER_ENTRY,
            display_id: [100, 0, 0, 0],
            display_probability: [100, 0, 0, 0],
            display_total_probability: 100,
            ..Default::default()
        },
    ]);
    stores.display_addons =
        DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
            display_id: 100,
            ..Default::default()
        }]);
    stores.item_prototypes.insert_for_tests(ItemPrototype {
        item_id: HEALTHSTONE_ITEM,
        max_count: 1,
        stackable: 1,
        ..Default::default()
    });
    // Script-named stand-ins for the dispatch tests.
    for (id, name) in [
        (13_810_u32, "spell_hunter_frost_trap_aura"),
        (20_556_u32, "spell_golemaggs_trust"),
        (20_578_u32, "spell_cannibalize_aura"),
        (28_434_u32, "spell_maexxna_spider_web"),
        (23_603_u32, "spell_nefarian_polymorph"),
        (4_060_u32, "spell_discombobulate"),
    ] {
        stores.spells.spells.insert(
            id,
            SpellEntry {
                id,
                script_name: name.to_string(),
                effects: [
                    SpellEffectData {
                        effect: effect::SCHOOL_DAMAGE,
                        base_points: 10,
                        ..Default::default()
                    },
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
    }
    // Golemagg's Trust buff: plain damage-done aura.
    stores.spells.spells.insert(
        20_553,
        SpellEntry {
            id: 20_553,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    apply_aura_name: aura_type::MOD_DAMAGE_DONE,
                    base_points: 10,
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

fn setup() -> (Map, Arc<WorldStores>) {
    let stores = Arc::new(s9d_stores());
    let map = Map::new(
        0,
        0,
        MapConfig::default(),
        Arc::clone(&stores),
        WorldRng::from_seed(99),
    );
    (map, stores)
}

fn summon_at(map: &mut Map, entry: u32, x: f32, y: f32) -> ObjectGuid {
    map.summon_creature(
        entry,
        Position::new(x, y, 83.5, 0.0),
        ObjectGuid::EMPTY,
        0,
        0,
    )
    .expect("summon stand-in")
}

fn push_holder(map: &mut Map, owner: ObjectGuid, caster: ObjectGuid, spell_id: u32, aura: u32) {
    let mut holder = AuraHolder::new(spell_id, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura,
        amount: 0,
        base_points: 0,
        period_ms: 0,
        periodic_timer: 0,
        periodic_ticks: 0,
        misc_value: 0,
        mod_charges: 0,
    });
    map.unit_base_mut(owner)
        .expect("owner base")
        .auras
        .push(holder);
}

fn named_spell(id: u32, script_name: &str) -> SpellEntry {
    SpellEntry {
        id,
        script_name: script_name.to_string(),
        effects: [
            SpellEffectData {
                effect: effect::SCHOOL_DAMAGE,
                base_points: 10,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

/// `OnCheckProc` fires at the oracle's position but no
/// oracle script overrides it: the dispatch is `None`
/// for every script name.
#[test]
fn on_check_proc_empty_table_returns_none() {
    let (map, _) = setup();
    let spell = named_spell(7_777, "spell_mage_ignite");
    let holder = AuraHolder::new(7_777, ObjectGuid::EMPTY, 60, -1, true, false);
    let ctx = crate::procs::ProcHandlerCtx {
        owner: ObjectGuid::EMPTY,
        victim: None,
        amount: 0,
        original_amount: 0,
        holder: &holder,
        eff_index: 0,
        aura_spell: &spell,
        proc_spell: None,
        proc_flag: 0,
        proc_ex: 0,
        cooldown: 0,
    };
    assert_eq!(map.aura_script_on_check_proc(&ctx), None);
}

/// Melodius Rapture: Deeprun Rat passes, other entries fail.
#[test]
fn melodius_entry_gate() {
    let (mut map, _) = setup();
    let caster = ObjectGuid::EMPTY;
    let spell = named_spell(21_050, "spell_melodius_rapture");
    let rat = summon_at(&mut map, RAT_ENTRY, -8946.0, -130.0);
    assert_eq!(
        map.spell_script_on_check_cast(caster, &spell, CastTarget::Unit(rat)),
        None,
        "rat passes"
    );
    let rager = summon_at(&mut map, RAGER_ENTRY, -8945.0, -130.0);
    assert_eq!(
        map.spell_script_on_check_cast(caster, &spell, CastTarget::Unit(rager)),
        Some(cast_result::FAILED_BAD_TARGETS),
        "wrong entry fails"
    );
    assert_eq!(
        map.spell_script_on_check_cast(caster, &spell, CastTarget::SelfCast),
        Some(cast_result::FAILED_BAD_TARGETS),
        "no target fails"
    );
}

/// Healthstone: non-player casters fall through (oracle no-op).
#[test]
fn healthstone_non_player_allows() {
    let (mut map, _) = setup();
    let spell = named_spell(HEALTHSTONE_SPELL, "spell_warlock_create_healthstone");
    let beast = summon_at(&mut map, RAT_ENTRY, -8946.0, -130.0);
    assert_eq!(
        map.spell_script_on_check_cast(beast, &spell, CastTarget::SelfCast),
        None,
        "non-player falls through"
    );
}

/// Healthstone: at the carry limit the cast fails silently
/// with an equip-error packet; with room it passes.
#[test]
fn healthstone_bag_full_silent() {
    let infos = test_infos();
    let (mut map, _) = setup();
    let row = || InventoryRow {
        item: ItemInstanceRow {
            creator_guid: 0,
            gift_creator_guid: 0,
            count: 1,
            duration: 0,
            charges: String::new(),
            flags: 0,
            enchantments: String::new(),
            random_property_id: 0,
            durability: 0,
            text: 0,
            item_guid: 7,
            item_id: HEALTHSTONE_ITEM,
            generated_loot: 0,
        },
        bag: 0,
        slot: 0,
    };
    let full = materialize(7, &infos, vec![row()]);
    map.add_player(full, &RespawnTimes::default(), 1_800_000_000, 0);
    let caster = map.players.keys().next().copied().expect("player added");
    let _ = map.drain_events();
    let spell = named_spell(HEALTHSTONE_SPELL, "spell_warlock_create_healthstone");
    assert_eq!(
        map.spell_script_on_check_cast(caster, &spell, CastTarget::SelfCast),
        Some(cast_result::FAILED_DONT_REPORT),
        "full bags fail silently"
    );
    let events = map.drain_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, MapEvent::Packet { to, .. } if *to == caster)),
        "equip-error packet sent"
    );
    // Same player with room passes.
    let (mut map, _) = setup();
    let roomy = materialize(8, &infos, Vec::new());
    map.add_player(roomy, &RespawnTimes::default(), 1_800_000_000, 0);
    let caster = map.players.keys().next().copied().expect("player added");
    assert_eq!(
        map.spell_script_on_check_cast(caster, &spell, CastTarget::SelfCast),
        None,
        "room passes"
    );
}

/// Frost Trap: the periodic trigger raises the trap proc
/// without error and with no proc sources nothing fires.
#[test]
fn frost_trap_trigger_raises_proc() {
    let (mut map, stores) = setup();
    let caster = summon_at(&mut map, RAT_ENTRY, -8946.0, -130.0);
    let target = summon_at(&mut map, RAGER_ENTRY, -8945.0, -130.0);
    let spell = stores.spells.spells[&13_810].clone();
    let tick = PeriodicTick {
        target,
        caster,
        spell_id: 13_810,
        aura_type: 0,
        amount: 0,
        effect_index: 0,
        misc_value: 0,
    };
    let mut trigger = Some(13_810);
    map.aura_script_on_periodic_trigger(&tick, &spell, caster, &mut trigger);
    assert!(
        map.aura_holders(target).is_empty(),
        "no proc sources, nothing fires"
    );
}

/// Cannibalize: tick-end holds the emote while power matches.
/// Observable is the `SMSG_EMOTE` broadcast
/// (`HandleEmoteCommand`), not unit state.
#[test]
fn cannibalize_tick_holds_emote() {
    let infos = test_infos();
    let (mut map, _) = setup();
    let player = materialize(9, &infos, Vec::new());
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, 0);
    let victim = map.players.keys().next().copied().expect("player added");
    let power = map.unit_power_type(victim);
    let tick = PeriodicTick {
        target: victim,
        caster: victim,
        spell_id: 20_578,
        aura_type: 0,
        amount: 0,
        effect_index: 0,
        misc_value: i32::from(power),
    };
    let _ = map.drain_events();
    map.aura_script_on_periodic_tick_end(&tick);
    assert!(
        emote_packets(&map.drain_events(), victim).contains(&398),
        "emote 398 broadcast on power match"
    );
    // Removal clears it (via the after-apply dispatch).
    map.aura_script_on_after_apply(
        victim,
        20_578,
        victim,
        false,
        AuraRemoveMode::Default,
        AuraScriptState {
            gdr_accum: 0,
            origin: None,
        },
    );
    assert!(
        emote_packets(&map.drain_events(), victim).contains(&30),
        "emote 30 broadcast on remove"
    );
}

/// `SMSG_EMOTE` emote ids broadcast toward `guid`.
fn emote_packets(events: &[MapEvent], guid: ObjectGuid) -> Vec<u32> {
    use mangos_protocol::opcode_table::opcode_id;
    events
        .iter()
        .filter_map(|e| match e {
            MapEvent::Packet { to, packet }
                if *to == guid && packet.opcode() == opcode_id::SMSG_EMOTE =>
            {
                let body = packet.body();
                if body.len() >= 4 {
                    let bytes: [u8; 4] = body[0..4].try_into().unwrap_or([0; 4]);
                    Some(u32::from_le_bytes(bytes))
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

/// Discombobulate: apply strips mount auras.
#[test]
fn discombobulate_strips_mount() {
    let (mut map, _) = setup();
    let victim = summon_at(&mut map, RAT_ENTRY, -8946.0, -130.0);
    push_holder(&mut map, victim, victim, 20_805, aura_type::MOUNTED);
    map.aura_script_on_after_apply(
        victim,
        4_060,
        victim,
        true,
        AuraRemoveMode::Default,
        AuraScriptState {
            gdr_accum: 0,
            origin: None,
        },
    );
    assert!(map.aura_holders(victim).is_empty(), "mount aura stripped");
}

/// Nefarian polymorph: apply sets a table display and scale 1.
#[test]
fn nefarian_polymorph_sets_display() {
    let (mut map, _) = setup();
    let victim = summon_at(&mut map, RAT_ENTRY, -8946.0, -130.0);
    map.aura_script_on_after_apply(
        victim,
        23_603,
        victim,
        true,
        AuraRemoveMode::Default,
        AuraScriptState {
            gdr_accum: 0,
            origin: None,
        },
    );
    let display = map.unit_value_u32(victim, offsets::UNIT_FIELD_DISPLAYID);
    assert!(
        [1060, 4473, 7898].contains(&display),
        "table display set, got {display}"
    );
    let scale = map.object_get_float_value(victim, offsets::OBJECT_FIELD_SCALE_X);
    assert!((scale - 1.0).abs() < 0.001, "scale reset, got {scale}");
}

/// Golemagg's Trust: ragers in 30yd get 20553 while the
/// caster fights.
#[test]
fn golemagg_trust_buffs_ragers() {
    let (mut map, _) = setup();
    let caster = summon_at(&mut map, RAT_ENTRY, -8948.0, -130.0);
    let rager = summon_at(&mut map, RAGER_ENTRY, -8946.0, -130.0);
    map.attack_start(caster, rager);
    assert!(map.ai_in_combat(caster), "caster fights");
    let tick = PeriodicTick {
        target: caster,
        caster,
        spell_id: 20_556,
        aura_type: 0,
        amount: 0,
        effect_index: 0,
        misc_value: 0,
    };
    map.aura_script_on_periodic_dummy(&tick);
    assert!(
        map.aura_holders(rager).iter().any(|h| h.spell_id == 20_553),
        "rager buffed"
    );
}

/// Maexxna web: the victim launches toward the caster and
/// the effect is skipped.
#[test]
fn maexxna_web_pulls_victim() {
    let infos = test_infos();
    let (mut map, _) = setup();
    let player = materialize(9, &infos, Vec::new());
    map.add_player(player, &RespawnTimes::default(), 1_800_000_000, 0);
    let victim = map.players.keys().next().copied().expect("player added");
    map.relocate_unit(victim, Position::new(20.0, 0.0, 10.0, 0.0));
    let caster = summon_at(&mut map, RAT_ENTRY, 0.0, 0.0);
    let _ = map.drain_events();
    let spell = map.stores.spells.spells[&28_434].clone();
    let mut damage = 0.0;
    let keep = map.spell_script_on_effect_execute(
        caster,
        &spell,
        victim,
        0,
        &mut damage,
        0,
        0,
        None,
        None,
        60,
        [None, None, None],
    );
    assert!(!keep, "effect skipped");
    let events = map.drain_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, MapEvent::Packet { to, .. } if *to == victim)),
        "knockback packet to victim"
    );
}
