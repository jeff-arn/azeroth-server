//! Greedy trip planner: candidates, hard filters, scoring, grind filler.
//!
//! Decision 98 (`docs/BOT_LEVELING_DESIGN.md`, planner; JEF-98): the planner
//! decides WHAT to do next in **trips, not quests** — the hub round-trip of
//! turn in, accept everything suitable, execute a cluster of objectives,
//! return. It never commits to a full-zone sequence: every [`TripPlan`]
//! covers one trip, and the driver re-plans whenever a skill reports back,
//! bags fill, or the bot levels (see [`replan_due`]).
//!
//! Bench-only surface: pure data in, [`TripPlan`] out. Nothing in
//! `world_actor` constructs a planner, so production bots behave exactly as
//! before until a later slice wires it in (JEF-100 vertical slice). The
//! driver (later slice) feeds zone data extracted by
//! `scripts/extract_zone_data.py` into [`QuestDatum`] / [`GrindSpotDatum`] /
//! [`ZoneDatum`]; this module never parses JSON itself.
//!
//! Oracle mirrors (`scripts/bot_sim.py`, the decision-16 reference slice):
//! candidate generation follows `run_bot` (held incomplete plus available
//! new, turn-ins cleared opportunistically, forced town trip on full bags,
//! grind when nothing scores, abandon after N deaths / on stuck); scoring
//! follows `estimate_quest` (travel *time*, quest plus en-route kill XP,
//! survival blend) with the overlap adjustment; the grind circuit mirrors
//! the `grind_cap_offset` step-down; the trace vocabulary mirrors the
//! reference `plan` event (see [`crate::bench_trace::quest_plan`]).
//!
//! Deliberate divergences from the oracle, all required by the design:
//! anti-churn keep-bonus (guardrail 1), abandon blacklist as a cooldown
//! instead of forever (guardrail 2, on an absolute deadline per
//! `.agents/rules/bots.md`), congestion penalty (design section on
//! congestion), per-class over-level soft penalty (design: level fit is
//! legitimately per-class), hub-trip batching with nearest-neighbour visit
//! order (the design's trip shape; the reference plans one quest at a time
//! and the coordinator brief assigns closing that gap to this slice), and
//! the zone-exit candidate (design: exit is just a candidate whose score
//! rises at exit level). Quest-log pressure (vanilla cap 20) is enforced
//! here as a hard filter, per the JEF-97 handoff.
//!
//! Thresholds come from the shared [`BotTuning`](crate::tuning::BotTuning)
//! set (global or per-class only, never per-zone). World constants the
//! oracle hardcodes in `estimate_quest` (per-kill work seconds, drop
//! chance) stay hardcoded here with the oracle cited, so the climb cannot
//! spend parameters on physics.
//!
//! One oracle gap the driver (JEF-100 slice) closes, not this module:
//! `required_classes_mask` is checked here but is zero in all current zone
//! data — the check is a cheap correctness gate the oracle lacks. The
//! `exclusive_group` datum field and its accept filter shipped with the
//! driver (Silverpine carries none; the Barrens carries two).

use std::collections::HashSet;

use crate::Class;
use crate::tuning::BotTuning;

/// Vanilla quest-log cap. New accepts are hard-filtered at this size; held
/// quests already in the log always pass.
pub const QUEST_LOG_CAP: usize = 20;

/// Drop chance assumed when sizing collect-drop work (oracle
/// `Params.drop_chance`). A world constant, not a tunable.
const DROP_CHANCE: f32 = 0.45;

/// Work model per objective kind (oracle `estimate_quest` literals): seconds
/// of fighting per kill, per ground-object pickup, per deliver/talk stop.
const KILL_WORK_S: f32 = 22.0;
const OBJECT_WORK_S: f32 = 12.0;
const TALK_WORK_S: f32 = 5.0;

/// Grind kill rate cap (oracle `KILL_WORK_S` inverted): one kill per 22 s.
const GRIND_KILLS_PER_MIN: f32 = 60.0 / KILL_WORK_S;

/// Travel is amortised over a grind session this long (oracle
/// `grind_until` grinds up to 30 minutes per spot), so a far dense spot can
/// still win without the planner ping-ponging between spots.
const GRIND_SESSION_S: f32 = 1800.0;

/// Grind circuit-breaker constants (oracle `run_bot` literals): step the mob
/// cap down per death, down to this floor offset, then tolerate this many
/// failures at the floor before stalling.
const GRIND_FLOOR_OFFSET: i32 = -4;
const GRIND_FLOOR_FAILURES: u32 = 3;

/// Quest objective kinds the planner scores (oracle `objective["kind"]`
/// vocabulary; `Explore` carries no work or travel, like the oracle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectiveKind {
    Kill,
    CollectDrop,
    CollectObject,
    InteractGo,
    Deliver,
    Talk,
    Explore,
}

/// One quest objective with its work point resolved. The driver picks the
/// nearest hotspot to the bot (oracle `Zone.objective_point`) and resolves
/// the mob level (oracle `objective_mob_level`: `creature_level[1]`, else
/// the quest level as the standard stand-in) before handing the datum over.
/// `Deliver` and `Talk` objectives carry the turn-in point, matching the
/// oracle's work-point rule; only `Explore` carries no point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectiveDatum {
    pub kind: ObjectiveKind,
    /// Count that completes the objective (kills, drops, objects, uses).
    pub count: u32,
    /// Work point in world yards, if the objective has one.
    pub hotspot: Option<[f32; 2]>,
    /// Cluster size behind the hotspot (bench respawn model input; the
    /// planner ignores it — scoring reads density through grind spots).
    pub spawn_count: u32,
    /// Mob level for kill XP and risk on `Kill` / `CollectDrop`.
    pub mob_level: u32,
    /// Expected survival of one pull, 0..1 (oracle `estimate_quest`
    /// survival: 1 minus the worst objective's expected HP cost per kill).
    /// The driver computes it from its class model; the planner blends and
    /// floors it.
    pub survival: f32,
}

/// One quest the planner may consider. Field mapping from the extracted zone
/// JSON is the driver's job (later slice); the planner trusts the datum.
/// `unsoloable` is set by the driver from the quest type (oracle
/// `QuestDef.h`: elite 1, raid 62, dungeon 81 — escort 84 is implementable
/// via `EscortObjective` and must NOT set this flag).
#[derive(Clone, Debug, PartialEq)]
pub struct QuestDatum {
    pub quest_id: u32,
    pub min_level: u32,
    pub quest_level: u32,
    /// Zero passes everything (oracle `required_races_mask` rule); else the
    /// bot's race bit (`race_id - 1`) must be set. This is the faction gate:
    /// cross-faction quests carry the other faction's race bits.
    pub required_races_mask: u32,
    /// Zero passes everything (all current zone data is zero); else the
    /// bot's class bit (`class id - 1`) must be set. Checked here; the
    /// oracle ignores this mask.
    pub required_classes_mask: u32,
    /// Chain prerequisite (oracle `prev_quest` semantics): positive needs
    /// the quest completed, negative needs it completed OR in the log.
    pub prev_quest: i32,
    /// Exclusive group (oracle `exclusive_group`): zero means no group.
    /// Quests sharing a nonzero group are mutually exclusive — accepting
    /// one while another is held or completed is rejected by the hard
    /// filters. Silverpine has none; the Barrens has two.
    pub exclusive_group: u32,
    /// Extraction implementability flag (design: bespoke mechanics the
    /// skills cannot cover are skipped, never wedged on).
    pub implementable: bool,
    /// Elite/raid/dungeon quests no solo bot can complete.
    pub unsoloable: bool,
    /// Raw reward column; grey falloff is applied by scoring.
    pub reward_xp: u32,
    /// First turn-in spawn (oracle `Zone.first_spawn` over `quest["end"]`).
    pub turn_in_point: Option<[f32; 2]>,
    pub objectives: Vec<ObjectiveDatum>,
}

