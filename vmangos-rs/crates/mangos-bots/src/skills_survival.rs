//! Survival-and-movement skills: `Travel`, `Recover`, `DeathRecovery`, `Disengage`.
//!
//! Decision 94 (`docs/BOT_LEVELING_DESIGN.md`, skill library): the four
//! skills that keep a leveling bot alive and moving between fights. Each
//! implements the JEF-93 [`BotSkill`](crate::skill::BotSkill) contract —
//! preconditions, success condition, timeout, named failures — so the
//! bench logs every terminal through `bench_trace::skill_start/skill_end`.
//!
//! Bench-only surface: nothing in `world_actor` constructs these skills, so
//! production bots behave exactly as before. A later slice (planner, JEF-98)
//! wires them in. Thresholds come from the shared [`BotTuning`] set
//! (global or per-class only, never per-zone); the oracle numbers mirror
//! `scripts/bot_sim.py` (`RUN_SPEED_YPS`, `drink_below_mana_pct`,
//! `eat_below_health_pct`, the 120s ghost wait in `die`).
//!
//! Skills observe the [`SituationContext`] snapshot; the world moves the bot
//! between ticks. A skill never mutates the world itself, so progress (and
//! stuck detection) is measured in shrinking snapshot distances, and regen
//! or resurrection is applied by the driver between ticks.

use crate::context::SituationContext;
use crate::skill::{BotSkill, SkillFailure, SkillOutcome, SkillStep};
use crate::tuning::BotTuning;

/// Run speed in yards per second (oracle `RUN_SPEED_YPS`).
const RUN_SPEED_YPS: f32 = 7.0;
/// Mounted speed multiplier (vanilla 60% mount).
const MOUNT_MULT: f32 = 1.6;
/// Flight-path speed in yards per second (bench estimate, twice running).
const FLIGHT_SPEED_YPS: f32 = 14.0;
/// Hearthstone cast time in seconds (vanilla 10s cast).
const HEARTH_CAST_S: f32 = 10.0;
/// Ghost-form wait before a corpse can be reclaimed (oracle `die`).
const GHOST_WAIT_S: f32 = 120.0;
/// Full-health/mana bar, in snapshot percent units.
const FULL_PCT: f32 = 100.0;
/// Completion epsilon for a full bar (regen lands near, not on, 100).
const BAR_FULL_EPS: f32 = 0.5;
/// Travel progress epsilon: less shrinkage than this per tick is standing
/// still (navmesh jitter, not movement).
const TRAVEL_PROGRESS_EPS_YD: f32 = 0.5;
/// Extra seconds on top of a travel-time estimate (loading, turns).
const TRAVEL_MARGIN_S: f32 = 10.0;
/// Extra seconds on top of a full-bar regen estimate (sit/stand, lag).
const RECOVER_MARGIN_S: f32 = 20.0;

fn dist3(ax: f32, ay: f32, az: f32, bx: f32, by: f32, bz: f32) -> f32 {
    ((ax - bx).powi(2) + (ay - by).powi(2) + (az - bz).powi(2)).sqrt()
}

// === Travel ===

/// How Travel covers the distance. Auto-selected from the distance
/// thresholds at construction; `Hearth` is explicit only (it returns to the
/// bind point, never to an arbitrary hotspot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TravelMode {
    Walk,
    Mount,
    Flight,
    Hearth,
}

impl TravelMode {
    /// Bench-stable name recorded alongside the skill.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            TravelMode::Walk => "walk",
            TravelMode::Mount => "mount",
            TravelMode::Flight => "flight",
            TravelMode::Hearth => "hearth",
        }
    }
}

/// Get from A to B over distance. Handles mounting, flight paths, and
/// hearthstone; fails stuck when the snapshot stops shrinking; the runner
/// interrupts it when attacked (`interrupt_on_combat` stays true).
pub struct Travel {
    dest_x: f32,
    dest_y: f32,
    dest_z: f32,
    mode: TravelMode,
    timeout_budget_s: f32,
    last_dist_yd: Option<f32>,
    still_ticks: u32,
    interrupted: bool,
}

