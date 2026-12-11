//! Objective skills: `KillObjective`, the two `CollectObjective` variants,
//! `InteractObjective`, and `EscortObjective`.
//!
//! Decision 96 (`docs/BOT_LEVELING_DESIGN.md`, skill library; JEF-96): the
//! five skills that work a quest objective to completion. Each implements
//! the JEF-93 [`BotSkill`](crate::skill::BotSkill) contract —
//! preconditions, a success condition, a timeout, and named failures — so
//! the bench logs every terminal through
//! `bench_trace::skill_start/skill_end` with bench-stable names.
//!
//! Bench-only surface: nothing in `world_actor` constructs these skills, so
//! production bots behave exactly as before. A later slice (planner, JEF-98)
//! wires them in. Thresholds come from the shared [`BotTuning`] set
//! (global only, never per-zone); the oracle numbers mirror
//! `scripts/bot_sim.py` (`do_kill_like` counts and hotspot waits,
//! `do_collect_object`'s 3s interact channel, `work_quest`'s
//! `"complete"` / `"died"` / `"stuck"` vocabulary).
//!
//! Skills observe the [`SituationContext`] objective snapshot; the world
//! moves the bot and advances the counters between ticks. A skill never
//! mutates progress itself: kills, drops, uses, and escort movement are
//! applied by the driver, and the skill only names what it observes.
//! Combat between ticks preempts every objective skill
//! (`interrupt_on_combat` stays true): defending the objective IS combat,
//! and the planner resumes the objective from the handoff.
//!
//! The two `CollectObjective` variants share one design entry but are
//! distinct skills with distinct dominant failure modes, so they fail
//! differently on purpose: drops are patient on empty hotspots (respawns
//! resolve, mirroring the oracle's `wait_respawn`) and fail stuck on a dry
//! kill streak instead; objects fail stuck on an empty hotspot fast
//! (navigation is the dominant failure mode there).

use crate::context::SituationContext;
use crate::skill::{BotSkill, SkillFailure, SkillOutcome, SkillStep};
use crate::tuning::BotTuning;

/// Snapshot-distance epsilon: less shrinkage than this per tick is standing
/// still (navmesh jitter, not movement). Mirrors
/// `skills_survival::TRAVEL_PROGRESS_EPS_YD`, duplicated so the
/// objective-phase skills stay independent of the survival-phase file.
const PROGRESS_EPS_YD: f32 = 0.5;

/// Timeout budget for a count-based objective: one
/// [`BotTuning::objective_seconds_per_count`] per count, at least the
/// default skill budget (an empty objective still gets the floor). The
/// count saturates at `u16::MAX` for the float conversion (objective
/// counts are single digits, so the saturation never fires in practice),
/// keeping the conversion lossless.
fn count_budget(needed: u32, tune: &BotTuning) -> f32 {
    (f32::from(needed.max(1).min(u32::from(u16::MAX)) as u16) * tune.objective_seconds_per_count)
        .max(tune.skill_default_timeout_s)
}

/// Empty-hotspot patience in ticks, clamped to at least one so a zero
/// tunable degrades to "fail fast" instead of "wait forever".
fn empty_limit(tune: &BotTuning) -> u32 {
    u32::from(tune.objective_empty_stuck_ticks).max(1)
}

/// Still-tick patience for escort follow, reusing the Travel stall gate.
fn escort_still_limit(tune: &BotTuning) -> u32 {
    u32::from(tune.travel_stuck_ticks).max(1)
}

// === KillObjective ===

/// Go to a hotspot, kill until the count is met. Owns roaming between
/// spawn clusters and patience when spawns are sparse or camped: while the
/// hotspot reports empty the skill waits ([`KillObjective::should_roam`]
/// advises the driver to work another cluster point within the roam
/// radius), and past [`BotTuning::objective_empty_stuck_ticks`] empty ticks
/// it fails stuck so the planner moves clusters. A withdrawn hotspot
/// mid-run is [`SkillFailure::TargetLost`], not stuck.
pub struct KillObjective {
    hotspot: [f32; 3],
    needed: u32,
    timeout_budget_s: f32,
    empty_ticks: u32,
    interrupted: bool,
}