/// One held quest: progress counters plus the per-quest death count the
/// abandon rule reads (oracle `QuestProgress`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldQuest {
    pub quest_id: u32,
    pub counts: Vec<u32>,
    pub deaths: u32,
}

/// One grind spot (oracle `grind_spots` entry). The driver fills
/// `mob_level` per the oracle rule (`min(range top, cap)`) and `survival`
/// from its class model; the planner scores density, level, and safety.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrindSpotDatum {
    pub center: [f32; 2],
    pub level_lo: u32,
    pub level_hi: u32,
    pub spawn_count: u32,
    /// Mob level the bot would grind here (driver-resolved per cap).
    pub mob_level: u32,
    /// Expected survival of one pull, 0..1 (driver class model).
    pub survival: f32,
}

/// Zone-level planner input: the level at which the exit candidate starts
/// scoring (design: zone exit is just a candidate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneDatum {
    pub exit_level: u32,
}

/// Bot state the planner reads. Progress and history live here; the world
/// (driver) mutates them between plans, the planner only reads — except
/// through the explicit report helpers ([`report_quest_outcome`],
/// [`note_grind_outcome`]).
#[derive(Clone, Debug, PartialEq)]
pub struct BotPlanState {
    pub level: u32,
    pub pos: [f32; 2],
    pub race_id: u8,
    pub class: Class,
    pub completed: HashSet<u32>,
    pub log: Vec<HeldQuest>,
    /// Abandon blacklist with absolute-deadline cooldowns (guardrail 2):
    /// quest id plus the run-relative second at which it becomes eligible
    /// again. Never a countdown, per `.agents/rules/bots.md`. Entries are
    /// pruned when reports arrive (see [`prune_blacklist`]); the driver
    /// owns pruning on the plan path, which only reads.
    pub blacklisted_until: Vec<(u32, f64)>,
    /// Consecutive non-death skill failures per quest (JEF-99 fail-N defer
    /// then abandon): quest id plus the count since the last success.
    /// Deaths are tracked on [`HeldQuest::deaths`] and stuck is
    /// terminal on its own; this counts the `SkillFailed` reports that
    /// neither kills nor wedges the bot. The driver reads these counts for
    /// the learned-cost loop (JEF-105): they are the bench-visible signal
    /// that raises per-quest risk without code changes.
    pub quest_failures: Vec<(u32, u32)>,
    /// Grind circuit state (oracle `grind_cap_offset` /
    /// `grind_failures_at_floor`): mobs are ground at `level + offset`.
    pub grind_cap_offset: i32,
    pub grind_failures_at_floor: u32,
    /// Town need holds (the driver sets this from
    /// `TownTrip::needs_service`, which owns the bag/durability/stock
    /// thresholds — the planner does not re-threshold them).
    pub needs_town_trip: bool,
    /// Congestion input (design: shared zone-level counts): quest id plus
    /// friendly bots already targeting its hotspot.
    pub contested: Vec<(u32, u32)>,
}

/// One scored candidate for the trace (see
/// [`crate::bench_trace::quest_plan`]): quest id, held flag, score.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScoredQuest {
    pub quest_id: u32,
    pub held: bool,
    pub score: f32,
}

/// What the trip does after the turn-in prefix. Every variant after
/// `TurnInAndReplan` is a terminal re-plan point: the driver executes, the
/// skill reports back, [`replan_due`] fires.
#[derive(Clone, Debug, PartialEq)]
pub enum TripAction {
    /// Work the batched objectives in `visit_order` (nearest-neighbour from
    /// the bot; unknown-point objectives go last). `seed` is the
    /// top-scoring quest, `held_seed` whether it was already held.
    QuestBatch {
        seed: u32,
        held_seed: bool,
        batch: Vec<u32>,
        visit_order: Vec<u32>,
    },
    /// Grind filler at a spot index into the driver's spot list.
    Grind { spot: usize },
    /// Leave the zone via the cheated transition (Epic 6 owns the details):
    /// finish `turnins`, abandon [`TripPlan::abandon_on_exit`].
    ZoneExit,
    /// Only the prefix applies (turn-ins cleared, town trip serviced):
    /// the driver re-plans immediately after.
    TurnInAndReplan,
    /// The run cannot continue (oracle `run_stalled` vocabulary).
    Stalled { reason: &'static str },
}

/// One trip: the turn-in prefix plus the main action. The driver executes
/// `turnins` first (frees log space, mirrors the oracle's opportunistic hub
/// rule), services the town trip when `service_town_trip` holds, then runs
/// the action and re-plans on the skill report.
#[derive(Clone, Debug, PartialEq)]
pub struct TripPlan {
    /// Finished held quests to turn in before the action.
    pub turnins: Vec<u32>,
    pub action: TripAction,
    /// Forced maintenance detour (oracle bags-first rule): vendor, repair,
    /// restock, train via `TownTrip` after the turn-ins.
    pub service_town_trip: bool,
    /// Held incomplete quests dropped on a [`TripAction::ZoneExit`]
    /// (design: finish valuable turn-ins, abandon the dregs).
    pub abandon_on_exit: Vec<u32>,
    /// Top-scored candidates for the structured log, best first.
    pub scored: Vec<ScoredQuest>,
}

/// Re-plan trigger (design: re-plan whenever a skill reports back, bags
/// fill, or the bot levels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplanEvent {
    SkillDone,
    SkillFailed,
    SkillInterrupted,
    LevelUp,
    BagsFull,
    Death,
}

/// Whether the event ends the current trip and re-plans from scratch. Every
/// skill report ends the trip — short horizon, frequent re-planning — as do
/// level-ups (new pickups unlock), full bags (forced town trip), and death
/// (corpse run moved the bot).
#[must_use]
pub const fn replan_due(event: &ReplanEvent) -> bool {
    match event {
        ReplanEvent::SkillDone
        | ReplanEvent::SkillFailed
        | ReplanEvent::SkillInterrupted
        | ReplanEvent::LevelUp
        | ReplanEvent::BagsFull
        | ReplanEvent::Death => true,
    }
}

/// `u32` game amount → `f32` for scoring. Quest XP, mob XP, counts, and
/// levels stay far below 2^24, where every integer is exactly
/// representable, so the precision-loss concern does not apply to these
/// values.
#[allow(
    clippy::cast_precision_loss,
    reason = "game amounts stay below 2^24, exactly representable"
)]
fn score_f32(value: u32) -> f32 {
    value as f32
}

/// Vanilla-style mob XP (oracle `mob_xp` mirror): base by mob level,
/// adjusted by the difference, nothing for grey mobs.
#[must_use]
pub fn mob_xp(bot_level: u32, mob_level: u32) -> u32 {
    if mob_level + 6 <= bot_level {
        return 0;
    }
    let base = 45.0 + 5.0 * score_f32(mob_level);
    let factor = if mob_level > bot_level {
        1.0 + 0.05 * score_f32(mob_level - bot_level)
    } else {
        (1.0 - 0.12 * score_f32(bot_level - mob_level)).max(0.15)
    };
    (base * factor) as u32
}

/// Grey-quest falloff (oracle `quest_xp_scaled` mirror): full within 5
/// levels, then -20%/level down to 5%.
#[must_use]
pub fn quest_xp_scaled(reward_xp: u32, quest_level: u32, bot_level: u32) -> u32 {
    let diff = bot_level.saturating_sub(quest_level.max(1));
    if diff <= 5 {
        return reward_xp;
    }
    let factor = (1.0 - 0.2 * score_f32(diff - 5)).max(0.05);
    (score_f32(reward_xp) * factor).max(1.0) as u32
}

// === Hard filters ===