impl Travel {
    /// Auto-selects the mode from the distance thresholds:
    /// at/above `travel_flight_above_yd` flies, at/above
    /// `travel_mount_within_yd` mounts, below walks.
    #[must_use]
    pub fn plan_mode(dist_yd: f32, tune: &BotTuning) -> TravelMode {
        if dist_yd >= tune.travel_flight_above_yd {
            TravelMode::Flight
        } else if dist_yd >= tune.travel_mount_within_yd {
            TravelMode::Mount
        } else {
            TravelMode::Walk
        }
    }

    fn budget_for(mode: TravelMode, dist_yd: f32, tune: &BotTuning) -> f32 {
        let estimate = match mode {
            TravelMode::Walk => dist_yd / RUN_SPEED_YPS,
            TravelMode::Mount => dist_yd / (RUN_SPEED_YPS * MOUNT_MULT),
            TravelMode::Flight => dist_yd / FLIGHT_SPEED_YPS,
            TravelMode::Hearth => HEARTH_CAST_S,
        } + TRAVEL_MARGIN_S;
        estimate.max(tune.skill_default_timeout_s)
    }

    /// Travels from `from` to `dest`, auto-selecting walk/mount/flight.
    #[must_use]
    pub fn new(from: [f32; 3], dest: [f32; 3], tune: &BotTuning) -> Self {
        let dist_yd = dist3(from[0], from[1], from[2], dest[0], dest[1], dest[2]);
        let mode = Self::plan_mode(dist_yd, tune);
        Self {
            dest_x: dest[0],
            dest_y: dest[1],
            dest_z: dest[2],
            mode,
            timeout_budget_s: Self::budget_for(mode, dist_yd, tune),
            last_dist_yd: None,
            still_ticks: 0,
            interrupted: false,
        }
    }

    /// Travels with an explicit mode (used for flight legs the planner
    /// sequenced, or tests pinning a mode).
    #[must_use]
    pub fn with_mode(from: [f32; 3], dest: [f32; 3], mode: TravelMode, tune: &BotTuning) -> Self {
        let dist_yd = dist3(from[0], from[1], from[2], dest[0], dest[1], dest[2]);
        Self {
            dest_x: dest[0],
            dest_y: dest[1],
            dest_z: dest[2],
            mode,
            timeout_budget_s: Self::budget_for(mode, dist_yd, tune),
            last_dist_yd: None,
            still_ticks: 0,
            interrupted: false,
        }
    }

    /// Hearths to the bind point. Never auto-selected: the destination is
    /// the bind point by construction, and it consumes the hearth cooldown.
    #[must_use]
    pub fn hearth(bind: [f32; 3], tune: &BotTuning) -> Self {
        Self {
            dest_x: bind[0],
            dest_y: bind[1],
            dest_z: bind[2],
            mode: TravelMode::Hearth,
            timeout_budget_s: Self::budget_for(TravelMode::Hearth, 0.0, tune),
            last_dist_yd: None,
            still_ticks: 0,
            interrupted: false,
        }
    }

    /// Selected mode (for trace context and tests).
    #[must_use]
    pub const fn mode(&self) -> TravelMode {
        self.mode
    }

    /// Destination (for drivers sequencing legs).
    #[must_use]
    pub const fn dest(&self) -> [f32; 3] {
        [self.dest_x, self.dest_y, self.dest_z]
    }

    fn dist(&self, ctx: &SituationContext) -> f32 {
        dist3(
            ctx.pos_x,
            ctx.pos_y,
            ctx.pos_z,
            self.dest_x,
            self.dest_y,
            self.dest_z,
        )
    }
}

