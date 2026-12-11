//! Zone-data driver: extracted zone JSON into planner datums.
//!
//! Decision 100 (`docs/BOT_LEVELING_DESIGN.md`, proving grounds; JEF-100):
//! the bench bots quest Silverpine driven *only* by planner + skills +
//! extracted data — no per-quest scripting. This module is the data leg:
//! it parses one `scripts/extract_zone_data.py` document (schema 1,
//! `data/zones/silverpine.json`) into [`QuestDatum`] / [`GrindSpotDatum`] /
//! [`ZoneDatum`] without staging per-zone knowledge in weights or code.
//!
//! Field mapping (the JEF-98 handoff contract, mirrored from the
//! `scripts/bot_sim.py` oracle):
//!
//! - `unsoloable` from the quest `type` (elite 1, raid 62, dungeon 81;
//!   escort 84 stays soloable — it runs through `EscortObjective`);
//! - quest `exclusive_group` carried verbatim (Silverpine has none, the
//!   Barrens has two) for the planner's accept filter;
//! - objective hotspot = nearest cluster to the bot, `Deliver` / `Talk`
//!   objectives carry the turn-in point (oracle `Zone.objective_point`);
//! - mob level = `creature_level[1]`, else the quest level (oracle
//!   `objective_mob_level`; `collect_drop` always uses the quest level
//!   because drop-source levels are not in the zone JSON yet);
//! - survival = `1 - expected_damage_pct` from the per-class oracle table
//!   (the hunter factor assumes a live pet — see JEF-85);
//! - grind `mob_level` = `min(range top, level + cap offset)` (oracle
//!   `grind_until`) with survival from the same class model;
//! - `ZoneDatum.exit_level` = the zone `quest_level_band` top (24 for
//!   Silverpine), so exit is scored from data, not a magic number.
//!
//! Bench-only surface: pure parsing and mapping, no file I/O (callers hand
//! over the JSON text) and no world reads. Production bots behave exactly
//! as before until a later slice wires the planner in.

use std::fmt::{Display, Formatter, Result as FmtResult};

use serde_json::{Map, Value};

use crate::Class;
use crate::planner::{GrindSpotDatum, ObjectiveDatum, ObjectiveKind, QuestDatum, ZoneDatum};

/// Parse/mapping failure with the JSON path that broke.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneDataError(pub String);

impl Display for ZoneDataError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.0)
    }
}

/// Oracle class combat model (`CLASS_MODELS` in `scripts/bot_sim.py`).
/// Closed-form TTK/damage inputs; `damage_taken_factor` folds mitigation,
/// pets, and kiting into one composite. The hunter row assumes a live pet
/// at the bot's level — the bench stand-in until JEF-85 tames one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClassModel {
    /// 1.12 race id the oracle benches for this class (5 Undead, 8 Troll).
    pub race_id: u8,
    /// Base + per-level white DPS.
    pub dps_base: f32,
    /// Base + per-level white DPS.
    pub dps_per_level: f32,
    /// Base + per-level max HP.
    pub hp_base: f32,
    /// Base + per-level max HP.
    pub hp_per_level: f32,
    /// Base + per-level max mana (0 for rage classes).
    pub mana_base: f32,
    /// Base + per-level max mana (0 for rage classes).
    pub mana_per_level: f32,
    /// Mitigation / pet / kiting composite (warrior 0.75, hunter 0.55,
    /// priest 0.50 — priest folds Power Word: Shield into survival and pays
    /// in mana instead).
    pub damage_taken_factor: f32,
    /// Fraction of max mana one kill costs.
    pub mana_per_kill_pct: f32,
}