/// Whether the quest is held with every objective complete (oracle
/// `quest_finished`).
fn is_finished(held: &HeldQuest, quest: &QuestDatum) -> bool {
    quest
        .objectives
        .iter()
        .enumerate()
        .all(|(index, objective)| held.counts.get(index).copied().unwrap_or(0) >= objective.count)
}

/// Progress fraction of a held quest, 0..1 (guardrail 1 input). Objectives
/// the driver has not started yet count as zero.
fn progress_fraction(held: &HeldQuest, quest: &QuestDatum) -> f32 {
    let mut done = 0_u32;
    let mut needed = 0_u32;
    for (index, objective) in quest.objectives.iter().enumerate() {
        done += held
            .counts
            .get(index)
            .copied()
            .unwrap_or(0)
            .min(objective.count);
        needed += objective.count;
    }
    if needed == 0 {
        return 0.0;
    }
    score_f32(done) / score_f32(needed)
}

/// Hard filters, first (design; oracle `quest_available` plus the faction,
/// class, unsoloable, exclusive-group, and quest-log gates the brief assigns
/// here). `for_accept` is false for already-held quests: the log cap, the
/// blacklist, and the exclusive group never evict work in progress.
fn passes_filters(
    quest: &QuestDatum,
    quests: &[QuestDatum],
    state: &BotPlanState,
    tune: &BotTuning,
    now_s: f64,
    for_accept: bool,
) -> bool {
    if !quest.implementable {
        return false;
    }
    if quest.unsoloable {
        return false;
    }
    if state.completed.contains(&quest.quest_id) {
        return false;
    }
    if state.level < quest.min_level {
        return false;
    }
    if quest.quest_level > state.level + u32::from(tune.planner_level_window_above) {
        return false;
    }
    if quest.prev_quest > 0 {
        if !state.completed.contains(&quest.prev_quest.unsigned_abs()) {
            return false;
        }
    } else if quest.prev_quest < 0 {
        let needed = quest.prev_quest.unsigned_abs();
        let held = state.log.iter().any(|held| held.quest_id == needed);
        if !held && !state.completed.contains(&needed) {
            return false;
        }
    }
    if quest.required_races_mask != 0 {
        let bit = state.race_id.saturating_sub(1);
        if bit >= 32 || quest.required_races_mask & (1 << bit) == 0 {
            return false;
        }
    }
    if quest.required_classes_mask != 0 {
        let bit = state.class.id().saturating_sub(1);
        if bit >= 32 || quest.required_classes_mask & (1 << bit) == 0 {
            return false;
        }
    }
    if for_accept {
        if state.log.len() >= QUEST_LOG_CAP {
            return false;
        }
        if quest.exclusive_group != 0
            && quests.iter().any(|other| {
                other.quest_id != quest.quest_id
                    && other.exclusive_group == quest.exclusive_group
                    && (state.completed.contains(&other.quest_id)
                        || state.log.iter().any(|held| held.quest_id == other.quest_id))
            })
        {
            return false;
        }
        if state
            .blacklisted_until
            .iter()
            .any(|(quest_id, until)| *quest_id == quest.quest_id && now_s < *until)
        {
            return false;
        }
    }
    true
}

// === Scoring ===

/// Work point: the first objective hotspot, like the oracle (`Deliver` and
/// `Talk` objectives carry the turn-in point as their hotspot, so travel to
/// the turn-in is costed honestly; only `Explore` objectives carry none).
fn work_point(quest: &QuestDatum) -> Option<[f32; 2]> {
    quest
        .objectives
        .iter()
        .find_map(|objective| objective.hotspot)
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Per-class over-level soft penalty (design: a +2 quest is poor for a
/// warrior, fine for a hunter). Unknown classes plan conservatively.
fn overlevel_penalty(class: Class, tune: &BotTuning) -> f32 {
    match class {
        Class::Hunter => tune.planner_overlevel_penalty_hunter,
        Class::Priest => tune.planner_overlevel_penalty_priest,
        _ => tune.planner_overlevel_penalty_warrior,
    }
}

fn contested_count(state: &BotPlanState, quest_id: u32) -> u32 {
    state
        .contested
        .iter()
        .find(|(id, _)| *id == quest_id)
        .map_or(0, |(_, count)| *count)
}

/// Score one quest in XP per minute (oracle `estimate_quest` shape):
/// honest travel time at the tuned speed, quest plus en-route kill XP,
/// survival blend, then the keep-bonus, over-level, overlap, and congestion
/// adjustments. Returns `None` when the survival floor defers the quest
/// until the bot levels (the oracle rule; talk/deliver quests keep survival
/// 1.0 and are never deferred by it).
fn score_quest(
    quest: &QuestDatum,
    held: Option<&HeldQuest>,
    state: &BotPlanState,
    tune: &BotTuning,
    neighbours: u32,
) -> Option<(f32, Option<[f32; 2]>)> {
    let mut xp = score_f32(quest_xp_scaled(
        quest.reward_xp,
        quest.quest_level,
        state.level,
    ));
    let mut work_s = 0.0_f32;
    let mut survival = 1.0_f32;
    for objective in &quest.objectives {
        match objective.kind {
            ObjectiveKind::Kill => {
                xp += score_f32(objective.count * mob_xp(state.level, objective.mob_level));
                work_s += score_f32(objective.count) * KILL_WORK_S;
                survival = survival.min(objective.survival);
            }
            ObjectiveKind::CollectDrop => {
                let kills = score_f32(objective.count) / DROP_CHANCE.max(0.05);
                xp += kills * score_f32(mob_xp(state.level, objective.mob_level));
                work_s += kills * KILL_WORK_S;
                survival = survival.min(objective.survival);
            }
            ObjectiveKind::CollectObject | ObjectiveKind::InteractGo => {
                work_s += score_f32(objective.count) * OBJECT_WORK_S;
            }
            ObjectiveKind::Deliver | ObjectiveKind::Talk => {
                work_s += TALK_WORK_S;
            }
            ObjectiveKind::Explore => {}
        }
    }
    survival = survival.clamp(0.0, 1.0);
    if survival < tune.planner_survival_floor {
        return None;
    }
    let point = work_point(quest);
    let speed = tune.planner_travel_speed_yps.max(0.1);
    let mut travel_s = point.map_or(0.0, |work| dist(state.pos, work) / speed);
    if let (Some(work), Some(end)) = (point, quest.turn_in_point) {
        travel_s += 0.5 * dist(work, end) / speed;
    }
    let minutes = ((travel_s + work_s) / 60.0).max(0.25);
    let mut score = xp / minutes * (0.15 + 0.85 * survival);
    if let Some(progress) = held {
        // Guardrail 1: a quest with partial progress keeps a large bonus,
        // so a marginally better score cannot churn an 8/10 quest.
        score *= 1.0 + tune.planner_keep_bonus * progress_fraction(progress, quest);
    }
    let over = score_f32(quest.quest_level.saturating_sub(state.level));
    score *= (1.0 - overlevel_penalty(state.class, tune) * over).max(0.0);
    score *= 1.0 + tune.planner_overlap_bonus_per_quest * score_f32(neighbours);
    score /=
        1.0 + tune.planner_congestion_penalty * score_f32(contested_count(state, quest.quest_id));
    Some((score, point))
}

/// Score one grind spot as sustainable XP per minute (design: density,
/// level, safety per class): kill-rate XP at the spot's mob level, blended
/// by safety, throttled by spawn density, with travel amortised over a
/// session so far spots are not spuriously punished.
fn score_grind_spot(spot: &GrindSpotDatum, state: &BotPlanState, tune: &BotTuning) -> f32 {
    let safety = spot.survival.clamp(0.0, 1.0);
    let rate = (score_f32(spot.spawn_count) / 10.0).min(GRIND_KILLS_PER_MIN);
    let travel_s = dist(state.pos, spot.center) / tune.planner_travel_speed_yps.max(0.1);
    score_f32(mob_xp(state.level, spot.mob_level)) * (0.15 + 0.85 * safety) * rate
        / (1.0 + travel_s / GRIND_SESSION_S)
}

/// Eligible grind spots (oracle `grind_until` rule): the range covers the
/// cap from below and reaches near the bot's level.
fn grind_eligible(spot: &GrindSpotDatum, state: &BotPlanState) -> bool {
    let cap = i64::from(state.level) + i64::from(state.grind_cap_offset);
    i64::from(spot.level_lo) <= cap && i64::from(spot.level_hi) + 5 >= i64::from(state.level)
}

// === Trip assembly ===

/// Finished held quests awaiting turn-in.
fn finished_turnins(state: &BotPlanState, quests: &[QuestDatum]) -> Vec<u32> {
    state
        .log
        .iter()
        .filter(|held| {
            quests
                .iter()
                .find(|quest| quest.quest_id == held.quest_id)
                .is_some_and(|quest| is_finished(held, quest))
        })
        .map(|held| held.quest_id)
        .collect()
}

/// Nearest-neighbour visit order from the bot over the batch (the design's
/// small routing problem). Objectives without a known point go last.
fn visit_order(batch: &[u32], points: &[(u32, Option<[f32; 2]>)], from: [f32; 2]) -> Vec<u32> {
    let mut remaining: Vec<u32> = batch.to_vec();
    let mut order = Vec::with_capacity(remaining.len());
    let mut pos = from;
    while !remaining.is_empty() {
        let mut best = 0_usize;
        let mut best_dist = f32::INFINITY;
        for (index, quest_id) in remaining.iter().enumerate() {
            let point = points
                .iter()
                .find(|(id, _)| id == quest_id)
                .and_then(|(_, point)| *point);
            let cost = point.map_or(f32::INFINITY, |work| dist(pos, work));
            if cost < best_dist {
                best_dist = cost;
                best = index;
            }
        }
        let quest_id = remaining.remove(best);
        if best_dist.is_finite() {
            if let Some(point) = points
                .iter()
                .find(|(id, _)| *id == quest_id)
                .and_then(|(_, point)| *point)
            {
                pos = point;
            }
        }
        order.push(quest_id);
    }
    order
}

/// Exit candidate score (design: just a candidate, rising at exit level).
fn exit_score(state: &BotPlanState, zone: ZoneDatum, tune: &BotTuning) -> f32 {
    let above = score_f32(state.level.saturating_sub(zone.exit_level));
    if state.level >= zone.exit_level {
        tune.planner_zone_exit_ramp * (above + 1.0)
    } else {
        0.0
    }
}

fn stalled(turnins: Vec<u32>, reason: &'static str) -> TripPlan {
    TripPlan {
        turnins,
        action: TripAction::Stalled { reason },
        service_town_trip: false,
        abandon_on_exit: Vec::new(),
        scored: Vec::new(),
    }
}

/// One scored candidate plus its work point (internal trip-assembly row).
type ScoredRow<'q> = (f32, &'q QuestDatum, bool, Option<[f32; 2]>);

/// Candidate collection: scored rows, their work points, and the held ids.
type Collected<'q> = (
    Vec<ScoredRow<'q>>,
    Vec<(u32, Option<[f32; 2]>)>,
    HashSet<u32>,
);

