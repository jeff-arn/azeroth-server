//! Bot login morph (JEF-84): complete a bot's level-dependent state at
//! login so bench bots arrive production-correct with no bench-DB spell
//! or gear arrangement.
//!
//! The oracle (`CombatBotBaseAI::LearnPremadeSpecForClass` +
//! `LearnClassSpellsForLevel`, `DynamicBotAI` premade gear templates)
//! morphs every bot at spawn: `GiveLevel`, all class spells available
//! at the level, and a level-banded gear template (starter items below
//! the first template band). The Rust port had no equivalent: bots ran
//! with whatever the DB held, so bench bots needed hand-arranged spell
//! and weapon rows. This module is that equivalent, keyed by the bot's
//! own level:
//!
//! - spells: the union of taught spells from the bot class's trainer
//!   lists (`npc_trainer` + `npc_trainer_template` for
//!   `trainer_type == CLASS` templates of the bot's class), gated by
//!   the same req-level and fit checks the trainer list shows, minus
//!   talent and profession teaches. Free, like the oracle.
//! - gear: empty weapon slots (main hand, off hand, ranged) filled with
//!   the best usable level-banded pick. Armor slots are deliberately
//!   untouched: below the first template band the oracle falls back to
//!   starter items, and the bench donors already wear those.
//!
//! Both arms are additive-only (never replace or remove) and idempotent:
//! a bot that already knows its spells and holds weapons morphs to a
//! no-op, which is the production login-path regression story.

use std::collections::BTreeSet;

use mangos_guid::ObjectGuid;
use mangos_spells::defines::effect;
use mangos_world_data::creature_template::UNIT_NPC_FLAG_TRAINER;
use mangos_world_data::item_prototype::{ItemPrototype, allowed_equip_slots};

use mangos_db::character_load::InventoryRow;
use mangos_world_data::trainer_spells::TrainerSpell;

use crate::inventory::{BAG_MAIN, InvPos, NULL_SLOT, SLOT_MAIN_HAND, SLOT_OFF_HAND, SLOT_RANGED};
use crate::map::Map;

/// Class-trainer list kind (`TRAINER_TYPE_CLASS` in `trainer.rs`).
const TRAINER_TYPE_CLASS: u32 = 0;
/// Dual-wield teach spell (mirrors `can_dual_wield`).
const DUAL_WIELD_SPELL: u32 = 674;
/// Weapon inventory class: the gear arm only fills weapon slots.
const ITEM_CLASS_WEAPON: u32 = 2;
/// Grey quality never fills a slot (excludes `Monster -` placeholders).
const MIN_MORPH_QUALITY: u32 = 1;
/// Item-level headroom above the bot's level for banded picks (keeps
/// req-0 placeholder rows with inflated item levels out of the band).
const GEAR_BAND_HEADROOM: u32 = 5;
/// Secondary professions (mirrors `trainer.rs`).
const SECONDARY_PROFESSIONS: [u32; 3] = [356, 185, 129];
/// Profession skill category (mirrors `trainer.rs`).
const SKILL_CATEGORY_PROFESSION: i32 = 11;

/// Outcome of one bot-login morph (server-log evidence).
#[derive(Clone, Debug, Default)]
pub struct BotMorphOutcome {
    pub level: u32,
    pub spells_learned: Vec<u32>,
    pub gear_granted: Vec<(u8, u32)>,
}

impl Map {
    /// Complete a bot's level-dependent state at login (JEF-84).
    /// Additive-only and idempotent: known spells are skipped, filled
    /// slots are left alone.
    pub fn morph_bot_at_login(&mut self, guid: ObjectGuid) -> BotMorphOutcome {
        let mut outcome = BotMorphOutcome::default();
        let Some(entry) = self.players.get(&guid) else {
            return outcome;
        };
        let (class_id, level) = {
            let player = &entry.player;
            (player.unit.class(), player.unit.level())
        };
        outcome.level = level;
        for trigger in self.morph_spell_triggers(guid, class_id, level) {
            if self.learn_spell_full(guid, trigger) {
                outcome.spells_learned.push(trigger);
            }
        }
        for slot in [SLOT_MAIN_HAND, SLOT_OFF_HAND, SLOT_RANGED] {
            if let Some(item_id) = self.morph_weapon_slot(guid, slot, class_id, level) {
                outcome.gear_granted.push((slot, item_id));
            }
        }
        outcome
    }