impl KillObjective {
    /// Fresh invocation for `needed` kills around `hotspot`.
    #[must_use]
    pub fn new(hotspot: [f32; 3], needed: u32, tune: &BotTuning) -> Self {
        Self {
            hotspot,
            needed,
            timeout_budget_s: count_budget(needed, tune),
            empty_ticks: 0,
            interrupted: false,
        }
    }

    /// Hotspot center the driver routes to (for trace context and tests).
    #[must_use]
    pub const fn hotspot(&self) -> [f32; 3] {
        self.hotspot
    }

    /// Kill count that completes this invocation.
    #[must_use]
    pub const fn needed(&self) -> u32 {
        self.needed
    }

    /// Whether the driver should work another cluster point within
    /// [`BotTuning::objective_roam_radius_yd`] of the hotspot: true once an
    /// empty hotspot has spent some (but not all) of the skill's patience.
    /// The skill advises; the driver picks the point — the skill never
    /// mutates the world.
    #[must_use]
    pub fn should_roam(&self, tune: &BotTuning) -> bool {
        self.empty_ticks > 0 && self.empty_ticks < empty_limit(tune)
    }

    /// Whether the runner preempted this invocation (for tests asserting
    /// the clean handoff drops objective state).
    #[must_use]
    pub const fn was_interrupted(&self) -> bool {
        self.interrupted
    }
}

impl BotSkill for KillObjective {
    fn name(&self) -> &'static str {
        "KillObjective"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !ctx.has_objective_hotspot {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        // A zero-count invocation starts complete and succeeds without
        // side effects, per the `BotSkill` contract.
        ctx.objective_done_count >= self.needed
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep {
        if self.is_complete(ctx) {
            self.empty_ticks = 0;
            return SkillStep::Done(SkillOutcome::Success);
        }
        if !ctx.has_objective_hotspot {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::TargetLost));
        }
        if ctx.objective_hotspot_empty {
            self.empty_ticks += 1;
            if self.empty_ticks >= empty_limit(tune) {
                return SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck));
            }
            return SkillStep::InProgress;
        }
        self.empty_ticks = 0;
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: the runner may call this on an already-idle skill
        // after a tick race. Drop objective state.
        self.interrupted = true;
    }
}

// === CollectObjectiveDrops ===

/// Kill-for-drops until the drop count is met. Same hotspot loop as
/// [`KillObjective`], but patient where kills are impatient: an empty
/// hotspot never fails stuck by itself (respawns resolve, mirroring the
/// oracle's `wait_respawn`; the count-scaled timeout bounds a truly dead
/// hotspot). The named failure is the dry kill streak instead — kills
/// without a counted drop past
/// [`BotTuning::objective_drop_stuck_kills`] mean the wrong hotspot or
/// contested spawns, and the planner must move, not wait.
pub struct CollectObjectiveDrops {
    needed: u32,
    timeout_budget_s: f32,
    interrupted: bool,
}

impl CollectObjectiveDrops {
    /// Fresh invocation for `needed` drops.
    #[must_use]
    pub fn new(needed: u32, tune: &BotTuning) -> Self {
        Self {
            needed,
            timeout_budget_s: count_budget(needed, tune),
            interrupted: false,
        }
    }

    /// Drop count that completes this invocation.
    #[must_use]
    pub const fn needed(&self) -> u32 {
        self.needed
    }

    /// Whether the runner preempted this invocation (for tests asserting
    /// the clean handoff drops objective state).
    #[must_use]
    pub const fn was_interrupted(&self) -> bool {
        self.interrupted
    }
}

impl BotSkill for CollectObjectiveDrops {
    fn name(&self) -> &'static str {
        "CollectObjectiveDrops"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !ctx.has_objective_hotspot {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        ctx.objective_done_count >= self.needed
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep {
        if self.is_complete(ctx) {
            return SkillStep::Done(SkillOutcome::Success);
        }
        if !ctx.has_objective_hotspot {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::TargetLost));
        }
        if ctx.objective_kills_since_drop >= u32::from(tune.objective_drop_stuck_kills).max(1) {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck));
        }
        // Empty hotspot: wait, like the oracle. Drop-rate variance is the
        // dominant failure mode here, not navigation — patience, then the
        // timeout, bounds it.
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: the runner may call this on an already-idle skill
        // after a tick race. Drop objective state.
        self.interrupted = true;
    }
}