/// Oracle class table for the three golden classes. Anything else is `None`
/// — the driver fails closed rather than planning on invented numbers.
#[must_use]
pub const fn class_model(class: Class) -> Option<ClassModel> {
    match class {
        Class::Warrior => Some(ClassModel {
            race_id: 5,
            dps_base: 9.0,
            dps_per_level: 2.2,
            hp_base: 90.0,
            hp_per_level: 22.0,
            mana_base: 0.0,
            mana_per_level: 0.0,
            damage_taken_factor: 0.75,
            mana_per_kill_pct: 0.0,
        }),
        Class::Hunter => Some(ClassModel {
            race_id: 8,
            dps_base: 10.0,
            dps_per_level: 2.4,
            hp_base: 80.0,
            hp_per_level: 18.0,
            mana_base: 60.0,
            mana_per_level: 16.0,
            damage_taken_factor: 0.55,
            mana_per_kill_pct: 0.06,
        }),
        Class::Priest => Some(ClassModel {
            race_id: 5,
            dps_base: 8.0,
            dps_per_level: 2.0,
            hp_base: 70.0,
            hp_per_level: 15.0,
            mana_base: 80.0,
            mana_per_level: 20.0,
            damage_taken_factor: 0.5,
            mana_per_kill_pct: 0.25,
        }),
        _ => None,
    }
}

/// Game values stay far below 2^24, exactly representable in `f32`.
#[allow(
    clippy::cast_precision_loss,
    reason = "game amounts stay below 2^24, exactly representable"
)]
fn f32_of(value: u32) -> f32 {
    value as f32
}

/// World coordinates (~1e3 with 2 decimals) fit `f32` with room to spare.
#[allow(
    clippy::cast_precision_loss,
    reason = "yard coordinates need ~5 significant digits, f32 carries 7"
)]
fn f32_of_f64(value: f64) -> f32 {
    value as f32
}

/// Vanilla-style mob HP (oracle `mob_hp` mirror).
#[must_use]
pub fn mob_hp(mob_level: u32) -> f32 {
    let level = f32_of(mob_level);
    20.0 * level + 4.5 * level.powf(1.6)
}

/// Mean fraction of max HP one kill costs (oracle `expected_damage_pct`
/// mirror). The driver's survival input; the planner blends and floors it.
#[must_use]
pub fn expected_damage_pct(model: &ClassModel, bot_level: u32, mob_level: u32) -> f32 {
    let level = f32_of(bot_level);
    let mob = f32_of(mob_level);
    let over = (mob - level).max(0.0);
    let dps = (model.dps_base + model.dps_per_level * level) * (1.0 - 0.07 * over).max(0.55);
    let ttk = mob_hp(mob_level) / dps.max(1.0);
    let mob_dps = 1.6 * mob * (1.0 + 0.18 * over) * model.damage_taken_factor;
    let max_hp = model.hp_base + model.hp_per_level * level;
    mob_dps * ttk / max_hp.max(1.0)
}

/// Expected survival of one pull, 0..1 (oracle `estimate_quest` blend input).
#[must_use]
pub fn pull_survival(model: &ClassModel, bot_level: u32, mob_level: u32) -> f32 {
    (1.0 - expected_damage_pct(model, bot_level, mob_level)).clamp(0.0, 1.0)
}

// === Raw document access ===

fn err(path: &str, what: &str) -> ZoneDataError {
    ZoneDataError(format!("{path}: {what}"))
}

fn object<'a>(value: &'a Value, path: &str) -> Result<&'a Map<String, Value>, ZoneDataError> {
    value
        .as_object()
        .ok_or_else(|| err(path, "expected object"))
}

fn field<'a>(
    obj: &'a Map<String, Value>,
    doc: &str,
    key: &str,
) -> Result<&'a Value, ZoneDataError> {
    obj.get(key)
        .ok_or_else(|| err(doc, &format!("missing {key}")))
}

fn req_u32(obj: &Map<String, Value>, doc: &str, key: &str) -> Result<u32, ZoneDataError> {
    field(obj, doc, key)?
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| err(doc, &format!("{key} is not a u32")))
}

fn req_i32(obj: &Map<String, Value>, doc: &str, key: &str) -> Result<i32, ZoneDataError> {
    field(obj, doc, key)?
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| err(doc, &format!("{key} is not an i32")))
}

fn req_bool(obj: &Map<String, Value>, doc: &str, key: &str) -> Result<bool, ZoneDataError> {
    field(obj, doc, key)?
        .as_bool()
        .ok_or_else(|| err(doc, &format!("{key} is not a bool")))
}

fn req_str<'a>(
    obj: &'a Map<String, Value>,
    doc: &str,
    key: &str,
) -> Result<&'a str, ZoneDataError> {
    field(obj, doc, key)?
        .as_str()
        .ok_or_else(|| err(doc, &format!("{key} is not a string")))
}

