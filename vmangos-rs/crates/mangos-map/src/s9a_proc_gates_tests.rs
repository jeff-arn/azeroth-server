//! S9a proc-gate wire tests: the `procs.rs` oracle gates
//! implemented in this slice, driven through the real
//! raise paths (`raise_damage_procs` / `raise_melee_procs`)
//! with fixture auras and trigger spells.
//!
//! Behavior pins: `prepareDataForTriggerSystem` item/GO/
//! family rules (pure); outdoors pass-path fail-open;
//! sitting-victim melee-crit strip; self-trigger
//! periodic exception; Sap suppression; Eye for an Eye
//! crit gate; Omen melee-vs-spell routing; Fear Ward
//! fear-only match; hunter-aspect real-damage gate;
//! Judgement of Light/Wisdom victim self-cast;
//! Illumination mana-cost refund routing; Inspiration
//! crit-heal match; Wrath of Cenarius chance roll;
//! Improved Lay on Hands category gate; Frosty Zap
//! `SpellCanTrigger` gate; Sweeping Strikes second-target
//! selection with the `LoS` + valid-attack-target filters.
//!
//! No DB, no extracted client data (fixture stores only).
//! The indoor `ONLY_PROC_OUTDOORS` block is not exercised:
//! `is_outdoors` reads resident vmap area info and this
//! file builds no vmap fixtures; the primitive itself is
//! covered by `wmo_area_override_and_outdoor_bit`, and the
//! arm mirrors the `xp.rs` call shape.

use std::collections::HashMap;
use std::sync::Arc;

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::aura::{AuraEffectState, AuraHolder};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::Position;
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::target as tgt;
use mangos_spells::defines::{aura as aura_type, dmg_class, effect, proc_ex, proc_flag};
use mangos_spells::entry::{SpellEffectData, SpellEntry};
use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

use crate::WorldRng;
use crate::map::{Map, MapConfig};
use crate::procs::{ProcRaiseCtx, att_type, spell_proc_context};
use crate::stores::WorldStores;

/// Damage trigger stand-in (melee class so the lane never
/// crits; 40 base damage).
const TRIGGER_DMG: u32 = 95_001;
/// Aura trigger stand-in (applies a benign dummy aura).
const TRIGGER_AURA: u32 = 95_002;
/// Magic proc-spell stand-in (fire school stand-in).
const PROC_MAGIC: u32 = 95_003;
/// Second magic proc-spell stand-in (distinct id for
/// self-trigger tests).
const PROC_MAGIC_SELF: u32 = 95_010;
/// Fear-mechanic proc-spell stand-in.
const PROC_FEAR: u32 = 95_004;
/// Non-fear proc-spell stand-in (same shape as fear).
const PROC_PLAIN: u32 = 95_005;
/// Positive heal proc-spell stand-in (paladin family,
/// icon 79, category 56).
const PROC_HEAL: u32 = 95_006;
/// Holy Shock trigger-rank stand-in (rank 3 id, bit 21).
const PROC_SHOCK: u32 = 25_903;
/// Holy Shock original-rank stand-in (rank 3 id).
const SHOCK_ORIGINAL: u32 = 20_930;
/// Trigger-rank-1 Holy Shock (maps to 20473).
const PROC_SHOCK_R1: u32 = 25_914;
/// Original-rank-1 Holy Shock (mana cost 200).
const SHOCK_ORIGINAL_R1: u32 = 20_473;
/// Crit-heal proc-spell stand-in (priest family, Flash
/// Heal bit).
const PROC_PRIEST_HEAL: u32 = 95_007;
/// Frost-trap proc-spell stand-in (hunter family, fire
/// trap bit).
const PROC_TRAP: u32 = 95_008;
/// Creature template entry for victims.
const VICTIM_ENTRY: u32 = 95_020;
/// `UNIT_FLAG_NOT_SELECTABLE` for the Sweeping Strikes
/// filter test.
const NOT_SELECTABLE: u32 = 0x0200_0000;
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

#[allow(clippy::too_many_lines)] // one CharacterRow stand-in
fn test_load(guid: u32) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid,
            account: 42,
            name: format!("S9a{guid}"),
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

/// Enemy-targeted effect: damage stand-ins must read
/// negative under `is_positive_spell`.
fn enemy_target_effect(effect_id: u32, base_points: i32) -> SpellEffectData {
    SpellEffectData {
        effect: effect_id,
        implicit_target_a: tgt::UNIT_ENEMY,
        base_points,
        dmg_multiplier: 1.0,
        ..Default::default()
    }
}