// === CollectObjectiveObjects ===

/// Ground-object gathering until the count is met. Navigation is the
/// dominant failure mode (the oracle's `do_collect_object` can only wait
/// out half a respawn timer and re-travel), so unlike drops this skill
/// fails stuck fast on an empty hotspot — past
/// [`BotTuning::objective_empty_stuck_ticks`] empty ticks the planner must
/// re-route, not wait. A withdrawn hotspot mid-run is
/// [`SkillFailure::TargetLost`].
pub struct CollectObjectiveObjects {
    hotspot: [f32; 3],
    needed: u32,
    timeout_budget_s: f32,
    empty_ticks: u32,
    interrupted: bool,
}

impl CollectObjectiveObjects {
    /// Fresh invocation for `needed` objects around `hotspot`.
    #[must_use]
    pub fn new(hotspot: [f32; 3], needed: u32, tune: &BotTuning) -> Self {
        Self {
            hotspot,
            needed,
            timeout_budget_s: count_budget(needed, tune),
            empty_ticks: 0,
            interrupted: false,
        }
    }

    /// Hotspot center the driver routes to (for trace context and tests).
    #[must_use]
    pub const fn hotspot(&self) -> [f32; 3] {
        self.hotspot
    }

    /// Object count that completes this invocation.
    #[must_use]
    pub const fn needed(&self) -> u32 {
        self.needed
    }
}

impl BotSkill for CollectObjectiveObjects {
    fn name(&self) -> &'static str {
        "CollectObjectiveObjects"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !ctx.has_objective_hotspot {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        ctx.objective_done_count >= self.needed
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep {
        if self.is_complete(ctx) {
            self.empty_ticks = 0;
            return SkillStep::Done(SkillOutcome::Success);
        }
        if !ctx.has_objective_hotspot {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::TargetLost));
        }
        if ctx.objective_hotspot_empty {
            self.empty_ticks += 1;
            if self.empty_ticks >= empty_limit(tune) {
                return SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck));
            }
            return SkillStep::InProgress;
        }
        self.empty_ticks = 0;
        // At a stocked hotspot the driver runs the interact channel
        // (oracle: 3s per object) between ticks.
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: the runner may call this on an already-idle skill
        // after a tick race. Drop objective state.
        self.interrupted = true;
    }
}

// === InteractObjective ===

/// Go somewhere, use an object or quest item, defend while doing it. The
/// driver closes to the hotspot; the skill completes on the counted uses.
/// Defense comes free from the runner: `interrupt_on_combat` stays true, so
/// an add preempts into Combat and the planner resumes the interact from
/// the handoff. A withdrawn hotspot (despawned object) mid-run is
/// [`SkillFailure::TargetLost`]; the count-scaled timeout bounds a channel
/// that never lands.
pub struct InteractObjective {
    needed: u32,
    timeout_budget_s: f32,
    interrupted: bool,
}

impl InteractObjective {
    /// Fresh invocation for `needed` uses.
    #[must_use]
    pub fn new(needed: u32, tune: &BotTuning) -> Self {
        Self {
            needed,
            timeout_budget_s: count_budget(needed, tune),
            interrupted: false,
        }
    }

    /// Use count that completes this invocation.
    #[must_use]
    pub const fn needed(&self) -> u32 {
        self.needed
    }

    /// Whether the interact channel can start now: the hotspot is present
    /// and the snapshot reports in range. The driver channels when this
    /// turns true; the counted use completing is what the next ticks
    /// observe.
    #[must_use]
    pub fn ready_to_interact(ctx: &SituationContext) -> bool {
        ctx.has_objective_hotspot && ctx.objective_interact_ready && !ctx.in_combat
    }
}