fn req_array<'a>(
    obj: &'a Map<String, Value>,
    doc: &str,
    key: &str,
) -> Result<&'a [Value], ZoneDataError> {
    field(obj, doc, key)?
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| err(doc, &format!("{key} is not an array")))
}

/// One parsed zone document, ready to hand datums to the planner.
pub struct RawZone {
    doc: Value,
}

impl RawZone {
    /// Parse one extractor document (schema 1).
    ///
    /// # Errors
    ///
    /// Returns [`ZoneDataError`] when the text is not JSON or the top
    /// level is not the extractor's object shape.
    pub fn parse(json: &str) -> Result<Self, ZoneDataError> {
        let doc: Value = serde_json::from_str(json)
            .map_err(|parse| ZoneDataError(format!("invalid zone JSON: {parse}")))?;
        if !doc
            .as_object()
            .is_some_and(|obj| obj.contains_key("quests"))
        {
            return Err(err("<root>", "not an extracted zone document (no quests)"));
        }
        Ok(Self { doc })
    }

    fn quests_raw(&self) -> Result<&[Value], ZoneDataError> {
        object(&self.doc, "<root>")?
            .get("quests")
            .and_then(|quests| quests.as_array())
            .map(Vec::as_slice)
            .ok_or_else(|| err("<root>", "missing quests array"))
    }

    /// Total quests in the document (implementable plus needs-review).
    ///
    /// # Errors
    ///
    /// Returns [`ZoneDataError`] when the quest list is missing.
    pub fn quest_total(&self) -> Result<usize, ZoneDataError> {
        Ok(self.quests_raw()?.len())
    }

    /// Quests the extractor flags implementable (the planner's pool).
    ///
    /// # Errors
    ///
    /// Returns [`ZoneDataError`] when the quest list is malformed.
    pub fn implementable_total(&self) -> Result<usize, ZoneDataError> {
        let mut total = 0;
        for (index, quest) in self.quests_raw()?.iter().enumerate() {
            let doc = format!("quests[{index}]");
            let obj = object(quest, &doc)?;
            let classification = object(
                field(obj, &doc, "classification")?,
                &format!("{doc}.classification"),
            )?;
            if req_bool(
                classification,
                &format!("{doc}.classification"),
                "implementable",
            )? {
                total += 1;
            }
        }
        Ok(total)
    }

    /// Hub centers (`[x, y]` yards) for spawn placement.
    ///
    /// # Errors
    ///
    /// Returns [`ZoneDataError`] when hubs or their centers are malformed.
    pub fn hub_centers(&self) -> Result<Vec<[f32; 2]>, ZoneDataError> {
        let root = object(&self.doc, "<root>")?;
        let hubs = req_array(root, "<root>", "hubs")?;
        hubs.iter()
            .enumerate()
            .map(|(index, hub)| {
                let doc = format!("hubs[{index}]");
                let center = object(
                    field(object(hub, &doc)?, &doc, "center")?,
                    &format!("{doc}.center"),
                )?;
                let x = field(center, &format!("{doc}.center"), "x")?
                    .as_f64()
                    .ok_or_else(|| err(&doc, "center.x is not a number"))?;
                let y = field(center, &format!("{doc}.center"), "y")?
                    .as_f64()
                    .ok_or_else(|| err(&doc, "center.y is not a number"))?;
                Ok([f32_of_f64(x), f32_of_f64(y)])
            })
            .collect()
    }