impl BotSkill for Travel {
    fn name(&self) -> &'static str {
        "Travel"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        // Corpse/ghost movement belongs to DeathRecovery, not Travel.
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        self.dist(ctx) <= ctx.tune.travel_arrive_within_yd
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep {
        let dist_yd = self.dist(ctx);
        if dist_yd <= tune.travel_arrive_within_yd {
            return SkillStep::Done(SkillOutcome::Success);
        }
        match self.last_dist_yd {
            Some(last) if dist_yd >= last - TRAVEL_PROGRESS_EPS_YD => {
                self.still_ticks += 1;
            }
            _ => {
                self.still_ticks = 0;
                self.last_dist_yd = Some(dist_yd);
            }
        }
        if self.still_ticks >= u32::from(tune.travel_stuck_ticks).max(1) {
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck));
        }
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: the runner may call this on an already-idle skill
        // after a tick race. Stop movement, drop mount state.
        self.interrupted = true;
    }
}

// === Recover ===

/// Mana-user classes in 1.12 (warriors and rogues have no mana bar to
/// drink back). Unknown class ids (0) are treated as mana users so a
/// half-built snapshot never skips a drink it needs.
fn uses_mana(player_class: u8) -> bool {
    !matches!(player_class, 1 | 4)
}

/// Eat, drink, bandage, rebuff, feed/summon pet. One invocation tops the
/// latched needs to full (the oracle `recover` restores to full); the
/// driver applies regen between ticks. Interrupts cleanly when attacked
/// mid-drink: `interrupt_on_combat` stays true and `on_interrupt` drops the
/// channel state idempotently.
pub struct Recover {
    stuck: Option<SkillFailure>,
    drinking: bool,
}

impl Recover {
    /// Fresh invocation; needs latch from the snapshot on the first tick.
    #[must_use]
    pub fn new() -> Self {
        Self {
            stuck: None,
            drinking: false,
        }
    }

    /// Whether the bot is mid-channel (for tests asserting the clean
    /// mid-drink interrupt drops channel state).
    #[must_use]
    pub const fn is_drinking(&self) -> bool {
        self.drinking
    }

    fn needs_eat(ctx: &SituationContext, tune: &BotTuning) -> bool {
        ctx.health_pct < tune.recover_eat_below_health * FULL_PCT
    }

    fn needs_drink(ctx: &SituationContext, tune: &BotTuning) -> bool {
        uses_mana(ctx.player_class) && ctx.mana_pct < tune.recover_drink_below_mana * FULL_PCT
    }
}

impl Default for Recover {
    fn default() -> Self {
        Self::new()
    }
}

impl BotSkill for Recover {
    fn name(&self) -> &'static str {
        "Recover"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        // Sitting to eat/drink mid-fight is death; the runner would
        // interrupt on the first combat tick anyway, so refuse the start.
        if ctx.in_combat {
            return Err(SkillFailure::PreconditionFailed);
        }
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        let ate = !Self::needs_eat(ctx, &ctx.tune) || ctx.health_pct >= FULL_PCT - BAR_FULL_EPS;
        let drank = !Self::needs_drink(ctx, &ctx.tune) || ctx.mana_pct >= FULL_PCT - BAR_FULL_EPS;
        ate && drank && !ctx.buffs_expired && !ctx.pet_needs_summon && !ctx.pet_needs_feed
    }

    fn timeout_s(&self, tune: &BotTuning) -> f32 {
        // Worst case: a fully drained bar at the oracle regen rate, plus
        // margin for bandage/rebuff/pet steps.
        (FULL_PCT / (tune.recover_rate_pct_per_s * FULL_PCT) + RECOVER_MARGIN_S)
            .max(tune.skill_default_timeout_s)
    }

    fn on_tick(&mut self, ctx: &SituationContext, tune: &BotTuning) -> SkillStep {
        if let Some(failure) = self.stuck {
            return SkillStep::Done(SkillOutcome::Failed(failure));
        }
        // Missing consumables for a latched need is Stuck (cannot make
        // progress), not a timeout: it fires fast and names the cause.
        // Bandages supplement but never replace a meal.
        if Self::needs_eat(ctx, tune) && !ctx.has_food {
            self.stuck = Some(SkillFailure::Stuck);
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck));
        }
        if Self::needs_drink(ctx, tune) && !ctx.has_water {
            self.stuck = Some(SkillFailure::Stuck);
            return SkillStep::Done(SkillOutcome::Failed(SkillFailure::Stuck));
        }
        if self.is_complete(ctx) {
            self.drinking = false;
            return SkillStep::Done(SkillOutcome::Success);
        }
        // Still has work: channel (eat/drink) until the driver reports
        // full bars and cleared flags.
        self.drinking = true;
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Clean mid-drink interrupt: drop the channel. Idempotent.
        self.drinking = false;
    }
}