/// Score held incomplete plus available new quests through the hard
/// filters. Returns the rows, their work points, and the held ids.
fn collect_scored<'q>(
    state: &BotPlanState,
    quests: &'q [QuestDatum],
    tune: &BotTuning,
    now_s: f64,
) -> Collected<'q> {
    let mut scored: Vec<ScoredRow<'q>> = Vec::new();
    let mut points: Vec<(u32, Option<[f32; 2]>)> = Vec::new();
    let held_ids: HashSet<u32> = state.log.iter().map(|held| held.quest_id).collect();
    for held in &state.log {
        let Some(quest) = quests.iter().find(|quest| quest.quest_id == held.quest_id) else {
            continue;
        };
        if is_finished(held, quest) || !passes_filters(quest, quests, state, tune, now_s, false) {
            continue;
        }
        if let Some((score, point)) = score_quest(quest, Some(held), state, tune, 0) {
            points.push((quest.quest_id, point));
            scored.push((score, quest, true, point));
        }
    }
    for quest in quests {
        if held_ids.contains(&quest.quest_id) {
            continue;
        }
        if !passes_filters(quest, quests, state, tune, now_s, true) {
            continue;
        }
        if let Some((score, point)) = score_quest(quest, None, state, tune, 0) {
            points.push((quest.quest_id, point));
            scored.push((score, quest, false, point));
        }
    }
    (scored, points, held_ids)
}

/// Overlap adjustment (oracle): neighbours within the overlap radius share
/// the hotspot, so each counts the others. Sorts best-first.
fn apply_overlap<'q>(scored: &[ScoredRow<'q>], tune: &BotTuning) -> Vec<ScoredRow<'q>> {
    let mut adjusted: Vec<ScoredRow<'q>> = Vec::with_capacity(scored.len());
    for (index, (score, quest, held, point)) in scored.iter().enumerate() {
        let mut neighbours = 0_u32;
        if let Some(work) = point {
            for (other_index, (_, _, _, other_point)) in scored.iter().enumerate() {
                if other_index == index {
                    continue;
                }
                if let Some(other) = other_point {
                    if dist(*work, *other) <= tune.planner_overlap_radius_yd {
                        neighbours += 1;
                    }
                }
            }
        }
        adjusted.push((
            *score * (1.0 + tune.planner_overlap_bonus_per_quest * score_f32(neighbours)),
            *quest,
            *held,
            *point,
        ));
    }
    adjusted.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    adjusted
}

/// The empty-board branch: clear finished quests first (oracle order), else
/// grind, zone-exit, or stall, in that precedence.
#[allow(
    clippy::too_many_arguments,
    reason = "one branch of plan(): every input it reads"
)]
fn grind_or_exit_or_stall(
    state: &BotPlanState,
    spots: &[GrindSpotDatum],
    tune: &BotTuning,
    turnins: Vec<u32>,
    trace: Vec<ScoredQuest>,
    exit: f32,
) -> TripPlan {
    if !turnins.is_empty() {
        return TripPlan {
            turnins,
            action: TripAction::TurnInAndReplan,
            service_town_trip: false,
            abandon_on_exit: Vec::new(),
            scored: trace,
        };
    }
    let grind = if tune.planner_grind_when_empty {
        spots
            .iter()
            .enumerate()
            .filter(|(_, spot)| grind_eligible(spot, state))
            .map(|(index, spot)| (score_grind_spot(spot, state, tune), index))
            .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
    } else {
        None
    };
    if let Some((grind_score, index)) = grind {
        if grind_score > exit {
            return TripPlan {
                turnins,
                action: TripAction::Grind { spot: index },
                service_town_trip: false,
                abandon_on_exit: Vec::new(),
                scored: trace,
            };
        }
    }
    if exit > 0.0 {
        return TripPlan {
            turnins,
            action: TripAction::ZoneExit,
            service_town_trip: false,
            abandon_on_exit: state.log.iter().map(|held| held.quest_id).collect(),
            scored: trace,
        };
    }
    if tune.planner_grind_when_empty {
        return stalled(turnins, "no grind spot");
    }
    stalled(turnins, "no candidates and grinding disabled")
}