    /// Zone-level planner input: exit level from the quest-level band top.
    ///
    /// # Errors
    ///
    /// Returns [`ZoneDataError`] when the zone band is missing.
    pub fn zone(&self) -> Result<ZoneDatum, ZoneDataError> {
        let root = object(&self.doc, "<root>")?;
        let zone = object(field(root, "<root>", "zone")?, "<root>.zone")?;
        let band = req_array(zone, "<root>.zone", "quest_level_band")?;
        let top = band
            .last()
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| err("<root>.zone", "quest_level_band top is not a u32"))?;
        Ok(ZoneDatum { exit_level: top })
    }

    /// Planner quest datums for one bot: hard filters and scoring read these.
    /// Hotspots resolve to the nearest cluster from `bot_pos` (oracle
    /// `Zone.objective_point`); mob levels and survival resolve against
    /// `bot_level` through the class model, so re-resolve every plan — the
    /// driver owns freshness, the planner trusts the datum. Both
    /// implementable and review-flagged quests map; the planner's
    /// `implementable` filter excludes the latter.
    ///
    /// # Errors
    ///
    /// Returns [`ZoneDataError`] when the class has no oracle model or a
    /// quest entry is malformed.
    pub fn quests(
        &self,
        class: Class,
        bot_level: u32,
        bot_pos: [f32; 2],
    ) -> Result<Vec<QuestDatum>, ZoneDataError> {
        let model = class_model(class)
            .ok_or_else(|| ZoneDataError(format!("no oracle class model for {class:?}")))?;
        self.quests_raw()?
            .iter()
            .enumerate()
            .map(|(index, quest)| {
                map_quest(
                    quest,
                    &format!("quests[{index}]"),
                    &model,
                    bot_level,
                    bot_pos,
                )
            })
            .collect()
    }

    /// Planner grind datums for one bot at its current cap offset (oracle
    /// `grind_until` rule: mobs at `min(range top, level + offset)`).
    /// Re-resolve after every circuit step-down — the offset is the driver's
    /// input, not the datum's.
    ///
    /// # Errors
    ///
    /// Returns [`ZoneDataError`] when the class has no oracle model or a
    /// grind spot entry is malformed.
    pub fn grind_spots(
        &self,
        class: Class,
        bot_level: u32,
        cap_offset: i32,
    ) -> Result<Vec<GrindSpotDatum>, ZoneDataError> {
        let model = class_model(class)
            .ok_or_else(|| ZoneDataError(format!("no oracle class model for {class:?}")))?;
        let root = object(&self.doc, "<root>")?;
        let spots = req_array(root, "<root>", "grind_spots")?;
        let cap = i64::from(bot_level) + i64::from(cap_offset);
        spots
            .iter()
            .enumerate()
            .map(|(index, spot)| {
                let doc = format!("grind_spots[{index}]");
                let obj = object(spot, &doc)?;
                let center = object(field(obj, &doc, "center")?, &format!("{doc}.center"))?;
                let x = field(center, &format!("{doc}.center"), "x")?
                    .as_f64()
                    .ok_or_else(|| err(&doc, "center.x is not a number"))?;
                let y = field(center, &format!("{doc}.center"), "y")?
                    .as_f64()
                    .ok_or_else(|| err(&doc, "center.y is not a number"))?;
                let range = req_array(obj, &doc, "level_range")?;
                let lo = range
                    .first()
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| err(&doc, "level_range[0] is not a u32"))?;
                let hi = range
                    .get(1)
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| err(&doc, "level_range[1] is not a u32"))?;
                let spawns = req_u32(obj, &doc, "spawn_count").or_else(|_| {
                    // Older documents nest the count under `creatures`; the
                    // current extractor always writes it flat.
                    field(obj, &doc, "spawns").and_then(|v| {
                        v.as_u64()
                            .and_then(|n| u32::try_from(n).ok())
                            .ok_or_else(|| err(&doc, "spawn_count is not a u32"))
                    })
                })?;
                let mob_level = u32::try_from(i64::from(hi).min(cap).max(1))
                    .map_err(|_| err(&doc, "mob level out of range"))?;
                Ok(GrindSpotDatum {
                    center: [f32_of_f64(x), f32_of_f64(y)],
                    level_lo: lo,
                    level_hi: hi,
                    spawn_count: spawns,
                    mob_level,
                    survival: pull_survival(&model, bot_level, mob_level),
                })
            })
            .collect()
    }
}

/// First endpoint spawn, like the oracle (`Zone.first_spawn`): deliver and
/// talk objectives travel here, and quests turn in here.
fn first_spawn(endpoints: &[Value]) -> Option<[f32; 2]> {
    endpoints.iter().find_map(|endpoint| {
        let spawns = endpoint.as_object()?.get("spawns")?.as_array()?;
        let first = spawns.first()?;
        let x = first.get("x")?.as_f64()?;
        let y = first.get("y")?.as_f64()?;
        Some([f32_of_f64(x), f32_of_f64(y)])
    })
}