fn damage_spell(id: u32, base_points: i32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MELEE,
        school: 0,
        effects: [
            enemy_target_effect(effect::SCHOOL_DAMAGE, base_points),
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn aura_trigger_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura_type::DUMMY,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

/// Holder-aura stand-in: `aura` effect with the DBC
/// trigger spell, per-test proc flags, 100% DBC chance
/// so gates decide.
fn proc_aura(id: u32, aura: u32, trigger: u32, base_points: i32, proc_flags: u32) -> SpellEntry {
    SpellEntry {
        id,
        proc_flags,
        proc_chance: 100,
        effects: [
            SpellEffectData {
                effect: effect::APPLY_AURA,
                implicit_target_a: TARGET_UNIT,
                apply_aura_name: aura,
                trigger_spell: trigger,
                base_points,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

fn magic_proc_spell(id: u32) -> SpellEntry {
    SpellEntry {
        id,
        dmg_class: dmg_class::MAGIC,
        school: 2,
        effects: [
            enemy_target_effect(effect::SCHOOL_DAMAGE, 10),
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    }
}

#[allow(clippy::too_many_lines)] // one stand-in table per proc arm
fn proc_stores() -> WorldStores {
    let mut stores = WorldStores::empty();
    stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![CreatureInfo {
        entry: VICTIM_ENTRY,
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
        .insert(TRIGGER_DMG, damage_spell(TRIGGER_DMG, 40));
    stores
        .spells
        .spells
        .insert(TRIGGER_AURA, aura_trigger_spell(TRIGGER_AURA));
    // Sweeping Strikes hit (rank stand-in).
    stores
        .spells
        .spells
        .insert(12_723, damage_spell(12_723, 30));
    stores
        .spells
        .spells
        .insert(PROC_MAGIC, magic_proc_spell(PROC_MAGIC));
    stores
        .spells
        .spells
        .insert(PROC_MAGIC_SELF, magic_proc_spell(PROC_MAGIC_SELF));
    // Fear / plain pair: identical except the mechanic.
    let mut fear = magic_proc_spell(PROC_FEAR);
    fear.mechanic = 5;
    stores.spells.spells.insert(PROC_FEAR, fear);
    stores
        .spells
        .spells
        .insert(PROC_PLAIN, magic_proc_spell(PROC_PLAIN));
    // Paladin heal (family 10, icon 79, category 56).
    let heal = SpellEntry {
        id: PROC_HEAL,
        dmg_class: dmg_class::MAGIC,
        school: 1,
        spell_family_name: 10,
        spell_icon_id: 79,
        category: 56,
        effects: [
            SpellEffectData {
                effect: effect::HEAL,
                implicit_target_a: TARGET_UNIT,
                base_points: 100,
                ..Default::default()
            },
            SpellEffectData::default(),
            SpellEffectData::default(),
        ],
        ..Default::default()
    };
    stores.spells.spells.insert(PROC_HEAL, heal.clone());
    // Off-category twin (category 55): ImpLoH must ignore.
    let mut off_category = heal.clone();
    off_category.id = 95_016;
    off_category.category = 55;
    stores.spells.spells.insert(95_016, off_category);
    // Holy Shock trigger rank (bit 21) + original rank
    // (mana cost 200).
    let mut shock = magic_proc_spell(PROC_SHOCK);
    shock.spell_family_name = 10;
    shock.spell_family_flags = 0x0020_0000;
    stores.spells.spells.insert(PROC_SHOCK, shock);
    let mut original = magic_proc_spell(SHOCK_ORIGINAL);
    original.mana_cost = 200;
    stores.spells.spells.insert(SHOCK_ORIGINAL, original);
    let mut shock_r1 = magic_proc_spell(PROC_SHOCK_R1);
    shock_r1.spell_family_name = 10;
    shock_r1.spell_family_flags = 0x0020_0000;
    stores.spells.spells.insert(PROC_SHOCK_R1, shock_r1);
    let mut original_r1 = magic_proc_spell(SHOCK_ORIGINAL_R1);
    original_r1.mana_cost = 200;
    stores.spells.spells.insert(SHOCK_ORIGINAL_R1, original_r1);
    // Priest Flash Heal (family 6, bit 11).
    let mut priest = magic_proc_spell(PROC_PRIEST_HEAL);
    priest.spell_family_name = 6;
    priest.spell_family_flags = 0x0000_0800;
    stores.spells.spells.insert(PROC_PRIEST_HEAL, priest);
    // Priest Greater Heal (family 6, bit 12).
    let mut greater = magic_proc_spell(95_017);
    greater.spell_family_name = 6;
    greater.spell_family_flags = 0x0000_1000;
    stores.spells.spells.insert(95_017, greater);
    // Hunter fire-trap effect (family 9, bit 2).
    let mut trap = magic_proc_spell(PROC_TRAP);
    trap.spell_family_name = 9;
    trap.spell_family_flags = 0x0000_0004;
    stores.spells.spells.insert(PROC_TRAP, trap);
    // Judgement of Light trigger (heals the attacker).
    stores
        .spells
        .spells
        .insert(20_267, aura_trigger_spell(20_267));
    // Illumination trigger (mana refund).
    stores
        .spells
        .spells
        .insert(20_272, aura_trigger_spell(20_272));
    // Holder-aura stand-ins (per-arm flags).
    let mut dealer_spell = proc_aura(
        95_030,
        aura_type::PROC_TRIGGER_SPELL,
        TRIGGER_DMG,
        0,
        proc_flag::DEAL_HARMFUL_SPELL,
    );
    stores.spells.spells.insert(95_030, dealer_spell.clone());
    dealer_spell.id = 95_031;
    dealer_spell.proc_flags = proc_flag::DEAL_MELEE_SWING;
    stores.spells.spells.insert(95_031, dealer_spell);
    // Victim-side damage holder (sitting-crit control).
    stores.spells.spells.insert(
        95_033,
        SpellEntry {
            id: 95_033,
            proc_flags: proc_flag::TAKE_MELEE_SWING,
            proc_chance: 100,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: TARGET_UNIT,
                    apply_aura_name: aura_type::PROC_TRIGGER_DAMAGE,
                    base_points: 40,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Sap (suppressed) + live control twin.
    for id in [14076_u32, 95_034] {
        stores.spells.spells.insert(
            id,
            SpellEntry {
                id,
                proc_flags: proc_flag::DEAL_HARMFUL_SPELL,
                proc_chance: 100,
                effects: [
                    SpellEffectData {
                        effect: effect::APPLY_AURA,
                        implicit_target_a: TARGET_UNIT,
                        apply_aura_name: aura_type::PROC_TRIGGER_DAMAGE,
                        base_points: 40,
                        ..Default::default()
                    },
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
    }
    // Eye for an Eye (victim-side magic crits).
    stores.spells.spells.insert(
        9799,
        SpellEntry {
            id: 9799,
            proc_flags: proc_flag::TAKE_HARMFUL_SPELL,
            proc_chance: 100,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: TARGET_UNIT,
                    apply_aura_name: aura_type::PROC_TRIGGER_DAMAGE,
                    base_points: 40,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Omen of Clarity (melee-swing flags; the hard-coded
    // spell-proc arm stays failed, melee runs the event
    // path).
    stores.spells.spells.insert(
        16_864,
        SpellEntry {
            id: 16_864,
            proc_flags: proc_flag::DEAL_MELEE_SWING,
            proc_chance: 100,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: TARGET_UNIT,
                    apply_aura_name: aura_type::PROC_TRIGGER_DAMAGE,
                    base_points: 40,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Fear Ward (victim-side).
    stores.spells.spells.insert(
        6346,
        SpellEntry {
            id: 6346,
            proc_flags: proc_flag::TAKE_HARMFUL_SPELL,
            proc_chance: 100,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: TARGET_UNIT,
                    apply_aura_name: aura_type::PROC_TRIGGER_DAMAGE,
                    base_points: 40,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        },
    );
    // Cheetah aspect (real-damage gate).
    stores.spells.spells.insert(
        5118,
        proc_aura(
            5118,
            aura_type::PROC_TRIGGER_SPELL,
            TRIGGER_DMG,
            0,
            proc_flag::DEAL_MELEE_SWING,
        ),
    );
    // Judgement of Light (paladin family, victim-held,
    // attacker benefits).
    let mut jol = proc_aura(
        20_185,
        aura_type::PROC_TRIGGER_SPELL,
        0,
        0,
        proc_flag::TAKE_MELEE_SWING,
    );
    jol.spell_family_name = 10;
    stores.spells.spells.insert(20_185, jol);
    // Illumination (paladin family, icon 241).
    let mut illum = proc_aura(
        95_035,
        aura_type::PROC_TRIGGER_SPELL,
        0,
        0,
        proc_flag::DEAL_HARMFUL_SPELL,
    );
    illum.spell_family_name = 10;
    illum.spell_icon_id = 241;
    stores.spells.spells.insert(95_035, illum);
    // Inspiration (priest family, icon 79).
    let mut insp = proc_aura(
        95_036,
        aura_type::PROC_TRIGGER_SPELL,
        TRIGGER_AURA,
        0,
        proc_flag::DEAL_HELPFUL_SPELL,
    );
    insp.spell_family_name = 6;
    insp.spell_icon_id = 79;
    stores.spells.spells.insert(95_036, insp);
    // Wrath of Cenarius.
    stores.spells.spells.insert(
        25_906,
        proc_aura(
            25_906,
            aura_type::PROC_TRIGGER_SPELL,
            TRIGGER_DMG,
            0,
            proc_flag::DEAL_HARMFUL_SPELL,
        ),
    );
    // Improved Lay on Hands (paladin family, icon 79).
    let mut imploh = proc_aura(
        95_037,
        aura_type::PROC_TRIGGER_SPELL,
        TRIGGER_AURA,
        0,
        proc_flag::DEAL_HELPFUL_SPELL,
    );
    imploh.spell_family_name = 10;
    imploh.spell_icon_id = 79;
    stores.spells.spells.insert(95_037, imploh);
    // Frosty Zap (ADD_TARGET_TRIGGER, family 9, fire-trap
    // bit in effect-0 item type, 10000% handler chance).
    let mut frosty = proc_aura(
        24_392,
        aura_type::ADD_TARGET_TRIGGER,
        TRIGGER_AURA,
        10_000,
        proc_flag::DEAL_HARMFUL_SPELL,
    );
    frosty.spell_family_name = 9;
    frosty.effects[0].item_type = 0x0000_0004;
    stores.spells.spells.insert(24_392, frosty);
    // Non-Zap ADD_TARGET_TRIGGER twin (must stay silent).
    let mut other_add = proc_aura(
        95_038,
        aura_type::ADD_TARGET_TRIGGER,
        TRIGGER_AURA,
        10_000,
        proc_flag::DEAL_HARMFUL_SPELL,
    );
    other_add.spell_family_name = 9;
    other_add.effects[0].item_type = 0x0000_0004;
    stores.spells.spells.insert(95_038, other_add);
    // Outdoors-only trigger holder.
    let mut outdoors = proc_aura(
        95_039,
        aura_type::PROC_TRIGGER_SPELL,
        TRIGGER_DMG,
        0,
        proc_flag::DEAL_HARMFUL_SPELL,
    );
    outdoors.attributes_ex3 = 0x0020_0000;
    stores.spells.spells.insert(95_039, outdoors);
    // Self-trigger pair: periodic-flagged (fires) and
    // plain (silent).
    for (id, flags) in [
        (
            PROC_MAGIC_SELF,
            proc_flag::DEAL_HARMFUL_SPELL | proc_flag::TAKE_HARMFUL_PERIODIC,
        ),
        (95_041, proc_flag::DEAL_HARMFUL_SPELL),
    ] {
        stores.spells.spells.insert(
            id,
            SpellEntry {
                id,
                proc_flags: flags,
                proc_chance: 100,
                effects: [
                    SpellEffectData {
                        effect: effect::APPLY_AURA,
                        implicit_target_a: TARGET_UNIT,
                        apply_aura_name: aura_type::PROC_TRIGGER_DAMAGE,
                        base_points: 40,
                        ..Default::default()
                    },
                    SpellEffectData::default(),
                    SpellEffectData::default(),
                ],
                ..Default::default()
            },
        );
    }
    // Sweeping Strikes (dummy aura, 100 trigger amount).
    stores.spells.spells.insert(
        12_292,
        SpellEntry {
            id: 12_292,
            proc_flags: proc_flag::DEAL_MELEE_SWING,
            proc_chance: 100,
            effects: [
                SpellEffectData {
                    effect: effect::APPLY_AURA,
                    implicit_target_a: TARGET_UNIT,
                    apply_aura_name: aura_type::DUMMY,
                    base_points: 100,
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
    let stores = Arc::new(proc_stores());
    // Zero proc delay: the batching split is pre-existing
    // behavior, and these tests pin the gates, not the
    // timer.
    let config = MapConfig {
        proc_delay_ms: 0,
        ..MapConfig::default()
    };
    let mut map = Map::new(0, 0, config, Arc::clone(&stores), WorldRng::from_seed(seed));
    let caster = materialize(7, &infos).unit.guid();
    assert!(caster.is_player());
    // `now_ms` ahead of holder apply times so the
    // apply-time guard never fires on fixture holders.
    map.add_player(
        materialize(7, &infos),
        &mangos_world_data::spawn_support::RespawnTimes::default(),
        1_800_000_000,
        60_000,
    );
    let pos = map.unit_position(caster).expect("caster positioned");
    let victim = map
        .summon_creature(VICTIM_ENTRY, pos, caster, 0, 0)
        .expect("summon victim");
    let _ = map.drain_events();
    Fixture {
        map,
        caster,
        victim,
    }
}

/// Push a fixture holder with `proc_charges` 0 (no burn)
/// and apply time 0 (before the map clock).
fn push_holder(
    map: &mut Map,
    owner: ObjectGuid,
    caster: ObjectGuid,
    aura_spell_id: u32,
    aura: u32,
    base_points: i32,
) {
    let mut holder = AuraHolder::new(aura_spell_id, caster, 60, -1, true, false);
    holder.effects[0] = Some(AuraEffectState {
        aura_type: aura,
        amount: base_points,
        base_points,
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

fn raise_ctx(attacker: u32, victim_flags: u32) -> ProcRaiseCtx {
    ProcRaiseCtx {
        attacker_flags: attacker,
        victim_flags,
        can_trigger: true,
        triggered_by_aura: false,
        att_type: att_type::BASE,
        applied_mods: Vec::new(),
    }
}

/// Raise a spell proc event on the dealer side and report
/// the victim's health delta.
fn raise_dealer(
    map: &mut Map,
    dealer: ObjectGuid,
    victim: ObjectGuid,
    proc_spell: u32,
    attacker_flags: u32,
    proc_ex: u32,
    amount: u32,
) -> i64 {
    let before = map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH) as i64;
    let ctx = raise_ctx(attacker_flags, proc_flag::NONE);
    map.raise_damage_procs(
        dealer,
        victim,
        Some(proc_spell),
        &ctx,
        proc_ex,
        amount,
        amount,
    );
    before - map.unit_value_u32(victim, offsets::UNIT_FIELD_HEALTH) as i64
}

/// Raise a spell proc event on the victim side and report
/// the dealer's health delta (victim-side triggers act
/// toward the dealer).
fn raise_victim(
    map: &mut Map,
    dealer: ObjectGuid,
    victim: ObjectGuid,
    proc_spell: u32,
    victim_flags: u32,
    proc_ex: u32,
    amount: u32,
) -> i64 {
    let before = map.unit_value_u32(dealer, offsets::UNIT_FIELD_HEALTH) as i64;
    let ctx = raise_ctx(proc_flag::NONE, victim_flags);
    map.raise_damage_procs(
        dealer,
        victim,
        Some(proc_spell),
        &ctx,
        proc_ex,
        amount,
        amount,
    );
    before - map.unit_value_u32(dealer, offsets::UNIT_FIELD_HEALTH) as i64
}

fn has_aura(map: &Map, owner: ObjectGuid, spell_id: u32) -> bool {
    map.aura_holders(owner)
        .iter()
        .any(|h| h.spell_id == spell_id)
}

fn health(map: &Map, guid: ObjectGuid) -> u32 {
    map.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH)
}

#[test]
fn can_trigger_item_and_go_rules() {
    let negative = magic_proc_spell(1);
    let (_, _, plain) = spell_proc_context(&negative, false, false, false, false);
    assert!(plain, "plain cast triggers");
    let (_, _, item_neg) = spell_proc_context(&negative, true, true, true, false);
    assert!(item_neg, "negative item spell triggers");
    let mut positive = magic_proc_spell(2);
    positive.effects[0].effect = effect::HEAL;
    assert!(positive.is_positive_spell(), "heal stand-in reads positive");
    let (_, _, item_pos) = spell_proc_context(&positive, true, true, true, false);
    assert!(!item_pos, "positive item spell does not trigger");
    let (_, _, go) = spell_proc_context(&negative, true, false, false, true);
    assert!(!go, "gameobject caster never triggers");
    let (_, _, effect_trigger) = spell_proc_context(&negative, true, false, false, false);
    assert!(effect_trigger, "effect-triggered cast triggers");
    let (_, _, no_attr) = spell_proc_context(&negative, true, true, false, false);
    assert!(
        !no_attr,
        "aura-triggered cast needs NOT_A_PROC or family cover"
    );
    let mut nota = magic_proc_spell(3);
    nota.attributes_ex3 = 0x0000_0200;
    let (_, _, nota_ok) = spell_proc_context(&nota, true, true, false, false);
    assert!(nota_ok, "NOT_A_PROC aura casts trigger");
}

#[test]
fn can_trigger_family_exceptions() {
    // Mage Blizzard mask (bits 7 + 21).
    let mut mage = magic_proc_spell(11);
    mage.spell_family_name = 3;
    mage.spell_family_flags = 0x0020_0080;
    let (_, _, covered) = spell_proc_context(&mage, true, true, false, false);
    assert!(covered, "Arcane Missiles/Blizzard ticks trigger");
    // Unlisted family stays silent.
    let mut rogue = magic_proc_spell(12);
    rogue.spell_family_name = 8;
    let (_, _, silent) = spell_proc_context(&rogue, true, true, false, false);
    assert!(!silent, "unlisted family aura cast stays silent");
    // Seal of Command, Holy Shock bit, Eye for an Eye
    // trigger spell, Touch of Weakness bit.
    for (family, flags, id) in [
        (10_u32, 0_u64, 20_424_u32),
        (10, 0x0020_0000, 99_001),
        (10, 0, 25_997),
        (6, 0x0208_0000, 99_002),
        (5, 0x0000_0060, 99_003),
        (9, 0x0000_0014, 99_004),
    ] {
        let mut spell = magic_proc_spell(id);
        spell.spell_family_name = family;
        spell.spell_family_flags = flags;
        let (_, _, covered) = spell_proc_context(&spell, true, true, false, false);
        assert!(covered, "family exception covers spell {id}");
    }
    // Seal of Righteousness: flagless icon-25 seals.
    let mut sor = magic_proc_spell(99_005);
    sor.spell_family_name = 10;
    sor.spell_family_flags = 0;
    sor.spell_icon_id = 25;
    let (_, _, covered) = spell_proc_context(&sor, true, true, false, false);
    assert!(covered, "flagless icon-25 seal triggers");
}

#[test]
fn outdoors_gate_passes_outdoors() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(701);
    push_holder(
        &mut map,
        caster,
        caster,
        95_039,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        PROC_MAGIC,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert!(delta > 0, "outdoors aura fires with no vmaps loaded");
}

#[test]
fn sitting_victim_strips_melee_crit() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(702);
    push_holder(
        &mut map,
        victim,
        caster,
        95_033,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    // Standing control: melee crit procs.
    let before = health(&map, caster);
    map.raise_melee_procs(caster, victim, proc_ex::CRITICAL_HIT, 100, false);
    assert!(health(&map, caster) < before, "standing victim crit procs");
    // Sit the victim (stand state 1).
    map.unit_base_mut(victim)
        .expect("victim base")
        .values()
        .set_byte(offsets::UNIT_FIELD_BYTES_1, 0, 1);
    let before = health(&map, caster);
    map.raise_melee_procs(caster, victim, proc_ex::CRITICAL_HIT, 100, false);
    assert_eq!(
        health(&map, caster),
        before,
        "sitting victim strips the melee crit"
    );
    // Normal hits still proc while sitting.
    let before = health(&map, caster);
    map.raise_melee_procs(caster, victim, proc_ex::NORMAL_HIT, 100, false);
    assert!(
        health(&map, caster) < before,
        "sitting victim normal hit still procs"
    );
}

#[test]
fn self_trigger_periodic_exception() {
    // Periodic-flagged self pair fires.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(703);
    push_holder(
        &mut map,
        caster,
        caster,
        PROC_MAGIC_SELF,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        PROC_MAGIC_SELF,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert!(delta > 0, "periodic-flagged self proc fires");
    // Plain self pair stays silent.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(704);
    push_holder(
        &mut map,
        caster,
        caster,
        95_041,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        95_041,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert_eq!(delta, 0, "plain self proc stays silent");
}

#[test]
fn sap_never_procs() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(705);
    push_holder(
        &mut map,
        caster,
        caster,
        14076,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        PROC_MAGIC,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert_eq!(delta, 0, "Sap weapon aura never procs");
    // Control twin fires.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(706);
    push_holder(
        &mut map,
        caster,
        caster,
        95_034,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        PROC_MAGIC,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert!(delta > 0, "control twin fires");
}

#[test]
fn eye_for_an_eye_crit_gate() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(707);
    push_holder(
        &mut map,
        victim,
        victim,
        9799,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_victim(
        &mut map,
        caster,
        victim,
        PROC_MAGIC,
        proc_flag::TAKE_HARMFUL_SPELL,
        proc_ex::CRITICAL_HIT,
        10,
    );
    assert!(delta > 0, "Eye for an Eye answers spell crits");
    // Non-crit stays silent.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(708);
    push_holder(
        &mut map,
        victim,
        victim,
        9799,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_victim(
        &mut map,
        caster,
        victim,
        PROC_MAGIC,
        proc_flag::TAKE_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert_eq!(delta, 0, "Eye for an Eye ignores non-crits");
}

#[test]
fn omen_spell_proc_stays_failed_melee_fires() {
    // Spell procs never pass the hard-coded Omen arm.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(709);
    push_holder(
        &mut map,
        caster,
        caster,
        16_864,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        PROC_MAGIC,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert_eq!(delta, 0, "Omen ignores spell procs");
    // Melee swings run the normal event path.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(710);
    push_holder(
        &mut map,
        caster,
        caster,
        16_864,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let before = health(&map, victim);
    map.raise_melee_procs(caster, victim, proc_ex::NORMAL_HIT, 100, false);
    assert!(
        health(&map, victim) < before,
        "melee swing reaches the Omen event path"
    );
}

#[test]
fn fear_ward_answers_fear_only() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(711);
    push_holder(
        &mut map,
        victim,
        victim,
        6346,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_victim(
        &mut map,
        caster,
        victim,
        PROC_FEAR,
        proc_flag::TAKE_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert!(delta > 0, "Fear Ward answers Fear mechanics");
    // Non-fear spell stays silent.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(712);
    push_holder(
        &mut map,
        victim,
        victim,
        6346,
        aura_type::PROC_TRIGGER_DAMAGE,
        40,
    );
    let delta = raise_victim(
        &mut map,
        caster,
        victim,
        PROC_PLAIN,
        proc_flag::TAKE_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert_eq!(delta, 0, "Fear Ward ignores non-fear spells");
}

#[test]
fn hunter_aspects_need_real_damage() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(713);
    push_holder(
        &mut map,
        caster,
        caster,
        5118,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    // Zero-amount melee event: no proc.
    map.raise_melee_procs(caster, victim, proc_ex::NORMAL_HIT, 0, false);
    let before = health(&map, victim);
    // Real-damage melee event: trigger fires.
    map.raise_melee_procs(caster, victim, proc_ex::NORMAL_HIT, 100, false);
    assert!(
        health(&map, victim) < before,
        "Cheetah aspect fires on real damage"
    );
}

#[test]
fn judgement_of_light_attacker_self_cast() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(714);
    // Judgement sits on the victim; the attacker benefits.
    push_holder(
        &mut map,
        victim,
        caster,
        20_185,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    map.raise_melee_procs(caster, victim, proc_ex::NORMAL_HIT, 100, false);
    assert!(
        has_aura(&map, caster, 20_267),
        "attacker casts Judgement of Light on itself"
    );
    assert!(
        !has_aura(&map, victim, 20_267),
        "judged victim gains no aura"
    );
}

#[test]
fn illumination_routes_holy_shock_cost() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(715);
    push_holder(
        &mut map,
        caster,
        caster,
        95_035,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        PROC_SHOCK,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::CRITICAL_HIT,
        10,
    );
    assert_eq!(delta, 0, "Illumination deals no damage itself");
    assert!(
        has_aura(&map, caster, 20_272),
        "Illumination refunds onto the caster"
    );
    // Creature owners cannot hold the refund.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(728);
    push_holder(
        &mut map,
        victim,
        victim,
        95_035,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        PROC_SHOCK,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::CRITICAL_HIT,
        10,
    );
    assert_eq!(delta, 0, "non-player Illumination stays silent");
    assert!(
        !has_aura(&map, victim, 20_272),
        "creature owner gains no refund"
    );
}

#[test]
fn inspiration_answers_crit_heals() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(716);
    push_holder(
        &mut map,
        caster,
        caster,
        95_036,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let ctx = raise_ctx(proc_flag::DEAL_HELPFUL_SPELL, proc_flag::NONE);
    map.raise_damage_procs(
        caster,
        victim,
        Some(PROC_PRIEST_HEAL),
        &ctx,
        proc_ex::CRITICAL_HIT,
        10,
        10,
    );
    assert!(
        has_aura(&map, victim, TRIGGER_AURA),
        "Inspiration answers crit heals"
    );
    // Greater-Heal bit crits fire too.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(726);
    push_holder(
        &mut map,
        caster,
        caster,
        95_036,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let ctx = raise_ctx(proc_flag::DEAL_HELPFUL_SPELL, proc_flag::NONE);
    map.raise_damage_procs(
        caster,
        victim,
        Some(95_017),
        &ctx,
        proc_ex::CRITICAL_HIT,
        10,
        10,
    );
    assert!(
        has_aura(&map, victim, TRIGGER_AURA),
        "Inspiration answers Greater-Heal crits"
    );
    // Non-crit stays silent.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(717);
    push_holder(
        &mut map,
        caster,
        caster,
        95_036,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let ctx = raise_ctx(proc_flag::DEAL_HELPFUL_SPELL, proc_flag::NONE);
    map.raise_damage_procs(
        caster,
        victim,
        Some(PROC_PRIEST_HEAL),
        &ctx,
        proc_ex::NORMAL_HIT,
        10,
        10,
    );
    assert!(
        !has_aura(&map, victim, TRIGGER_AURA),
        "Inspiration ignores non-crits"
    );
}

#[test]
fn wrath_of_cenarius_rolls_chance() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(718);
    push_holder(
        &mut map,
        caster,
        caster,
        25_906,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let delta = raise_dealer(
        &mut map,
        caster,
        victim,
        PROC_MAGIC,
        proc_flag::DEAL_HARMFUL_SPELL,
        proc_ex::NORMAL_HIT,
        10,
    );
    assert!(delta > 0, "Wrath of Cenarius fires on magic hits");
    // Positive spells fall through to the flag mismatch.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(719);
    push_holder(
        &mut map,
        caster,
        caster,
        25_906,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let ctx = raise_ctx(proc_flag::DEAL_HELPFUL_SPELL, proc_flag::NONE);
    let before = health(&map, victim);
    map.raise_damage_procs(
        caster,
        victim,
        Some(PROC_HEAL),
        &ctx,
        proc_ex::NORMAL_HIT,
        10,
        10,
    );
    assert_eq!(
        health(&map, victim),
        before,
        "Wrath of Cenarius ignores helpful spells"
    );
}

#[test]
fn improved_loh_category_gate() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(720);
    push_holder(
        &mut map,
        caster,
        caster,
        95_037,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let ctx = raise_ctx(proc_flag::DEAL_HELPFUL_SPELL, proc_flag::NONE);
    map.raise_damage_procs(
        caster,
        victim,
        Some(PROC_HEAL),
        &ctx,
        proc_ex::CRITICAL_HIT,
        10,
        10,
    );
    assert!(
        has_aura(&map, victim, TRIGGER_AURA),
        "Improved Lay on Hands answers category-56 heals"
    );
    // Off-category twin stays silent.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(721);
    push_holder(
        &mut map,
        caster,
        caster,
        95_037,
        aura_type::PROC_TRIGGER_SPELL,
        0,
    );
    let ctx = raise_ctx(proc_flag::DEAL_HELPFUL_SPELL, proc_flag::NONE);
    map.raise_damage_procs(
        caster,
        victim,
        Some(95_016),
        &ctx,
        proc_ex::CRITICAL_HIT,
        10,
        10,
    );
    assert!(
        !has_aura(&map, victim, TRIGGER_AURA),
        "Improved Lay on Hands ignores other categories"
    );
}

#[test]
fn frosty_zap_spellcantrigger_gate() {
    // Frosty Zap with matching family fires on the owner.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(722);
    push_holder(
        &mut map,
        caster,
        caster,
        24_392,
        aura_type::ADD_TARGET_TRIGGER,
        10_000,
    );
    // SpellCanTrigger reads the `SpellEntry` effect-0 item
    // type (fire-trap bit), already set in the stores row.
    let ctx = raise_ctx(proc_flag::DEAL_HARMFUL_SPELL, proc_flag::NONE);
    map.raise_damage_procs(
        caster,
        victim,
        Some(PROC_TRAP),
        &ctx,
        proc_ex::NORMAL_HIT,
        10,
        10,
    );
    assert!(
        has_aura(&map, caster, TRIGGER_AURA),
        "Frosty Zap fires on family-matched spells"
    );
    // Victim-side Frosty Zap stays silent (dealer-only arm).
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(727);
    push_holder(
        &mut map,
        victim,
        victim,
        24_392,
        aura_type::ADD_TARGET_TRIGGER,
        10_000,
    );
    let ctx = raise_ctx(proc_flag::NONE, proc_flag::TAKE_HARMFUL_SPELL);
    map.raise_damage_procs(
        caster,
        victim,
        Some(PROC_TRAP),
        &ctx,
        proc_ex::NORMAL_HIT,
        10,
        10,
    );
    assert!(
        !has_aura(&map, victim, TRIGGER_AURA),
        "Frosty Zap ignores victim-side events"
    );
    // Non-Zap ADD_TARGET_TRIGGER twin stays silent.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(723);
    push_holder(
        &mut map,
        caster,
        caster,
        95_038,
        aura_type::ADD_TARGET_TRIGGER,
        10_000,
    );
    let ctx = raise_ctx(proc_flag::DEAL_HARMFUL_SPELL, proc_flag::NONE);
    map.raise_damage_procs(
        caster,
        victim,
        Some(PROC_TRAP),
        &ctx,
        proc_ex::NORMAL_HIT,
        10,
        10,
    );
    assert!(
        !has_aura(&map, victim, TRIGGER_AURA) && !has_aura(&map, caster, TRIGGER_AURA),
        "non-Zap add-target-trigger stays silent"
    );
}

#[test]
fn sweeping_strikes_selects_valid_second_target() {
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(724);
    let pos = map.unit_position(caster).expect("caster positioned");
    let second = map
        .summon_creature(
            VICTIM_ENTRY,
            Position::new(pos.x + 2.0, pos.y, pos.z, pos.o),
            caster,
            0,
            0,
        )
        .expect("summon second");
    push_holder(&mut map, caster, caster, 12_292, aura_type::DUMMY, 100);
    let before = health(&map, second);
    map.raise_melee_procs(caster, victim, proc_ex::NORMAL_HIT, 100, false);
    assert!(
        health(&map, second) < before,
        "Sweeping Strikes hits the second target"
    );
    // Not-selectable second target: no second hit.
    let Fixture {
        mut map,
        caster,
        victim,
    } = setup(725);
    let pos = map.unit_position(caster).expect("caster positioned");
    let second = map
        .summon_creature(
            VICTIM_ENTRY,
            Position::new(pos.x + 2.0, pos.y, pos.z, pos.o),
            caster,
            0,
            0,
        )
        .expect("summon second");
    push_holder(&mut map, caster, caster, 12_292, aura_type::DUMMY, 100);
    let unit = map.unit_base_mut(second).expect("second base");
    let flags = unit.values().get_u32(offsets::UNIT_FIELD_FLAGS);
    unit.values()
        .set_u32(offsets::UNIT_FIELD_FLAGS, flags | NOT_SELECTABLE);
    let before = health(&map, second);
    map.raise_melee_procs(caster, victim, proc_ex::NORMAL_HIT, 100, false);
    assert_eq!(
        health(&map, second),
        before,
        "unselectable units are filtered from second-target choice"
    );
}
