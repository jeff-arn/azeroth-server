//! Hub-loop skills: `QuestAdmin` and `TownTrip`.
//!
//! Decision 97 (`docs/BOT_LEVELING_DESIGN.md`, skill library; JEF-97): the
//! two skills that complete a hub round-trip without planner intervention
//! beyond invoking them. Each implements the JEF-93
//! [`BotSkill`](crate::skill::BotSkill) contract — preconditions, a success
//! condition, a timeout, and named failures — so the bench logs every
//! terminal through `bench_trace::skill_start/skill_end` with bench-stable
//! names.
//!
//! Bench-only surface: nothing in `world_actor` constructs these skills, so
//! production bots behave exactly as before. The planner (JEF-98) sequences
//! `Travel` → `QuestAdmin` → `TownTrip`. Thresholds come from the shared
//! [`BotTuning`] set (global only, never per-zone); the oracle numbers
//! mirror `scripts/bot_sim.py` (`accept_quest`/`turn_in` advancing 2.0s per
//! item, `town_trip` vending at `bags_towntrip_pct`, the `"town_trip"` and
//! `"quest_turned_in"` / `"quest_accepted"` event vocabulary).
//!
//! Skills observe the [`SituationContext`] hub snapshot; the world moves the
//! bot between hubs and advances the quest/vendor/repair/restock/train steps
//! between ticks. A skill never mutates progress itself: turn-ins, accepts,
//! chain offers, sales, repairs, and training are applied by the driver,
//! and the skill only names what it observes. Combat between ticks preempts
//! both hub skills (`interrupt_on_combat` stays true): the planner resumes
//! the hub stop from the handoff.
//!
//! Batching is the whole point. `QuestAdmin` stays active while anything is
//! pending at the hub — turn-ins first, then the chained next-steps the
//! same NPC offers free at the turn-in moment, then accepts — so one stop
//! clears the hub. `TownTrip` stays active while any town need holds —
//! bags at/above the vendor trigger, durability at/below the repair gate,
//! stock at/below the restock gate, or an unclaimed training visit — so one
//! stop vendors, repairs, restocks, and trains. Quest-log pressure (vanilla
//! cap 20) stays out of both skills: the JEF-97 brief assigns it to planner
//! filters (JEF-98), which choose what the batch may accept.

use crate::context::SituationContext;
use crate::skill::{BotSkill, SkillFailure, SkillOutcome, SkillStep};
use crate::tuning::BotTuning;

/// Snapshot `0..100` scale for the bag/durability/stock snapshot fields,
/// matching the `FULL_PCT` convention in `skills_survival`.
const FULL_PCT: f32 = 100.0;

/// Timeout budget for a hub admin batch: one
/// [`BotTuning::quest_admin_seconds_per_item`] per item, at least the
/// default skill budget (an empty batch still gets the floor, and chains
/// offered mid-stop fit under it). Counts saturate at `u16::MAX` for the
/// float conversion (hub batches are single digits, so the saturation never
/// fires in practice), keeping the conversion lossless. Mirrors the
/// `count_budget` shape in `skills_objectives`.
fn admin_budget(items: u32, tune: &BotTuning) -> f32 {
    (f32::from(items.max(1).min(u32::from(u16::MAX)) as u16) * tune.quest_admin_seconds_per_item)
        .max(tune.skill_default_timeout_s)
}

/// Pending hub admin work in one snapshot: turn-ins, chained follow-ups,
/// then accepts. Saturates instead of wrapping (hub batches are single
/// digits, so the saturation never fires in practice).
fn pending_admin(ctx: &SituationContext) -> u32 {
    ctx.hub_quest_turnins
        .saturating_add(ctx.hub_chained_followups)
        .saturating_add(ctx.hub_quest_accepts)
}

// === QuestAdmin ===

/// Accept and turn in at a hub, batching everything suitable in one stop.
/// The turn-in moment chains next steps from the same NPC: the driver adds
/// them to `hub_chained_followups` as turn-ins complete, and the skill keeps
/// batching until nothing is pending. A hub that loses its NPCs mid-run
/// (the snapshot leaves the hub) is [`SkillFailure::TargetLost`], not
/// stuck — mirroring the withdrawn-hotspot rule in `skills_objectives`.
pub struct QuestAdmin {
    items: u32,
    timeout_budget_s: f32,
    interrupted: bool,
}

impl QuestAdmin {
    /// Fresh invocation for a hub stop with `turnins` quests ready to turn
    /// in and `accepts` new quests on offer. Chains arriving mid-run extend
    /// the batch without extending the budget: the default-timeout floor
    /// leaves headroom for them.
    #[must_use]
    pub fn new(turnins: u32, accepts: u32, tune: &BotTuning) -> Self {
        let items = turnins.saturating_add(accepts);
        Self {
            items,
            timeout_budget_s: admin_budget(items, tune),
            interrupted: false,
        }
    }

