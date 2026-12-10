//! Starting-skill seeding (JEF-269 claim A): characters are created
//! with no `character_skills` rows, so the skill window stays empty
//! and every proficiency-gated equip fails with
//! `ERR_NO_PROFICIENCY`. The oracle grants skills as a side effect
//! of learning spells (`Player::Create -> LearnDefaultSpells ->
//! AddSpell -> UpdateSpellTrainedSkills` from `SpellLearnSkill` /
//! `SkillLineAbility` data); this suite pins the Rust port on
//! fixture data mirroring the real 5875 rows for a human mage.
//!
//! Fixture spells mirror `playercreateinfo_spell` (race 1, class 8)
//! and the `skill_line_ability` rows that grant on learn
//! (`learn_on_get_skill = 2`, first ranks only):
//! 133 Fireball -> Fire (8), 168 Frost Armor -> Frost (6),
//! 204/81/522 wounded dummies -> Defense (95), 668 -> Common (98),
//! 227 -> Staves (136), 203 -> Unarmed (162), 5009 -> Wands (228),
//! 9078 -> Cloth (415), 20599 -> Human racial (754). Spell 6603
//! (Attack) links to Generic DND (183), which has no race/class
//! row and must be skipped.

use std::collections::{HashMap, HashSet};

use mangos_db::character_load::{CharacterLoad, CharacterRow};
use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
use mangos_protocol::update_field_table::offsets;
use mangos_spells::defines::effect;
use mangos_spells::entry::{SkillLineAbilityEntry, SpellEffectData, SpellEntry, SpellStore};
use mangos_world_data::player_info::{
    PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
};
use mangos_world_data::skill_info::{
    RaceClassSkill, SKILL_CATEGORY_ARMOR, SKILL_CATEGORY_LANGUAGES, SkillDbc,
};

/// Mage default spells under test (subset of the real list).
const DEFAULTS: &[u32] = &[133, 168, 204, 668, 227, 203, 5009, 9078, 20599, 6603];

fn ability(skill_id: u32, spell_id: u32, race_mask: u32, class_mask: u32) -> SkillLineAbilityEntry {
    SkillLineAbilityEntry {
        skill_id,
        spell_id,
        race_mask,
        class_mask,
        learn_on_get_skill: 2,
        ..Default::default()
    }
}

fn spell_store() -> SpellStore {
    let mut spells = SpellStore::default();
    for &id in DEFAULTS {
        spells.spells.insert(
            id,
            SpellEntry {
                id,
                ..Default::default()
            },
        );
    }
    // Profession-style SKILL-effect spell: Alchemy (171), step 1.
    let mut alchemy_effects = [
        SpellEffectData::default(),
        SpellEffectData::default(),
        SpellEffectData::default(),
    ];
    alchemy_effects[0] = SpellEffectData {
        effect: effect::SKILL,
        base_points: 1,
        misc_value: 171,
        ..Default::default()
    };
    spells.spells.insert(
        2259,
        SpellEntry {
            id: 2259,
            effects: alchemy_effects,
            ..Default::default()
        },
    );
    for (skill, spell, race_mask, class_mask) in [
        (8u32, 133u32, 0u32, 128u32),
        (6, 168, 0, 128),
        (95, 204, 0, 0),
        (98, 668, 0, 0),
        (136, 227, 0, 1493),
        (162, 203, 0, 0),
        (228, 5009, 0, 400),
        (415, 9078, 0, 1503),
        (754, 20599, 1, 0),
        (183, 6603, 0, 0),
    ] {
        spells
            .skill_line_abilities
            .push(ability(skill, spell, race_mask, class_mask));
    }
    spells
}

fn stores() -> (SpellStore, SkillDbc) {
    let spells = spell_store();
    let dbc = SkillDbc {
        categories: HashMap::from([
            (415, SKILL_CATEGORY_ARMOR),
            (98, SKILL_CATEGORY_LANGUAGES),
            (8, 7),
            (6, 7),
            (95, 6),
            (136, 6),
            (162, 6),
            (228, 6),
            (754, 6),
        ]),
        race_class: vec![
            RaceClassSkill {
                skill_id: 415,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 98,
                // Alliance races 1,3,4,7.
                race_mask: 0b0100_1101,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 8,
                class_mask: 128,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 6,
                class_mask: 128,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 95,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 136,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 162,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 228,
                class_mask: 400,
                ..Default::default()
            },
            RaceClassSkill {
                skill_id: 754,
                race_mask: 1,
                ..Default::default()
            },
        ],
        tiers: HashSet::new(),
    };
    (spells, dbc)
}