// === DeathRecovery ===

/// How this invocation returns to life. Corpse runs reclaim the body;
/// spirit healers resurrect at the cost of rez sickness. The planner picks
/// by attempt count against `death_max_corpse_attempts` and passes the
/// count in, so attempts accumulate across invocations instead of
/// resetting each time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathRecoveryMode {
    CorpseRun,
    SpiritHealer,
}

impl DeathRecoveryMode {
    /// Bench-stable name recorded alongside the skill.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            DeathRecoveryMode::CorpseRun => "corpse_run",
            DeathRecoveryMode::SpiritHealer => "spirit_healer",
        }
    }
}

/// Corpse run versus spirit healer. Completes when the snapshot reports
/// the bot alive again; the driver (corpse reclaim or spirit rez) moves
/// the world between ticks. Combat-immune: a corpse/ghost is not
/// preempted by combat ticks.
pub struct DeathRecovery {
    mode: DeathRecoveryMode,
    timeout_budget_s: f32,
}

impl DeathRecovery {
    /// `prior_corpse_attempts` counts failed corpse runs for this death.
    /// At `death_max_corpse_attempts` (or when the corpse is unrecoverable)
    /// the bot takes the spirit healer instead of running again.
    #[must_use]
    pub fn new(prior_corpse_attempts: u8, corpse_recoverable: bool, tune: &BotTuning) -> Self {
        let mode = if corpse_recoverable && prior_corpse_attempts < tune.death_max_corpse_attempts {
            DeathRecoveryMode::CorpseRun
        } else {
            DeathRecoveryMode::SpiritHealer
        };
        // Corpse runs pay the oracle ghost wait plus the default budget;
        // spirit rez is quick.
        let timeout_budget_s = match mode {
            DeathRecoveryMode::CorpseRun => tune.skill_default_timeout_s + GHOST_WAIT_S,
            DeathRecoveryMode::SpiritHealer => tune.skill_default_timeout_s,
        };
        Self {
            mode,
            timeout_budget_s,
        }
    }

    /// Selected mode (for trace context and tests).
    #[must_use]
    pub const fn mode(&self) -> DeathRecoveryMode {
        self.mode
    }
}

impl BotSkill for DeathRecovery {
    fn name(&self) -> &'static str {
        "DeathRecovery"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if !(ctx.is_dead || ctx.is_ghost) {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        !ctx.is_dead && !ctx.is_ghost
    }

    fn timeout_s(&self, _tune: &BotTuning) -> f32 {
        self.timeout_budget_s
    }

    fn interrupt_on_combat(&self) -> bool {
        false
    }

    fn on_tick(&mut self, ctx: &SituationContext, _tune: &BotTuning) -> SkillStep {
        if self.is_complete(ctx) {
            return SkillStep::Done(SkillOutcome::Success);
        }
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Nothing channelled; idempotent by construction.
    }
}

// === Disengage ===

/// Flee or reset a pull gone wrong instead of dying in place. Completes
/// when the snapshot reports out of combat (fled, feigned, vanished, or
/// the pack leashed); the world moves the bot toward `has_flee_target`
/// between ticks. Combat-immune: this skill IS the combat response, so a
/// combat tick must never preempt it.
pub struct Disengage {
    interrupted: bool,
}