    /// Taught-spell ids the bot's class trainers offer at its level, in
    /// learn order (req level, rank, id). Same fit gate the trainer list
    /// shows; talent and profession teaches excluded.
    fn morph_spell_triggers(&self, guid: ObjectGuid, class_id: u8, level: u32) -> Vec<u32> {
        let Some(entry) = self.players.get(&guid) else {
            return Vec::new();
        };
        let player = &entry.player;
        let mut triggers: BTreeSet<(u32, u32, u32)> = BTreeSet::new();
        for (_, info) in self.stores.creature_templates.iter() {
            if info.npc_flags & UNIT_NPC_FLAG_TRAINER == 0
                || info.trainer_type != TRAINER_TYPE_CLASS
                || info.trainer_class != u32::from(class_id)
            {
                continue;
            }
            let mut rows: Vec<&TrainerSpell> = Vec::new();
            if let Some(data) = self.stores.trainer_spells.creature_spells(info.entry) {
                rows.extend(data.spells.iter());
            }
            if info.trainer_id != 0
                && let Some(data) = self.stores.trainer_spells.template_spells(info.trainer_id)
            {
                rows.extend(data.spells.iter());
            }
            for row in rows {
                let Some(wrapper) = self.stores.spells.get(row.spell) else {
                    continue;
                };
                if wrapper.effects.first().map_or(0, |e| e.effect) != effect::LEARN_SPELL {
                    continue;
                }
                let trigger = wrapper.effects.first().map_or(0, |e| e.trigger_spell);
                let Some(taught) = self.stores.spells.get(trigger) else {
                    continue;
                };
                if taught.spell_level == 0 || row.req_level > level {
                    continue;
                }
                if !self.is_spell_fit_by_class_and_race(player, trigger) {
                    continue;
                }
                if self.stores.spells.talent_spell_pos(trigger).is_some() {
                    continue;
                }
                if self.morph_teaches_profession(trigger) {
                    continue;
                }
                if self.player_knows_spell(guid, trigger) {
                    continue;
                }
                let rank = self.stores.spells.spell_rank(trigger);
                triggers.insert((row.req_level, rank, trigger));
            }
        }
        triggers
            .into_iter()
            .map(|(_, _, trigger)| trigger)
            .collect()
    }

    /// Whether the taught spell opens a profession (first rank or
    /// otherwise): those stays with profession trainers, never the
    /// class morph. Weapon and armor proficiency teaches pass.
    fn morph_teaches_profession(&self, trigger: u32) -> bool {
        let Some(skill) = self.stores.spells.profession_skill_of_spell(trigger) else {
            return false;
        };
        self.stores.skills.category(skill) == Some(SKILL_CATEGORY_PROFESSION)
            || SECONDARY_PROFESSIONS.contains(&skill)
    }