/// The quest branch: hub-trip batching (closes the reference gap) around
/// the seed, with quest-log pressure applied to the accepts.
#[allow(
    clippy::too_many_arguments,
    reason = "one branch of plan(): every input it reads"
)]
fn quest_batch_trip(
    state: &BotPlanState,
    adjusted: &[ScoredRow<'_>],
    points: &[(u32, Option<[f32; 2]>)],
    held_ids: &HashSet<u32>,
    tune: &BotTuning,
    turnins: Vec<u32>,
    trace: Vec<ScoredQuest>,
) -> TripPlan {
    let seed = adjusted[0].1;
    let seed_point = work_point(seed);
    let mut batch = vec![seed.quest_id];
    for (_, quest, _, _) in adjusted.iter().skip(1) {
        let join = match (seed_point, work_point(quest)) {
            (Some(seed_work), Some(work)) => {
                dist(seed_work, work) <= tune.planner_overlap_radius_yd
            }
            _ => false,
        };
        if join {
            batch.push(quest.quest_id);
        }
    }
    // Quest-log pressure (JEF-97 handoff): held quests need no slot;
    // turn-ins free the rest. A new seed with no free slot clears the hub
    // first (oracle order) or stalls when nothing can clear.
    let free_slots = QUEST_LOG_CAP
        .saturating_sub(state.log.len())
        .saturating_add(turnins.len());
    let mut new_kept = 0_usize;
    let mut accepted_batch = Vec::with_capacity(batch.len());
    for quest_id in batch {
        if held_ids.contains(&quest_id) {
            accepted_batch.push(quest_id);
        } else if new_kept < free_slots {
            new_kept += 1;
            accepted_batch.push(quest_id);
        }
    }
    if accepted_batch.is_empty() {
        if turnins.is_empty() {
            return stalled(Vec::new(), "quest log full with nothing finished");
        }
        return TripPlan {
            turnins,
            action: TripAction::TurnInAndReplan,
            service_town_trip: false,
            abandon_on_exit: Vec::new(),
            scored: trace,
        };
    }
    let order = visit_order(&accepted_batch, points, state.pos);
    TripPlan {
        turnins,
        action: TripAction::QuestBatch {
            seed: seed.quest_id,
            held_seed: adjusted[0].2,
            batch: accepted_batch,
            visit_order: order,
        },
        service_town_trip: false,
        abandon_on_exit: Vec::new(),
        scored: trace,
    }
}

/// Whether the log is jammed (oracle `run_stalled` vocabulary): full, with
/// nothing finished, yet something would be acceptable with room. Runs
/// before the grind branch so a full log reports itself instead of
/// stalling as a missing grind spot.
fn log_jammed(
    state: &BotPlanState,
    quests: &[QuestDatum],
    held_ids: &HashSet<u32>,
    tune: &BotTuning,
    now_s: f64,
) -> bool {
    if state.log.len() < QUEST_LOG_CAP {
        return false;
    }
    let mut room = state.clone();
    room.log.truncate(QUEST_LOG_CAP - 1);
    quests.iter().any(|quest| {
        !held_ids.contains(&quest.quest_id)
            && passes_filters(quest, quests, &room, tune, now_s, true)
    })
}

/// Build one trip: candidates, hard filters, scoring, grind filler,
/// zone-exit decision. Pure: reads `state`, the zone data, and `tune`.
#[must_use]
pub fn plan(
    state: &BotPlanState,
    zone: &ZoneDatum,
    quests: &[QuestDatum],
    spots: &[GrindSpotDatum],
    tune: &BotTuning,
    now_s: f64,
) -> TripPlan {
    let turnins = finished_turnins(state, quests);
    // Oracle bags-first rule: maintenance is a forced detour, not a scored
    // candidate. The turn-in prefix still runs first.
    if state.needs_town_trip {
        return TripPlan {
            turnins,
            action: TripAction::TurnInAndReplan,
            service_town_trip: true,
            abandon_on_exit: Vec::new(),
            scored: Vec::new(),
        };
    }
    let (scored, points, held_ids) = collect_scored(state, quests, tune, now_s);
    let adjusted = apply_overlap(&scored, tune);
    let trace: Vec<ScoredQuest> = adjusted
        .iter()
        .take(3)
        .map(|(score, quest, held, _)| ScoredQuest {
            quest_id: quest.quest_id,
            held: *held,
            score: *score,
        })
        .collect();
    let exit = exit_score(state, *zone, tune);
    if adjusted.is_empty() {
        if turnins.is_empty() && log_jammed(state, quests, &held_ids, tune, now_s) {
            return stalled(Vec::new(), "quest log full with nothing finished");
        }
        // The grind threshold (design): an empty board, or a best score
        // below the floor, means the zone has nothing worth working.
        return grind_or_exit_or_stall(state, spots, tune, turnins, trace, exit);
    }
    let best = adjusted[0].0;
    if best < tune.planner_grind_score_floor {
        return grind_or_exit_or_stall(state, spots, tune, turnins, trace, exit);
    }
    if exit > best {
        return TripPlan {
            turnins,
            action: TripAction::ZoneExit,
            service_town_trip: false,
            abandon_on_exit: state.log.iter().map(|held| held.quest_id).collect(),
            scored: trace,
        };
    }
    quest_batch_trip(state, &adjusted, &points, &held_ids, tune, turnins, trace)
}

// === Skill-report handling ===

/// What a quest execution report did to the quest (JEF-99 named failures).
/// Both terminal variants use the same mechanics — leave the log, join the
/// blacklist cooldown, retryable after it expires — and differ only in the
/// named reason the driver logs (see [`crate::bench_trace`): a deferred
/// quest hit a transient failure budget, an abandoned one was given up on
/// for this pass. Terminal abandon policy beyond the cooldown (never
/// re-accept this zone pass) belongs to the driver (JEF-100 vertical
/// slice), which reads the reason and the failure counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestOutcome {
    /// Progress kept (and the failure count reset): the keep-bonus still
    /// applies on the next plan.
    Kept,
    /// Left the log onto the blacklist cooldown; retryable after expiry.
    Deferred { reason: &'static str },
    /// Given up on for this pass; same cooldown mechanics, terminal name.
    Abandoned { reason: &'static str },
}

impl QuestOutcome {
    /// True for either terminal variant (deferred or abandoned).
    #[must_use]
    pub const fn terminal(self) -> bool {
        match self {
            QuestOutcome::Kept => false,
            QuestOutcome::Deferred { .. } | QuestOutcome::Abandoned { .. } => true,
        }
    }

    /// The named failure reason, if terminal (the bench log records this).
    #[must_use]
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            QuestOutcome::Kept => None,
            QuestOutcome::Deferred { reason } | QuestOutcome::Abandoned { reason } => Some(reason),
        }
    }
}

/// Whether a quest is on the blacklist cooldown right now (guardrail 2
/// lifecycle query). Expired entries do not count; they are dropped by
/// [`prune_blacklist`].
#[must_use]
pub fn is_blacklisted(state: &BotPlanState, quest_id: u32, now_s: f64) -> bool {
    state
        .blacklisted_until
        .iter()
        .any(|(id, until)| *id == quest_id && now_s < *until)
}

/// Drop expired blacklist entries (guardrail 2 lifecycle). Report paths
/// call this so the list stays bounded; the driver owns calling it on the
/// read-only plan path, which never mutates.
pub fn prune_blacklist(state: &mut BotPlanState, now_s: f64) {
    state.blacklisted_until.retain(|(_, until)| now_s < *until);
}

/// Consecutive non-death failures recorded for a quest (fail-N input).
#[must_use]
pub fn quest_failure_count(state: &BotPlanState, quest_id: u32) -> u32 {
    state
        .quest_failures
        .iter()
        .find(|(id, _)| *id == quest_id)
        .map_or(0, |(_, count)| *count)
}

/// Clear a quest's failure count and blacklist entry (the driver calls this
/// on turn-in: a completed quest re-enters later passes with a clean
/// record, and the learned-cost loop reads completed-vs-failed counts).
pub fn note_quest_completed(state: &mut BotPlanState, quest_id: u32) {
    state.quest_failures.retain(|(id, _)| *id != quest_id);
    state.blacklisted_until.retain(|(id, _)| *id != quest_id);
}