/// Nearest hotspot to the bot (oracle `objective_point` for combat and
/// gathering objectives) with its cluster size for the bench respawn model.
/// Missing or empty cluster lists resolve to no point — review-flagged
/// objectives may carry none.
fn nearest_hotspot(hotspots: &[Value], bot_pos: [f32; 2]) -> (Option<[f32; 2]>, u32) {
    let mut best: Option<([f32; 2], f64, u32)> = None;
    for hotspot in hotspots {
        let (Some(x), Some(y)) = (
            hotspot.get("x").and_then(Value::as_f64),
            hotspot.get("y").and_then(Value::as_f64),
        ) else {
            continue;
        };
        let dist = (x - f64::from(bot_pos[0])).hypot(y - f64::from(bot_pos[1]));
        let spawns = hotspot
            .get("spawn_count")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        if best.is_none_or(|(_, known, _)| dist < known) {
            best = Some(([f32_of_f64(x), f32_of_f64(y)], dist, spawns));
        }
    }
    best.map_or((None, 0), |(point, _, spawns)| (Some(point), spawns))
}

fn spots_of(obj: &Map<String, Value>) -> Option<&[Value]> {
    obj.get("hotspots")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
}

/// One objective with its work point resolved (oracle `estimate_quest`
/// shape). Unknown extractor kinds (`collect_unknown`, `spellcast`) map to
/// the zero-work `Explore` placeholder: they always ship with a skip reason,
/// so the planner's implementable filter excludes them before scoring.
fn map_objective(
    raw: &Value,
    doc: &str,
    quest_level: u32,
    turn_in: Option<[f32; 2]>,
    model: &ClassModel,
    bot_level: u32,
    bot_pos: [f32; 2],
) -> Result<ObjectiveDatum, ZoneDataError> {
    let obj = object(raw, doc)?;
    let kind = req_str(obj, doc, "kind")?;
    let count = obj
        .get("count")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(u32::from(kind == "talk" || kind == "deliver"));
    let (point, spawns) = spots_of(obj).map_or((None, 0), |spots| nearest_hotspot(spots, bot_pos));
    let (objective_kind, mob_level, hotspot, spawn_count, survival) = match kind {
        "kill" => {
            let mob = obj
                .get("creature_level")
                .and_then(Value::as_array)
                .and_then(|levels| levels.get(1))
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(quest_level);
            (
                ObjectiveKind::Kill,
                mob,
                point,
                spawns,
                pull_survival(model, bot_level, mob),
            )
        }
        "collect_drop" => {
            // Drop-source creature levels are not in the zone JSON yet; the
            // quest level is the standard stand-in (oracle `estimate_quest`).
            (
                ObjectiveKind::CollectDrop,
                quest_level,
                point,
                spawns,
                pull_survival(model, bot_level, quest_level),
            )
        }
        "collect_object" => (
            ObjectiveKind::CollectObject,
            quest_level,
            point,
            spawns,
            1.0,
        ),
        "interact_go" => (ObjectiveKind::InteractGo, quest_level, point, spawns, 1.0),
        "deliver" => (ObjectiveKind::Deliver, quest_level, turn_in, 0, 1.0),
        "talk" => (ObjectiveKind::Talk, quest_level, turn_in, 0, 1.0),
        // `explore` and any future extractor kind the planner does not
        // score: zero-work placeholder, excluded by the implementable flag.
        _ => (ObjectiveKind::Explore, quest_level, None, 0, 1.0),
    };
    Ok(ObjectiveDatum {
        kind: objective_kind,
        count,
        hotspot,
        spawn_count,
        mob_level,
        survival,
    })
}

/// Quest `type` values no solo bot can complete (extractor `GROUP_TYPES`).
/// Escort 84 is deliberately absent: it runs through `EscortObjective`.
const UNSOLOABLE_TYPES: [u32; 3] = [1, 62, 81];