    /// Fill one empty weapon slot with the best usable level-banded
    /// pick. Returns the granted item id, or `None` when the slot is
    /// filled, nothing usable exists, or storage is full.
    fn morph_weapon_slot(
        &mut self,
        guid: ObjectGuid,
        slot: u8,
        class_id: u8,
        level: u32,
    ) -> Option<u32> {
        let occupied = |rows: &[InventoryRow]| rows.iter().any(|r| r.bag == 0 && r.slot == slot);
        if self
            .players
            .get(&guid)
            .is_none_or(|e| occupied(&e.player.deferred.inventory))
        {
            return None;
        }
        // A two-hander in the main hand closes the off hand.
        if slot == SLOT_OFF_HAND
            && self.players.get(&guid).is_some_and(|e| {
                e.player.deferred.inventory.iter().any(|r| {
                    r.bag == 0
                        && r.slot == SLOT_MAIN_HAND
                        && self
                            .inv_proto(r.item.item_id)
                            .is_some_and(|p| p.inventory_type == 17)
                })
            })
        {
            return None;
        }
        let dual_wield = self.players.get(&guid).is_some_and(|e| {
            e.player
                .deferred
                .spells
                .iter()
                .any(|s| s.spell == DUAL_WIELD_SPELL)
        });
        let mut candidates: Vec<(u32, u32, u32)> = Vec::new();
        for proto in self.stores.item_prototypes.iter() {
            if !Self::morph_proto_in_band(proto, level) {
                continue;
            }
            if !allowed_equip_slots(proto, u32::from(class_id), dual_wield)
                .into_iter()
                .flatten()
                .any(|s| s == slot)
            {
                continue;
            }
            candidates.push((proto.item_level, proto.quality, proto.item_id));
        }
        candidates.sort_unstable();
        // Best-first: satisfy (oracle `SatisfyItemRequirements` order)
        // then gate, so bare shells without weapon skills still equip.
        // A learned proficiency for a rejected candidate is benign and
        // logged through the normal learn path.
        let mut picked: Option<ItemPrototype> = None;
        for (_, _, item_id) in candidates.into_iter().rev() {
            let Some(proto) = self.inv_proto(item_id).cloned() else {
                continue;
            };
            if let Some(teach) = Self::proficiency_spell(&proto)
                && !self.player_knows_spell(guid, teach)
            {
                self.learn_spell_full(guid, teach);
            }
            let usable = self.players.get(&guid).is_some_and(|e| {
                self.can_equip_item(&e.player, slot, &proto, None, false)
                    .is_ok()
            });
            if usable {
                picked = Some(proto);
                break;
            }
        }
        let proto = picked?;
        let player = &self.players.get(&guid)?.player;
        let dests = self
            .can_store_auto(player, BAG_MAIN, NULL_SLOT, &proto, 1, false, None)
            .ok()?;
        let row = self.new_item_row(&proto, 1);
        let placed = self.store_new_item(guid, &row, &dests)?;
        self.send_new_item(guid, &placed, 1);
        // Fresh grants land in the backpack (`bag == 0`); anything else
        // (a merge into a stacked row) is left in the bags.
        if placed.bag != 0 {
            return None;
        }
        self.auto_equip_item(guid, InvPos::new(BAG_MAIN, placed.slot));
        let item_id = proto.item_id;
        let equipped = self.players.get(&guid).is_some_and(|e| {
            e.player
                .deferred
                .inventory
                .iter()
                .any(|r| r.bag == 0 && r.slot == slot && r.item.item_id == item_id)
        });
        equipped.then_some(item_id)
    }

    /// Proficiency teach spell for a weapon subclass, transcribed from
    /// the oracle (`ItemPrototype::GetProficiencySpell`): the morph
    /// learns it before equipping, mirroring
    /// `SatisfyItemRequirements`. Armor subclasses are absent on
    /// purpose — the gear arm fills weapon slots only.
    fn proficiency_spell(proto: &ItemPrototype) -> Option<u32> {
        if proto.class != ITEM_CLASS_WEAPON {
            return None;
        }
        match proto.subclass {
            0 => Some(196),
            1 => Some(197),
            2 => Some(264),
            3 => Some(266),
            4 => Some(198),
            5 => Some(199),
            6 => Some(200),
            7 => Some(201),
            8 => Some(202),
            10 => Some(227),
            15 => Some(1180),
            16 => Some(2567),
            18 => Some(5011),
            19 => Some(5009),
            _ => None,
        }
    }