/// Move a quest off the log and onto the blacklist cooldown (shared defer /
/// abandon mechanics). Failure counts are kept so a re-accepted quest
/// resumes its escalation instead of restarting it.
fn blacklist_quest(state: &mut BotPlanState, quest_id: u32, tune: &BotTuning, now_s: f64) {
    prune_blacklist(state, now_s);
    state.log.retain(|held| held.quest_id != quest_id);
    state.blacklisted_until.retain(|(id, _)| *id != quest_id);
    state
        .blacklisted_until
        .push((quest_id, now_s + f64::from(tune.planner_abandon_cooldown_s)));
}

/// Fold a quest execution report into the planner state (design: re-plan on
/// every skill report). `stuck` mirrors the oracle `"stuck"` outcome;
/// `quest_deaths` is the held quest's death count. A stuck quest, or one at
/// the death threshold, is abandoned with its named reason (guardrail 2);
/// anything else keeps its progress for the keep-bonus and resets the
/// fail-N count. Returns the named outcome for the trace.
pub fn report_quest_outcome(
    state: &mut BotPlanState,
    quest_id: u32,
    stuck: bool,
    quest_deaths: u32,
    tune: &BotTuning,
    now_s: f64,
) -> QuestOutcome {
    if stuck {
        blacklist_quest(state, quest_id, tune, now_s);
        return QuestOutcome::Abandoned { reason: "stuck" };
    }
    if quest_deaths >= u32::from(tune.planner_abandon_after_deaths) {
        blacklist_quest(state, quest_id, tune, now_s);
        return QuestOutcome::Abandoned {
            reason: "too many deaths",
        };
    }
    state.quest_failures.retain(|(id, _)| *id != quest_id);
    prune_blacklist(state, now_s);
    QuestOutcome::Kept
}

/// Fold a non-death skill failure into the fail-N escalation (design: a
/// quest that fails N times is deferred, then abandoned). The first
/// failures keep progress for the keep-bonus; at the defer threshold the
/// quest leaves the log for the blacklist cooldown; at the abandon
/// threshold it is abandoned with its terminal name. Counts survive the
/// cooldown so re-accepted quests escalate instead of looping forever.
/// Returns the named outcome for the trace.
pub fn report_quest_failure(
    state: &mut BotPlanState,
    quest_id: u32,
    tune: &BotTuning,
    now_s: f64,
) -> QuestOutcome {
    let count = quest_failure_count(state, quest_id) + 1;
    if let Some(entry) = state
        .quest_failures
        .iter_mut()
        .find(|(id, _)| *id == quest_id)
    {
        entry.1 = count;
    } else {
        state.quest_failures.push((quest_id, count));
    }
    // Abandon-first so a misconfiguration (abandon <= defer) still
    // abandons instead of deferring forever.
    if count >= u32::from(tune.planner_abandon_after_failures) {
        blacklist_quest(state, quest_id, tune, now_s);
        return QuestOutcome::Abandoned {
            reason: "too many failures",
        };
    }
    if count >= u32::from(tune.planner_defer_after_failures) {
        blacklist_quest(state, quest_id, tune, now_s);
        return QuestOutcome::Deferred {
            reason: "failures deferred",
        };
    }
    prune_blacklist(state, now_s);
    QuestOutcome::Kept
}

/// Grind circuit aftermath (oracle `run_bot` grind branch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrindAftermath {
    /// The bot levelled: reset the cap and the floor counter.
    Reset,
    /// Deaths without a level: step the mob cap down to this offset.
    SteppedDownTo(i32),
    /// Lethal even at the floor, repeatedly: the run cannot continue.
    StalledFloor,
}