    /// Admin items counted at construction (chains arriving mid-run add to
    /// the batch without changing this count).
    #[must_use]
    pub const fn items(&self) -> u32 {
        self.items
    }

    /// Whether the runner preempted this invocation (for tests asserting
    /// the clean handoff drops hub state).
    #[must_use]
    pub const fn was_interrupted(&self) -> bool {
        self.interrupted
    }
}

impl BotSkill for QuestAdmin {
    fn name(&self) -> &'static str {
        "QuestAdmin"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !ctx.at_hub {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        pending_admin(ctx) == 0
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn on_tick(&mut self, ctx: &SituationContext, _tune: &BotTuning) -> SkillStep {
        if !ctx.at_hub {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::TargetLost));
        }
        if self.is_complete(ctx) {
            return SkillStep::Done(SkillOutcome::Success);
        }
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: drop hub batch state.
        self.interrupted = true;
    }
}

// === TownTrip ===

/// Vendor, repair, restock food/water/ammo/reagents, and train new spells
/// on level-up — one stop clearing every town need. The driver performs
/// each step (sale, repair, restock, training visit) and the skill only
/// observes the snapshot move under the triggers.
pub struct TownTrip {
    timeout_budget_s: f32,
    interrupted: bool,
}

impl TownTrip {
    /// Fresh invocation. The budget is the shared `TownTrip` timeout: vendor
    /// plus repair plus restock plus a training visit runs longer than the
    /// default skill budget.
    #[must_use]
    pub fn new(tune: &BotTuning) -> Self {
        Self {
            timeout_budget_s: tune.towntrip_timeout_s,
            interrupted: false,
        }
    }

    /// Whether any town need holds in this snapshot: bags at/above the
    /// vendor trigger, durability at/below the repair gate, stock at/below
    /// the restock gate, or an unclaimed training visit. The driver and the
    /// completion check share this one predicate so a serviced stop and a
    /// fresh stop agree on what "done" means.
    #[must_use]
    pub fn needs_service(ctx: &SituationContext, tune: &BotTuning) -> bool {
        ctx.bag_full_pct >= tune.towntrip_bag_full_pct * FULL_PCT
            || ctx.gear_durability_pct <= tune.towntrip_repair_below_durability * FULL_PCT
            || ctx.consumable_stock_pct <= tune.towntrip_restock_below_stock * FULL_PCT
            || ctx.needs_train
    }

    /// Whether the runner preempted this invocation (for tests asserting
    /// the clean handoff drops town state).
    #[must_use]
    pub const fn was_interrupted(&self) -> bool {
        self.interrupted
    }
}

impl BotSkill for TownTrip {
    fn name(&self) -> &'static str {
        "TownTrip"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !ctx.at_hub {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        !Self::needs_service(ctx, &ctx.tune)
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn on_tick(&mut self, ctx: &SituationContext, _tune: &BotTuning) -> SkillStep {
        if !ctx.at_hub {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::TargetLost));
        }
        if self.is_complete(ctx) {
            return SkillStep::Done(SkillOutcome::Success);
        }
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: drop town state.
        self.interrupted = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench_trace;
    use crate::skill::{SkillDone, SkillRunner};

    fn ctx() -> (SituationContext, BotTuning) {
        (SituationContext::default(), BotTuning::default())
    }

    fn hub_ctx(turnins: u32, accepts: u32) -> (SituationContext, BotTuning) {
        let (mut ctx, tune) = ctx();
        ctx.at_hub = true;
        ctx.hub_quest_turnins = turnins;
        ctx.hub_quest_accepts = accepts;
        ctx.tune = tune.clone();
        (ctx, tune)
    }

    fn run_skill(
        skill: impl BotSkill + 'static,
        ctx: &SituationContext,
        tune: &BotTuning,
        now_s: f64,
    ) -> Result<Option<SkillDone>, SkillFailure> {
        let mut runner = SkillRunner::new();
        runner.start(Box::new(skill), ctx, tune, now_s)?;
        Ok(runner.tick(ctx, tune, now_s))
    }

    // === QuestAdmin ===

    #[test]
    fn quest_admin_batch_clears_turnins_then_accepts_with_success_trace() {
        let (mut ctx, tune) = hub_ctx(2, 1);
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(QuestAdmin::new(2, 1, &tune)), &ctx, &tune, 0.0)
            .unwrap();
        // Driver turns in one quest per tick; the skill stays active.
        ctx.hub_quest_turnins = 1;
        assert!(runner.tick(&ctx, &tune, 2.0).is_none());
        ctx.hub_quest_turnins = 0;
        assert!(runner.tick(&ctx, &tune, 4.0).is_none());
        // Then the accepts drain.
        ctx.hub_quest_accepts = 0;
        let done = runner.tick(&ctx, &tune, 6.0).expect("batch clears");
        assert_eq!(done.skill, "QuestAdmin");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(6.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
        assert!(line.contains("\"reason\":null"), "{line}");
    }