    /// Level-band gate for morph gear picks: weapons at or below the
    /// bot's level, with item-level headroom so req-0 placeholder rows
    /// (inflated item levels, `Monster -`/`Deprecated` names) stay out.
    fn morph_proto_in_band(proto: &ItemPrototype, level: u32) -> bool {
        if proto.class != ITEM_CLASS_WEAPON {
            return false;
        }
        if proto.required_level > level {
            return false;
        }
        if proto.item_level > level.saturating_add(GEAR_BAND_HEADROOM) {
            return false;
        }
        if proto.quality < MIN_MORPH_QUALITY {
            return false;
        }
        if proto.required_skill != 0 || proto.required_spell != 0 {
            return false;
        }
        if proto.name.starts_with("Monster - ") || proto.name.starts_with("Deprecated") {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod morph_tests {
    //! Offline pins for the JEF-84 login morph: trainer-spell
    //! resolution (level, talent, profession gates) and weapon-slot
    //! fills (banding, filled-slot and two-hander guards, idempotency).

    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;

    use mangos_db::character_load::{CharacterLoad, CharacterRow, ItemInstanceRow};
    use mangos_entities::player::{MAX_MONEY_AMOUNT, MaterializeInputs, Player, RestRates};
    use mangos_guid::ObjectGuid;
    use mangos_spells::defines::effect as spell_effect;
    use mangos_spells::entry::{
        SkillLineAbilityEntry, SpellEffectData, SpellEntry, TalentSpellPos,
    };
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::item_prototype::ItemPrototype;
    use mangos_world_data::player_info::{
        PlayerClassLevelInfo, PlayerCreateInfo, PlayerInfos, PlayerLevelInfo,
    };
    use mangos_world_data::skill_info::{RaceClassSkill, SkillDbc};
    use mangos_world_data::trainer_spells::{TrainerSpell, TrainerSpellData, TrainerStores};

    use crate::WorldRng;
    use crate::inventory::{SLOT_MAIN_HAND, SLOT_OFF_HAND};
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    /// Wrapper spell teaching `trigger` at `req_level`.
    const WRAPPER_OK: u32 = 9001;
    const TRIGGER_OK: u32 = 9002;
    /// Template-list wrapper teaching a second spell at req 10.
    const WRAPPER_TEMPLATE: u32 = 9010;
    const TRIGGER_TEMPLATE: u32 = 9011;
    /// Above-level wrapper (req 20): never learned at 11.
    const WRAPPER_HIGH: u32 = 9003;
    const TRIGGER_HIGH: u32 = 9004;
    /// Talent wrapper: skipped (talents are not in the morph triple).
    const WRAPPER_TALENT: u32 = 9005;
    const TRIGGER_TALENT: u32 = 9006;
    /// Profession wrapper: stays with profession trainers.
    const WRAPPER_PROF: u32 = 9007;
    const TRIGGER_PROF: u32 = 9008;
    const BLACKSMITHING: u32 = 164;

    fn learn_wrapper(id: u32, trigger: u32) -> SpellEntry {
        SpellEntry {
            id,
            effects: [
                SpellEffectData {
                    effect: spell_effect::LEARN_SPELL,
                    trigger_spell: trigger,
                    ..Default::default()
                },
                SpellEffectData::default(),
                SpellEffectData::default(),
            ],
            ..Default::default()
        }
    }

    fn taught(id: u32, level: u32) -> SpellEntry {
        SpellEntry {
            id,
            name: format!("spell{id}"),
            spell_level: level,
            effects: Default::default(),
            ..Default::default()
        }
    }

    fn prof_taught(id: u32, level: u32) -> SpellEntry {
        let mut entry = taught(id, level);
        entry.effects[1] = SpellEffectData {
            effect: spell_effect::SKILL,
            misc_value: i32::try_from(BLACKSMITHING).unwrap_or(0),
            ..Default::default()
        };
        entry
    }

    fn ability(skill_id: u32, spell_id: u32) -> SkillLineAbilityEntry {
        SkillLineAbilityEntry {
            skill_id,
            spell_id,
            race_mask: 0,
            class_mask: 0,
            learn_on_get_skill: 2,
            ..Default::default()
        }
    }

    fn trainer_row(spell: u32, req_level: u32) -> TrainerSpell {
        TrainerSpell {
            spell,
            spell_cost: 0,
            req_skill: 0,
            req_skill_value: 0,
            req_level,
        }
    }

    /// One-handed sword in the L11 band.
    fn sword_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: 7001,
            name: "Morphic Sword".to_string(),
            class: 2,
            subclass: 7,
            inventory_type: 13,
            allowable_class: 1,
            allowable_race: 16,
            quality: 1,
            item_level: 8,
            required_level: 1,
            stackable: 1,
            max_durability: 30,
            ..Default::default()
        }
    }

    /// Two-hander at the top of the L11 band: beats the sword.
    fn axe_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: 7002,
            name: "Morphic Axe".to_string(),
            class: 2,
            subclass: 5,
            inventory_type: 17,
            allowable_class: 1,
            allowable_race: 16,
            quality: 2,
            item_level: 15,
            required_level: 10,
            stackable: 1,
            max_durability: 40,
            ..Default::default()
        }
    }

    /// Out-of-band placeholder: req-0 row with an inflated item level.
    fn monster_proto() -> ItemPrototype {
        ItemPrototype {
            item_id: 7003,
            name: "Monster - Axe".to_string(),
            class: 2,
            subclass: 5,
            inventory_type: 17,
            allowable_class: 1,
            allowable_race: 16,
            quality: 0,
            item_level: 50,
            required_level: 0,
            stackable: 1,
            ..Default::default()
        }
    }

    fn warrior_infos() -> PlayerInfos {
        PlayerInfos::from_maps_for_tests(
            60,
            HashMap::from([(
                (5, 1),
                PlayerCreateInfo {
                    map_id: 0,
                    area_id: 12,
                    position_x: 522.0,
                    position_y: 1626.0,
                    position_z: 105.0,
                    orientation: 0.0,
                    display_id_m: 57,
                    display_id_f: 58,
                },
            )]),
            HashMap::from([(
                1,
                vec![
                    PlayerClassLevelInfo {
                        basehealth: 40,
                        basemana: 0,
                    };
                    60
                ],
            )]),
            HashMap::from([((5, 1), vec![PlayerLevelInfo { stats: [20; 5] }; 60])]),
            vec![400; 61],
        )
    }

    fn warrior_load(guid: u32) -> CharacterLoad {
        CharacterLoad {
            row: CharacterRow {
                guid,
                account: 42,
                name: format!("Morph{guid}"),
                race: 5,
                class: 1,
                gender: 1,
                level: 11,
                xp: 0,
                money: 0,
                skin: 1,
                face: 2,
                hair_style: 3,
                hair_color: 4,
                facial_hair: 5,
                bank_bag_slots: 0,
                character_flags: 0,
                position_x: 522.0,
                position_y: 1626.0,
                position_z: 105.0,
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
            skills: vec![],
            mails: vec![],
            mailed_items: vec![],
            forgotten_skills: vec![],
            pets: Vec::new(),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn morph_stores() -> WorldStores {
        let mut stores = WorldStores::empty();
        for entry in [
            learn_wrapper(WRAPPER_OK, TRIGGER_OK),
            taught(TRIGGER_OK, 6),
            learn_wrapper(WRAPPER_TEMPLATE, TRIGGER_TEMPLATE),
            taught(TRIGGER_TEMPLATE, 10),
            learn_wrapper(WRAPPER_HIGH, TRIGGER_HIGH),
            taught(TRIGGER_HIGH, 18),
            learn_wrapper(WRAPPER_TALENT, TRIGGER_TALENT),
            taught(TRIGGER_TALENT, 6),
            learn_wrapper(WRAPPER_PROF, TRIGGER_PROF),
            prof_taught(TRIGGER_PROF, 6),
        ] {
            stores.spells.spells.insert(entry.id, entry);
        }
        for spell in [
            WRAPPER_OK,
            TRIGGER_OK,
            WRAPPER_TEMPLATE,
            TRIGGER_TEMPLATE,
            WRAPPER_HIGH,
            TRIGGER_HIGH,
            WRAPPER_TALENT,
            TRIGGER_TALENT,
            WRAPPER_PROF,
            TRIGGER_PROF,
        ] {
            stores.spells.skill_line_abilities.push(ability(26, spell));
        }
        // Proficiency teaches (spells 201/199): grant skills 43/172
        // on learn so the sword/axe pass the use gate.
        for (id, skill) in [(201, 43), (199, 160)] {
            stores.spells.spells.insert(
                id,
                SpellEntry {
                    id,
                    name: format!("teach{id}"),
                    ..Default::default()
                },
            );
            stores.spells.skill_line_abilities.push(ability(skill, id));
        }
        stores.spells.talent_spell_pos.insert(
            TRIGGER_TALENT,
            TalentSpellPos {
                talent_id: 1,
                rank: 0,
            },
        );
        stores.skills = SkillDbc {
            categories: HashMap::from([(BLACKSMITHING, 11), (43, 6), (160, 6)]),
            race_class: vec![
                RaceClassSkill {
                    skill_id: 43,
                    ..Default::default()
                },
                RaceClassSkill {
                    skill_id: 160,
                    ..Default::default()
                },
            ],
            tiers: HashSet::new(),
        };
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(vec![
            CreatureInfo {
                entry: 900,
                npc_flags: 0x10,
                trainer_type: TRAINER_TYPE_CLASS,
                trainer_class: 1,
                trainer_id: 77,
                ..Default::default()
            },
            // Wrong-class trainer: never consulted for a warrior.
            CreatureInfo {
                entry: 901,
                npc_flags: 0x10,
                trainer_type: TRAINER_TYPE_CLASS,
                trainer_class: 5,
                ..Default::default()
            },
        ]);
        stores.trainer_spells = TrainerStores::from_maps_for_tests(
            HashMap::from([(
                900,
                TrainerSpellData {
                    spells: vec![
                        trainer_row(WRAPPER_OK, 6),
                        trainer_row(WRAPPER_HIGH, 20),
                        trainer_row(WRAPPER_TALENT, 6),
                        trainer_row(WRAPPER_PROF, 6),
                    ],
                    trainer_type: TRAINER_TYPE_CLASS,
                },
            )]),
            HashMap::from([(
                77,
                TrainerSpellData {
                    spells: vec![trainer_row(WRAPPER_TEMPLATE, 10)],
                    trainer_type: TRAINER_TYPE_CLASS,
                },
            )]),
            HashMap::new(),
        );
        stores.item_prototypes.insert_for_tests(sword_proto());
        stores.item_prototypes.insert_for_tests(axe_proto());
        stores.item_prototypes.insert_for_tests(monster_proto());
        stores
    }

    fn setup(guid: u32) -> (Map, ObjectGuid) {
        let infos = warrior_infos();
        let stores = Arc::new(morph_stores());
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::clone(&stores),
            WorldRng::from_seed(7),
        );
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
            skills: Some(&stores.skills),
            item_prototypes: None,
            quest_templates: None,
            taxi: None,
        };
        let player = Player::materialize(warrior_load(guid), &inputs).expect("materialize");
        let guid = player.unit.guid();
        let respawns = mangos_world_data::spawn_support::RespawnTimes::default();
        map.add_player(player, &respawns, 1_800_000_000, 0);
        (map, guid)
    }

    /// Creature + template trainer lists resolve to the in-band,
    /// fittable teaches in learn order.
    #[test]
    fn learns_class_trainer_spells_in_order() {
        let (mut map, guid) = setup(101);
        let outcome = map.morph_bot_at_login(guid);
        assert_eq!(outcome.level, 11);
        assert_eq!(outcome.spells_learned, vec![TRIGGER_OK, TRIGGER_TEMPLATE]);
        let entry = map.players.get(&guid).expect("player");
        assert!(
            entry
                .player
                .deferred
                .spells
                .iter()
                .any(|r| r.spell == TRIGGER_OK)
        );
        assert!(
            entry
                .player
                .deferred
                .spells
                .iter()
                .any(|r| r.spell == TRIGGER_TEMPLATE)
        );
    }

    /// Above-level, talent, and profession teaches are skipped; the
    /// wrong-class trainer is never consulted.
    #[test]
    fn skips_gated_teaches() {
        let (mut map, guid) = setup(102);
        let outcome = map.morph_bot_at_login(guid);
        assert!(!outcome.spells_learned.contains(&TRIGGER_HIGH));
        assert!(!outcome.spells_learned.contains(&TRIGGER_TALENT));
        assert!(!outcome.spells_learned.contains(&TRIGGER_PROF));
        let entry = map.players.get(&guid).expect("player");
        for id in [TRIGGER_HIGH, TRIGGER_TALENT, TRIGGER_PROF] {
            assert!(!entry.player.deferred.spells.iter().any(|r| r.spell == id));
        }
    }

    /// Best in-band pick fills the empty main hand; the placeholder
    /// row and the weaker sword lose.
    #[test]
    fn fills_main_hand_with_best_banded_pick() {
        let (mut map, guid) = setup(103);
        let outcome = map.morph_bot_at_login(guid);
        assert_eq!(
            outcome.gear_granted,
            vec![(SLOT_MAIN_HAND, axe_proto().item_id)]
        );
        let entry = map.players.get(&guid).expect("player");
        assert!(entry.player.deferred.inventory.iter().any(|r| r.bag == 0
            && r.slot == SLOT_MAIN_HAND
            && r.item.item_id == axe_proto().item_id));
    }

    /// A two-hander in the main hand closes the off hand; filled slots
    /// are never replaced and a second morph is a full no-op.
    #[test]
    fn two_hander_closes_offhand_and_morph_is_idempotent() {
        let (mut map, guid) = setup(104);
        let first = map.morph_bot_at_login(guid);
        assert!(first.gear_granted.iter().any(|(s, _)| *s == SLOT_MAIN_HAND));
        assert!(!first.gear_granted.iter().any(|(s, _)| *s == SLOT_OFF_HAND));
        let second = map.morph_bot_at_login(guid);
        assert!(second.spells_learned.is_empty());
        assert!(second.gear_granted.is_empty());
        let entry = map.players.get(&guid).expect("player");
        assert_eq!(
            entry
                .player
                .deferred
                .spells
                .iter()
                .filter(|r| r.spell == TRIGGER_OK)
                .count(),
            1
        );
    }

    /// A pre-equipped weapon is kept: the morph never replaces gear.
    #[test]
    fn keeps_pre_equipped_weapon() {
        let (mut map, guid) = setup(105);
        let item_guid = map.stores.generate_item_guid();
        map.players
            .get_mut(&guid)
            .expect("player")
            .player
            .deferred
            .inventory
            .push(InventoryRow {
                item: ItemInstanceRow {
                    creator_guid: 0,
                    gift_creator_guid: 0,
                    count: 1,
                    duration: 0,
                    charges: String::new(),
                    flags: 0,
                    enchantments: String::new(),
                    random_property_id: 0,
                    durability: sword_proto().max_durability as u16,
                    text: 0,
                    item_guid,
                    item_id: sword_proto().item_id,
                    generated_loot: 0,
                },
                bag: 0,
                slot: SLOT_MAIN_HAND,
            });
        let outcome = map.morph_bot_at_login(guid);
        assert!(
            !outcome
                .gear_granted
                .iter()
                .any(|(s, _)| *s == SLOT_MAIN_HAND)
        );
        let entry = map.players.get(&guid).expect("player");
        assert!(entry.player.deferred.inventory.iter().any(|r| r.bag == 0
            && r.slot == SLOT_MAIN_HAND
            && r.item.item_id == sword_proto().item_id));
    }

    /// Banding rejects the out-of-band placeholder even when it is the
    /// only main-hand candidate.
    #[test]
    fn band_gate_rejects_placeholders() {
        assert!(!Map::morph_proto_in_band(&monster_proto(), 11));
        assert!(Map::morph_proto_in_band(&axe_proto(), 11));
        assert!(!Map::morph_proto_in_band(&axe_proto(), 9));
    }
}