impl BotSkill for InteractObjective {
    fn name(&self) -> &'static str {
        "InteractObjective"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !ctx.has_objective_hotspot {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        ctx.objective_done_count >= self.needed
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn on_tick(&mut self, ctx: &SituationContext, _tune: &BotTuning) -> SkillStep {
        if self.is_complete(ctx) {
            return SkillStep::Done(SkillOutcome::Success);
        }
        if !ctx.has_objective_hotspot {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::TargetLost));
        }
        // Still closing, channeling, or defending (combat preempts via the
        // runner): working, not stuck.
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: the runner may call this on an already-idle skill
        // after a tick race. Drop objective state.
        self.interrupted = true;
    }
}

// === EscortObjective ===

/// Follow and protect an NPC until it reaches its destination. Completes
/// when the snapshot reports the escort arrived alive; the escort dying
/// mid-run is [`SkillFailure::TargetLost`], never completion. The driver
/// closes inside [`BotTuning::escort_follow_within_yd`] between ticks;
/// when the distance stops shrinking the follow is wedged (bodyguarded
/// into a wall, leashed pack) and the skill fails stuck on the Travel
/// stall gate so the planner re-routes. Protection comes from the runner:
/// `interrupt_on_combat` stays true, so adds preempt into Combat and the
/// planner resumes the escort from the handoff.
pub struct EscortObjective {
    timeout_budget_s: f32,
    last_distance_yd: Option<f32>,
    still_ticks: u32,
    interrupted: bool,
}

impl EscortObjective {
    /// Fresh invocation.
    #[must_use]
    pub fn new(tune: &BotTuning) -> Self {
        Self {
            timeout_budget_s: tune.escort_timeout_s.max(tune.skill_default_timeout_s),
            last_distance_yd: None,
            still_ticks: 0,
            interrupted: false,
        }
    }

    /// Whether the runner preempted this invocation (for tests asserting
    /// the clean handoff drops objective state).
    #[must_use]
    pub const fn was_interrupted(&self) -> bool {
        self.interrupted
    }
}

impl Default for EscortObjective {
    fn default() -> Self {
        Self::new(&BotTuning::default())
    }
}