/// Fold a grind session report into the circuit state (oracle grind
/// step-down mirror): a level resets the cap, deaths step it down to the
/// floor, and repeated failures at the floor stall the run instead of
/// corpse-looping.
pub fn note_grind_outcome(state: &mut BotPlanState, leveled: bool, deaths: u32) -> GrindAftermath {
    if leveled {
        state.grind_cap_offset = 1;
        state.grind_failures_at_floor = 0;
        return GrindAftermath::Reset;
    }
    if deaths == 0 {
        return GrindAftermath::Reset;
    }
    if state.grind_cap_offset > GRIND_FLOOR_OFFSET {
        state.grind_cap_offset -= 1;
        state.grind_failures_at_floor = 0;
        return GrindAftermath::SteppedDownTo(state.grind_cap_offset);
    }
    state.grind_failures_at_floor += 1;
    if state.grind_failures_at_floor >= GRIND_FLOOR_FAILURES {
        return GrindAftermath::StalledFloor;
    }
    GrindAftermath::SteppedDownTo(state.grind_cap_offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kill_quest(id: u32, x: f32, reward: u32) -> QuestDatum {
        QuestDatum {
            quest_id: id,
            min_level: 1,
            quest_level: 10,
            required_races_mask: 0,
            required_classes_mask: 0,
            prev_quest: 0,
            exclusive_group: 0,
            implementable: true,
            unsoloable: false,
            reward_xp: reward,
            turn_in_point: Some([0.0, 0.0]),
            objectives: vec![ObjectiveDatum {
                kind: ObjectiveKind::Kill,
                count: 10,
                hotspot: Some([x, 0.0]),
                spawn_count: 5,
                mob_level: 10,
                survival: 1.0,
            }],
        }
    }

    fn talk_quest(id: u32) -> QuestDatum {
        QuestDatum {
            quest_id: id,
            min_level: 1,
            quest_level: 10,
            required_races_mask: 0,
            required_classes_mask: 0,
            prev_quest: 0,
            exclusive_group: 0,
            implementable: true,
            unsoloable: false,
            reward_xp: 500,
            turn_in_point: Some([70.0, 0.0]),
            objectives: vec![ObjectiveDatum {
                kind: ObjectiveKind::Talk,
                count: 1,
                hotspot: Some([70.0, 0.0]),
                spawn_count: 0,
                mob_level: 10,
                survival: 1.0,
            }],
        }
    }

    fn state() -> (BotPlanState, BotTuning) {
        (
            BotPlanState {
                level: 10,
                pos: [0.0, 0.0],
                race_id: 5,
                class: Class::Warrior,
                completed: HashSet::new(),
                log: Vec::new(),
                blacklisted_until: Vec::new(),
                quest_failures: Vec::new(),
                grind_cap_offset: 1,
                grind_failures_at_floor: 0,
                needs_town_trip: false,
                contested: Vec::new(),
            },
            BotTuning::default(),
        )
    }

    fn zone() -> ZoneDatum {
        ZoneDatum { exit_level: 20 }
    }

    fn seed_of(plan: &TripPlan) -> Option<u32> {
        match &plan.action {
            TripAction::QuestBatch { seed, .. } => Some(*seed),
            _ => None,
        }
    }

    #[test]
    fn xp_helpers_mirror_the_oracle() {
        // Grey mob: six below the bot pays nothing.
        assert_eq!(mob_xp(10, 4), 0);
        assert_eq!(mob_xp(10, 10), 95);
        // Grey quest: full within five, -20%/level after, floored at 5%.
        assert_eq!(quest_xp_scaled(1000, 10, 10), 1000);
        assert_eq!(quest_xp_scaled(1000, 10, 15), 1000);
        assert_eq!(quest_xp_scaled(1000, 10, 16), 800);
        assert_eq!(quest_xp_scaled(1000, 10, 40), 50);
    }

    #[test]
    fn filters_reject_the_impossible_first() {
        let (mut bot, tune) = state();
        let zone = zone();
        let mut quests = vec![kill_quest(1, 70.0, 1000)];
        // Implementable flag off.
        quests[0].implementable = false;
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        // Unsoloable (driver maps elite/raid/dungeon types).
        quests[0].implementable = true;
        quests[0].unsoloable = true;
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        // Completed, too high, chain-locked.
        quests[0].unsoloable = false;
        bot.completed.insert(1);
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        bot.completed.clear();
        quests[0].min_level = 11;
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        quests[0].min_level = 1;
        quests[0].quest_level = 13;
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        quests[0].quest_level = 10;
        quests[0].prev_quest = 7;
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        // Negative prerequisite passes when held OR completed (oracle rule).
        quests[0].prev_quest = -7;
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        bot.log.push(HeldQuest {
            quest_id: 7,
            counts: vec![0],
            deaths: 0,
        });
        // Quest 7 itself has no datum: it is simply ignored as a candidate.
        assert_eq!(
            seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)),
            Some(1)
        );
    }

    #[test]
    fn faction_and_class_gates_use_the_race_and_class_bits() {
        let (bot, tune) = state();
        let zone = zone();
        let mut quests = vec![kill_quest(1, 70.0, 1000)];
        // Undead is race 5: Horde-only mask passes, Alliance-only fails.
        quests[0].required_races_mask = 0b1_0000;
        assert_eq!(
            seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)),
            Some(1)
        );
        quests[0].required_races_mask = 0b1010;
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        // Warrior is class 1: matching class mask passes, others fail.
        quests[0].required_races_mask = 0;
        quests[0].required_classes_mask = 0b1;
        assert_eq!(
            seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)),
            Some(1)
        );
        quests[0].required_classes_mask = 0b100;
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
    }

    #[test]
    fn exclusive_group_blocks_only_sibling_accepts() {
        let (mut bot, tune) = state();
        let zone = zone();
        let mut quests = vec![kill_quest(1, 70.0, 1000), kill_quest(2, 80.0, 1000)];
        quests[0].exclusive_group = 235;
        quests[1].exclusive_group = 235;
        // Sibling held: quest 1 is no longer acceptable, quest 2 still is.
        bot.log.push(HeldQuest {
            quest_id: 2,
            counts: vec![0],
            deaths: 0,
        });
        let trip = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(seed_of(&trip), Some(2));
        // Sibling completed: quest 1 stays rejected even with room.
        bot.log.clear();
        bot.completed.insert(2);
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)).is_none());
        // Held work itself is never evicted by the group gate.
        bot.completed.clear();
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![0],
            deaths: 0,
        });
        assert_eq!(
            seed_of(&plan(&bot, &zone, &quests, &[], &tune, 0.0)),
            Some(1)
        );
    }

    #[test]
    fn survival_floor_defers_kills_but_never_talk() {
        let (bot, tune) = state();
        let zone = zone();
        let mut quests = vec![kill_quest(1, 70.0, 1000)];
        quests[0].objectives[0].survival = 0.1;
        // Lethal kill quest, no grind spots: stalls for lack of a spot.
        let stalled_plan = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(
            stalled_plan.action,
            TripAction::Stalled {
                reason: "no grind spot"
            }
        );
        // A talk quest at the same danger keeps survival 1.0 and plans.
        assert_eq!(
            seed_of(&plan(&bot, &zone, &[talk_quest(2)], &[], &tune, 0.0)),
            Some(2)
        );
    }

    #[test]
    fn nearer_quest_wins_on_honest_travel_costing() {
        let (bot, tune) = state();
        let zone = zone();
        let quests = vec![kill_quest(1, 70.0, 1000), kill_quest(2, 700.0, 1000)];
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(seed_of(&planned), Some(1));
    }

    #[test]
    fn keep_bonus_holds_partial_progress_against_a_better_score() {
        let (mut bot, tune) = state();
        let zone = zone();
        let quests = vec![kill_quest(1, 70.0, 1000), kill_quest(2, 70.0, 1200)];
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![8],
            deaths: 0,
        });
        // 8/10 done: 1.4x keep-bonus beats the 1.2x richer quest.
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(seed_of(&planned), Some(1));
    }

    #[test]
    fn overlevel_penalty_is_per_class() {
        let (warrior, tune) = state();
        let mut hunter = warrior.clone();
        hunter.class = Class::Hunter;
        let zone = zone();
        let mut quests = vec![kill_quest(1, 70.0, 1000)];
        quests[0].quest_level = 12;
        let warrior_score = plan(&warrior, &zone, &quests, &[], &tune, 0.0).scored[0].score;
        let hunter_score = plan(&hunter, &zone, &quests, &[], &tune, 0.0).scored[0].score;
        // +2 over level: hunter keeps 0.9x, warrior keeps 0.7x.
        assert!(hunter_score > warrior_score);
    }

    #[test]
    fn congestion_counts_score_the_hotspot_down() {
        let (mut bot, tune) = state();
        let zone = zone();
        let quests = vec![kill_quest(1, 70.0, 1000), kill_quest(2, 70.0, 1000)];
        bot.contested.push((2, 4));
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(seed_of(&planned), Some(1));
    }

    #[test]
    fn hub_trip_batches_the_cluster_in_visit_order() {
        let (bot, tune) = state();
        let zone = zone();
        let quests = vec![
            kill_quest(1, 100.0, 1000),
            kill_quest(2, 150.0, 900),
            kill_quest(3, 2000.0, 300),
        ];
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        match &planned.action {
            TripAction::QuestBatch {
                seed,
                batch,
                visit_order,
                ..
            } => {
                assert_eq!(*seed, 1);
                assert_eq!(*batch, vec![1, 2]);
                assert_eq!(*visit_order, vec![1, 2]);
            }
            action => panic!("expected a quest batch, got {action:?}"),
        }
    }

    #[test]
    fn empty_board_grinds_the_eligible_spot() {
        let (bot, tune) = state();
        let zone = zone();
        let spots = vec![
            GrindSpotDatum {
                center: [500.0, 0.0],
                level_lo: 9,
                level_hi: 12,
                spawn_count: 40,
                mob_level: 11,
                survival: 1.0,
            },
            GrindSpotDatum {
                center: [50.0, 0.0],
                level_lo: 20,
                level_hi: 22,
                spawn_count: 60,
                mob_level: 20,
                survival: 1.0,
            },
        ];
        // Cap is level + 1: the near high-level spot is ineligible.
        let planned = plan(&bot, &zone, &[], &spots, &tune, 0.0);
        assert_eq!(planned.action, TripAction::Grind { spot: 0 });
    }

    #[test]
    fn grind_threshold_beats_weak_quests() {
        let (bot, mut tune) = state();
        let zone = zone();
        let quests = vec![talk_quest(1)];
        let spots = vec![GrindSpotDatum {
            center: [70.0, 0.0],
            level_lo: 9,
            level_hi: 12,
            spawn_count: 40,
            mob_level: 11,
            survival: 1.0,
        }];
        tune.planner_grind_score_floor = 1_000_000.0;
        let planned = plan(&bot, &zone, &quests, &spots, &tune, 0.0);
        assert_eq!(planned.action, TripAction::Grind { spot: 0 });
    }

    #[test]
    fn zone_exit_rises_until_it_wins() {
        let (mut bot, tune) = state();
        bot.level = 20;
        let zone = zone();
        let mut quests = vec![kill_quest(1, 70.0, 2000)];
        quests[0].quest_level = 20;
        quests[0].objectives[0].mob_level = 20;
        // At the exit level a level-appropriate rich quest still wins.
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(seed_of(&planned), Some(1));
        // Ten levels on, the exit candidate wins and drops the dregs.
        bot.level = 30;
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![3],
            deaths: 0,
        });
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(planned.action, TripAction::ZoneExit);
        assert_eq!(planned.abandon_on_exit, vec![1]);
    }

    #[test]
    fn maintenance_is_a_forced_detour_with_turnins_first() {
        let (mut bot, tune) = state();
        let zone = zone();
        let mut finished = kill_quest(1, 70.0, 1000);
        finished.objectives[0].count = 2;
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![2],
            deaths: 0,
        });
        bot.needs_town_trip = true;
        let planned = plan(&bot, &zone, &[finished], &[], &tune, 0.0);
        assert_eq!(planned.turnins, vec![1]);
        assert!(planned.service_town_trip);
        assert_eq!(planned.action, TripAction::TurnInAndReplan);
    }

    #[test]
    fn full_log_stalls_only_when_nothing_can_clear() {
        let (mut bot, tune) = state();
        let zone = zone();
        for id in 100..100 + QUEST_LOG_CAP as u32 {
            bot.log.push(HeldQuest {
                quest_id: id,
                counts: vec![0],
                deaths: 0,
            });
        }
        let quests = vec![kill_quest(1, 70.0, 1000)];
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(
            planned.action,
            TripAction::Stalled {
                reason: "quest log full with nothing finished"
            }
        );
    }

    #[test]
    fn stuck_and_repeated_deaths_blacklist_on_a_cooldown() {
        let (mut bot, tune) = state();
        let zone = zone();
        let quests = vec![kill_quest(1, 70.0, 1000)];
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![3],
            deaths: 0,
        });
        // Below the abandon threshold, a report keeps progress and names
        // nothing.
        let kept = report_quest_outcome(&mut bot, 1, false, 2, &tune, 0.0);
        assert_eq!(kept, QuestOutcome::Kept);
        assert_eq!(kept.reason(), None);
        assert_eq!(bot.log.len(), 1);
        // A stuck outcome abandons onto the cooldown with its named reason.
        let abandoned = report_quest_outcome(&mut bot, 1, true, 0, &tune, 100.0);
        assert_eq!(abandoned, QuestOutcome::Abandoned { reason: "stuck" });
        assert!(abandoned.terminal());
        assert!(bot.log.is_empty());
        assert!(is_blacklisted(&bot, 1, 200.0));
        assert!(seed_of(&plan(&bot, &zone, &quests, &[], &tune, 200.0)).is_none());
        // Past the cooldown the quest is eligible again (guardrail 2).
        assert!(!is_blacklisted(&bot, 1, 2000.0));
        assert_eq!(
            seed_of(&plan(&bot, &zone, &quests, &[], &tune, 2000.0)),
            Some(1)
        );
        // Deaths at the threshold abandon with the death reason.
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![3],
            deaths: 3,
        });
        assert_eq!(
            report_quest_outcome(&mut bot, 1, false, 3, &tune, 2100.0),
            QuestOutcome::Abandoned {
                reason: "too many deaths"
            }
        );
    }

    #[test]
    fn fail_n_defers_then_abandons_with_named_reasons() {
        let (mut bot, tune) = state();
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![3],
            deaths: 0,
        });
        // First failure keeps progress for the keep-bonus (defaults: defer
        // at 2, abandon at 3).
        assert_eq!(
            report_quest_failure(&mut bot, 1, &tune, 0.0),
            QuestOutcome::Kept
        );
        assert_eq!(bot.log.len(), 1);
        assert_eq!(quest_failure_count(&bot, 1), 1);
        // Second failure defers onto the cooldown with its named reason.
        assert_eq!(
            report_quest_failure(&mut bot, 1, &tune, 10.0),
            QuestOutcome::Deferred {
                reason: "failures deferred"
            }
        );
        assert!(bot.log.is_empty());
        // The count survives the cooldown, so a re-accepted quest escalates
        // instead of looping accept-fail forever: the third failure
        // abandons with the terminal name.
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![0],
            deaths: 0,
        });
        assert_eq!(
            report_quest_failure(&mut bot, 1, &tune, 2000.0),
            QuestOutcome::Abandoned {
                reason: "too many failures"
            }
        );
        // A success clears the count: the next failure starts over.
        note_quest_completed(&mut bot, 1);
        assert_eq!(quest_failure_count(&bot, 1), 0);
        assert!(!is_blacklisted(&bot, 1, 2100.0));
        assert_eq!(
            report_quest_failure(&mut bot, 1, &tune, 2200.0),
            QuestOutcome::Kept
        );
    }

    #[test]
    fn abandon_first_when_thresholds_are_misordered() {
        let (mut bot, mut tune) = state();
        tune.planner_defer_after_failures = 5;
        tune.planner_abandon_after_failures = 1;
        // Abandon is checked first, so a misconfiguration still abandons
        // instead of deferring forever.
        assert_eq!(
            report_quest_failure(&mut bot, 1, &tune, 0.0),
            QuestOutcome::Abandoned {
                reason: "too many failures"
            }
        );
    }

    #[test]
    fn prune_blacklist_drops_only_expired_entries() {
        let (mut bot, _) = state();
        bot.blacklisted_until.push((1, 100.0));
        bot.blacklisted_until.push((2, 3000.0));
        prune_blacklist(&mut bot, 500.0);
        assert!(!is_blacklisted(&bot, 1, 500.0));
        assert!(is_blacklisted(&bot, 2, 500.0));
        assert_eq!(bot.blacklisted_until, vec![(2, 3000.0)]);
    }

    #[test]
    fn thin_progress_does_not_hold_against_a_better_score() {
        let (mut bot, tune) = state();
        let zone = zone();
        let quests = vec![kill_quest(1, 70.0, 1000), kill_quest(2, 70.0, 1200)];
        bot.log.push(HeldQuest {
            quest_id: 1,
            counts: vec![1],
            deaths: 0,
        });
        // 1/10 done: 1.05x keep-bonus cannot beat the 1.2x richer quest, so
        // the bonus only prevents churn on real progress (8/10 case above).
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(seed_of(&planned), Some(2));
    }

    #[test]
    fn travel_speed_tunable_drives_honest_costing() {
        let (bot, mut tune) = state();
        let zone = zone();
        let quests = vec![kill_quest(1, 70.0, 1000), kill_quest(2, 700.0, 1200)];
        // At the honest run speed the near quest wins on XP per minute.
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(seed_of(&planned), Some(1));
        // Near-instant travel removes the time cost, so the richer far quest
        // wins: the outcome is driven by the travel-time term, not raw XP.
        tune.planner_travel_speed_yps = 700.0;
        let planned = plan(&bot, &zone, &quests, &[], &tune, 0.0);
        assert_eq!(seed_of(&planned), Some(2));
    }

    #[test]
    fn grind_circuit_steps_down_then_stalls_at_the_floor() {
        let (mut bot, _) = state();
        assert_eq!(note_grind_outcome(&mut bot, true, 0), GrindAftermath::Reset);
        assert_eq!(bot.grind_cap_offset, 1);
        assert_eq!(
            note_grind_outcome(&mut bot, false, 2),
            GrindAftermath::SteppedDownTo(0)
        );
        bot.grind_cap_offset = -4;
        assert_eq!(
            note_grind_outcome(&mut bot, false, 2),
            GrindAftermath::SteppedDownTo(-4)
        );
        assert_eq!(bot.grind_failures_at_floor, 1);
        note_grind_outcome(&mut bot, false, 1);
        assert_eq!(
            note_grind_outcome(&mut bot, false, 1),
            GrindAftermath::StalledFloor
        );
    }

    #[test]
    fn every_skill_report_replans() {
        for event in [
            ReplanEvent::SkillDone,
            ReplanEvent::SkillFailed,
            ReplanEvent::SkillInterrupted,
            ReplanEvent::LevelUp,
            ReplanEvent::BagsFull,
            ReplanEvent::Death,
        ] {
            assert!(replan_due(&event));
        }
    }
}