fn row(skill: u32, rows: &[(u32, u32, u32)]) -> Option<(u32, u32)> {
    rows.iter()
        .find(|row| row.0 == skill)
        .map(|row| (row.1, row.2))
}

/// Fresh human mage defaults seed every expected starting skill,
/// including Cloth (415), and skip the DND skill without a
/// race/class row.
#[test]
fn starting_rows_cover_mage_defaults() {
    let (spells, dbc) = stores();
    let rows: Vec<(u32, u32, u32)> =
        Player::starting_skill_rows(DEFAULTS, 1, 8, 1, &spells, Some(&dbc))
            .into_iter()
            .map(|row| (row.skill, row.value, row.max))
            .collect();
    // Cloth proficiency: the reported equip block.
    assert_eq!(row(415, &rows), Some((1, 1)));
    // Common: fixed 300/300.
    assert_eq!(row(98, &rows), Some((300, 300)));
    // Class, defense, and weapon skills at level cap 5.
    for skill in [8, 6, 95, 136, 162, 228, 754] {
        assert_eq!(row(skill, &rows), Some((1, 5)), "skill {skill}");
    }
    // Generic DND has no race/class row: skipped.
    assert_eq!(row(183, &rows), None);
    assert_eq!(rows.len(), 9);
    // No skill id repeats.
    let mut ids: Vec<u32> = rows.iter().map(|row| row.0).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), rows.len());
}

/// Profession spells seed through the DBC SKILL effect, not the
/// ability table.
#[test]
fn starting_rows_cover_skill_effect_spells() {
    let (spells, dbc) = stores();
    let rows = Player::starting_skill_rows(&[2259], 1, 8, 1, &spells, Some(&dbc));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].skill, 171);
    assert_eq!((rows[0].value, rows[0].max), (1, 75));
}

/// Unknown spells and missing DBC input seed nothing.
#[test]
fn starting_rows_ignore_unknown_spells() {
    let (spells, dbc) = stores();
    assert!(Player::starting_skill_rows(&[999_999], 1, 8, 1, &spells, Some(&dbc)).is_empty());
    assert!(Player::starting_skill_rows(DEFAULTS, 1, 8, 1, &spells, None).is_empty());
}