impl Disengage {
    /// Fresh invocation.
    #[must_use]
    pub fn new() -> Self {
        Self { interrupted: false }
    }
}

impl Default for Disengage {
    fn default() -> Self {
        Self::new()
    }
}

impl BotSkill for Disengage {
    fn name(&self) -> &'static str {
        "Disengage"
    }

    fn check_preconditions(&self, ctx: &SituationContext) -> Result<(), SkillFailure> {
        if ctx.is_dead || ctx.is_ghost {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !(ctx.in_combat || ctx.is_being_meleed) {
            return Err(SkillFailure::PreconditionFailed);
        }
        if !ctx.has_flee_target {
            return Err(SkillFailure::PreconditionFailed);
        }
        Ok(())
    }

    fn is_complete(&self, ctx: &SituationContext) -> bool {
        !ctx.in_combat
    }

    fn interrupt_on_combat(&self) -> bool {
        false
    }

    fn on_tick(&mut self, ctx: &SituationContext, _tune: &BotTuning) -> SkillStep {
        if self.is_complete(ctx) {
            return SkillStep::Done(SkillOutcome::Success);
        }
        SkillStep::InProgress
    }

    fn on_interrupt(&mut self, _by: &'static str) {
        // Idempotent: stop flee movement.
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

    // === Travel ===

    #[test]
    fn travel_mode_thresholds_follow_tuning() {
        let tune = BotTuning::default();
        assert_eq!(Travel::plan_mode(10.0, &tune), TravelMode::Walk);
        assert_eq!(
            Travel::plan_mode(tune.travel_mount_within_yd, &tune),
            TravelMode::Mount
        );
        assert_eq!(
            Travel::plan_mode(tune.travel_flight_above_yd, &tune),
            TravelMode::Flight
        );
        assert_eq!(Travel::plan_mode(5000.0, &tune), TravelMode::Flight);
    }

    #[test]
    fn travel_reaches_destination_with_success_trace() {
        let (mut ctx, tune) = ctx();
        ctx.pos_x = 0.0;
        let dest = [100.0, 0.0, 0.0];
        let skill = Travel::new([ctx.pos_x, ctx.pos_y, ctx.pos_z], dest, &tune);
        assert_eq!(skill.mode(), TravelMode::Mount);
        let mut runner = SkillRunner::new();
        runner.start(Box::new(skill), &ctx, &tune, 0.0).unwrap();
        // Walk the snapshot toward the destination; the skill observes.
        ctx.pos_x = 50.0;
        assert!(runner.tick(&ctx, &tune, 5.0).is_none());
        ctx.pos_x = 99.0;
        let done = runner.tick(&ctx, &tune, 12.0).expect("arrives");
        assert_eq!(done.skill, "Travel");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(12.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
        assert!(line.contains("\"reason\":null"), "{line}");
    }

    #[test]
    fn travel_hearth_mode_names_bench_stable_mode() {
        let tune = BotTuning::default();
        let skill = Travel::hearth([0.0, 0.0, 0.0], &tune);
        assert_eq!(skill.mode(), TravelMode::Hearth);
        assert_eq!(skill.mode().as_str(), "hearth");
        assert_eq!(TravelMode::Mount.as_str(), "mount");
        assert_eq!(TravelMode::Flight.as_str(), "flight");
        assert_eq!(TravelMode::Walk.as_str(), "walk");
    }

    #[test]
    fn travel_stuck_fires_named_failure_with_trace() {
        let (mut ctx, tune) = ctx();
        ctx.pos_x = 0.0;
        let skill = Travel::new([0.0, 0.0, 0.0], [500.0, 0.0, 0.0], &tune);
        let mut runner = SkillRunner::new();
        runner.start(Box::new(skill), &ctx, &tune, 0.0).unwrap();
        // Snapshot never moves: stuck after `travel_stuck_ticks` still ticks.
        let mut done = None;
        for t in 1..=10 {
            done = runner.tick(&ctx, &tune, f64::from(t));
            if done.is_some() {
                break;
            }
        }
        let done = done.expect("stuck fires");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::Stuck));
        let line = bench_trace::skill_end(4.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"reason\":\"stuck\""), "{line}");
    }

    #[test]
    fn travel_refuses_dead_bot() {
        let (mut ctx, tune) = ctx();
        ctx.is_ghost = true;
        let skill = Travel::new([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], &tune);
        assert_eq!(
            run_skill(skill, &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
    }

    #[test]
    fn travel_interrupted_when_attacked_with_handoff() {
        let (mut ctx, tune) = ctx();
        let skill = Travel::new([0.0, 0.0, 0.0], [500.0, 0.0, 0.0], &tune);
        let mut runner = SkillRunner::new();
        runner.start(Box::new(skill), &ctx, &tune, 0.0).unwrap();
        ctx.in_combat = true;
        let done = runner.tick(&ctx, &tune, 1.0).expect("combat preempts");
        assert_eq!(done.outcome, SkillOutcome::Interrupted { by: "Combat" });
        assert_eq!(
            runner.last_handoff(),
            Some(crate::skill::SkillHandoff {
                from: "Travel",
                by: "Combat",
            })
        );
    }

    #[test]
    fn travel_timeout_fires_on_endless_walk() {
        let (mut ctx, tune) = ctx();
        let dest = [5000.0, 0.0, 0.0];
        let budget = Travel::new([0.0, 0.0, 0.0], dest, &tune).timeout_s(&tune);
        let skill = Travel::new([0.0, 0.0, 0.0], dest, &tune);
        let mut runner = SkillRunner::new();
        runner.start(Box::new(skill), &ctx, &tune, 0.0).unwrap();
        // Keep moving (never stuck) but never arrive before the budget.
        let budget_f64 = f64::from(budget);
        let mut t = 0.0;
        while t < budget_f64 - 1.0 {
            t += 1.0;
            ctx.pos_x += 1.0;
            assert!(runner.tick(&ctx, &tune, t).is_none());
        }
        let done = runner
            .tick(&ctx, &tune, budget_f64)
            .expect("deadline fires");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::Timeout));
    }

    // === Recover ===

    fn hungry_ctx() -> (SituationContext, BotTuning) {
        let (mut ctx, tune) = ctx();
        ctx.player_class = 5; // priest: eats and drinks
        ctx.health_pct = 40.0;
        ctx.mana_pct = 20.0;
        ctx.has_food = true;
        ctx.has_water = true;
        ctx.tune = tune.clone();
        (ctx, tune)
    }

    #[test]
    fn recover_full_cycle_succeeds_with_trace() {
        let (mut ctx, tune) = hungry_ctx();
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Recover::new()), &ctx, &tune, 0.0)
            .unwrap();
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        // Driver restores the bars between ticks; flags already clear.
        ctx.health_pct = 100.0;
        ctx.mana_pct = 100.0;
        ctx.tune = tune.clone();
        let done = runner.tick(&ctx, &tune, 25.0).expect("topped off");
        assert_eq!(done.skill, "Recover");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(25.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
    }

    #[test]
    fn recover_stuck_without_food_names_cause() {
        let (mut ctx, tune) = hungry_ctx();
        ctx.has_food = false;
        let done = run_skill(Recover::new(), &ctx, &tune, 0.0)
            .expect("starts")
            .expect("stuck fast");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::Stuck));
        let line = bench_trace::skill_end(0.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"reason\":\"stuck\""), "{line}");
    }

    #[test]
    fn recover_warrior_ignores_mana_bar() {
        let (mut ctx, tune) = ctx();
        ctx.player_class = 1; // warrior: no mana bar to drink back
        ctx.health_pct = 100.0;
        ctx.mana_pct = 0.0;
        ctx.tune = tune.clone();
        let done = run_skill(Recover::new(), &ctx, &tune, 0.0)
            .expect("starts")
            .expect("already complete");
        assert_eq!(done.outcome, SkillOutcome::Success);
    }

    #[test]
    fn recover_refuses_start_in_combat() {
        let (mut ctx, tune) = hungry_ctx();
        ctx.in_combat = true;
        assert_eq!(
            run_skill(Recover::new(), &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
    }

    #[test]
    fn recover_interrupted_mid_drink_drops_channel() {
        let (mut ctx, tune) = hungry_ctx();
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Recover::new()), &ctx, &tune, 0.0)
            .unwrap();
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        // An add arrives mid-drink: runner interrupts, channel drops, a
        // fresh invocation starts clean after the fight.
        ctx.in_combat = true;
        let done = runner.tick(&ctx, &tune, 2.0).expect("add preempts");
        assert_eq!(done.outcome, SkillOutcome::Interrupted { by: "Combat" });
        assert_eq!(
            runner.last_handoff(),
            Some(crate::skill::SkillHandoff {
                from: "Recover",
                by: "Combat",
            })
        );
        ctx.in_combat = false;
        runner
            .start(Box::new(Recover::new()), &ctx, &tune, 3.0)
            .unwrap();
        assert_eq!(runner.active_name(), Some("Recover"));
    }

    #[test]
    fn recover_rebuff_and_pet_flags_block_completion() {
        let (mut ctx, tune) = ctx();
        ctx.health_pct = 100.0;
        ctx.mana_pct = 100.0;
        ctx.buffs_expired = true;
        ctx.tune = tune.clone();
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Recover::new()), &ctx, &tune, 0.0)
            .unwrap();
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        ctx.buffs_expired = false;
        ctx.tune = tune.clone();
        let done = runner.tick(&ctx, &tune, 2.0).expect("rebuffed");
        assert_eq!(done.outcome, SkillOutcome::Success);
    }

    // === DeathRecovery ===

    fn ghost_ctx() -> (SituationContext, BotTuning) {
        let (mut ctx, tune) = ctx();
        ctx.is_dead = true;
        ctx.is_ghost = true;
        ctx.corpse_recoverable = true;
        (ctx, tune)
    }

    #[test]
    fn death_recovery_corpse_run_completes_on_rez() {
        let (mut ctx, tune) = ghost_ctx();
        let skill = DeathRecovery::new(0, true, &tune);
        assert_eq!(skill.mode(), DeathRecoveryMode::CorpseRun);
        let mut runner = SkillRunner::new();
        runner.start(Box::new(skill), &ctx, &tune, 0.0).unwrap();
        assert!(runner.tick(&ctx, &tune, 60.0).is_none());
        ctx.is_dead = false;
        ctx.is_ghost = false;
        let done = runner.tick(&ctx, &tune, 130.0).expect("reclaimed");
        assert_eq!(done.skill, "DeathRecovery");
        assert_eq!(done.outcome, SkillOutcome::Success);
    }

    #[test]
    fn death_recovery_spirit_healer_after_max_attempts() {
        let tune = BotTuning::default();
        assert_eq!(
            DeathRecovery::new(tune.death_max_corpse_attempts, true, &tune).mode(),
            DeathRecoveryMode::SpiritHealer
        );
        assert_eq!(
            DeathRecovery::new(0, false, &tune).mode(),
            DeathRecoveryMode::SpiritHealer
        );
        assert_eq!(DeathRecoveryMode::SpiritHealer.as_str(), "spirit_healer");
        assert_eq!(DeathRecoveryMode::CorpseRun.as_str(), "corpse_run");
    }

    #[test]
    fn death_recovery_refuses_living_bot() {
        let (ctx, tune) = ctx();
        let skill = DeathRecovery::new(0, true, &tune);
        assert_eq!(
            run_skill(skill, &ctx, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
    }

    #[test]
    fn death_recovery_survives_combat_ticks() {
        let (mut ctx, tune) = ghost_ctx();
        ctx.in_combat = true; // stale flag on the corpse must not preempt
        let mut runner = SkillRunner::new();
        runner
            .start(
                Box::new(DeathRecovery::new(0, true, &tune)),
                &ctx,
                &tune,
                0.0,
            )
            .unwrap();
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        assert_eq!(runner.active_name(), Some("DeathRecovery"));
    }

    // === Disengage ===

    fn losing_ctx() -> (SituationContext, BotTuning) {
        let (mut ctx, tune) = ctx();
        ctx.in_combat = true;
        ctx.is_being_meleed = true;
        ctx.has_flee_target = true;
        ctx.health_pct = 18.0;
        (ctx, tune)
    }

    #[test]
    fn disengage_escape_succeeds_with_trace() {
        let (mut ctx, tune) = losing_ctx();
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Disengage::new()), &ctx, &tune, 0.0)
            .unwrap();
        // Combat-immune: combat ticks never preempt the flee.
        assert!(runner.tick(&ctx, &tune, 1.0).is_none());
        ctx.in_combat = false;
        let done = runner.tick(&ctx, &tune, 2.0).expect("escaped");
        assert_eq!(done.skill, "Disengage");
        assert_eq!(done.outcome, SkillOutcome::Success);
        let line = bench_trace::skill_end(2.0, "run-1", "Brannock", 11, done.skill, done);
        assert!(line.contains("\"outcome\":\"success\""), "{line}");
    }

    #[test]
    fn disengage_refuses_without_fight_or_flee_target() {
        let (idle, tune) = ctx();
        assert_eq!(
            run_skill(Disengage::new(), &idle, &tune, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
        let (mut ctx2, tune2) = ctx();
        ctx2.in_combat = true;
        // No flee target: nowhere to run.
        assert_eq!(
            run_skill(Disengage::new(), &ctx2, &tune2, 0.0),
            Err(SkillFailure::PreconditionFailed)
        );
    }

    #[test]
    fn disengage_timeout_when_never_escapes() {
        let (mut fleeing, mut tune) = losing_ctx();
        tune.skill_default_timeout_s = 5.0;
        let mut runner = SkillRunner::new();
        runner
            .start(Box::new(Disengage::new()), &fleeing, &tune, 0.0)
            .unwrap();
        assert!(runner.tick(&fleeing, &tune, 4.9).is_none());
        fleeing.health_pct = 10.0;
        let done = runner.tick(&fleeing, &tune, 5.0).expect("deadline fires");
        assert_eq!(done.outcome, SkillOutcome::Failed(SkillFailure::Timeout));
    }

    #[test]
    #[allow(clippy::float_cmp)] // exact decimal-literal round-trip
    fn timeout_budgets_derive_from_tuning() {
        let tune = BotTuning::default();
        // Full-bar regen at the oracle rate plus the step margin.
        assert_eq!(
            Recover::new().timeout_s(&tune),
            (100.0 / (tune.recover_rate_pct_per_s * 100.0) + 20.0).max(30.0)
        );
        assert_eq!(
            DeathRecovery::new(0, true, &tune).timeout_s(&tune),
            tune.skill_default_timeout_s + 120.0
        );
        assert_eq!(
            DeathRecovery::new(99, true, &tune).timeout_s(&tune),
            tune.skill_default_timeout_s
        );
        // Disengage inherits the shared default (a flee must resolve fast;
        // the runner deadline enforces it).
        assert_eq!(
            Disengage::new().timeout_s(&tune),
            tune.skill_default_timeout_s
        );
    }

    #[test]
    fn skill_names_cover_the_new_cluster() {
        for name in ["Travel", "Recover", "DeathRecovery", "Disengage"] {
            assert!(crate::skill::SKILL_NAMES.contains(&name), "{name}");
        }
    }
}