impl BotSkill for EscortObjective {
    fn name(&self) -> &'static str {
        "EscortObjective"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !ctx.has_escort {
            return Err(SkillFailure::PreconditionFailed);
        }
        // A corpse is not an escort assignment: name the dead NPC.
        if !ctx.escort_alive {
            return Err(SkillFailure::TargetLost);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        ctx.has_escort && ctx.escort_alive && ctx.escort_at_destination
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep {
        if !ctx.escort_alive {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::TargetLost));
        }
        if self.is_complete(ctx) {
            self.still_ticks = 0;
            return SkillStep::Done(SkillOutcome::Success);
        }
        if ctx.escort_distance_yd <= tune.escort_follow_within_yd {
            self.last_distance_yd = Some(ctx.escort_distance_yd);
            self.still_ticks = 0;
            return SkillStep::InProgress;
        }
        match self.last_distance_yd {
            Some(last) if ctx.escort_distance_yd >= last - PROGRESS_EPS_YD => {
                self.still_ticks += 1;
            }
            _ => {
                self.still_ticks = 0;
                self.last_distance_yd = Some(ctx.escort_distance_yd);
            }
        }
        if self.still_ticks >= escort_still_limit(tune) {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck));
        }
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: the runner may call this on an already-idle skill
        // after a tick race. Drop objective state.
        self.interrupted = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench_trace;
    use crate::skill::{SKILL_NAMES, SkillDone, SkillRunner};

    const HOTSPOT: [f32; 3] = [100.0, 200.0, 30.0];

    fn objective_ctx(needed: u32) -> (SituationContext, BotTuning) {
        let mut ctx = SituationContext::default();
        let tune = BotTuning::default();
        ctx.has_objective_hotspot = true;
        ctx.objective_hotspot_x = HOTSPOT[0];
        ctx.objective_hotspot_y = HOTSPOT[1];
        ctx.objective_hotspot_z = HOTSPOT[2];
        ctx.objective_needed_count = needed;
        ctx.tune = tune.clone();
        (ctx, tune)
    }

    fn escort_ctx() -> (SituationContext, BotTuning) {
        let mut ctx = SituationContext::default();
        let tune = BotTuning::default();
        ctx.has_escort = true;
        ctx.escort_alive = true;
        ctx.escort_distance_yd = 50.0;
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

    // === KillObjective ===

    #[test]
    fn kill_names_match_skill_registry() {
        let tune = BotTuning::default();
        assert!(SKILL_NAMES.contains(&KillObjective::new(HOTSPOT, 10, &tune).name()));
        assert!(SKILL_NAMES.contains(&CollectObjectiveDrops::new(10, &tune).name()));
        assert!(SKILL_NAMES.contains(&CollectObjectiveObjects::new(HOTSPOT, 10, &tune).name()));
        assert!(SKILL_NAMES.contains(&InteractObjective::new(1, &tune).name()));
        assert!(SKILL_NAMES.contains(&EscortObjective::new(&tune).name()));
    }

    #[test]
    fn kill_completes_when_count_met_with_trace() {
        let (mut ctx, tune) = objective_ctx(10);
        ctx.objective_done_count = 10;
        let done = run_skill(KillObjective::new(HOTSPOT, 10, &tune), &ctx, &tune, 0.0)
            .expect("starts")
            .expect("finishes");
        assert_eq!(done.skill, "KillObjective");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(1.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
    }

    #[test]
    fn kill_zero_count_starts_complete() {
        let (ctx, tune) = objective_ctx(0);
        let done = run_skill(KillObjective::new(HOTSPOT, 0, &tune), &ctx, &tune, 0.0)
            .expect("starts")
            .expect("finishes");
        assert_eq!(done.outcome, SkillOutcome::Success);
    }

    #[test]
    fn kill_refuses_without_hotspot_or_when_dead() {
        let (mut ctx, tune) = objective_ctx(10);
        ctx.has_objective_hotspot = false;
        assert_eq!(
            run_skill(KillObjective::new(HOTSPOT, 10, &tune), &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
        let (mut ctx, tune) = objective_ctx(10);
        ctx.is_dead = true;
        assert_eq!(
            run_skill(KillObjective::new(HOTSPOT, 10, &tune), &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact hotspot round-trip
    fn kill_works_while_stocked_and_roams_while_waiting() {
        let (ctx, tune) = objective_ctx(10);
        let mut skill = KillObjective::new(HOTSPOT, 10, &tune);
        assert_eq!(skill.hotspot(), HOTSPOT);
        assert!(!skill.should_roam(&tune));
        // Stocked hotspot: working, not stuck.
        assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        // First empty tick: waiting — advise roaming, not stuck.
        let (mut ctx, tune) = objective_ctx(10);
        ctx.objective_hotspot_empty = true;
        assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        assert!(skill.should_roam(&tune));
    }

    #[test]
    fn kill_stuck_after_respawn_patience_runs_out() {
        let (mut ctx, tune) = objective_ctx(10);
        ctx.objective_hotspot_empty = true;
        let mut skill = KillObjective::new(HOTSPOT, 10, &tune);
        let limit = u32::from(tune.objective_empty_stuck_ticks);
        for _ in 0..limit - 1 {
            assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        }
        assert_eq!(
            skill.on_tick(&ctx, &tune),
            SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck))
        );
        assert!(!skill.should_roam(&tune));
    }

    #[test]
    fn kill_hotspot_withdrawn_mid_run_is_target_lost() {
        let (mut ctx, tune) = objective_ctx(10);
        let mut runner = SkillRunner::new();
        runner
            .start(
                Box::new(KillObjective::new(HOTSPOT, 10, &tune)),
                &ctx,
                &tune,
                0.0,
            )
            .unwrap();
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        ctx.has_objective_hotspot = false;
        let done = runner.tick(&ctx, &tune, 2.0).expect("hotspot gone");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::TargetLost));
        let line = bench_trace::skill_end(2.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"reason\":\"target_lost\""), "{line}");
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact tunable arithmetic
    fn kill_timeout_scales_with_count() {
        let tune = BotTuning::default();
        let one = KillObjective::new(HOTSPOT, 1, &tune);
        let ten = KillObjective::new(HOTSPOT, 10, &tune);
        assert!(ten.timeout_s(&tune) > one.timeout_s(&tune));
        assert_eq!(one.timeout_s(&tune), tune.objective_seconds_per_count);
        assert_eq!(
            ten.timeout_s(&tune),
            10.0 * tune.objective_seconds_per_count
        );
    }

    #[test]
    fn kill_combat_tick_interrupts_with_handoff() {
        let (mut ctx, tune) = objective_ctx(10);
        let mut runner = SkillRunner::new();
        runner
            .start(
                Box::new(KillObjective::new(HOTSPOT, 10, &tune)),
                &ctx,
                &tune,
                0.0,
            )
            .unwrap();
        ctx.in_combat = true;
        let done = runner.tick(&ctx, &tune, 1.0).expect("combat preempts");
        assert_eq!(done.outcome, SkillOutcome::Interrupted { by: "Combat" });
        assert_eq!(
            runner.last_handoff().map(|handoff| handoff.from),
            Some("KillObjective")
        );
    }

    // === CollectObjectiveDrops ===

    #[test]
    fn drops_patient_on_empty_hotspot_with_trace() {
        let (mut ctx, tune) = objective_ctx(5);
        ctx.objective_hotspot_empty = true;
        let mut skill = CollectObjectiveDrops::new(5, &tune);
        // Far past the kill/object stuck limit: drops still wait, like the
        // oracle's `wait_respawn`.
        for _ in 0..2 * u32::from(tune.objective_empty_stuck_ticks) {
            assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        }
        ctx.objective_hotspot_empty = false;
        ctx.objective_done_count = 5;
        let done = run_skill(skill, &ctx, &tune, 0.0)
            .expect("starts")
            .expect("finishes");
        assert_eq!(done.skill, "CollectObjectiveDrops");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(1.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
    }

    #[test]
    fn drops_stuck_on_dry_kill_streak() {
        let (mut ctx, tune) = objective_ctx(5);
        ctx.objective_kills_since_drop = u32::from(tune.objective_drop_stuck_kills);
        let done = run_skill(CollectObjectiveDrops::new(5, &tune), &ctx, &tune, 0.0)
            .expect("starts")
            .expect("dry streak fails");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::Stuck));
        let line = bench_trace::skill_end(1.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"reason\":\"stuck\""), "{line}");
    }

    #[test]
    fn drops_hotspot_withdrawn_mid_run_is_target_lost() {
        let (mut ctx, tune) = objective_ctx(5);
        let mut skill = CollectObjectiveDrops::new(5, &tune);
        assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        ctx.has_objective_hotspot = false;
        assert_eq!(
            skill.on_tick(&ctx, &tune),
            SkillStep::Done(SkillOutcome::Failed(SkillFailure::TargetLost))
        );
    }

    // === CollectObjectiveObjects ===

    #[test]
    #[allow(clippy::float_cmp)] // exact hotspot round-trip
    fn objects_stuck_fast_on_empty_hotspot() {
        let (mut ctx, tune) = objective_ctx(3);
        ctx.objective_hotspot_empty = true;
        let mut skill = CollectObjectiveObjects::new(HOTSPOT, 3, &tune);
        assert_eq!(skill.hotspot(), HOTSPOT);
        let limit = u32::from(tune.objective_empty_stuck_ticks);
        for _ in 0..limit - 1 {
            assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        }
        let done = skill.on_tick(&ctx, &tune);
        assert_eq!(
            done,
            SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck))
        );
        // Navigation, not variance: the trace names the object skill.
        let mut runner = SkillRunner::new();
        let (ctx, tune) = objective_ctx(3);
        runner
            .start(
                Box::new(CollectObjectiveObjects::new(HOTSPOT, 3, &tune)),
                &ctx,
                &tune,
                0.0,
            )
            .unwrap();
        let done = runner
            .interrupt(1.0, "Combat")
            .expect("interrupt names the object skill");
        assert_eq!(done.skill, "CollectObjectiveObjects");
    }

    #[test]
    fn objects_complete_when_count_met() {
        let (mut ctx, tune) = objective_ctx(3);
        ctx.objective_done_count = 3;
        let done = run_skill(
            CollectObjectiveObjects::new(HOTSPOT, 3, &tune),
            &ctx,
            &tune,
            0.0,
        )
        .expect("starts")
        .expect("finishes");
        assert_eq!(done.outcome, SkillOutcome::Success);
    }

    // === InteractObjective ===

    #[test]
    fn interact_ready_gate_and_completion() {
        let (mut ctx, tune) = objective_ctx(1);
        assert!(!InteractObjective::ready_to_interact(&ctx));
        ctx.objective_interact_ready = true;
        assert!(InteractObjective::ready_to_interact(&ctx));
        ctx.in_combat = true;
        assert!(!InteractObjective::ready_to_interact(&ctx));
        ctx.in_combat = false;
        let mut skill = InteractObjective::new(1, &tune);
        assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        ctx.objective_done_count = 1;
        assert_eq!(
            skill.on_tick(&ctx, &tune),
            SkillStep::Done(SkillOutcome::Success)
        );
    }

    #[test]
    fn interact_despawn_mid_run_is_target_lost() {
        let (mut ctx, tune) = objective_ctx(1);
        ctx.objective_interact_ready = true;
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(InteractObjective::new(1, &tune)), &ctx, &tune, 0.0)
            .unwrap();
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        ctx.has_objective_hotspot = false;
        let done = runner.tick(&ctx, &tune, 2.0).expect("object gone");
        assert_eq!(done.skill, "InteractObjective");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::TargetLost));
    }

    // === EscortObjective ===

    #[test]
    fn escort_completes_at_destination_with_trace() {
        let (mut ctx, tune) = escort_ctx();
        ctx.escort_at_destination = true;
        let done = run_skill(EscortObjective::new(&tune), &ctx, &tune, 0.0)
            .expect("starts")
            .expect("finishes");
        assert_eq!(done.skill, "EscortObjective");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(1.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
    }

    #[test]
    fn escort_refuses_without_assignment_and_names_dead_npc() {
        let (mut ctx, tune) = escort_ctx();
        ctx.has_escort = false;
        assert_eq!(
            run_skill(EscortObjective::new(&tune), &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
        let (mut ctx, tune) = escort_ctx();
        ctx.escort_alive = false;
        assert_eq!(
            run_skill(EscortObjective::new(&tune), &ctx, &tune, 0.0),
            Err(SkillFailure::TargetLost)
        );
    }

    #[test]
    fn escort_death_mid_run_is_target_lost_not_completion() {
        let (mut ctx, tune) = escort_ctx();
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(EscortObjective::new(&tune)), &ctx, &tune, 0.0)
            .unwrap();
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        ctx.escort_alive = false;
        ctx.escort_at_destination = true;
        let done = runner.tick(&ctx, &tune, 2.0).expect("escort died");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::TargetLost));
    }

    #[test]
    fn escort_stuck_when_follow_wedged() {
        let (mut ctx, tune) = escort_ctx();
        ctx.escort_distance_yd = 50.0;
        let mut skill = EscortObjective::new(&tune);
        assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        // Distance frozen: the follow is wedged.
        let limit = u32::from(tune.travel_stuck_ticks);
        for _ in 0..limit - 1 {
            assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        }
        assert_eq!(
            skill.on_tick(&ctx, &tune),
            SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck))
        );
    }

    #[test]
    fn escort_closing_distance_keeps_working() {
        let (mut ctx, tune) = escort_ctx();
        let mut skill = EscortObjective::new(&tune);
        for distance in [50.0, 40.0, 30.0, 20.0] {
            ctx.escort_distance_yd = distance;
            assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
        }
        // Inside the follow radius: keeping up, never stuck.
        ctx.escort_distance_yd = tune.escort_follow_within_yd;
        assert_eq!(skill.on_tick(&ctx, &tune), SkillStep::InProgress);
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact tunable floor
    fn escort_timeout_is_its_own_budget() {
        let tune = BotTuning::default();
        assert_eq!(
            EscortObjective::new(&tune).timeout_s(&tune),
            tune.escort_timeout_s
        );
    }
}