fn mage_infos() -> PlayerInfos {
    PlayerInfos::from_maps_for_tests(
        60,
        HashMap::from([(
            (1, 8),
            PlayerCreateInfo {
                map_id: 0,
                area_id: 12,
                position_x: -8949.95,
                position_y: -132.493,
                position_z: 83.5312,
                orientation: 1.5,
                display_id_m: 49,
                display_id_f: 50,
            },
        )]),
        HashMap::from([(
            8,
            vec![
                PlayerClassLevelInfo {
                    basehealth: 20,
                    basemana: 100,
                };
                60
            ],
        )]),
        HashMap::from([((1, 8), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
        vec![400; 61],
    )
}

fn mage_load(skills: Vec<mangos_db::character_load::SkillRow>) -> CharacterLoad {
    CharacterLoad {
        row: CharacterRow {
            guid: 7,
            account: 42,
            name: "Jaina".into(),
            race: 1,
            class: 8,
            gender: 1,
            level: 1,
            xp: 0,
            money: 0,
            skin: 1,
            face: 2,
            hair_style: 3,
            hair_color: 4,
            facial_hair: 5,
            bank_bag_slots: 0,
            character_flags: 0,
            position_x: -8949.95,
            position_y: -132.493,
            position_z: 83.5312,
            map: 0,
            orientation: 1.5,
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
            power3: 100,
            power4: 0,
            power5: 0,
            explored_zones: String::new(),
            ammo_id: 0,
            action_bars: 0,
            world_phase_mask: 1,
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
        skills,
        mails: vec![],
        mailed_items: vec![],
        forgotten_skills: vec![],
        pets: Vec::new(),
    }
}

fn materialize_mage(skills: Vec<mangos_db::character_load::SkillRow>, dbc: &SkillDbc) -> Player {
    let infos = mage_infos();
    let inputs = MaterializeInputs {
        infos: &infos,
        race: None,
        power_type: 0,
        display_scale: 1.0,
        model: None,
        saved_map_known: true,
        saved_map_is_instance: false,
        max_money: MAX_MONEY_AMOUNT,
        now_unix: 1_800_000_000,
        rest_rates: RestRates::default(),
        skills: Some(dbc),
        item_prototypes: None,
        quest_templates: None,
        taxi: None,
    };
    Player::materialize(mage_load(skills), &inputs).expect("materialize")
}

fn skill_field(player: &Player, slot: u16) -> (u32, u32) {
    let values = player.unit.world.object.values();
    let base = offsets::PLAYER_SKILL_INFO_1_1 + slot * 3;
    (values.get_u32(base), values.get_u32(base + 1))
}

/// Seeded rows project into the visible skill fields: the K window
/// is no longer empty (9 of 127 triplets nonzero for the mage
/// defaults above).
#[test]
fn seeded_rows_project_into_skill_fields() {
    let (spells, dbc) = stores();
    let rows = Player::starting_skill_rows(DEFAULTS, 1, 8, 1, &spells, Some(&dbc));
    let player = materialize_mage(rows, &dbc);
    let filled: Vec<(u32, u32)> = (0..127u16).map(|slot| skill_field(&player, slot)).collect();
    let nonzero: Vec<(u32, u32)> = filled
        .into_iter()
        .filter(|(_, packed)| *packed != 0)
        .collect();
    assert_eq!(nonzero.len(), 9);
    // Cloth projects as (415, value 1 / max 1).
    assert!(nonzero.contains(&(415, 1 | (1 << 16))));
    // Tail slots stay zeroed.
    assert_eq!(skill_field(&player, 126), (0, 0));
}

/// Grants merge upward and never duplicate: learning an owned
/// spell again is a no-op, and the backfill over seeded rows adds
/// nothing.
#[test]
fn learn_merges_without_duplicates() {
    let (spells, dbc) = stores();
    let rows = Player::starting_skill_rows(DEFAULTS, 1, 8, 1, &spells, Some(&dbc));
    let mut player = materialize_mage(rows, &dbc);
    let before = player.deferred.skills.len();
    for &spell in DEFAULTS {
        player.update_spell_trained_skills(spell, true, &spells, Some(&dbc));
    }
    assert_eq!(player.deferred.skills.len(), before);
}

/// Unlearning the only rank revokes the skill; re-learning
/// restores a trained weapon value from the remembered row.
#[test]
fn unlearn_revokes_and_relearn_restores() {
    let (spells, dbc) = stores();
    let mut player = materialize_mage(Vec::new(), &dbc);
    player.update_spell_trained_skills(227, true, &spells, Some(&dbc));
    assert!(player.deferred.skills.iter().any(|row| row.skill == 136));
    // Simulate training, then unlearn: the value is remembered.
    if let Some(row) = player
        .deferred
        .skills
        .iter_mut()
        .find(|row| row.skill == 136)
    {
        row.value = 4;
    }
    player.update_spell_trained_skills(227, false, &spells, Some(&dbc));
    assert!(!player.deferred.skills.iter().any(|row| row.skill == 136));
    assert_eq!(
        player
            .deferred
            .forgotten_skills
            .iter()
            .find(|row| row.skill == 136)
            .map(|row| row.value),
        Some(4)
    );
    // Re-grant restores the remembered 4, capped at the level max.
    player.update_spell_trained_skills(227, true, &spells, Some(&dbc));
    assert_eq!(
        player
            .deferred
            .skills
            .iter()
            .find(|row| row.skill == 136)
            .map(|row| (row.value, row.max)),
        Some((4, 5))
    );
}

/// Cast-time skill-step grants (`EffectLearnSkill` shape) keep the
/// higher value: training is never reset by a re-grant.
#[test]
fn skill_step_grant_keeps_trained_value() {
    let (_, dbc) = stores();
    let mut player = materialize_mage(Vec::new(), &dbc);
    player.apply_skill_step(43, 1, Some(&dbc));
    assert_eq!(
        player
            .deferred
            .skills
            .iter()
            .find(|row| row.skill == 43)
            .map(|row| (row.value, row.max)),
        Some((1, 75))
    );
    if let Some(row) = player
        .deferred
        .skills
        .iter_mut()
        .find(|row| row.skill == 43)
    {
        row.value = 10;
        row.max = 75;
    }
    player.apply_skill_step(43, 1, Some(&dbc));
    assert_eq!(
        player
            .deferred
            .skills
            .iter()
            .find(|row| row.skill == 43)
            .map(|row| (row.value, row.max)),
        Some((10, 75))
    );
}