fn map_quest(
    raw: &Value,
    doc: &str,
    model: &ClassModel,
    bot_level: u32,
    bot_pos: [f32; 2],
) -> Result<QuestDatum, ZoneDataError> {
    let obj = object(raw, doc)?;
    let quest_id = req_u32(obj, doc, "id")?;
    let quest_level = req_u32(obj, doc, "quest_level")?;
    let end = req_array(obj, doc, "end")?;
    let turn_in = first_spawn(end);
    let objectives = req_array(obj, doc, "objectives")?;
    let mapped = objectives
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            map_objective(
                raw,
                &format!("{doc}.objectives[{index}]"),
                quest_level,
                turn_in,
                model,
                bot_level,
                bot_pos,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let classification = object(
        field(obj, doc, "classification")?,
        &format!("{doc}.classification"),
    )?;
    let quest_type = req_u32(obj, doc, "type")?;
    let rewards = object(field(obj, doc, "rewards")?, &format!("{doc}.rewards"))?;
    Ok(QuestDatum {
        quest_id,
        min_level: req_u32(obj, doc, "min_level")?,
        quest_level,
        required_races_mask: req_u32(obj, doc, "required_races_mask")?,
        required_classes_mask: req_u32(obj, doc, "required_classes_mask")?,
        prev_quest: req_i32(obj, doc, "prev_quest")?,
        exclusive_group: req_u32(obj, doc, "exclusive_group")?,
        implementable: req_bool(
            classification,
            &format!("{doc}.classification"),
            "implementable",
        )?,
        unsoloable: UNSOLOABLE_TYPES.contains(&quest_type),
        reward_xp: req_u32(rewards, &format!("{doc}.rewards"), "xp_column")?,
        turn_in_point: turn_in,
        objectives: mapped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The real extracted document: the driver must map the whole zone, not
    // just hand-built snippets.
    const SILVERPINE: &str = include_str!("../../../../data/zones/silverpine.json");

    fn silverpine() -> RawZone {
        RawZone::parse(SILVERPINE).expect("silverpine.json parses")
    }

    #[test]
    fn silverpine_counts_match_the_extractor_summary() {
        let zone = silverpine();
        assert_eq!(zone.quest_total().expect("quest total"), 42);
        assert_eq!(zone.implementable_total().expect("implementable total"), 22);
        assert_eq!(zone.zone().expect("zone datum").exit_level, 24);
        assert_eq!(zone.hub_centers().expect("hubs").len(), 6);
    }

    #[test]
    fn prove_your_worth_maps_to_a_kill_datum() {
        // Quest 421 at the Sepulcher: 5 kills, creature level 10-11.
        let zone = silverpine();
        let at_sepulcher = [522.4, 1626.2];
        let quests = zone
            .quests(Class::Warrior, 11, at_sepulcher)
            .expect("quest datums");
        let quest = quests
            .iter()
            .find(|quest| quest.quest_id == 421)
            .expect("quest 421 maps");
        assert!(quest.implementable);
        assert!(!quest.unsoloable);
        assert_eq!(quest.quest_level, 10);
        assert_eq!(quest.exclusive_group, 0);
        assert_eq!(quest.reward_xp, 840);
        assert_eq!(quest.objectives.len(), 1);
        let objective = &quest.objectives[0];
        assert_eq!(objective.kind, ObjectiveKind::Kill);
        assert_eq!(objective.count, 5);
        assert_eq!(objective.mob_level, 11);
        assert!(objective.hotspot.is_some());
        assert!(objective.spawn_count > 0);
        assert!((0.0..1.0).contains(&objective.survival));
        assert!(quest.turn_in_point.is_some());
    }

    #[test]
    fn every_implementable_quest_has_scored_objectives() {
        // The planner scores six kinds; anything else on an implementable
        // quest would silently plan as zero work.
        let zone = silverpine();
        let quests = zone
            .quests(Class::Priest, 14, [522.4, 1626.2])
            .expect("quest datums");
        let mut implementable = 0;
        for quest in &quests {
            if !quest.implementable {
                continue;
            }
            implementable += 1;
            assert!(!quest.unsoloable, "quest {} soloable", quest.quest_id);
            assert!(
                !quest.objectives.is_empty(),
                "quest {} has objectives",
                quest.quest_id
            );
            for objective in &quest.objectives {
                assert!(
                    matches!(
                        objective.kind,
                        ObjectiveKind::Kill
                            | ObjectiveKind::CollectDrop
                            | ObjectiveKind::CollectObject
                            | ObjectiveKind::InteractGo
                            | ObjectiveKind::Deliver
                            | ObjectiveKind::Talk
                    ),
                    "quest {} objective kind {:?} is scored",
                    quest.quest_id,
                    objective.kind
                );
            }
        }
        assert_eq!(implementable, 22);
    }

    #[test]
    fn talk_objectives_default_to_count_one() {
        // The extractor writes bare `{"kind": "talk"}` with no count; the
        // oracle treats those as one stop.
        let zone = silverpine();
        let quests = zone
            .quests(Class::Hunter, 11, [522.4, 1626.2])
            .expect("quest datums");
        let talks: Vec<_> = quests
            .iter()
            .filter(|quest| quest.implementable)
            .flat_map(|quest| &quest.objectives)
            .filter(|objective| objective.kind == ObjectiveKind::Talk)
            .collect();
        assert!(!talks.is_empty());
        assert!(talks.iter().all(|objective| objective.count == 1));
    }

    #[test]
    fn grind_spots_resolve_mob_level_from_the_cap() {
        let zone = silverpine();
        let spots = zone
            .grind_spots(Class::Warrior, 11, 1)
            .expect("grind datums");
        assert_eq!(spots.len(), 12);
        for spot in &spots {
            assert!(spot.mob_level >= 1);
            assert!(spot.mob_level <= spot.level_hi);
            assert!((0.0..=1.0).contains(&spot.survival));
        }
        // Stepping the circuit down lowers the resolved mob level.
        let stepped = zone
            .grind_spots(Class::Warrior, 11, -4)
            .expect("stepped datums");
        for (base, low) in spots.iter().zip(stepped.iter()) {
            assert!(low.mob_level <= base.mob_level);
        }
    }

    #[test]
    fn unknown_classes_and_kinds_fail_closed_or_degrade() {
        let zone = silverpine();
        assert!(zone.quests(Class::Paladin, 11, [0.0, 0.0]).is_err());
        assert!(zone.grind_spots(Class::Druid, 11, 1).is_err());
        assert!(RawZone::parse("not json").is_err());
        assert!(RawZone::parse("{\"zone\": {}").is_err());
        // Unknown extractor kinds degrade to the zero-work placeholder on
        // review-flagged quests instead of failing the whole zone load.
        let sneaky = serde_json::json!({
            "zone": {"quest_level_band": [10, 20]},
            "hubs": [],
            "grind_spots": [],
            "quests": [{
                "id": 1, "quest_level": 10, "min_level": 9, "type": 0,
                "required_races_mask": 0, "required_classes_mask": 0,
                "prev_quest": 0, "exclusive_group": 0,
                "start": [], "end": [],
                "objectives": [{"kind": "spellcast", "spell_id": 123}],
                "rewards": {"xp_column": 100},
                "classification": {"implementable": false, "reasons": ["spell"]},
            }],
        });
        let parsed = RawZone::parse(&sneaky.to_string()).expect("snippet parses");
        let quests = parsed
            .quests(Class::Warrior, 10, [0.0, 0.0])
            .expect("snippet maps");
        assert_eq!(quests[0].objectives[0].kind, ObjectiveKind::Explore);
        // Elite / raid / dungeon types are unsoloable; escort is not.
        let elite = serde_json::json!({
            "zone": {"quest_level_band": [10, 20]},
            "hubs": [],
            "grind_spots": [],
            "quests": [
                {"id": 1, "quest_level": 10, "min_level": 9, "type": 1,
                 "required_races_mask": 0, "required_classes_mask": 0,
                 "prev_quest": 0, "exclusive_group": 7,
                 "start": [], "end": [],
                 "objectives": [{"kind": "talk"}],
                 "rewards": {"xp_column": 100},
                 "classification": {"implementable": false, "reasons": ["elite"]}},
                {"id": 2, "quest_level": 10, "min_level": 9, "type": 84,
                 "required_races_mask": 0, "required_classes_mask": 0,
                 "prev_quest": 0, "exclusive_group": 0,
                 "start": [], "end": [],
                 "objectives": [{"kind": "talk"}],
                 "rewards": {"xp_column": 100},
                 "classification": {"implementable": false, "reasons": ["escort"]}},
            ],
        });
        let parsed = RawZone::parse(&elite.to_string()).expect("snippet parses");
        let quests = parsed
            .quests(Class::Warrior, 10, [0.0, 0.0])
            .expect("snippet maps");
        assert!(quests[0].unsoloable);
        assert_eq!(quests[0].exclusive_group, 7);
        assert!(!quests[1].unsoloable);
    }
}