    #[test]
    fn quest_admin_chains_followup_from_same_npc_without_replan() {
        let (mut ctx, tune) = hub_ctx(1, 0);
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(QuestAdmin::new(1, 0, &tune)), &ctx, &tune, 0.0)
            .unwrap();
        // The turn-in moment offers the next step free from the same NPC:
        // the turn-in drains but a chained follow-up appears, so the skill
        // keeps batching instead of succeeding early.
        ctx.hub_quest_turnins = 0;
        ctx.hub_chained_followups = 1;
        assert!(runner.tick(&ctx, &tune, 2.0).is_none());
        // The chain completes: now the hub is clear.
        ctx.hub_chained_followups = 0;
        let done = runner.tick(&ctx, &tune, 4.0).expect("chain clears");
        assert_eq!(done.outcome, SkillOutcome::Success);
    }

    #[test]
    fn quest_admin_empty_hub_succeeds_without_side_effects() {
        let (ctx, tune) = hub_ctx(0, 0);
        let done = run_skill(QuestAdmin::new(0, 0, &tune), &ctx, &tune, 0.0)
            .unwrap()
            .expect("empty batch succeeds");
        assert_eq!(done.outcome, SkillOutcome::Success);
    }

    #[test]
    fn quest_admin_precondition_fails_away_from_hub_and_dead() {
        let (mut ctx, tune) = ctx();
        // Away from the hub there are no NPCs to batch.
        let err = run_skill(QuestAdmin::new(1, 1, &tune), &ctx, &tune, 0.0).unwrap_err();
        assert_eq!(err, SkillFailure::PreconditionFailed);
        // Dead at the hub is the same refusal.
        ctx.at_hub = true;
        ctx.is_dead = true;
        let err = run_skill(QuestAdmin::new(1, 1, &tune), &ctx, &tune, 0.0).unwrap_err();
        assert_eq!(err, SkillFailure::PreconditionFailed);
    }

    #[test]
    fn quest_admin_hub_lost_mid_run_is_target_lost() {
        let (mut ctx, tune) = hub_ctx(2, 0);
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(QuestAdmin::new(2, 0, &tune)), &ctx, &tune, 0.0)
            .unwrap();
        ctx.hub_quest_turnins = 1;
        assert!(runner.tick(&ctx, &tune, 2.0).is_none());
        // The hub withdraws mid-run (no NPCs left to batch).
        ctx.at_hub = false;
        let done = runner.tick(&ctx, &tune, 4.0).expect("hub lost ends run");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::TargetLost));
        let line = bench_trace::skill_end(4.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"reason\":\"target_lost\""), "{line}");
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact per-item budget arithmetic
    fn quest_admin_timeout_scales_with_batch_over_default_floor() {
        let tune = BotTuning::default();
        // Small batches ride the default-budget floor (chains fit under it).
        assert_eq!(
            QuestAdmin::new(1, 0, &tune).timeout_s(&tune),
            tune.skill_default_timeout_s
        );
        // Large batches scale per item: 30 items at 2.0s each.
        assert_eq!(
            QuestAdmin::new(20, 10, &tune).timeout_s(&tune),
            30.0 * tune.quest_admin_seconds_per_item
        );
    }

    #[test]
    fn quest_admin_combat_tick_interrupts_with_clean_handoff() {
        let (mut ctx, tune) = hub_ctx(2, 1);
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(QuestAdmin::new(2, 1, &tune)), &ctx, &tune, 0.0)
            .unwrap();
        ctx.in_combat = true;
        let done = runner.tick(&ctx, &tune, 1.0).expect("combat preempts");
        assert_eq!(done.outcome, SkillOutcome::Interrupted { by: "Combat" });
        assert_eq!(
            runner.last_handoff(),
            Some(crate::skill::SkillHandoff {
                from: "QuestAdmin",
                by: "Combat",
            })
        );
        let line = bench_trace::skill_end(1.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"interrupted\""), "{line}");
        assert!(line.contains("\"by\":\"Combat\""), "{line}");
    }

    // === TownTrip ===

    /// Snapshot with every town need holding at once.
    fn full_town_ctx() -> (SituationContext, BotTuning) {
        let (mut ctx, tune) = ctx();
        ctx.at_hub = true;
        ctx.bag_full_pct = 90.0;
        ctx.gear_durability_pct = 30.0;
        ctx.consumable_stock_pct = 20.0;
        ctx.needs_train = true;
        ctx.tune = tune.clone();
        (ctx, tune)
    }

    #[test]
    fn town_trip_needs_service_names_each_trigger() {
        let tune = BotTuning::default();
        let (ctx, _) = ctx();
        assert!(!TownTrip::needs_service(&ctx, &tune));
        let mut bags = ctx.clone();
        bags.bag_full_pct = tune.towntrip_bag_full_pct * FULL_PCT;
        assert!(TownTrip::needs_service(&bags, &tune));
        let mut worn = ctx.clone();
        worn.gear_durability_pct = tune.towntrip_repair_below_durability * FULL_PCT;
        assert!(TownTrip::needs_service(&worn, &tune));
        let mut low = ctx.clone();
        low.consumable_stock_pct = tune.towntrip_restock_below_stock * FULL_PCT;
        assert!(TownTrip::needs_service(&low, &tune));
        let mut ding = ctx.clone();
        ding.needs_train = true;
        assert!(TownTrip::needs_service(&ding, &tune));
    }

    #[test]
    fn town_trip_full_stop_clears_every_need_with_success_trace() {
        let (mut ctx, tune) = full_town_ctx();
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(TownTrip::new(&tune)), &ctx, &tune, 0.0)
            .unwrap();
        // Driver vendors, repairs, restocks, and trains across ticks.
        ctx.bag_full_pct = 0.0;
        assert!(runner.tick(&ctx, &tune, 20.0).is_none());
        ctx.gear_durability_pct = 100.0;
        ctx.consumable_stock_pct = 100.0;
        assert!(runner.tick(&ctx, &tune, 40.0).is_none());
        ctx.needs_train = false;
        let done = runner.tick(&ctx, &tune, 60.0).expect("stop clears");
        assert_eq!(done.skill, "TownTrip");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(60.0, "run-1", "Brannock", 12, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
        assert!(line.contains("\"reason\":null"), "{line}");
    }

    #[test]
    fn town_trip_serviced_hub_succeeds_without_side_effects() {
        let (ctx, tune) = ctx();
        // Default snapshot: fresh bags, full durability, full stock, trained.
        // Not at a hub, so stand at one with nothing to do.
        let mut ready = ctx.clone();
        ready.at_hub = true;
        ready.tune = tune.clone();
        let done = run_skill(TownTrip::new(&tune), &ready, &tune, 0.0)
            .unwrap()
            .expect("serviced stop succeeds");
        assert_eq!(done.outcome, SkillOutcome::Success);
    }

    #[test]
    fn town_trip_precondition_fails_away_from_hub_and_dead() {
        let (mut ctx, tune) = full_town_ctx();
        ctx.at_hub = false;
        let err = run_skill(TownTrip::new(&tune), &ctx, &tune, 0.0).unwrap_err();
        assert_eq!(err, SkillFailure::PreconditionFailed);
        ctx.at_hub = true;
        ctx.is_ghost = true;
        let err = run_skill(TownTrip::new(&tune), &ctx, &tune, 0.0).unwrap_err();
        assert_eq!(err, SkillFailure::PreconditionFailed);
    }

    #[test]
    fn town_trip_hub_lost_mid_run_is_target_lost() {
        let (mut ctx, tune) = full_town_ctx();
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(TownTrip::new(&tune)), &ctx, &tune, 0.0)
            .unwrap();
        ctx.bag_full_pct = 0.0;
        assert!(runner.tick(&ctx, &tune, 20.0).is_none());
        ctx.at_hub = false;
        let done = runner.tick(&ctx, &tune, 40.0).expect("hub lost ends run");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::TargetLost));
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact decimal-literal round-trip
    fn town_trip_timeout_comes_from_tuning() {
        let tune = BotTuning::default();
        assert_eq!(TownTrip::new(&tune).timeout_s(&tune), 90.0);
        let mut custom = tune.clone();
        custom.towntrip_timeout_s = 120.0;
        assert_eq!(TownTrip::new(&custom).timeout_s(&custom), 120.0);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact decimal-literal round-trip
    fn hub_tuning_defaults_reproduce_oracle_and_estimates() {
        let tune = BotTuning::default();
        // Oracle mirror: `bags_towntrip_pct` in scripts/bot_sim.py.
        assert_eq!(tune.towntrip_bag_full_pct, 0.85);
        // Fresh bench estimates (the oracle has no repair/stock model).
        assert_eq!(tune.towntrip_repair_below_durability, 0.4);
        assert_eq!(tune.towntrip_restock_below_stock, 0.3);
        assert_eq!(tune.towntrip_timeout_s, 90.0);
        assert_eq!(tune.quest_admin_seconds_per_item, 2.0);
    }
}
